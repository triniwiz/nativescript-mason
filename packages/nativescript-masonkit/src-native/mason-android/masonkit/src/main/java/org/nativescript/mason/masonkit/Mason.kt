package org.nativescript.mason.masonkit

import android.content.Context
import android.content.res.Resources
import android.text.TextPaint
import android.util.Log
import com.google.gson.Gson
import dalvik.annotation.optimization.CriticalNative
import org.nativescript.fontmanager.FontFace
import org.nativescript.fontmanager.FontFaceSet
import org.nativescript.mason.masonkit.enums.TextType
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.PointerEvent
import java.lang.ref.WeakReference
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.UUID
import java.util.WeakHashMap
import java.util.concurrent.ConcurrentHashMap


/** Style slots per arena chunk; matches Rust's SLOTS_PER_CHUNK. */
private const val STYLE_SLOTS_PER_CHUNK = 64

class Mason {
  internal val gc by lazy {
    GC(this)
  }

  internal val nativePtr by lazy {
    nativeInit()
  }
  private var isAlive = true

  /** The arena's chunks, fetched once each; they never move while this Mason is alive. */
  private val styleChunks = ArrayList<ByteBuffer>()

  // ConcurrentHashMap: written from the UI thread on node creation but removed
  // from GC.kt's Cleaner/PhantomReference callback thread — a plain HashMap
  // raced between those two can corrupt its bucket list and hang a lookup.
  internal val nodes = ConcurrentHashMap<Long, WeakReference<Node>>()
  private val viewNodes = WeakHashMap<android.view.View, WeakReference<Node>>()

  private val nodeEventListeners =
    WeakHashMap<Node, MutableMap<String, MutableMap<UUID, (Event) -> Unit>>>()

  // Pointer listeners added and not removed; until one exists touches skip pointer dispatch.
  internal var pointerListenerCount = 0

  // True while Rust holds a lock during compute — prevents re-entrant
  // compute calls on the UI thread (e.g. layout → dirty → layout).
  @JvmField
  internal var inCompute = false

  private class PendingStyleRecords(val node: Node, val pointer: Long, var textChanges: StateKeys)
  private val pendingStyleRecords = LinkedHashMap<Style, PendingStyleRecords>()

  internal fun deferStyleRecords(style: Style, kind: StyleRecordKind? = null, textChanges: StateKeys = StateKeys.NONE) {
    val node = style.node
    val recordChange = when (kind) {
      StyleRecordKind.TEXT_SHADOW -> StateKeys.TEXT_SHADOWS
      StyleRecordKind.FONT_FEATURES -> StateKeys.FONT_FEATURE_SETTINGS
      else -> StateKeys.NONE
    }
    val textChange = textChanges or recordChange
    val pending = pendingStyleRecords[style]
    if (pending != null && pending.node === node && pending.pointer == node.nativePtr) {
      pending.textChanges = pending.textChanges or textChange
    } else {
      pendingStyleRecords[style] = PendingStyleRecords(node, node.nativePtr, textChange)
    }
  }

  internal var computeEpoch = 0
    private set

  internal fun beginCompute() {
    inCompute = true
  }

  internal fun endCompute() {
    inCompute = false
    computeFinished()
    TextEngine.runDeferredClears()
    if (pendingStyleRecords.isEmpty()) return
    val pending = pendingStyleRecords.filter { (style, write) ->
      style.node === write.node && write.pointer != 0L && write.node.nativePtr == write.pointer
    }
    pendingStyleRecords.clear()
    for (style in pending.keys) style.prepareMut()
    nativeFlushStyleCssRecords(nativePtr)
    for ((style, write) in pending) {
      if (write.textChanges.low != 0L || write.textChanges.high != 0L) {
        style.notifyTextStyleChanged(write.textChanges)
      }
    }
  }

  internal fun computeFinished() {
    computeEpoch++
  }

  var scale: Float = Resources.getSystem().displayMetrics.density
    private set

  private var appResources: Resources? = null

  /**
   * The display metrics text converts font sizes with. Views outlive an Activity relaunch, and
   * their own resources keep the old density, so this prefers the application's.
   */
  internal fun displayMetrics(view: android.view.View?): android.util.DisplayMetrics =
    appResources?.displayMetrics ?: view?.resources?.displayMetrics ?: Resources.getSystem().displayMetrics

