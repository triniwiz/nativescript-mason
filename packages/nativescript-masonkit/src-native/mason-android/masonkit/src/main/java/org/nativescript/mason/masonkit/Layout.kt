package org.nativescript.mason.masonkit

import kotlin.math.abs

private val EMPTY_FLOATS = FloatArray(0)
private val EMPTY_INTS = IntArray(0)

// MARK: - Flat Layout Tree (Android equivalent of iOS MasonLayoutTree)

class MasonLayoutTree {
  // Per-node floats: stride-4 (x, y, width, height)
  var frames = EMPTY_FLOATS
    internal set

  // Per-node floats: stride-4 (top, right, bottom, left)
  var borders = EMPTY_FLOATS
    internal set
  var margins = EMPTY_FLOATS
    internal set
  var paddings = EMPTY_FLOATS
    internal set

  // Per-node floats: stride-2 (width, height)
  var contentSizes = EMPTY_FLOATS
    internal set
  var scrollbarSizes = EMPTY_FLOATS
    internal set

  // Per-node ints
  var order = EMPTY_INTS
    internal set
  var childStart = EMPTY_INTS
    internal set
  var childCount = EMPTY_INTS
    internal set

  // Flat list of child indices
  var childIndices = EMPTY_INTS
    internal set

  var nodeCount = 0
    internal set

  /** Pre-allocated reusable cursor — use in hot paths instead of allocating new MasonNodeView. */
  val cursor = MasonNodeView(this, 0)

  private var childIndicesCount = 0

  internal var exportBuffer = EMPTY_FLOATS
    private set

  internal var deltaNodeIds = EMPTY_INTS
    private set

  internal val deltaMeta = LongArray(2)

  internal var isDeltaTree = false
    internal set

  @JvmField
  internal var pendingFullApply = false

  internal var lastExportedEpoch = 0L
    internal set

  // Maps stable slot index -> Android Node.objectId (-1 when unoccupied).
  internal var slotNodeIds = EMPTY_INTS
    private set

  private var freeSlots = EMPTY_INTS
  private var freeSlotTop = 0

  private var parseStackNode = IntArray(32)
  private var parseStackRemaining = IntArray(32)

  internal fun ensureExportCapacity(required: Int) {
    if (required > exportBuffer.size) {
      exportBuffer = FloatArray(required)
    }
  }

  internal fun ensureDeltaCapacity(requiredNodes: Int) {
    if (requiredNodes > deltaNodeIds.size) {
      deltaNodeIds = IntArray(requiredNodes)
    }
    val requiredFloats = requiredNodes * 22
    if (requiredFloats > exportBuffer.size) {
      exportBuffer = FloatArray(requiredFloats)
    }
  }

  internal fun setExportBuffer(buffer: FloatArray) {
    exportBuffer = buffer
  }

  // Set while applyLayoutFlat()'s DFS walks this tree (see Element.kt); a
  // reentrant refill mid-traversal would overwrite arrays the DFS still
  // has live references into. fromFloatArray() refuses to run while true.
  @JvmField
  internal var reading = false

