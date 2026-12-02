package org.nativescript.mason.masonkit

import android.content.Context
import android.view.View
import android.view.ViewGroup
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * JVM regression tests for incremental dirty-subtree pruning in Android
 * MasonLayoutTree, Node.computedLayout, and Element.applyLayoutFlat / applyLayoutDelta.
 */
class DeltaLayoutPruningTests {

  private fun setField(obj: Any, name: String, value: Any?) {
    var cls: Class<*>? = obj.javaClass
    while (cls != null) {
      try {
        val f = cls.getDeclaredField(name)
        f.isAccessible = true
        f.set(obj, value)
        return
      } catch (_: NoSuchFieldException) {
        cls = cls.superclass
      }
    }
    throw NoSuchFieldException("$name on ${obj.javaClass}")
  }

  private fun newTestNode(nativePtr: Long, nodeType: NodeType = NodeType.Element): Node {
    val unsafeClass = Class.forName("sun.misc.Unsafe")
    val theUnsafe = unsafeClass.getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null)
    val alloc = unsafeClass.getMethod("allocateInstance", Class::class.java)
    val node = alloc.invoke(theUnsafe, Node::class.java) as Node
    val tree = MasonLayoutTree()
    setField(node, "nativePtr", nativePtr)
    setField(node, "type", nodeType)
    setField(node, "layoutTree", tree)
    setField(node, "layoutTreeRef", tree)
    setField(node, "children", ChildList(4))
    return node
  }

  private fun record(
    order: Float = 0f,
    x: Float = 0f, y: Float = 0f, width: Float = 100f, height: Float = 50f,
    childCount: Int = 0
  ): FloatArray = floatArrayOf(
    order, x, y, width, height,
    0f, 0f, 0f, 0f,
    0f, 0f, 0f, 0f,
    0f, 0f, 0f, 0f,
    width, height,
    0f, 0f,
    childCount.toFloat()
  )

  private fun feedDelta(
    tree: MasonLayoutTree,
    ids: IntArray,
    records: List<FloatArray>,
    fullReset: Boolean
  ): Boolean {
    val count = ids.size
    tree.ensureDeltaCapacity(maxOf(count, 16))
    for (i in 0 until count) {
      tree.deltaNodeIds[i] = ids[i]
      System.arraycopy(records[i], 0, tree.exportBuffer, i * 22, 22)
    }
    return tree.applyDelta(count, fullReset)
  }

  private open class ProbeLeafView(ctx: Context? = null) : View(ctx) {
    var fakeParent: ProbeElementGroup? = null
    var fakeLayoutRequested = false
    var applyVisits = 0

    override fun isLayoutRequested(): Boolean = fakeLayoutRequested
    override fun getVisibility(): Int {
      applyVisits++
      return View.GONE
    }

    override fun requestLayout() {
      fakeLayoutRequested = true
      fakeParent?.requestLayout()
    }
  }

  private open class ProbeElementGroup(
    override val node: Node
  ) : ViewGroup(null), Element {
    var fakeParent: ProbeElementGroup? = null
    var fakeLayoutRequested = false
    var applyVisits = 0

    override val view: View get() = this
    override val style: Style get() = node.style
    override fun invalidateLayout() {}

    override fun getVisibility(): Int {
      applyVisits++
      return View.GONE
    }

    override fun isLayoutRequested(): Boolean = fakeLayoutRequested

    override fun requestLayout() {
      fakeLayoutRequested = true
      fakeParent?.requestLayout()
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {}
  }

  @Test
  fun intermediateViewGroupClearingIsLayoutRequestedStillVisitsForeignLeaf() {
    val rootNode = newTestNode(40L, NodeType.Element)
    val midNode = newTestNode(41L, NodeType.Element)
    val leafNode = newTestNode(42L, NodeType.Element)

    val rootView = ProbeElementGroup(rootNode)
    val midView = object : ProbeElementGroup(midNode) {
      override fun getVisibility(): Int {
        val res = super.getVisibility()
        fakeLayoutRequested = false
        return res
      }
    }
    val leafView = ProbeLeafView()
    midView.fakeParent = rootView
    leafView.fakeParent = midView

    rootNode.view = rootView
    midNode.view = midView
    leafNode.view = leafView

    rootNode.children.add(midNode)
    midNode.layoutParent = rootNode
    midNode.children.add(leafNode)
    leafNode.layoutParent = midNode

    val tree = rootNode.layoutTree
    assertTrue(
      feedDelta(
        tree,
        ids = intArrayOf(rootNode.objectId, midNode.objectId, leafNode.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 300f, height = 200f, childCount = 1),
          record(x = 0f, y = 0f, width = 300f, height = 100f, childCount = 1),
          record(x = 0f, y = 0f, width = 120f, height = 40f, childCount = 0)
        ),
        fullReset = true
      )
    )
    rootView.applyLayoutFlat(rootNode, tree)
    assertEquals(1, leafView.applyVisits)

    leafView.requestLayout()
    rootView.applyLayoutFlat(rootNode, tree)
    assertEquals(2, leafView.applyVisits)
  }

  @Test
  fun anonymousWrapperStillDescendsForForeignLeafRequestLayout() {
    val rootNode = newTestNode(1L, NodeType.Element)
    val anonNode = newTestNode(2L, NodeType.Element).apply { isAnonymous = true }
    val leafNode = newTestNode(3L, NodeType.Element)

    val rootView = ProbeElementGroup(rootNode)
    val leafView = ProbeLeafView()
    leafView.fakeParent = rootView

    rootNode.view = rootView
    anonNode.view = null
    leafNode.view = leafView

    rootNode.children.add(anonNode)
    anonNode.layoutParent = rootNode
    anonNode.children.add(leafNode)
    leafNode.layoutParent = anonNode

    val tree = rootNode.layoutTree
    assertTrue(
      feedDelta(
        tree,
        ids = intArrayOf(rootNode.objectId, anonNode.objectId, leafNode.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 300f, height = 200f, childCount = 1),
          record(x = 0f, y = 0f, width = 300f, height = 100f, childCount = 1),
          record(x = 0f, y = 0f, width = 120f, height = 40f, childCount = 0)
        ),
        fullReset = true
      )
    )
    rootView.applyLayoutFlat(rootNode, tree)
    assertEquals(1, leafView.applyVisits)

    leafView.requestLayout()
    rootView.applyLayoutFlat(rootNode, tree)
    assertEquals(2, leafView.applyVisits)
  }

  @Test
  fun computedLayoutReturnsValidChildrenBeforeApplyAndForTextChildren() {
    val rootNode = newTestNode(10L, NodeType.Element)
    val elemChild = newTestNode(11L, NodeType.Element)
    val textChild = newTestNode(12L, NodeType.Text)

    val rootView = ProbeElementGroup(rootNode)
    val elemView = ProbeElementGroup(elemChild)
    rootNode.view = rootView
    elemChild.view = elemView

    rootNode.children.add(elemChild)
    elemChild.layoutParent = rootNode
    rootNode.children.add(textChild)
    textChild.layoutParent = rootNode

    val tree = rootNode.layoutTree
    assertTrue(
      feedDelta(
        tree,
        ids = intArrayOf(rootNode.objectId, elemChild.objectId, textChild.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 300f, height = 100f, childCount = 2),
          record(x = 10f, y = 20f, width = 150f, height = 40f, childCount = 0),
          record(x = 10f, y = 60f, width = 80f, height = 20f, childCount = 0)
        ),
        fullReset = true
      )
    )

    val beforeApply = rootNode.computedLayout
    assertEquals(150f, beforeApply.children[0].width, 0.01f)
    assertEquals(80f, beforeApply.children[1].width, 0.01f)

    rootView.applyLayoutFlat(rootNode, tree)
    val afterApply = rootNode.computedLayout
    assertEquals(150f, afterApply.children[0].width, 0.01f)
    assertEquals(80f, afterApply.children[1].width, 0.01f)
    assertEquals(20f, afterApply.children[1].height, 0.01f)
  }

  @Test
  fun nestedRootInvalidatesOuterEpochAndDoesNotDropCleanDescendantApply() {
    val rootNode = newTestNode(20L, NodeType.Element)
    val subNode = newTestNode(21L, NodeType.Element)
    val childNode = newTestNode(22L, NodeType.Element)

    val rootView = ProbeElementGroup(rootNode)
    val subView = ProbeElementGroup(subNode)
    val childView = ProbeLeafView()
    childView.fakeParent = subView
    subView.fakeParent = rootView

    rootNode.view = rootView
    subNode.view = subView
    childNode.view = childView

    subNode.children.add(childNode)
    childNode.layoutParent = subNode
    rootNode.children.add(subNode)
    subNode.layoutParent = rootNode

    val rootTree = rootNode.layoutTree
    assertTrue(
      feedDelta(
        rootTree,
        ids = intArrayOf(rootNode.objectId, subNode.objectId, childNode.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 300f, height = 400f, childCount = 1),
          record(x = 0f, y = 0f, width = 300f, height = 100f, childCount = 1),
          record(x = 10f, y = 10f, width = 50f, height = 20f, childCount = 0)
        ),
        fullReset = true
      )
    )
    rootTree.lastExportedEpoch = 1L
    rootView.applyLayoutFlat(rootNode, rootTree)
    assertEquals(1, childView.applyVisits)
    assertSame(rootTree, childNode.layoutTreeRef)

    val subTree = subNode.layoutTree
    assertTrue(
      feedDelta(
        subTree,
        ids = intArrayOf(subNode.objectId, childNode.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 300f, height = 100f, childCount = 1),
          record(x = 10f, y = 10f, width = 50f, height = 20f, childCount = 0)
        ),
        fullReset = true
      )
    )
    subTree.lastExportedEpoch = 2L
    subView.applyLayoutFlat(subNode, subTree)
    assertEquals(2, childView.applyVisits)
    assertEquals("outer root epoch must be invalidated when nested root rebinds descendants", 0L, rootTree.lastExportedEpoch)

    childNode.markNeedsLayoutApply()
    assertTrue(
      feedDelta(
        rootTree,
        ids = intArrayOf(subNode.objectId),
        records = listOf(
          record(x = 0f, y = 80f, width = 300f, height = 100f, childCount = 1)
        ),
        fullReset = false
      )
    )
    rootTree.lastExportedEpoch = 3L
    rootView.applyLayoutFlat(rootNode, rootTree)
    assertEquals(3, childView.applyVisits)
  }

  @Test
  fun incrementalApplyDeltaAppendingChildKeepsChildIndicesCoherent() {
    val rootNode = newTestNode(30L, NodeType.Element)
    val c1 = newTestNode(31L, NodeType.Element)
    val c2 = newTestNode(32L, NodeType.Element)

    val tree = rootNode.layoutTree
    assertTrue(
      feedDelta(
        tree,
        ids = intArrayOf(rootNode.objectId, c1.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 200f, height = 100f, childCount = 1),
          record(x = 0f, y = 0f, width = 100f, height = 50f, childCount = 0)
        ),
        fullReset = true
      )
    )
    rootNode.layoutTreeRef = tree
    rootNode.layoutTreeIndex = 0
    c1.layoutTreeRef = tree
    c1.layoutTreeIndex = 1

    assertTrue(
      feedDelta(
        tree,
        ids = intArrayOf(rootNode.objectId, c2.objectId),
        records = listOf(
          record(x = 0f, y = 0f, width = 200f, height = 100f, childCount = 2),
          record(x = 0f, y = 50f, width = 100f, height = 50f, childCount = 0)
        ),
        fullReset = false
      )
    )

    val rootNv = MasonNodeView(tree, 0)
    assertEquals(2, rootNv.childNodeCount)
    assertEquals(c2.layoutTreeIndex, rootNv.childTreeIndex(1))
    val fromTree = Layout.fromMasonTree(tree, 0)
    assertEquals(2, fromTree.children.size)
    assertEquals(50f, fromTree.children[1].y, 0.01f)
    assertEquals(100f, fromTree.children[1].width, 0.01f)
    assertFalse(fromTree.children[1].width == 200f)
  }
}