  /**
   * The context CSS relative units resolve against, mirroring the TS side's
   * `units.ts`. `rem` needs a root font size (the CSS default is 16) and
   * `vw`/`vh`/`vmin`/`vmax` need the viewport, which is 0 until it is known —
   * an unresolvable viewport unit collapses to 0 rather than silently becoming
   * a bare number in the wrong unit.
   */
  var rootFontSize: Float = Constants.DEFAULT_FONT_SIZE.toFloat()

  var viewportWidth: Float = Resources.getSystem().displayMetrics.widthPixels / scale

  var viewportHeight: Float = Resources.getSystem().displayMetrics.heightPixels / scale

  /** Told the new viewport (CSS px) when a configuration change resizes it. */
  fun interface ViewportListener {
    fun onViewportChanged(width: Float, height: Float)
  }

  var viewportListener: ViewportListener? = null

  private var viewportCallbacks: android.content.ComponentCallbacks? = null

  /** Follow rotation and resizes from now on, so viewport units resolve against the current size. */
  fun watchViewport(context: Context) {
    val app = context.applicationContext ?: context
    appResources = app.resources
    updateViewport(app)
    if (viewportCallbacks != null) return
    val callbacks = object : android.content.ComponentCallbacks {
      override fun onConfigurationChanged(newConfig: android.content.res.Configuration) = updateViewport(app)

      @Deprecated("Deprecated in Java")
      override fun onLowMemory() {}
    }
    app.registerComponentCallbacks(callbacks)
    viewportCallbacks = callbacks
  }

  /** The display's real size, as `Screen.mainScreen` reports it. */
  @Suppress("DEPRECATION")
  fun updateViewport(context: Context) {
    val wm = context.getSystemService(Context.WINDOW_SERVICE) as? android.view.WindowManager ?: return
    val metrics = android.util.DisplayMetrics()
    wm.defaultDisplay.getRealMetrics(metrics)
    if (metrics.density <= 0f) return
    // A density change (Settings > Display size) relaunches the Activity; the listener
    // hears of it before the views are styled again, even when the viewport in dp is unchanged.
    val densityChanged = metrics.density != scale
    if (densityChanged) {
      setDeviceScale(metrics.density)
      refreshTextMetrics()
    }
    setViewport(metrics.widthPixels / metrics.density, metrics.heightPixels / metrics.density, densityChanged)
  }

  // Text sized at the old density (font px, the paint's density) is sized again.
  private fun refreshTextMetrics() {
    val keys = StateKeys.ALL_TEXT
    for (ref in nodes.values) {
      val view = ref.get()?.view as? TextView ?: continue
      view.onChange(keys.low, keys.high)
      view.requestLayout()
      view.invalidate()
    }
  }

  @JvmOverloads
  fun setViewport(width: Float, height: Float, force: Boolean = false) {
    if (!force && width == viewportWidth && height == viewportHeight) return
    viewportWidth = width
    viewportHeight = height
    HTMLParser.refreshViewportStyles(this)
    viewportListener?.onViewportChanged(width, height)
  }