  /**
   * Applies `count` dirty-node records from [deltaNodeIds] and [exportBuffer] into stable
   * per-node slots without clearing untouched clean nodes. Returns false if a DFS is mid-walk.
   *
   * On a full reset (`fullReset == true`), parses the DFS-ordered flat array directly into
   * contiguous primitive arrays (avoiding per-node `ObjectManager` / `WeakReference` lookups)
   * and marks [pendingFullApply] so `applyLayoutFlat` binds each `Node` in a single DFS walk.
   */
  internal fun applyDelta(count: Int, fullReset: Boolean): Boolean {
    if (reading) {
      return false
    }
    if (fullReset) {
      freeSlotTop = 0
      if (count <= 0) {
        isDeltaTree = true
        pendingFullApply = false
        nodeCount = 0
        childIndicesCount = 0
        return true
      }
      val parsed = parseFlatArray(exportBuffer, count * 22)
      if (!parsed) {
        return false
      }
      System.arraycopy(deltaNodeIds, 0, slotNodeIds, 0, nodeCount)
      isDeltaTree = true
      pendingFullApply = true
      return true
    }
    isDeltaTree = true
    if (count <= 0) {
      return true
    }
    val ids = deltaNodeIds
    val data = exportBuffer
    val mgr = ObjectManager.shared
    var arrayIndex = 0
    var needsChildRelink = false
    for (i in 0 until count) {
      val nodeId = ids[i]
      val node = mgr.getNode(nodeId)
      if (node == null) {
        arrayIndex += 22
        continue
      }
      var reused = false
      val slot = if (node.layoutTreeRef === this) {
        val existing = node.layoutTreeIndex
        if (existing >= 0 && existing < nodeCount && slotNodeIds[existing] == nodeId) {
          reused = true
          existing
        } else {
          allocSlot(nodeId)
        }
      } else {
        val prevTree = node.layoutTreeRef
        if (prevTree !== this && prevTree.isDeltaTree && prevTree.lastExportedEpoch != 0L) {
          prevTree.lastExportedEpoch = 0L
        }
        allocSlot(nodeId)
      }

      val f4 = slot * 4
      val s2 = slot * 2
      order[slot] = data[arrayIndex++].toInt()
      frames[f4] = data[arrayIndex++]
      frames[f4 + 1] = data[arrayIndex++]
      frames[f4 + 2] = data[arrayIndex++]
      frames[f4 + 3] = data[arrayIndex++]

      borders[f4] = data[arrayIndex++]
      borders[f4 + 1] = data[arrayIndex++]
      borders[f4 + 2] = data[arrayIndex++]
      borders[f4 + 3] = data[arrayIndex++]

      margins[f4] = data[arrayIndex++]
      margins[f4 + 1] = data[arrayIndex++]
      margins[f4 + 2] = data[arrayIndex++]
      margins[f4 + 3] = data[arrayIndex++]

      paddings[f4] = data[arrayIndex++]
      paddings[f4 + 1] = data[arrayIndex++]
      paddings[f4 + 2] = data[arrayIndex++]
      paddings[f4 + 3] = data[arrayIndex++]

      contentSizes[s2] = data[arrayIndex++]
      contentSizes[s2 + 1] = data[arrayIndex++]

      scrollbarSizes[s2] = data[arrayIndex++]
      scrollbarSizes[s2 + 1] = data[arrayIndex++]

      val oldChildCnt = if (reused) childCount[slot] else -1
      val newChildCnt = data[arrayIndex++].toInt()
      childCount[slot] = newChildCnt
      if (!reused || oldChildCnt != newChildCnt) {
        needsChildRelink = true
      }

      node.layoutTreeRef = this
      node.layoutTreeIndex = slot
      node.markNeedsLayoutApply()
    }
    if (needsChildRelink) {
      relinkDirtyParents(ids, count, mgr)
    }
    return true
  }

  private fun relinkDirtyParents(ids: IntArray, count: Int, mgr: ObjectManager) {
    for (i in 0 until count) {
      val node = mgr.getNode(ids[i]) ?: continue
      if (node.layoutTreeRef !== this) continue
      val slot = node.layoutTreeIndex
      if (slot < 0 || slot >= nodeCount) continue
      val cnt = childCount[slot]
      if (cnt <= 0) continue

      val kids = node.children
      var nativeKidCount = 0
      for (k in 0 until kids.size) {
        if (kids[k].nativePtr != 0L) nativeKidCount++
      }

      val oldStart = childStart[slot]
      val start = childIndicesCount
      ensureChildIndicesCapacity(start + cnt)
      var written = 0

      if (nativeKidCount > 0) {
        for (k in 0 until kids.size) {
          val kid = kids[k]
          if (kid.nativePtr == 0L) continue
          if (written < cnt) {
            childIndices[start + written] =
              if (kid.layoutTreeRef === this && kid.layoutTreeIndex in 0 until nodeCount) kid.layoutTreeIndex else -1
            written++
          }
        }
      } else {
        // Fallback when node.children is not linked (e.g. synthetic delta tests):
        // preserve prior valid child indices and append newly-emitted delta children.
        var scan = oldStart
        while (written < cnt && scan < childIndicesCount) {
          val existing = childIndices[scan]
          if (existing in 1 until nodeCount && existing != slot) {
            childIndices[start + written] = existing
            written++
            scan++
          } else {
            break
          }
        }
        var d = i + 1
        while (written < cnt && d < count) {
          val cand = mgr.getNode(ids[d])
          if (cand != null && cand.layoutTreeRef === this) {
            val cs = cand.layoutTreeIndex
            if (cs in 0 until nodeCount && cs != slot) {
              var dup = false
              for (p in 0 until written) {
                if (childIndices[start + p] == cs) {
                  dup = true
                  break
                }
              }
              if (!dup) {
                childIndices[start + written] = cs
                written++
              }
            }
          }
          d++
        }
      }
      while (written < cnt) {
        childIndices[start + written] = -1
        written++
      }
      childStart[slot] = start
      childIndicesCount = start + cnt
    }
  }

