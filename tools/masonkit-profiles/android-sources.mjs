import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { nativeFiles, nativeSource, replaceOnce, workspaceRoot } from './sources.mjs';
import { KotlinSource, parseKotlinSources } from './kotlin-source.mjs';

export const androidHostFiles = Object.freeze([
  'AppFonts.kt', 'AvailableSpace.kt', 'BackdropHelper.kt', 'Background.kt', 'Border.kt',
  'BoxShadowRenderer.kt', 'ChildList.kt', 'ClipPath.kt', 'ColorInterpolation.kt',
  'ComputedStyle.kt', 'Constants.kt', 'Dimension.kt', 'DimensionSerializer.kt', 'Element.kt',
  'ElementExtensions.kt', 'EventTarget.kt', 'GC.kt', 'GradientStops.kt', 'GridPlacement.kt',
  'GridTemplate.kt', 'GridTrackRepetition.kt', 'HitTesting.kt', 'IdleHandler.kt',
  'InlineSegment.java', 'Layout.kt', 'LengthPercentage.kt', 'LengthPercentageAuto.kt',
  'LengthPercentageAutoSerializer.kt', 'LengthPercentageSerializer.kt', 'Line.kt',
  'LoadingState.kt', 'Mask.kt', 'Mason.kt', 'MasonPositioning.kt', 'MaxSizing.kt',
  'MeasureFunc.kt', 'MeasureOutput.kt', 'MinMax.kt', 'MinSizing.kt', 'NativeHelpers.java',
  'NativeObject.kt', 'NineSlice.kt', 'Node.kt', 'NodeHelper.kt', 'NodeType.kt', 'NodeUtils.kt',
  'ObjectManager.kt', 'Point.kt', 'PointerDispatch.kt', 'Rect.kt', 'Scroll.kt', 'Shadow.kt', 'SharedBoxShadowCache.kt',
  'Size.kt', 'Style.kt', 'StyleHelpers.kt', 'Styles.kt', 'SvgParser.kt', 'SvgText.kt', 'TextDefaultAttributes.kt',
  'Transform.kt', 'TwoDScrollView.kt', 'Utils.kt', 'View.kt', 'ViewLayoutFactory.kt',
  'ViewUtils.kt', 'WebScroll.kt', 'CSSFilters.kt',
  ...nativeFiles().filter((name) => name.startsWith('enums/') || /(?:Buffer(?:Reader)?|ParseScratch|StyleWrite)\.kt$/.test(name)),
  'events/Event.kt', 'events/EventOptions.kt', 'events/PointerEvent.kt',
]);

function replaceCount(text, before, after, count) {
  if (text.split(before).length !== count + 1) throw new Error(`Android source changed: expected ${count} copies of ${before}.`);
  return text.replaceAll(before, after);
}

function functions(source, name, owner, predicate) {
  return source.declarations(name, owner).filter((node) => node.kind === 'KtNamedFunction' && (!predicate || predicate(node.parameters)));
}

