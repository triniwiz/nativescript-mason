package org.nativescript.mason.masonkit

import java.lang.ref.WeakReference

class ObjectManager private constructor() {

  // Volatile snapshot array gives lock-free, allocation-free O(1) indexed reads on hot paths
  // (JNI measure callbacks and incremental layout delta application) without boxing Int keys.
  @Volatile
  private var slots: Array<Any?> = arrayOfNulls(256)
  private var freeStack = IntArray(64)
  private var freeTop = 0
  private var nextId = 0
  private var liveCount = 0

  @Synchronized
  fun add(value: Any): Int {
    val id = if (freeTop > 0) {
      freeTop--
      freeStack[freeTop]
    } else {
      nextId++
    }
    var arr = slots
    if (id >= arr.size) {
      arr = arr.copyOf(maxOf(id + 1, arr.size * 2))
      slots = arr
    }
    arr[id] = value
    liveCount++
    return id
  }

  @Synchronized
  fun remove(id: Int) {
    val arr = slots
    if (id in arr.indices && arr[id] != null) {
      arr[id] = null
      liveCount--
      if (freeTop == freeStack.size) {
        freeStack = freeStack.copyOf(freeStack.size * 2)
      }
      freeStack[freeTop++] = id
    }
  }

  val size: Int
    @Synchronized get() = liveCount

  operator fun get(id: Int): Any? {
    val arr = slots
    return if (id >= 0 && id < arr.size) arr[id] else null
  }

  internal fun getNode(id: Int): Node? {
    val arr = slots
    if (id < 0 || id >= arr.size) return null
    val entry = arr[id] ?: return null
    return (entry as? WeakReference<*>)?.get() as? Node
  }

  @Synchronized
  fun clear() {
    slots = arrayOfNulls(256)
    freeTop = 0
    nextId = 0
    liveCount = 0
  }

  companion object {
    @JvmStatic
    val shared = ObjectManager()

    @JvmStatic
    fun addItem(value: Any): Int {
      return shared.add(value)
    }
  }
}