  private fun allocSlot(nodeId: Int): Int {
    if (freeSlotTop > 0) {
      freeSlotTop--
      val slot = freeSlots[freeSlotTop]
      slotNodeIds[slot] = nodeId
      return slot
    }
    // Reclaim slots belonging to GC'd or reparented nodes if churn grew the table large.
    if (nodeCount >= 2048) {
      reclaimDeadSlots()
      if (freeSlotTop > 0) {
        freeSlotTop--
        val slot = freeSlots[freeSlotTop]
        slotNodeIds[slot] = nodeId
        return slot
      }
    }
    val slot = nodeCount
    ensureCapacity(slot + 1, 0)
    slotNodeIds[slot] = nodeId
    nodeCount = slot + 1
    return slot
  }

  private fun reclaimDeadSlots() {
    val mgr = ObjectManager.shared
    for (slot in 1 until nodeCount) {
      val id = slotNodeIds[slot]
      if (id < 0) continue
      val n = mgr.getNode(id)
      if (n == null || n.layoutTreeRef !== this || n.layoutTreeIndex != slot || n.nativePtr == 0L) {
        slotNodeIds[slot] = -1
        if (freeSlotTop == freeSlots.size) {
          freeSlots = freeSlots.copyOf(maxOf(freeSlots.size * 2, 64))
        }
        freeSlots[freeSlotTop++] = slot
      }
    }
  }

  /** Returns false (and leaves this tree untouched) if a DFS is currently reading it. */
  fun fromFloatArray(args: FloatArray, length: Int = args.size): Boolean {
    if (reading) {
      return false
    }
    isDeltaTree = false
    pendingFullApply = false
    lastExportedEpoch = 0L
    return parseFlatArray(args, length)
  }

  private fun parseFlatArray(args: FloatArray, length: Int): Boolean {
    require(length in 0..args.size) { "fromFloatArray: invalid length $length for array size ${args.size}" }
    val STRIDE = 22
    val estimatedNodes = length / STRIDE
    ensureCapacity(estimatedNodes, estimatedNodes) // rough estimate for child indices too
    nodeCount = 0
    childIndicesCount = 0

    var arrayIndex = 0

    // DFS stack of parents still taking children: index and children remaining.
    var stackTop = -1

    while (arrayIndex < length) {
      // Ensure there are enough floats remaining for one node
      if (arrayIndex + STRIDE > length) {
        throw IllegalArgumentException("fromFloatArray: truncated args (expected stride=$STRIDE, remaining=${length - arrayIndex})")
      }

      // Make sure arrays can hold this node before writing
      ensureCapacity(nodeCount + 1, childIndicesCount)

      val nodeOrder = args[arrayIndex++].toInt()
      val x = args[arrayIndex++]
      val y = args[arrayIndex++]
      val width = args[arrayIndex++]
      val height = args[arrayIndex++]

      val nodeIndex = nodeCount

      val f4 = nodeIndex * 4
      frames[f4] = x
      frames[f4 + 1] = y
      frames[f4 + 2] = width
      frames[f4 + 3] = height

      borders[f4] = args[arrayIndex++]
      borders[f4 + 1] = args[arrayIndex++]
      borders[f4 + 2] = args[arrayIndex++]
      borders[f4 + 3] = args[arrayIndex++]

      margins[f4] = args[arrayIndex++]
      margins[f4 + 1] = args[arrayIndex++]
      margins[f4 + 2] = args[arrayIndex++]
      margins[f4 + 3] = args[arrayIndex++]

      paddings[f4] = args[arrayIndex++]
      paddings[f4 + 1] = args[arrayIndex++]
      paddings[f4 + 2] = args[arrayIndex++]
      paddings[f4 + 3] = args[arrayIndex++]

      val s2 = nodeIndex * 2
      contentSizes[s2] = args[arrayIndex++]
      contentSizes[s2 + 1] = args[arrayIndex++]

      scrollbarSizes[s2] = args[arrayIndex++]
      scrollbarSizes[s2 + 1] = args[arrayIndex++]

      val childrenCountNode = args[arrayIndex++].toInt()

      if (childrenCountNode < 0) {
        throw IllegalArgumentException("fromFloatArray: negative childrenCount ($childrenCountNode) at nodeIndex=$nodeIndex")
      }

      order[nodeIndex] = nodeOrder
      childStart[nodeIndex] = childIndicesCount
      childCount[nodeIndex] = childrenCountNode

      // Reserve slots for this node's children (filled as we encounter them)
      ensureChildIndicesCapacity(childIndicesCount + childrenCountNode)
      for (i in 0 until childrenCountNode) {
        childIndices[childIndicesCount + i] = 0
      }
      childIndicesCount += childrenCountNode

      // Register this node as the next child of the parent on the stack, then pop completed parents
      if (stackTop >= 0) {
        val parentIndex = parseStackNode[stackTop]
        val slot = childStart[parentIndex] + (childCount[parentIndex] - parseStackRemaining[stackTop])
        childIndices[slot] = nodeIndex
        parseStackRemaining[stackTop]--
        while (stackTop >= 0 && parseStackRemaining[stackTop] == 0) {
          stackTop--
        }
      }

      if (childrenCountNode > 0) {
        stackTop++
        if (stackTop == parseStackNode.size) {
          parseStackNode = parseStackNode.copyOf(stackTop * 2)
          parseStackRemaining = parseStackRemaining.copyOf(stackTop * 2)
        }
        parseStackNode[stackTop] = nodeIndex
        parseStackRemaining[stackTop] = childrenCountNode
      }

      nodeCount++
    }

    return true
  }

