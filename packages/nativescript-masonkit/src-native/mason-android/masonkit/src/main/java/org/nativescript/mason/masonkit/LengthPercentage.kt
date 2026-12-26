package org.nativescript.mason.masonkit

sealed class LengthPercentage {
  data class Points(val points: Float) : LengthPercentage()
  data class Percent(val percentage: Float) : LengthPercentage()
  data object Zero : LengthPercentage()

  enum class Kind(val value: Byte) {
    Points(0),
    Percent(1)
  }


  companion object {
    @JvmStatic
    fun isValid(type: Byte, value: Float): Boolean {
      return when (type) {
        Kind.Points.value, Kind.Percent.value -> true
        else -> false
      }
    }

    @JvmStatic
    fun from(value: LengthPercentage): LengthPercentage {
      return when (value) {
        is Percent -> Percent(value.percentage)
        is Points -> Points(value.points)
        Zero -> Zero
      }
    }

    @JvmStatic
    fun fromTypeValue(type: Byte, value: Float): LengthPercentage? {
      return when (type) {
        Kind.Points.value -> Points(value)
        Kind.Percent.value -> Percent(value)
        // calc() mixing % with a length; layout reads its length from the style buffer.
        StyleKeys.CALC_TYPE -> Percent(value)
        else -> null
      }
    }
  }

  internal val type: Byte
    get() = when (this) {
      is Points -> Kind.Points.value
      is Zero -> Kind.Points.value
      is Percent -> Kind.Percent.value
    }

  internal val value: Float
    get() = when (this) {
      is Points -> this.points
      is Zero -> 0f
      is Percent -> this.percentage
    }

  val jsonValue: String
    get() = when (this) {
      is Points -> Json.length(points, Constants.PX_UNIT)
      is Percent -> Json.length(percentage, Constants.PERCENT_UNIT)
      is Zero -> Json.length(0f, Constants.PX_UNIT)
    }

  val cssValue: String
    get() {
      return when (this) {
        is Points -> {
          "$points${Constants.PX_UNIT}"
        }

        is Zero -> {
          "0${Constants.PX_UNIT}"
        }

        is Percent -> {
          "${percentage * 100}${Constants.PERCENT_UNIT}"
        }
      }
    }
}

val Rect<LengthPercentage>.jsonValue: String
  get() = Json.rect(this) { it.jsonValue }

val Rect<LengthPercentage>.cssValue: String
  get() {
    return "\"{\"left\":${left.cssValue},\"right\":${right.cssValue},\"top\":${top.cssValue},\"bottom\":${bottom.cssValue}}\""
  }


val Size<LengthPercentage>.jsonValue: String
  get() = Json.size(this) { it.jsonValue }

val Size<LengthPercentage>.cssValue: String
  get() {
    return "{\"width\":${width.cssValue},\"height\":${height.cssValue}}"
  }

val Size<LengthPercentage>.widthCssValue: String
  get() {
    return width.cssValue
  }

val Size<LengthPercentage>.heightCssValue: String
  get() {
    return height.cssValue
  }

val Size<LengthPercentage>.widthJsonValue: String
  get() {
    return width.jsonValue
  }

val Size<LengthPercentage>.heightJsonValue: String
  get() {
    return height.jsonValue
  }