export function projectAndroidSources({ images = false, inputs = false } = {}) {
  const filenames = androidHostFiles.filter((name) => name.endsWith('.kt')).map((name) => nativeSource(name));
  // Container construction also uses this context helper, currently housed in
  // the text widget's file. Extract only that unchanged declaration.
  const contextSource = nativeSource('TextView.kt');
  filenames.push(contextSource);
  const textNode = nativeSource('TextNode.kt');
  if (inputs) filenames.push(textNode);
  const parsed = parseKotlinSources(filenames);
  const optionalFactories = new Set([
    ...(images ? ['createImageNode', 'createImageView'] : []),
    ...(inputs ? ['createInput', 'createTextArea'] : []),
  ]);
  const sources = androidHostFiles.map((name) => {
    const filename = nativeSource(name);
    if (!name.endsWith('.kt')) return { name, text: readFileSync(filename, 'utf8') };
    const source = new KotlinSource(filename, parsed[filename]);
    if (name === 'Mason.kt') {
      for (const member of ['mHtmlParser', 'getHtmlParser', 'refreshTextMetrics']) source.remove(member, 'Mason');
      for (const node of source.nodes.filter((node) => node.owner === 'Mason' && node.kind === 'KtNamedFunction' && node.name.startsWith('create') && !['createNode', 'createView', 'createScrollView'].includes(node.name)
        && !optionalFactories.has(node.name))) source.edit(node);
      source.branch('event.type == "click" && !event.defaultPrevented');
    }
    if (name === 'Node.kt') {
      for (const member of [
        'assignedInnerHTML', 'mHtmlAttributes', 'htmlAttributes', 'document', 'hasTextDescendant',
        'lastTextAttachParent', 'detachTextEpoch', 'getOrCreateAnonymousTextContainer',
        'getOrCreateAnonymousInlineContainer', 'normalizingRuns', 'runsEstablished',
        'establishesInlineRuns', 'joinsInlineRun', 'isRunContainer', 'detachViewQuietly',
        'normalizeInlineRuns', 'runDisplay', 'layoutMatches', 'applyRunPlan', 'fillRun',
        'runForAppend', 'appendToRun', 'attachForRebuild', 'detachForRebuild',
        'onFlowTypeChanged', 'markHasTextDescendant', 'invalidateOnAttach',
        ...(inputs ? [] : ['mAttributes', 'attributes']), 'removeAuthorChild', 'insertAuthorChild', 'replaceAuthorChild',
      ]) source.remove(member, 'Node');
      if (!inputs) source.remove('getDefaultAttributes', '');
      for (const member of ['textInvalidationEpoch', 'inAttachWalk', 'bumpTextInvalidationEpoch', 'invalidateDescendantInlineSegments', 'invalidateDescendantTextViewsInner']) source.remove(member, 'Node.Companion');
      source.remove('invalidateDescendantTextViews', 'Node.Companion', 2);
      source.replace('parent', 'Node', `open var parent: Node?
    internal set(value) { dirtyMarkedEpoch = -1; layoutParent = value }
    get() = layoutParent`);
      for (const member of ['replaceChildAt', 'addChildAt', 'removeChildAt', 'removeChild']) source.remove(member, 'Node');
      const append = functions(source, 'appendChild', 'Node', (parameters) => parameters[0] === 'Node');
      if (append.length !== 1) throw new Error('Android Node.appendChild boundary changed.');
      source.edit(append[0], readFileSync(resolve(workspaceRoot, 'tools/masonkit-profiles/android-node-children.kt'), 'utf8'));
    }
    if (name === 'Element.kt') {
      for (const member of ['innerHTML', 'detailsRole', 'detailsOpen']) source.remove(member, 'Element');
      for (const member of ['append', 'prepend', 'addChildAt', 'replaceChildAt']) {
        const overloads = functions(source, member, 'Element', (parameters) => parameters.some((type) => type === 'String' || type === 'Array<String>'));
        const count = ['append', 'prepend'].includes(member) ? 2 : 1;
        if (overloads.length !== count) throw new Error(`Android Element.${member} text overloads changed.`);
        overloads.forEach((node) => source.edit(node));
      }
      const listAppend = functions(source, 'append', 'Element', (parameters) => parameters[0] === 'List<*>');
      const nodeAppend = functions(source, 'append', 'Element', (parameters) => parameters[0] === 'Array<Node>');
      if (listAppend.length !== 1 || nodeAppend.length !== 1) throw new Error('Android collection append boundary changed.');
      source.edit(listAppend[0], replaceOnce(source.text.slice(nodeAppend[0].start, nodeAppend[0].end), 'Array<Node>', 'List<Node>'));
      const documentBranches = source.nodes.filter((node) => node.kind === 'KtIfExpression' && node.name === 'root.type == NodeType.Document');
      if (documentBranches.length !== 3) throw new Error('Android document layout boundary changed.');
      for (const node of documentBranches) {
        if (node.otherwise === null) source.edit(node);
        else source.keepElse(node);
      }
      source.branch('view is TextContainer');
      const textPadding = 'view is TextContainer || view is TextArea';
      if (inputs) {
        const nodes = source.nodes.filter((node) => node.kind === 'KtIfExpression' && node.name === textPadding);
        if (nodes.length !== 1) throw new Error('Android TextArea padding boundary changed.');
        const node = nodes[0];
        source.edit(node, source.text.slice(node.start, node.end).replace(textPadding, 'view is TextArea').replace('view is Scroll || view is ListView', 'view is Scroll'));
      } else {
        source.branch(textPadding);
      }
      source.branch('node.detailsHidden || node.layoutParent?.detailsRole == Details.DETAILS');
      source.branch('textHost != null', { otherwise: true });
      if (!inputs) source.branch('view is Input', { otherwise: true });
      source.branch('child.layoutParent?.view is TextContainer && child.view is TextContainer');
    }
    if (name === 'View.kt' || name === 'Scroll.kt') {
      const owner = name.slice(0, -3);
      source.remove('onInitializeAccessibilityNodeInfo', owner);
      source.remove('performAccessibilityAction', owner);
      if (name === 'View.kt') source.branch('TextEngine.hasAnyTextFlags(low, high)');
    }
    if (name === 'NodeUtils.kt') {
      source.replace('isInlineLike', 'NodeUtils', `fun isInlineLike(node: Node): Boolean = node.style.isValueInitialized &&
    node.style.display in arrayOf(Display.Inline, Display.InlineBlock, Display.InlineFlex, Display.InlineGrid)`);
      source.branch('node.type == NodeType.Text');
    }
    if (name === 'Style.kt') {
      // Commit the slow-style flag before synchronizing. Otherwise the first
      // grid-template write sees the old flag and never reaches JNI; writing
      // it after synchronization also undoes resetState(). Full source stays
      // untouched so this behavioral fix can be offered upstream separately.
      source.replace('isSlowDirty', 'Style', `private var isSlowDirty = false
    set(value) {
      field = value
      if (value && !inBatch) {
        node.dirty()
        updateNativeStyle()
      }
    }`);
      source.branch('node.view is TextContainer', { otherwise: true, expression: true });
      source.branch('node.detailsRole == Details.SUMMARY');
      source.branch('StateKeys.hasFlag(low, high, StateKeys.DISPLAY)');
      if (!inputs) source.branch('(node.view as? Input)?.interceptDisplayWhileHidden(value) == true');
      source.branch('flowChanged');
      source.branch('flowChanged || directionDirty || stateKeys.hasFlag(StateKeys.MAX_SIZE)');
    }
    let text = source.result();
    const replacements = {
      'Mason.kt': [
        ['      refreshTextMetrics()', ''], ['    HTMLParser.refreshViewportStyles(this)', ''],
        ['    TextEngine.runDeferredClears()\n', ''], ['    TextEngine.forgetPreparedTexts(this)\n', ''],
        // Match syncStyleParts: a foreign leaf's own dirty flag does not
        // invalidate the root's cached flat layout for unchanged constraints.
        ['    node.dirty()\n    view.requestLayout()', '    node.dirty()\n    node.getRootNode()?.computeCacheDirty = true\n    view.requestLayout()'],
      ],
      'Element.kt': [
        ['    TextEngine.flushPendingTextStyles(node)', ''],
        ['      root.type == NodeType.Document -> root.document?.documentElement?.view\n', ''],
        ['root.type != NodeType.Document && targetView.isAttachedToWindow', 'targetView.isAttachedToWindow'],
        ['      if (node.view is Br.FakeView) continue', ''],
        ['          val isText = view is TextContainer', '          val isText = false'],
        ['view !is Li && !view.isLayoutRequested', '!view.isLayoutRequested'],
        ['          val textHost = view.parent as? TextView', ''],
      ],
      'HitTesting.kt': [
        ['var node: Node? = (if (view === hit && view is TextView) view.inlineNodeAt(point[0], point[1]) else null) ?: element.node', 'var node: Node? = element.node'],
      ],
      'View.kt': [['    ListMarkers.draw(this, style, c)', '']],
      'Scroll.kt': [
        ['    Node.invalidateDescendantTextViews(node, low, high)', ''],
        ['        ListMarkers.draw(this@Scroll, style, this)', ''],
      ],
      'Style.kt': [
        ['        (node.parent?.view as? TextView)?.engine?.invalidateInlineSegments()', ''],
        ['            (node.view as? TextContainer)?.engine?.invalidateInlineSegments()', ''],
        ['    val firstSync = !isValueInitialized\n', ''],
        [
          '    // A first sync counts too: until then display reads as unset, whatever its value.\n' +
          '    val flowChanged = firstSync || stateKeys.hasFlag(StateKeys.DISPLAY) || stateKeys.hasFlag(StateKeys.DISPLAY_MODE) ||\n' +
          '      stateKeys.hasFlag(StateKeys.POSITION) || stateKeys.hasFlag(StateKeys.FLOAT)\n',
          '',
        ],
      ],
      'ViewUtils.kt': [
        ['if (view is TextView) view.drawGlyphMask(canvas)', 'if (view is MasonBackgroundGlyphProvider) view.drawGlyphMask(canvas)'],
        ['if (view is TextArea) 0f else view.scrollX.toFloat()', 'view.scrollX.toFloat()'],
        ['if (view is TextArea) 0f else view.scrollY.toFloat()', 'view.scrollY.toFloat()'],
      ],
    };
    if (inputs && name === 'ViewUtils.kt') replacements[name].splice(1);
    if (inputs && name === 'Style.kt') {
      // Input's hidden state still needs to override JS-driven display writes.
      const hook = '    // Likewise for `display`:';
      replacements[name].push([hook, '    if (StateKeys.hasFlag(low, high, StateKeys.DISPLAY)) (node.view as? Input)?.enforceHiddenDisplay()\n' + hook]);
    }
    for (const [before, after] of replacements[name] ?? []) text = replaceOnce(text, before, after);
    if (name === 'Element.kt') text = replaceCount(text, '    TextEngine.warmMeasures(node)', '', 2);
    if (name === 'NodeHelper.kt') {
      text = replaceCount(text, '        is TextView -> view.node\n', '', 2);
      text = replaceOnce(text, '      is TextView -> view.node\n', '');
    }
    return { name, text };
  });
  const context = new KotlinSource(contextSource, parsed[contextSource]);
  const declarations = context.declarations('ThemelessContext', '');
  if (declarations.length !== 1) throw new Error('Android ThemelessContext boundary changed.');
  const declaration = declarations[0];
  sources.push({ name: 'ThemelessContext.kt', originalName: 'TextView.kt', text: `package org.nativescript.mason.masonkit
import android.content.Context
import android.view.ContextThemeWrapper
import android.os.Build
import android.text.TextPaint
import java.lang.ref.WeakReference
import java.util.WeakHashMap

` + context.text.slice(declaration.start, declaration.end) + '\n' });
  if (images) sources.push({ name: 'Img.kt', text: readFileSync(nativeSource('Img.kt'), 'utf8') });
  if (inputs) {
    const files = ['Input.kt', 'TextArea.kt', 'HueTrackDrawable.kt', 'SaturationValueView.kt', 'A11y.kt',
      'events/InputEvent.kt', 'events/FileInputEvent.kt', ...nativeFiles().filter((name) => name.startsWith('input/'))];
    for (const name of files) {
      const text = readFileSync(nativeSource(name), 'utf8');
      sources.push({ name, text: name === 'Input.kt' ? text.replaceAll('TextNode.', 'InputTextStyle.') : text });
    }
    // Preserve the input placeholder's styling without bringing along TextNode or its paragraph renderer.
    const source = new KotlinSource(textNode, parsed[textNode]);
    const selected = [
      ['TextNode', ['LineBoxes', 'LineScan', 'InlineBox', 'FixedLineHeightSpan', 'NormalLineHeightSpan']],
      ['TextNode.Companion', ['isBold', 'isItalic', 'normalLineHeight', 'fixedLineHeightDip', 'runStyleSpan',
        'applyAttributes', 'processText', 'normalizeNewlines', 'processPreLine', 'isCollapsible', 'collapseWhitespace']],
    ].flatMap(([owner, names]) => names.map((name) => {
      const nodes = source.declarations(name, owner);
      if (nodes.length !== 1) throw new Error(`Review shared Android text declaration ${owner}.${name}.`);
      return source.text.slice(nodes[0].start, nodes[0].end);
    }));
    sources.push({
      name: 'InputTextStyle.kt',
      originalName: 'TextNode.kt',
      text: source.text.slice(0, source.text.indexOf('open class TextNode')) +
        `internal object InputTextStyle {\n${selected.join('\n\n')}\n}\n`,
    });
    const spans = nativeSource('Spans.kt');
    const projectedSpans = new KotlinSource(spans, parseKotlinSources([spans])[spans]);
    const inputSpans = new Set(['Type', 'NSCSpan', 'RunStyleSpan', 'DecorationSpan', 'BackgroundColorSpan', 'BlurredTextShadowSpan', 'TextShadowSpan']);
    for (const node of projectedSpans.nodes.filter((node) => node.owner === 'Spans')) {
      if (!inputSpans.has(node.name)) projectedSpans.edit(node);
    }
    sources.push({ name: 'Spans.kt', text: projectedSpans.result() });
  }
  return sources;
}

export const backgroundGlyphProvider = `package org.nativescript.mason.masonkit
import android.graphics.Canvas
/** Optional glyph masks for text-clipped backgrounds. Layout profiles can accept a glyph provider. */
interface MasonBackgroundGlyphProvider { fun drawGlyphMask(canvas: Canvas) }
`;