  private fun ensureCapacity(nodes: Int, childIndicesCap: Int) {
    if (nodes * 4 > frames.size) {
      val newSize = maxOf(nodes, nodeCount * 2, 16)
      frames = frames.copyOf(newSize * 4)
      borders = borders.copyOf(newSize * 4)
      margins = margins.copyOf(newSize * 4)
      paddings = paddings.copyOf(newSize * 4)
      contentSizes = contentSizes.copyOf(newSize * 2)
      scrollbarSizes = scrollbarSizes.copyOf(newSize * 2)
      order = order.copyOf(newSize)
      childStart = childStart.copyOf(newSize)
      childCount = childCount.copyOf(newSize)
      val oldSlotLen = slotNodeIds.size
      slotNodeIds = slotNodeIds.copyOf(newSize)
      for (k in oldSlotLen until newSize) {
        slotNodeIds[k] = -1
      }
    }
    ensureChildIndicesCapacity(childIndicesCap)
  }

  private fun ensureChildIndicesCapacity(needed: Int) {
    if (needed > childIndices.size) {
      childIndices = childIndices.copyOf(maxOf(needed, childIndices.size * 2, 16))
    }
  }

  companion object {
    @JvmStatic
    val empty = MasonLayoutTree()
  }
}

// MARK: - Node View (reusable, mutable cursor into MasonLayoutTree — no allocation per node)

// Primitive reads: getOrNull boxes every Float.
@PublishedApi
internal inline fun FloatArray.atOrZero(i: Int): Float = if (i >= 0 && i < size) this[i] else 0f

@PublishedApi
internal inline fun IntArray.atOrZero(i: Int): Int = if (i >= 0 && i < size) this[i] else 0

class MasonNodeView(var tree: MasonLayoutTree, var index: Int) {

  /** Re-point this view at a different node index without allocating. */
  fun pointTo(newIndex: Int) {
    index = newIndex
  }

  /** Re-point this view at a different tree and index without allocating. */
  fun pointTo(newTree: MasonLayoutTree, newIndex: Int) {
    tree = newTree; index = newIndex
  }

  inline val x get() = tree.frames.atOrZero(index * 4)
  inline val y get() = tree.frames.atOrZero(index * 4 + 1)
  inline val width get() = tree.frames.atOrZero(index * 4 + 2)
  inline val height get() = tree.frames.atOrZero(index * 4 + 3)

