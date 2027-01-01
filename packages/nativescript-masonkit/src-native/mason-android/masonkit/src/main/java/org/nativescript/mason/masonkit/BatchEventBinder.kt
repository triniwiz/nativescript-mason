package org.nativescript.mason.masonkit

import android.view.View
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.InputEvent
import org.nativescript.mason.masonkit.events.KeyboardEvent
import org.nativescript.mason.masonkit.events.PointerEvent
import java.util.UUID

/**
 * Bit-keyed event listener binder for [MasonBatchExecutor] (`OP_SET_EVENT_MASK`).
 *
 * Replaces per-event-bit listener branching with a single descriptor table for all
 * Mason [Element] events plus view-level focus/layout/click hooks.
 */
internal class BatchEventBinder(initialCapacity: Int) {

  private class Registration(val mason: Mason, val node: Node?, val view: View?) {
    val groupIds: Array<ArrayList<Pair<String, UUID>>?> = arrayOfNulls(8)
    var hasViewClick: Boolean = false
    var focusListener: View.OnFocusChangeListener? = null
    var layoutListener: View.OnLayoutChangeListener? = null
  }

  private class Descriptor(
    val slot: Int,
    val bit: Int,
    val types: Array<String>,
    val payload: (Any, Event) -> String?
  )

  private var masks: IntArray = IntArray(initialCapacity)
  private var regs: Array<Registration?> = arrayOfNulls(initialCapacity)

  fun resize(newSize: Int) {
    masks = masks.copyOf(newSize)
    regs = regs.copyOf(newSize)
  }

  fun currentMask(nodeId: Int): Int = if (nodeId in masks.indices) masks[nodeId] else 0

  fun clearMask(nodeId: Int) {
    if (nodeId in masks.indices) masks[nodeId] = 0
  }

  fun updateMask(
    nodeId: Int,
    newMask: Int,
    obj: Any,
    mason: Mason,
    node: Node?,
    listenerProvider: () -> BatchEventListener?
  ) {
    val oldMask = masks[nodeId]
    if (oldMask == newMask) return

    val turnedOn = newMask and oldMask.inv()
    val turnedOff = oldMask and newMask.inv()
    val element = obj as? Element
    val view = obj as? View
    val reg = regs[nodeId] ?: if (newMask != 0) {
      Registration(mason, node, view).also { regs[nodeId] = it }
    } else null

    if (reg != null) {
      for (desc in DESCRIPTORS) {
        if ((turnedOn and desc.bit) != 0 && element != null) {
          val list = ArrayList<Pair<String, UUID>>(desc.types.size)
          for (type in desc.types) {
            val id = element.addEventListener(type) { ev ->
              val listener = listenerProvider()
              if (listener != null) {
                // JS BatchEventListener dispatches and bubbles up the JS parent chain honoring
                // JS stopPropagation(). Stop native Mason bubbling here so ancestor nodes with
                // the same event bit don't fire a second native callback that bypasses JS.
                ev.stopPropagation()
                listener.onEvent(nodeId, type, desc.payload(obj, ev))
              }
            }
            list.add(type to id)
          }
          reg.groupIds[desc.slot] = list
        } else if ((turnedOff and desc.bit) != 0) {
          reg.groupIds[desc.slot]?.forEach { (t, id) ->
            if (node != null) mason.removeEventListener(node, t, id)
          }
          reg.groupIds[desc.slot] = null
        }
      }

      if (element == null && view != null) {
        if ((turnedOn and MasonBatchExecutor.EVENT_TAP) != 0) {
          view.isClickable = true
          view.setOnClickListener { listenerProvider()?.onEvent(nodeId, "click", null) }
          reg.hasViewClick = true
        } else if ((turnedOff and MasonBatchExecutor.EVENT_TAP) != 0 && reg.hasViewClick) {
          view.setOnClickListener(null)
          reg.hasViewClick = false
        }
      }

      if ((turnedOn and MasonBatchExecutor.EVENT_FOCUS) != 0 && view != null) {
        val l = View.OnFocusChangeListener { _, hasFocus ->
          listenerProvider()?.onEvent(nodeId, if (hasFocus) "focus" else "blur", null)
        }
        reg.focusListener = l
        view.onFocusChangeListener = l
      } else if ((turnedOff and MasonBatchExecutor.EVENT_FOCUS) != 0) {
        if (view != null && reg.focusListener != null && view.onFocusChangeListener === reg.focusListener) {
          view.onFocusChangeListener = null
        }
        reg.focusListener = null
      }

      if ((turnedOn and MasonBatchExecutor.EVENT_LAYOUT) != 0 && view != null) {
        val l = View.OnLayoutChangeListener { _, left, top, right, bottom, ol, ot, or, ob ->
          if (left != ol || top != ot || right != or || bottom != ob) {
            listenerProvider()?.onEvent(nodeId, "layout", "$left,$top,${right - left},${bottom - top}")
          }
        }
        reg.layoutListener = l
        view.addOnLayoutChangeListener(l)
      } else if ((turnedOff and MasonBatchExecutor.EVENT_LAYOUT) != 0) {
        reg.layoutListener?.let { view?.removeOnLayoutChangeListener(it) }
        reg.layoutListener = null
      }

      if (newMask == 0) regs[nodeId] = null
    }
    masks[nodeId] = newMask
  }