  init {
    nativeSetDeviceScale(nativePtr, scale)

    // set default style font metrics
    val buffer = styleSlot(0)

    fun setFontData(face: FontFace) {
      buffer?.let {
        val paint = TextPaint().apply {
          textSize =
            Constants.DEFAULT_FONT_SIZE * scale
          this.typeface = face.font
        }

        val fm = paint.fontMetrics

        // Android reports a negative `ascent` and positive `descent`.
        // Convert `ascent` to a positive distance for downstream sizing
        // (consumers expect positive metric values).
        val ascent = -fm.ascent
        val descent = fm.descent
        val leading = fm.leading

        val xBounds = android.graphics.Rect()

        val capBounds = android.graphics.Rect()

        // Android doesn't directly expose x-height or cap-height
        // We approximate them based on the font
        val xHeight = Style.getXHeight(paint, xBounds) ?: (ascent * 0.5f)
        val capHeight = Style.getCapHeight(paint, capBounds) ?: (ascent * 0.7f)

        it.putFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET, ascent)
        it.putFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET, descent)
        it.putFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, xHeight)
        it.putFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET, leading)
        it.putFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, capHeight)
      }
    }

    val defaultFont = FontFace("sans-serif")
    FontFaceSet.instance.addOnLoadingDoneListener { face ->
      if (face == defaultFont) {
        setFontData(face)
      }
    }
    FontFaceSet.instance.add(defaultFont)
    defaultFont.addOnReloadListener { face, error ->
      setFontData(face)
    }
  }

  internal var mHtmlParser: HTMLParser? = null

  fun getHtmlParser(context: Context): HTMLParser? {
    if (mHtmlParser == null) {
      mHtmlParser = HTMLParser(this, context)
    }
    return mHtmlParser
  }

  fun drain() {
    gc.drain()
  }

  private fun track(native: NativeObject) {
    gc.track(native)
  }

  fun setDeviceScale(value: Float) {
    scale = value
    nativeSetDeviceScale(nativePtr, value)
  }

  fun clear() {
    TextEngine.forgetPreparedTexts(this)
    pendingStyleRecords.clear()
    nativeClear(nativePtr)
  }

  fun getNativePtr(): Long {
    return nativePtr
  }

  fun printTree(node: Node) {
    nativePrintTree(nativePtr, node.nativePtr)
  }

  /** Public wrapper for native float rects (convenience for JVM callers). */
  fun getFloatRects(node: Node): FloatArray {
    return NativeHelpers.nativeNodeGetFloatRects(nativePtr, node.nativePtr)
  }

  /** Public wrapper to retrieve Android ids associated with float rects. */
  fun getFloatRectAndroidIds(node: Node): IntArray {
    return NativeHelpers.nativeNodeGetFloatRectAndroidIds(nativePtr, node.nativePtr)
  }

  fun printArenaStats() {
    nativePrintArenaStats(nativePtr)
  }

  fun debugStats(): Map<String, Long> {
    val native = nativeDebugStats(nativePtr)
    return linkedMapOf(
      "liveNodes" to native[0],
      "totalBuffers" to native[1],
      "activeBuffers" to native[2],
      "sharedBuffers" to native[3],
      "freeSlots" to native[4],
      "bufferMemory" to native[5],
      "trackedNodes" to nodes.size.toLong(),
      "objectManager" to ObjectManager.shared.size.toLong(),
    )
  }

  fun addEventListener(
    node: Node,
    type: String,
    listener: (Event) -> Unit
  ): UUID {
    val id = UUID.randomUUID()

    val byType = nodeEventListeners.getOrPut(node) { mutableMapOf() }
    val byId = byType.getOrPut(type) { mutableMapOf() }

    byId[id] = listener
    if (type in PointerEvent.TYPES) pointerListenerCount++
    if (LOG_EVENTS) {
      Log.d("Mason", "addEventListener node=${node.objectId()} type=$type id=$id")
    }
    return id
  }

  fun removeEventListener(
    node: Node,
    type: String,
    id: UUID
  ) {
    val removed = nodeEventListeners[node]
      ?.get(type)
      ?.remove(id)
    if (removed != null && type in PointerEvent.TYPES && pointerListenerCount > 0) pointerListenerCount--
  }

  /** Calls only the target's own listeners, for events that don't bubble (scroll, scrollend). */
  internal fun dispatchAtTarget(event: Event) {
    val node = event.target?.node ?: return
    val listeners = nodeEventListeners[node]?.get(event.type)?.values?.toList() ?: return
    for (listener in listeners) {
      if (event.immediatePropagationStopped) break
      listener(event)
    }
  }

  internal fun hasListener(node: Node, type: String): Boolean =
    nodeEventListeners[node]?.get(type)?.isNotEmpty() == true

  /** True when [node] or one of its ancestors listens for [type]. */
  internal fun hasListenerOnPath(node: Node, type: String): Boolean {
    var current: Node? = node
    while (current != null) {
      if (nodeEventListeners[current]?.get(type)?.isNotEmpty() == true) return true
      current = current.parent
    }
    return false
  }

  /** True when [node] or one of its ancestors listens for any of [types]. */
  internal fun hasListenerOnPath(node: Node, types: Set<String>): Boolean {
    var current: Node? = node
    while (current != null) {
      val byType = nodeEventListeners[current]
      if (byType != null && types.any { byType[it]?.isNotEmpty() == true }) return true
      current = current.parent
    }
    return false
  }

  fun dispatch(event: Event) {
    if (LOG_EVENTS) {
      Log.d("Mason", "dispatch type=${event.type} target=${event.target?.node?.objectId()}")
    }
    val path = mutableListOf<Node>()
    var current: Node? = event.target?.node
    while (current != null) {
      path.add(current)
      current = current.parent
    }

    for (node in path) {
      if (event.propagationStopped) break

      val listeners =
        nodeEventListeners[node]
          ?.get(event.type)
          ?.values
          ?.toList()
          ?: continue

      if (LOG_EVENTS) {
        Log.d("Mason", "dispatch: invoking ${listeners.size} listeners on node=${node.objectId()}")
      }
      for (listener in listeners) {
        if (event.immediatePropagationStopped) break
        listener(event)
      }
    }
    // The click's default action, unless it was prevented.
    if (event.type == "click" && !event.defaultPrevented) {
      event.target?.node?.let { Details.activate(it) }
    }
  }

  @JvmOverloads
  fun createNode(children: Array<Node>? = null, isAnonymous: Boolean = false): Node {
    val nodePtr = children?.let {
      NativeHelpers.nativeNodeNewWithChildren(
        nativePtr,
        children.map { it.nativePtr }.toLongArray(),
      )
    } ?: NativeHelpers.nativeNodeNew(nativePtr, isAnonymous)
    val node = Node(this, nodePtr).apply {
      children?.let {
        children.forEach {
          it.parent = this
          NativeHelpers.nativeSetAndroidNode(nativePtr, it.nativePtr, it.objectId)
        }
        this.children.addAll(children)
      }
      nodes[nodePtr] = WeakReference(this)
      this.isAnonymous = isAnonymous
    }

    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  fun createNode(measure: MeasureFunc, isAnonymous: Boolean = false): Node {
    val func = MeasureFuncImpl(WeakReference(measure))
    val nodePtr = NativeHelpers.nativeNodeNewWithContext(nativePtr, func.objectId, isAnonymous)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      measureFunc = measure
      measureFuncImpl = func
      this.isAnonymous = isAnonymous
    }
    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    drain()
    return node
  }

  @JvmOverloads
  fun createTextNode(children: Array<Node>? = null, isAnonymous: Boolean = false): Node {
    val nodePtr = children?.let {
      NativeHelpers.nativeNodeNewWithChildren(
        nativePtr, children.map { map ->
          if (map.nativePtr == 0L) {
            null
          } else {
            map.nativePtr
          }
        }.mapNotNull { it }.toLongArray()
      )
    } ?: NativeHelpers.nativeNodeNewText(nativePtr, isAnonymous)
    val node = Node(this, nodePtr).apply {
      children?.let {
        children.forEach {
          it.parent = this
          NativeHelpers.nativeSetAndroidNode(nativePtr, it.nativePtr, it.objectId)
        }
        this.children.addAll(children)
        this.isAnonymous = isAnonymous
      }
      nodes[nodePtr] = WeakReference(this)
    }

    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  fun createTextNode(measure: MeasureFunc, isAnonymous: Boolean = false): Node =
    createTextNode(isAnonymous = isAnonymous).apply {
      this.isAnonymous = isAnonymous
      setMeasureFunction(measure)
    }

  internal fun createTextEngineNode(textView: TextView, isAnonymous: Boolean): Node {
    val func = MeasureFuncImpl(WeakReference(textView))
    val nodePtr = NativeHelpers.nativeNodeNewTextWithContext(nativePtr, func.objectId, isAnonymous)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      measureFunc = textView
      measureFuncImpl = func
      this.isAnonymous = isAnonymous
    }

    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  fun createImageNode(measure: MeasureFunc): Node {
    val func = MeasureFuncImpl(WeakReference(measure))
    val nodePtr = NativeHelpers.nativeNodeNewImageWithContext(nativePtr, func.objectId)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      measureFunc = measure
      measureFuncImpl = func
    }
    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)


    track(node)

    return node
  }

  fun createButtonNode(measure: MeasureFunc): Node {
    val nodePtr = NativeHelpers.nativeNodeNewButton(nativePtr)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      setMeasureFunction(measure)
    }
    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  internal fun createTextEngineButtonNode(button: Button): Node {
    val func = MeasureFuncImpl(WeakReference(button))
    val nodePtr = NativeHelpers.nativeNodeNewButtonWithContext(nativePtr, func.objectId)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      measureFunc = button
      measureFuncImpl = func
    }
    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  fun createLineBreakNode(measure: MeasureFunc): Node {
    val func = MeasureFuncImpl(WeakReference(measure))
    val nodePtr = NativeHelpers.nativeNodeNewLineBreakWithContext(nativePtr, func.objectId)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      measureFunc = measure
      measureFuncImpl = func
    }
    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  fun createView(context: Context): View {
    return View(context, this)
  }

  @JvmOverloads
  fun createListView(context: Context, isOrdered: Boolean = false): ListView {
    return ListView(context, this).apply {
      this.isOrdered = isOrdered
    }
  }

  fun createListItemNode(measure: MeasureFunc): Node {
    val func = MeasureFuncImpl(WeakReference(measure))
    val nodePtr = NativeHelpers.nativeNodeNewListItemWithContext(nativePtr, func.objectId)
    val node = Node(this, nodePtr).apply {
      nodes[nodePtr] = WeakReference(this)
      measureFunc = measure
      measureFuncImpl = func
    }

    NativeHelpers.nativeSetAndroidNode(nativePtr, node.nativePtr, node.objectId)

    track(node)

    return node
  }

  fun createListItem(context: Context): Li {
    return Li(context, this)
  }

  @JvmOverloads
  fun createTextView(
    context: Context, type: TextType = TextType.None, isAnonymous: Boolean = false
  ): TextView {
    return TextView(context, this, type, isAnonymous)
  }

  fun createTextArea(context: Context): TextArea {
    return TextArea(context, this)
  }

  fun createImageView(context: Context): Img {
    return Img(context, this)
  }

  fun createScrollView(context: Context): Scroll {
    return Scroll(context, this)
  }

  fun createButton(
    context: Context,
  ): Button {
    return Button(context, this)
  }

  fun createBr(context: Context): Br {
    return Br(context, this)
  }

  @JvmOverloads
  fun createInput(context: Context, type: Input.Type = Input.Type.Text): Input {
    return Input(context, this, type)
  }

  fun configureStyleForView(view: android.view.View, block: (Style) -> Unit) {
    val node = nodeForView(view)
    node.style.inBatch = true
    block(node.style)
    node.style.inBatch = false
    node.style.updateNativeStyle()
  }

  fun nodeForView(view: android.view.View): Node {
    return when (view) {
      is Element -> {
        val existingRef = nodes[view.node.nativePtr]
        val existing = existingRef?.get()
        if (existing != null) {
          existing
        } else {
          val node = createNode().apply {
            this.view = view
          }
          nodes[view.node.nativePtr] = WeakReference(node)
          node
        }
      }

      else -> {
        val existingRef = viewNodes[view]
        val existing = existingRef?.get()
        if (existing != null) {
          existing
        } else {
          // is leaf to ensure it triggers android's view measure
          val node = createNode().apply {
            this.view = view
            setDefaultMeasureFunction()
          }
          viewNodes[view] = WeakReference(node)
          node
        }
      }
    }
  }

  /** The node of a foreign (non-Mason) view, if it has one; never creates it. */
  internal fun foreignNode(view: android.view.View): Node? = viewNodes[view]?.get()

  /** Commits a JS-written style buffer using four signed 32-bit dirty words, low to high. */
  fun syncStyleParts(view: android.view.View, lowLow: Int, lowHigh: Int, highLow: Int, highHigh: Int) {
    if (view is Element) {
      view.syncStyleParts(lowLow, lowHigh, highLow, highHigh)
      return
    }
    val low = (lowHigh.toLong() shl 32) or (lowLow.toLong() and 0xFFFFFFFFL)
    val high = (highHigh.toLong() shl 32) or (highLow.toLong() and 0xFFFFFFFFL)
    val node = nodeForView(view)
    node.style.setStateFromHalves(low, high)
    // Foreign views have no Element.invalidateLayout() to invalidate the leaf cache.
    node.dirty()
    node.getRootNode()?.computeCacheDirty = true
    view.requestLayout()
  }

  fun styleForView(view: android.view.View): Style {
    val node = nodeForView(view)
    return node.style
  }

  /**
   * Percentage width/height (a 0-1 fraction, NaN clears it) of a view Mason doesn't own, resolved
   * against its containing block.
   */
  fun setPercentWidth(view: android.view.View, fraction: Float) = setPercent(view, true, fraction)

  fun setPercentHeight(view: android.view.View, fraction: Float) = setPercent(view, false, fraction)

  private fun setPercent(view: android.view.View, horizontal: Boolean, fraction: Float) {
    if (view is Element) return
    val node = nodeForView(view)
    val size = if (fraction.isNaN()) Dimension.Auto else Dimension.Percent(fraction)
    if (horizontal) node.style.setSizeWidth(size) else node.style.setSizeHeight(size)
    // A leaf's style write doesn't invalidate its layout the way an Element's does.
    node.dirty()
    view.requestLayout()
  }

  fun styleForViewOrNode(viewOrNode: Any?): Style? {
    val view = viewOrNode as? android.view.View
    if (view != null) {
      val node = nodeForView(view)
      return node.style
    }
    val node = viewOrNode as? Node
    return node?.style
  }

  /** A direct ByteBuffer over one arena chunk of 64 style slots, or null past the last chunk. */
  fun styleChunk(chunk: Int): ByteBuffer? {
    while (styleChunks.size <= chunk) {
      val buffer = Style.nativeStyleChunk(nativePtr, styleChunks.size) ?: return null
      styleChunks.add(buffer.order(ByteOrder.nativeOrder()))
    }
    return styleChunks[chunk]
  }

  /** A ByteBuffer over style slot `slot`, sliced from its chunk. */
  internal fun styleSlot(slot: Int): ByteBuffer? {
    val chunk = styleChunk(slot / STYLE_SLOTS_PER_CHUNK) ?: return null
    val offset = (slot % STYLE_SLOTS_PER_CHUNK) * StyleKeys.STYLE_BUFFER_SIZE
    val view = chunk.duplicate()
    view.position(offset)
    view.limit(offset + StyleKeys.STYLE_BUFFER_SIZE)
    return view.slice().order(ByteOrder.nativeOrder())
  }

  /** The view's own style slot index (taking one if it shares a default), or -1 outside the shared Mason. */
  fun prepareStyleSlot(view: android.view.View): Int {
    if (this !== shared) return -1
    val style = (view as? Element)?.style ?: styleForViewOrNode(view) ?: return -1
    return style.prepareSlot()
  }

  fun requestLayout(node: Long) {
    nodes[node]?.get()?.style?.updateNativeStyle()
  }

  fun requestLayout(view: android.view.View) {
    if (view is Element) {
      view.style.updateNativeStyle()
    } else {
      viewNodes[view]?.get()?.style?.updateNativeStyle()
    }
  }


  @Synchronized
  @Throws(Throwable::class)
  protected fun finalize() {
    if (isAlive) {
      nativeDestroy(nativePtr)
      isAlive = false
    }
  }

  companion object {
    @JvmStatic

    @JvmStatic
    external fun nativeParseCss(
      value: String, kind: Int, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float, currentColor: Int
    ): DoubleArray?

    @JvmStatic
    external fun nativeApplyEffectBatch(
      mason: Long, node: Long, input: ByteArray, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float, currentColor: Int,
    ): Array<Any?>?

    @JvmStatic
    external fun nativeSetStyleCssRecords(
      mason: Long, node: Long, kind: Int, value: String, scale: Float, fontSize: Float,
      rootFontSize: Float, viewportWidth: Float, viewportHeight: Float, currentColor: Int
    ): DoubleArray?

    @JvmStatic
    private external fun nativeFlushStyleCssRecords(mason: Long)

    @JvmStatic
    external fun nativeClipPathParse(value: String): Long

    @JvmStatic
    external fun nativeClipPathRelease(handle: Long)

    @JvmStatic
    external fun nativeClipPathInstall(owner: Any?, handle: Long, mason: Long, node: Long)

    @JvmStatic
    external fun nativeSvgPathRecords(value: String): DoubleArray?

    @JvmStatic
    external fun nativeClipPathRecords(
      owner: Any, handle: Long, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float
    ): DoubleArray?

    @JvmStatic
    external fun nativeClipPathOffset(owner: Any, handle: Long, index: Int): Long

    @JvmStatic
    external fun nativeTransformParse(value: String): Long

    @JvmStatic
    external fun nativeTransformIsEmpty(handle: Long): Boolean

    @JvmStatic
    external fun nativeTransformRelease(handle: Long)

    @JvmStatic
    external fun nativeTransformInstall(owner: Any, handle: Long, mason: Long, node: Long)

    @JvmStatic
    external fun nativeTransformAffine(
      owner: Any, handle: Long, width: Float, height: Float, scale: Float, fontSize: Float,
      rootFontSize: Float, viewportWidth: Float, viewportHeight: Float
    ): FloatArray?

    @JvmStatic
    external fun nativeFilterParse(value: String): Long

    @JvmStatic
    external fun nativeFilterProject(
      owner: Any, handle: Long, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float, currentColor: Int
    ): DoubleArray?

    @JvmStatic
    external fun nativeFilterRelease(handle: Long)

    @JvmStatic
    external fun nativeBackgroundCreate(): Long

    @JvmStatic
    external fun nativeBackgroundParse(value: String, currentColor: Int): Long

    @JvmStatic
    external fun nativeBackgroundRead(
      owner: Any, handle: Long, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float, reusedLayers: Int
    ): Array<Any?>?

    @JvmStatic
    external fun nativePaintSnapshotRelease(handle: Long)

    @JvmStatic
    external fun nativeBackgroundReplace(owner: Any, handle: Long, value: String, currentColor: Int): Long

    @JvmStatic
    external fun nativeBackgroundSetLonghand(owner: Any, handle: Long, property: String, value: String): Int

    @JvmStatic
    external fun nativeBackgroundApply(owner: Any, handle: Long, input: ByteArray, currentColor: Int): LongArray?

    @JvmStatic
    external fun nativeBackgroundInstall(owner: Any?, handle: Long, mason: Long, node: Long)

    @JvmStatic
    external fun nativeBackgroundRelease(handle: Long)

    @JvmStatic
    external fun nativeMaskParse(values: Array<String>, currentColor: Int): Long

    @JvmStatic
    external fun nativeMaskRead(
      owner: Any, handle: Long, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float
    ): Array<Any?>?

    @JvmStatic
    external fun nativeMaskInstall(owner: Any?, handle: Long, mason: Long, node: Long)

    @JvmStatic
    external fun nativeMaskRelease(handle: Long)

    @JvmStatic
    external fun nativeBorderImageParse(value: String, currentColor: Int): Long

    @JvmStatic
    external fun nativeMaskBorderParse(values: Array<String>, currentColor: Int): Long

    @JvmStatic
    external fun expandCssShorthand(name: String, value: String): Array<String>?

    @JvmStatic
    external fun nativeSetTextOverflow(mason: Long, node: Long, kind: Byte, token: ByteArray?)

    @JvmStatic
    private external fun nativeTextOverflowTokenBytes(key: Long): ByteArray?

    internal fun nativeTextOverflowToken(key: Long): String? = nativeTextOverflowTokenBytes(key)?.decodeToString()

    @JvmStatic
    external fun nativeDetachedTextOverflowToken(token: ByteArray): Long

    @JvmStatic
    external fun nativeReleaseDetachedTextOverflowToken(key: Long)

    @JvmStatic
    external fun nativeCompileInlineCss(value: String, scale: Float, fontSize: Float, parentFontSize: Float,
                                        rootFontSize: Float, viewportWidth: Float, viewportHeight: Float,
                                        viewportRefresh: Boolean): Array<String>?

    @JvmStatic
    external fun nativeCompileInlineCssReplay(value: String, scale: Float, fontSize: Float, parentFontSize: Float,
                                              rootFontSize: Float, viewportWidth: Float, viewportHeight: Float,
                                              previousFontSize: Float): Array<String>?

    internal fun htmlKeyword(property: String, value: String): Byte? =
      expandCssShorthand("html-keyword:$property", value)?.firstOrNull()?.toByteOrNull()

    @JvmStatic
    external fun nativeNineSliceValues(
      owner: Any, handle: Long, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float
    ): DoubleArray?

    @JvmStatic
    external fun nativeNineSliceMathWidths(
      owner: Any, handle: Long, width: Float, height: Float, scale: Float, fontSize: Float,
      rootFontSize: Float, viewportWidth: Float, viewportHeight: Float
    ): FloatArray?

    @JvmStatic
    external fun nativeNineSliceSource(owner: Any, handle: Long, urlOnly: Boolean): String?

    @JvmStatic
    external fun nativeNineSliceGradient(owner: Any, handle: Long): Long

    @JvmStatic
    external fun nativeNineSliceInstall(owner: Any?, handle: Long, mason: Long, node: Long, mask: Boolean)

    @JvmStatic
    external fun nativeNineSliceRelease(handle: Long)

    @JvmStatic
    external fun nativeBackgroundLonghandParse(property: String, value: String, allowInvalidEntries: Boolean): Long

    @JvmStatic
    external fun nativeBackgroundLonghandRecords(
      owner: Any, handle: Long, scale: Float, rootFontSize: Float, viewportWidth: Float, viewportHeight: Float
    ): DoubleArray?

    @JvmStatic
    external fun nativeBackgroundLonghandRelease(handle: Long)

    @JvmStatic
    external fun nativeBackgroundLonghandOffset(owner: Any, handle: Long, index: Int): Long

    @JvmStatic
    external fun nativePaintOffsetRetain(owner: Any, address: Long): Long

    @JvmStatic
    external fun nativePaintOffsetRelease(handle: Long)

    @JvmStatic
    external fun nativePaintOffsetResolve(
      owner: Any, handle: Long, basis: Float, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float
    ): Float

    @JvmStatic
    external fun nativePaintOffsetText(owner: Any, handle: Long, horizontal: Boolean): String?

    @JvmStatic
    external fun nativeGradientParse(value: String, currentColor: Int): Long

    @JvmStatic
    external fun nativeGradientRelease(handle: Long)

    @JvmStatic
    external fun nativeGradientInfo(handle: Long): Array<String>?

    @JvmStatic
    external fun nativeGradientStopTexts(owner: Any, handle: Long): Array<String>?

    @JvmStatic
    external fun nativeGradientPaint(
      owner: Any, handle: Long, width: Float, height: Float, scale: Float, fontSize: Float, rootFontSize: Float,
      viewportWidth: Float, viewportHeight: Float
    ): DoubleArray?

    private const val LOG_EVENTS = false

    internal fun initLib() {
      NativeHelpers.initLib()
    }

    init {
      initLib()
    }

    @JvmStatic
    val shared = Mason()

    internal val gson =
      Gson().newBuilder().registerTypeAdapter(Dimension::class.java, DimensionSerializer())
        .registerTypeAdapter(LengthPercentageSerializer::class.java, LengthPercentageSerializer())
        .registerTypeAdapter(
          LengthPercentageAutoSerializer::class.java, LengthPercentageAutoSerializer()
        ).create()

    @JvmStatic
    @CriticalNative
    private external fun nativeInit(): Long

    @JvmStatic
    @CriticalNative
    private external fun nativeInitWithCapacity(capacity: Int): Long

    @JvmStatic
    @CriticalNative
    private external fun nativeClear(mason: Long)

    @JvmStatic
    @CriticalNative
    private external fun nativeDestroy(mason: Long)

    @JvmStatic
    private external fun nativePrintTree(mason: Long, node: Long)

    @JvmStatic
    @CriticalNative
    private external fun nativeSetDeviceScale(mason: Long, scale: Float)

    @JvmStatic
    private external fun nativePrintArenaStats(mason: Long)

    @JvmStatic
    private external fun nativeDebugStats(mason: Long): LongArray

    /**
     * Enable or disable CSS Preflight (web-normalised / Tailwind-like) defaults.
     *
     * When enabled every element starts with a clean slate:
     *  - `box-sizing: border-box`
     *  - `margin: 0`, `padding: 0`, `border-width: 0`
     *  - `background: transparent`
     *  - `list-style: none` on lists
     *  - `display: block` on replaced elements (`<img>`)
     *
     * The flag is global; calling this also re-seeds the current Mason
     * instance's arena so that unstyled nodes immediately inherit the new
     * defaults.  Nodes that have already been individually styled are
     * unaffected.
     */
    @JvmStatic
    private external fun nativeSetPreflight(mason: Long, enabled: Boolean)

    @JvmStatic
    private external fun nativeGetPreflight(): Boolean

    /**
     * User-agent default (font-size, margin) for a block text tag ("p",
     * "h1".."h6", "blockquote", "pre"), in unscaled CSS px. Returns a
     * 5-element array `[fontSize, marginTop, marginBottom, marginLeft,
     * marginRight]`, or an empty array if the tag has no UA default.
     *
     * Single source of truth lives in mason-core (`ua_default_for_tag`);
     * must stay in sync with iOS MasonText.swift's equivalent call.
     */
    @JvmStatic
    external fun nativeUaDefaultForTag(tag: String): FloatArray

  }

  // Preflight

  /**
   * Whether CSS Preflight (web-normalised) defaults are active.
   *
   * Set this **before** creating views so that newly created nodes start from
   * the preflight baseline.  Changing it after the fact re-seeds default
   * handles but does not retroactively alter nodes that were already individually
   * styled.
   */
  var preflight: Boolean
    get() = nativeGetPreflight()
    set(value) {
      nativeSetPreflight(nativePtr, value)
      // Rewrites the shared default buffers in place.
      Style.sharedBufferEpoch++
    }
}