  inline val borderTop get() = tree.borders.atOrZero(index * 4)
  inline val borderRight get() = tree.borders.atOrZero(index * 4 + 1)
  inline val borderBottom get() = tree.borders.atOrZero(index * 4 + 2)
  inline val borderLeft get() = tree.borders.atOrZero(index * 4 + 3)

  inline val marginTop get() = tree.margins.atOrZero(index * 4)
  inline val marginRight get() = tree.margins.atOrZero(index * 4 + 1)
  inline val marginBottom get() = tree.margins.atOrZero(index * 4 + 2)
  inline val marginLeft get() = tree.margins.atOrZero(index * 4 + 3)

  inline val paddingTop get() = tree.paddings.atOrZero(index * 4)
  inline val paddingRight get() = tree.paddings.atOrZero(index * 4 + 1)
  inline val paddingBottom get() = tree.paddings.atOrZero(index * 4 + 2)
  inline val paddingLeft get() = tree.paddings.atOrZero(index * 4 + 3)

  inline val contentWidth get() = tree.contentSizes.atOrZero(index * 2)
  inline val contentHeight get() = tree.contentSizes.atOrZero(index * 2 + 1)

  inline val scrollbarWidth get() = tree.scrollbarSizes.atOrZero(index * 2)
  inline val scrollbarHeight get() = tree.scrollbarSizes.atOrZero(index * 2 + 1)

  inline val order get() = tree.order.atOrZero(index)

  val hasChildren get() = tree.childCount.atOrZero(index) > 0

  val childNodeCount get() = tree.childCount.atOrZero(index)

  /** Returns the child tree index (not a new MasonNodeView). Use with pointTo(). */
  fun childTreeIndex(i: Int): Int {
    val start = tree.childStart.atOrZero(index)
    return tree.childIndices[start + i]
  }

  /** Convenience for tests / non-hot-path code. Allocates a new MasonNodeView. */
  fun childAt(i: Int): MasonNodeView {
    return MasonNodeView(tree, childTreeIndex(i))
  }

  val sizeIsEmpty get() = width == 0f && height == 0f

  val paddingIsEmpty get() = paddingTop == 0f && paddingRight == 0f && paddingBottom == 0f && paddingLeft == 0f

  val marginIsEmpty get() = marginTop == 0f && marginRight == 0f && marginBottom == 0f && marginLeft == 0f

  val borderIsEmpty get() = borderTop == 0f && borderRight == 0f && borderBottom == 0f && borderLeft == 0f
}

// MARK: - Legacy recursive Layout (kept for backward compatibility)

