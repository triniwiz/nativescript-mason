package org.nativescript.mason.masonkit.enums

enum class ListStyleType(val value: Byte) {
  None(0),
  Custom(1),
  Disc(2),
  Circle(3),
  Square(4),
  Decimal(5),
  DecimalLeadingZero(6),
  LowerAlpha(7),
  UpperAlpha(8),
  LowerRoman(9),
  UpperRoman(10),
  LowerGreek(11);

  val cssValue: String
    get() {
      return when (this) {
        None -> "none"
        Custom -> "custom"
        Disc -> "disc"
        Circle -> "circle"
        Square -> "square"
        Decimal -> "decimal"
        DecimalLeadingZero -> "decimal-leading-zero"
        LowerAlpha -> "lower-alpha"
        UpperAlpha -> "upper-alpha"
        LowerRoman -> "lower-roman"
        UpperRoman -> "upper-roman"
        LowerGreek -> "lower-greek"
      }
    }

  companion object {
    fun from(value: Byte): ListStyleType {
      return when (value) {
        0.toByte() -> None
        1.toByte() -> Custom
        2.toByte() -> Disc
        3.toByte() -> Circle
        4.toByte() -> Square
        5.toByte() -> Decimal
        6.toByte() -> DecimalLeadingZero
        7.toByte() -> LowerAlpha
        8.toByte() -> UpperAlpha
        9.toByte() -> LowerRoman
        10.toByte() -> UpperRoman
        11.toByte() -> LowerGreek
        else -> throw IllegalArgumentException("Unknown enum value: $value")
      }
    }
  }
}