  fun detach(nodeId: Int) {
    if (nodeId !in regs.indices) return
    val reg = regs[nodeId] ?: return
    val mason = reg.mason
    val node = reg.node
    val view = reg.view
    for (i in reg.groupIds.indices) {
      reg.groupIds[i]?.forEach { (t, id) -> if (node != null) mason.removeEventListener(node, t, id) }
      reg.groupIds[i] = null
    }
    if (reg.hasViewClick) view?.setOnClickListener(null)
    if (view != null && reg.focusListener != null && view.onFocusChangeListener === reg.focusListener) {
      view.onFocusChangeListener = null
    }
    reg.layoutListener?.let { view?.removeOnLayoutChangeListener(it) }
    regs[nodeId] = null
    masks[nodeId] = 0
  }

  fun clearUpTo(limit: Int) {
    val end = minOf(limit, regs.size)
    for (id in 0 until end) {
      if (regs[id] != null) detach(id)
      masks[id] = 0
    }
  }

  private companion object {
    val POINTER_PAYLOAD: (Any, Event) -> String? = { _, ev ->
      (ev as? PointerEvent)?.let { "${it.clientX},${it.clientY},${it.pointerId}" }
    }

    val DESCRIPTORS = arrayOf(
      Descriptor(0, MasonBatchExecutor.EVENT_TAP, arrayOf("click")) { _, _ -> null },
      Descriptor(1, MasonBatchExecutor.EVENT_POINTER, arrayOf("pointerdown", "pointermove", "pointerup", "pointercancel"), POINTER_PAYLOAD),
      Descriptor(2, MasonBatchExecutor.EVENT_HOVER, arrayOf("pointerenter", "pointerleave"), POINTER_PAYLOAD),
      Descriptor(3, MasonBatchExecutor.EVENT_INPUT, arrayOf("input", "change")) { obj, ev ->
        (ev as? InputEvent)?.data ?: (obj as? Input)?.value ?: (obj as? TextArea)?.value
      },
      Descriptor(5, MasonBatchExecutor.EVENT_SCROLL, arrayOf("scroll", "scrollend")) { obj, _ ->
        val v = obj as? View
        "${v?.scrollX ?: 0},${v?.scrollY ?: 0}"
      },
      Descriptor(7, MasonBatchExecutor.EVENT_KEY, arrayOf("keydown", "keyup")) { _, ev ->
        (ev as? KeyboardEvent)?.key
      }
    )
  }
}
