package org.nativescript.mason.masonkit.events

/** A key pressed in a text field. */
class KeyboardEvent(type: String, @JvmField val key: String, @JvmField val code: String = key) :
  Event(type, EventOptions().apply {
    bubbles = true
    cancelable = true
  })
