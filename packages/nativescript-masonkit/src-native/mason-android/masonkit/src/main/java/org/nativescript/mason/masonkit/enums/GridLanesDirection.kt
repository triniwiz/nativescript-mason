package org.nativescript.mason.masonkit.enums

enum class GridLanesDirection(val value: Byte) {
  Normal(0), Row(1), Column(2);

  val cssValue: String
    get() {
      return when (this) {
        Normal -> "normal"
        Row -> "row"
        Column -> "column"
      }
    }

  companion object {
    fun from(value: Byte): GridLanesDirection {
      return when (value) {
        1.toByte() -> Row
        2.toByte() -> Column
        else -> Normal
      }
    }
  }
}
