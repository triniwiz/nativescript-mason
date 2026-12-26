package org.nativescript.mason.masonkit


sealed class LengthPercentageAuto {
  data class Points(var points: Float) : LengthPercentageAuto()
  data class Percent(var percentage: Float) : LengthPercentageAuto()
  data object Auto : LengthPercentageAuto()
  data object Zero : LengthPercentageAuto()

  enum class Kind(val value: Byte) {
    Auto(0),
    Points(1),
    Percent(2)
  }

  companion object {
    @JvmStatic
    fun isValid(type: Byte, value: Float): Boolean {
      return when (type) {
        Kind.Auto.value, Kind.Points.value, Kind.Percent.value -> true
        else -> false
      }
    }

    @JvmStatic
    fun fromTypeValue(type: Byte, value: Float): LengthPercentageAuto? {
      return when (type) {
        Kind.Auto.value -> Auto
        Kind.Points.value-> Points(value)
        Kind.Percent.value -> Percent(value)
        // calc() mixing % with a length; layout reads its length from the style buffer.
        StyleKeys.CALC_TYPE -> Percent(value)
        else -> null
      }
    }
  }

  internal val type: Byte
    get() = when (this) {
      is Auto -> Kind.Auto.value
      is Points -> Kind.Points.value
      is Percent -> Kind.Percent.value
      is Zero -> Kind.Points.value
    }

  internal val value: Float
    get() = when (this) {
      is Points -> this.points
      is Percent -> this.percentage
      is Auto -> 0f
      is Zero -> 0f
    }

  internal fun updateValue(value: Float) {
    when (this) {
      is Points -> {
        this.points = value
      }

      is Percent -> {
        this.percentage = value
      }

      else -> {}
    }
  }

  val jsonValue: String
    get() = when (this) {
      is Points -> Json.length(points, Constants.PX_UNIT)
      is Percent -> Json.length(percentage, Constants.PERCENT_UNIT)
      is Zero -> Json.length(0f, Constants.PX_UNIT)
      is Auto -> Json.string(cssValue)
    }

  val cssValue: String
    get() {
      return when (this) {
        is Points -> {
          "$points${Constants.PX_UNIT}"
        }

        is Percent -> {
          "${percentage * 100}${Constants.PERCENT_UNIT}"
        }

        is Auto -> {
          Constants.AUTO_VALUE
        }

        is Zero -> {
          "0${Constants.PX_UNIT}"
        }
      }
    }
}

val Rect<LengthPercentageAuto>.jsonValue: String
  get() = Json.rect(this) { it.jsonValue }

val Rect<LengthPercentageAuto>.cssValue: String
  get() {
    return "\"{\"left\":${left.cssValue},\"right\":${right.cssValue},\"top\":${top.cssValue},\"bottom\":${bottom.cssValue}}\""
  }


val Size<LengthPercentageAuto>.jsonValue: String
  get() = Json.size(this) { it.jsonValue }

val Size<LengthPercentageAuto>.cssValue: String
  get() {
    return "{\"width\":${width.cssValue},\"height\":${height.cssValue}}"
  }

val Size<LengthPercentageAuto>.widthCssValue: String
  get() {
    return width.cssValue
  }

val Size<LengthPercentageAuto>.heightCssValue: String
  get() {
    return height.cssValue
  }

val Size<LengthPercentageAuto>.widthJsonValue: String
  get() {
    return width.jsonValue
  }

val Size<LengthPercentageAuto>.heightJsonValue: String
  get() {
    return height.jsonValue
  }
