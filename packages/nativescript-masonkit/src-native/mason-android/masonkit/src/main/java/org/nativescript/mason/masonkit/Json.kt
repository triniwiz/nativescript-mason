package org.nativescript.mason.masonkit

import org.json.JSONObject

/** The JSON forms behind the `jsonValue` getters, the same ones iOS writes. */
internal object Json {
  fun string(value: String): String = JSONObject.quote(value)

  fun length(value: Float, unit: String): String =
    "{\"value\":${JSONObject.numberToString(value)},\"unit\":\"$unit\"}"

  fun <T> rect(rect: Rect<T>, item: (T) -> String): String =
    "{\"left\":${item(rect.left)},\"right\":${item(rect.right)},\"top\":${item(rect.top)},\"bottom\":${item(rect.bottom)}}"

  fun <T> size(size: Size<T>, item: (T) -> String): String =
    "{\"width\":${item(size.width)},\"height\":${item(size.height)}}"
}