data class Layout(
  val order: Int,
  val x: Float,
  val y: Float,
  val width: Float,
  val height: Float,
  val border: Rect<Float>,
  val margin: Rect<Float>,
  val padding: Rect<Float>,
  val contentSize: Size<Float>,
  val scrollbarSize: Size<Float>,
  val children: List<Layout>,
) {
  var baseline: Int = -1
    internal set

  companion object {
    internal fun fromFloatArray(args: FloatArray, offset: Int): Pair<Int, Layout> {
      var position = offset

      val order = args[position++]
      val x = args[position++]
      val y = args[position++]
      val width = args[position++]
      val height = args[position++]

      val border = Rect(
        args[position++],
        args[position++],
        args[position++],
        args[position++]
      )

      val margin = Rect(
        args[position++],
        args[position++],
        args[position++],
        args[position++]
      )

      val padding = Rect(
        args[position++],
        args[position++],
        args[position++],
        args[position++]
      )

      val contentSize = Size(
        args[position++],
        args[position++]
      )

      val scrollbarSize = Size(
        args[position++],
        args[position++]
      )


      val childCount = args[position++].toInt()
      val children = ArrayList<Layout>(childCount)

      for (i in 0 until childCount) {
        val child = fromFloatArray(args, position)
        position = child.first
        children.add(child.second)
      }

      return Pair(
        position,
        Layout(
          order.toInt(),
          x,
          y,
          width,
          height,
          border,
          margin,
          padding,
          contentSize,
          scrollbarSize,
          children
        )
      )
    }

    @JvmStatic
    val empty = Layout(
      0,
      0F,
      0F,
      0F,
      0F,
      Rect(0F, 0F, 0F, 0F),
      Rect(0F, 0F, 0F, 0F),
      Rect(0F, 0F, 0F, 0F),
      Size(0F, 0F),
      Size(0F, 0F),
      listOf()
    )

    @JvmStatic
    fun fromMasonTree(tree: MasonLayoutTree, index: Int): Layout {
      try {
        if (tree.nodeCount == 0) return empty

        val i = index
        val fIdx = i * 4
        val sIdx = i * 2

        val order = tree.order.atOrZero(i)
        val x = tree.frames.atOrZero(fIdx)
        val y = tree.frames.atOrZero(fIdx + 1)
        val width = tree.frames.atOrZero(fIdx + 2)
        val height = tree.frames.atOrZero(fIdx + 3)

        val border = Rect(
          tree.borders.atOrZero(fIdx),
          tree.borders.atOrZero(fIdx + 1),
          tree.borders.atOrZero(fIdx + 2),
          tree.borders.atOrZero(fIdx + 3)
        )

        val margin = Rect(
          tree.margins.atOrZero(fIdx),
          tree.margins.atOrZero(fIdx + 1),
          tree.margins.atOrZero(fIdx + 2),
          tree.margins.atOrZero(fIdx + 3)
        )

        val padding = Rect(
          tree.paddings.atOrZero(fIdx),
          tree.paddings.atOrZero(fIdx + 1),
          tree.paddings.atOrZero(fIdx + 2),
          tree.paddings.atOrZero(fIdx + 3)
        )

        val contentSize = Size(
          tree.contentSizes.atOrZero(sIdx),
          tree.contentSizes.atOrZero(sIdx + 1)
        )

        val scrollbarSize = Size(
          tree.scrollbarSizes.atOrZero(sIdx),
          tree.scrollbarSizes.atOrZero(sIdx + 1)
        )

        val childCount = tree.childCount.atOrZero(i)
        val childStart = tree.childStart.atOrZero(i)
        val children = ArrayList<Layout>(childCount)
        for (c in 0 until childCount) {
          val childIdx = tree.childIndices.getOrNull(childStart + c) ?: continue
          if (childIdx !in 0 until tree.nodeCount || childIdx == i) continue
          children.add(fromMasonTree(tree, childIdx))
        }

        return Layout(
          order,
          x,
          y,
          width,
          height,
          border,
          margin,
          padding,
          contentSize,
          scrollbarSize,
          children
        )
      } catch (_: Throwable) {
        return empty
      }
    }

    @JvmStatic
    internal fun fromNode(node: Node): Layout {
      val tree = node.layoutTreeRef
      if (tree.nodeCount == 0) return empty
      val i = node.layoutTreeIndex
      if (i < 0 || i >= tree.nodeCount) return empty
      val fIdx = i * 4
      val sIdx = i * 2
      val rawChildren = node.children
      val children = ArrayList<Layout>(rawChildren.size)
      for (c in 0 until rawChildren.size) {
        val child = rawChildren[c]
        if (child.nativePtr == 0L) continue
        children.add(fromNode(child))
      }
      return Layout(
        tree.order.atOrZero(i),
        tree.frames.atOrZero(fIdx),
        tree.frames.atOrZero(fIdx + 1),
        tree.frames.atOrZero(fIdx + 2),
        tree.frames.atOrZero(fIdx + 3),
        Rect(
          tree.borders.atOrZero(fIdx),
          tree.borders.atOrZero(fIdx + 1),
          tree.borders.atOrZero(fIdx + 2),
          tree.borders.atOrZero(fIdx + 3)
        ),
        Rect(
          tree.margins.atOrZero(fIdx),
          tree.margins.atOrZero(fIdx + 1),
          tree.margins.atOrZero(fIdx + 2),
          tree.margins.atOrZero(fIdx + 3)
        ),
        Rect(
          tree.paddings.atOrZero(fIdx),
          tree.paddings.atOrZero(fIdx + 1),
          tree.paddings.atOrZero(fIdx + 2),
          tree.paddings.atOrZero(fIdx + 3)
        ),
        Size(
          tree.contentSizes.atOrZero(sIdx),
          tree.contentSizes.atOrZero(sIdx + 1)
        ),
        Size(
          tree.scrollbarSizes.atOrZero(sIdx),
          tree.scrollbarSizes.atOrZero(sIdx + 1)
        ),
        children
      )
    }
  }
}
