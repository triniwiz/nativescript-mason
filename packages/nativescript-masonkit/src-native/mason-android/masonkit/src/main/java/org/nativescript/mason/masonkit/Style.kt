package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.text.TextPaint
import android.view.View
import dalvik.annotation.optimization.CriticalNative
import dalvik.annotation.optimization.FastNative
import org.nativescript.fontmanager.FontFace
import org.nativescript.fontmanager.FontStyle
import org.nativescript.fontmanager.FontWeight
import org.nativescript.mason.masonkit.Border.IKeyCorner
import org.nativescript.mason.masonkit.Styles.TextJustify
import org.nativescript.mason.masonkit.Styles.TextWrap
import org.nativescript.mason.masonkit.enums.Align
import org.nativescript.mason.masonkit.enums.AlignContent
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.AlignSelf
import org.nativescript.mason.masonkit.enums.BorderStyle
import org.nativescript.mason.masonkit.enums.BoxSizing
import org.nativescript.mason.masonkit.enums.Clear
import org.nativescript.mason.masonkit.enums.Direction
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.DisplayMode
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.FlexWrap
import org.nativescript.mason.masonkit.enums.FontVariantNumeric
import org.nativescript.mason.masonkit.enums.GridAutoFlow
import org.nativescript.mason.masonkit.enums.GridLanesDirection
import org.nativescript.mason.masonkit.enums.JustifyContent
import org.nativescript.mason.masonkit.enums.JustifyItems
import org.nativescript.mason.masonkit.enums.JustifySelf
import org.nativescript.mason.masonkit.enums.ListStylePosition
import org.nativescript.mason.masonkit.enums.ListStyleType
import org.nativescript.mason.masonkit.enums.ObjectFit
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextAlign
import org.nativescript.mason.masonkit.enums.VerticalAlign
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

internal fun Int.argbToCssHex(): String {
  // Android color ints are ARGB (0xAARRGGBB). Convert to CSS-style #RRGGBB or #RRGGBBAA.
  val color = this.toUInt()
  val a = ((color shr 24) and 0xFFu).toInt()
  val r = ((color shr 16) and 0xFFu).toInt()
  val g = ((color shr 8) and 0xFFu).toInt()
  val b = (color and 0xFFu).toInt()
  if (a == 255) {
    return "#%02X%02X%02X".format(r, g, b)
  }
  return "#%02X%02X%02X%02X".format(r, g, b, a)
}

object StyleKeys {
  // <style-keys:offsets> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  const val STYLE_BUFFER_SIZE = 920

  const val CALC_TYPE: Byte = 10 // calc() mixing % with a length: VALUE is the percent (a fraction), *_CALC_LENGTH the length
  const val DISPLAY_MODE_CONTENTS: Byte = 4 // display: contents
  const val TABLE_PART_TABLE: Byte = 1
  const val TABLE_PART_HEADER_GROUP: Byte = 2
  const val TABLE_PART_ROW_GROUP: Byte = 3
  const val TABLE_PART_FOOTER_GROUP: Byte = 4
  const val TABLE_PART_ROW: Byte = 5
  const val TABLE_PART_CELL: Byte = 6
  const val TABLE_PART_CAPTION: Byte = 7
  const val TABLE_PART_COLUMN: Byte = 8
  const val TABLE_PART_COLUMN_GROUP: Byte = 9
  const val TABLE_COLLAPSE: Byte = 1 // border-collapse: collapse
  const val TABLE_CAPTION_BOTTOM: Byte = 2 // caption-side: bottom
  const val TABLE_FIXED: Byte = 4 // table-layout: fixed
  const val TABLE_CELLS_MIDDLE: Byte = 8 // cells without a vertical-align are centred, as in an HTML table
  const val OUTLINE_STYLE_AUTO: Byte = 1
  const val OUTLINE_STYLE_NONE: Byte = 10 // written by the author; 0 is unset and keeps the focus ring
  const val SCROLL_SNAP_X: Byte = 1
  const val SCROLL_SNAP_Y: Byte = 2
  const val SCROLL_SNAP_BOTH: Byte = 3
  const val SCROLL_SNAP_BLOCK: Byte = 4
  const val SCROLL_SNAP_INLINE: Byte = 5
  const val SCROLL_SNAP_MANDATORY: Byte = 16
  const val STACKING_Z_INDEX: Byte = 1 // a z-index other than auto
  const val STACKING_ISOLATE: Byte = 2 // isolation: isolate
  const val CONTAIN_INLINE_SIZE: Byte = 1 // its content doesn't set its width
  const val CONTAIN_BLOCK_SIZE: Byte = 2 // nor its height
  const val SPACE_PRESERVE: Byte = 1 // transform-style: preserve-3d
  const val SPACE_HIDDEN_BACK: Byte = 2 // backface-visibility: hidden
  const val SPACE_ORIGIN: Byte = 4 // perspective-origin is set
  const val SPACE_TRANSFORMED: Byte = 8 // has a transform, set by the platform

  const val DISPLAY = 0
  const val POSITION = 1
  const val DIRECTION = 2
  const val FLEX_DIRECTION = 3
  const val FLEX_WRAP = 4
  const val OVERFLOW_X = 5
  const val OVERFLOW_Y = 6

  const val ALIGN_ITEMS = 7
  const val ALIGN_SELF = 8
  const val ALIGN_CONTENT = 9

  const val JUSTIFY_ITEMS = 10
  const val JUSTIFY_SELF = 11
  const val JUSTIFY_CONTENT = 12

  // Each box side group: four types, then four values.
  const val INSET_LEFT_TYPE = 13
  const val INSET_RIGHT_TYPE = 14
  const val INSET_TOP_TYPE = 15
  const val INSET_BOTTOM_TYPE = 16
  const val INSET_LEFT_VALUE = 17 // f32 (17-20)
  const val INSET_RIGHT_VALUE = 21 // f32 (21-24)
  const val INSET_TOP_VALUE = 25 // f32 (25-28)
  const val INSET_BOTTOM_VALUE = 29 // f32 (29-32)

  const val MARGIN_LEFT_TYPE = 33
  const val MARGIN_RIGHT_TYPE = 34
  const val MARGIN_TOP_TYPE = 35
  const val MARGIN_BOTTOM_TYPE = 36
  const val MARGIN_LEFT_VALUE = 37 // f32 (37-40)
  const val MARGIN_RIGHT_VALUE = 41 // f32 (41-44)
  const val MARGIN_TOP_VALUE = 45 // f32 (45-48)
  const val MARGIN_BOTTOM_VALUE = 49 // f32 (49-52)

  const val PADDING_LEFT_TYPE = 53
  const val PADDING_RIGHT_TYPE = 54
  const val PADDING_TOP_TYPE = 55
  const val PADDING_BOTTOM_TYPE = 56
  const val PADDING_LEFT_VALUE = 57 // f32 (57-60)
  const val PADDING_RIGHT_VALUE = 61 // f32 (61-64)
  const val PADDING_TOP_VALUE = 65 // f32 (65-68)
  const val PADDING_BOTTOM_VALUE = 69 // f32 (69-72)

  const val BORDER_LEFT_TYPE = 73
  const val BORDER_RIGHT_TYPE = 74
  const val BORDER_TOP_TYPE = 75
  const val BORDER_BOTTOM_TYPE = 76
  const val BORDER_LEFT_VALUE = 77 // f32 (77-80)
  const val BORDER_RIGHT_VALUE = 81 // f32 (81-84)
  const val BORDER_TOP_VALUE = 85 // f32 (85-88)
  const val BORDER_BOTTOM_VALUE = 89 // f32 (89-92)

  const val FLEX_GROW = 93 // f32 (93-96)
  const val FLEX_SHRINK = 97 // f32 (97-100)

  const val FLEX_BASIS_TYPE = 101
  const val FLEX_BASIS_VALUE = 102 // f32 (102-105)

  const val WIDTH_TYPE = 106
  const val HEIGHT_TYPE = 107
  const val WIDTH_VALUE = 108 // f32 (108-111)
  const val HEIGHT_VALUE = 112 // f32 (112-115)

  const val MIN_WIDTH_TYPE = 116
  const val MIN_HEIGHT_TYPE = 117
  const val MIN_WIDTH_VALUE = 118 // f32 (118-121)
  const val MIN_HEIGHT_VALUE = 122 // f32 (122-125)

  const val MAX_WIDTH_TYPE = 126
  const val MAX_HEIGHT_TYPE = 127
  const val MAX_WIDTH_VALUE = 128 // f32 (128-131)
  const val MAX_HEIGHT_VALUE = 132 // f32 (132-135)

  const val GAP_ROW_TYPE = 136
  const val GAP_COLUMN_TYPE = 137
  const val GAP_ROW_VALUE = 138 // f32 (138-141)
  const val GAP_COLUMN_VALUE = 142 // f32 (142-145)

  const val ASPECT_RATIO = 146 // f32 (146-149)
  const val GRID_AUTO_FLOW = 150
  const val GRID_COLUMN_START_TYPE = 151
  const val GRID_COLUMN_END_TYPE = 152
  const val GRID_ROW_START_TYPE = 153
  const val GRID_ROW_END_TYPE = 154
  const val GRID_COLUMN_START_VALUE = 155 // f32 (155-158)
  const val GRID_COLUMN_END_VALUE = 159 // f32 (159-162)
  const val GRID_ROW_START_VALUE = 163 // f32 (163-166)
  const val GRID_ROW_END_VALUE = 167 // f32 (167-170)
  const val SCROLLBAR_WIDTH = 171 // f32 (171-174)
  const val ALIGN = 175
  const val BOX_SIZING = 176
  const val OVERFLOW = 177
  const val TABLE_PART = 178 // TABLE_PART_*, with a display of block
  const val ITEM_IS_REPLACED = 179
  const val DISPLAY_MODE = 180
  const val FORCE_INLINE = 181
  const val MIN_CONTENT_WIDTH = 182 // f32 (182-185)
  const val MIN_CONTENT_HEIGHT = 186 // f32 (186-189)
  const val MAX_CONTENT_WIDTH = 190 // f32 (190-193)
  const val MAX_CONTENT_HEIGHT = 194 // f32 (194-197)

  const val BORDER_LEFT_STYLE = 198
  const val BORDER_RIGHT_STYLE = 199
  const val BORDER_TOP_STYLE = 200
  const val BORDER_BOTTOM_STYLE = 201

  const val BORDER_LEFT_COLOR = 202 // u32 (202-205)
  const val BORDER_RIGHT_COLOR = 206 // u32 (206-209)
  const val BORDER_TOP_COLOR = 210 // u32 (210-213)
  const val BORDER_BOTTOM_COLOR = 214 // u32 (214-217)

  // Elliptical radii: eight types, eight values, then four squircle exponents.
  const val BORDER_RADIUS_TOP_LEFT_X_TYPE = 218
  const val BORDER_RADIUS_TOP_LEFT_Y_TYPE = 219
  const val BORDER_RADIUS_TOP_RIGHT_X_TYPE = 220
  const val BORDER_RADIUS_TOP_RIGHT_Y_TYPE = 221
  const val BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE = 222
  const val BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE = 223
  const val BORDER_RADIUS_BOTTOM_LEFT_X_TYPE = 224
  const val BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE = 225
  const val BORDER_RADIUS_TOP_LEFT_X_VALUE = 226 // f32 (226-229)
  const val BORDER_RADIUS_TOP_LEFT_Y_VALUE = 230 // f32 (230-233)
  const val BORDER_RADIUS_TOP_RIGHT_X_VALUE = 234 // f32 (234-237)
  const val BORDER_RADIUS_TOP_RIGHT_Y_VALUE = 238 // f32 (238-241)
  const val BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE = 242 // f32 (242-245)
  const val BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE = 246 // f32 (246-249)
  const val BORDER_RADIUS_BOTTOM_LEFT_X_VALUE = 250 // f32 (250-253)
  const val BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE = 254 // f32 (254-257)
  const val BORDER_RADIUS_TOP_LEFT_EXPONENT = 258 // f32 (258-261)
  const val BORDER_RADIUS_TOP_RIGHT_EXPONENT = 262 // f32 (262-265)
  const val BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT = 266 // f32 (266-269)
  const val BORDER_RADIUS_BOTTOM_LEFT_EXPONENT = 270 // f32 (270-273)

  const val FLOAT = 274
  const val CLEAR = 275
  const val OBJECT_FIT = 276

  const val FONT_METRICS_ASCENT_OFFSET = 277 // f32 (277-280)
  const val FONT_METRICS_DESCENT_OFFSET = 281 // f32 (281-284)
  const val FONT_METRICS_X_HEIGHT_OFFSET = 285 // f32 (285-288)
  const val FONT_METRICS_LEADING_OFFSET = 289 // f32 (289-292)
  const val FONT_METRICS_CAP_HEIGHT_OFFSET = 293 // f32 (293-296)
  const val VERTICAL_ALIGN_OFFSET_OFFSET = 297 // f32 (297-300)
  const val VERTICAL_ALIGN_IS_PERCENT_OFFSET = 301
  const val VERTICAL_ALIGN_ENUM_OFFSET = 302
  const val VERTICAL_ALIGN_SET = 303 // written by the author
  const val FIRST_BASELINE_OFFSET = 306 // f32 (306-309)
  const val Z_INDEX = 310 // i32 (310-313)
  const val ITEM_IS_LIST = 314
  const val ITEM_IS_LIST_ITEM = 315
  const val LIST_STYLE_POSITION = 316
  const val LIST_STYLE_TYPE = 317
  const val LIST_STYLE_POSITION_STATE = 318
  const val LIST_STYLE_TYPE_STATE = 319
  const val REF_COUNT = 320 // u32 (320-323), copy-on-write share count

  // Inherited text fields. A *_STATE byte is nonzero once the node sets the field.
  const val FONT_COLOR = 324 // u32 (324-327)
  const val FONT_COLOR_STATE = 328
  const val FONT_SIZE = 329 // f32 (329-332)
  const val FONT_SIZE_TYPE = 333
  const val FONT_SIZE_STATE = 334
  const val FONT_WEIGHT = 335 // i32 (335-338)
  const val FONT_WEIGHT_STATE = 339
  const val FONT_STYLE_SLANT = 340 // i32 (340-343)
  const val FONT_STYLE_TYPE = 344
  const val FONT_STYLE_STATE = 345
  const val FONT_FAMILY_STATE = 346
  const val FONT_RESOLVED_DIRTY = 347
  const val BACKGROUND_COLOR = 348 // u32 (348-351)
  const val BACKGROUND_COLOR_STATE = 352
  const val BACKGROUND_COLOR_TYPE = 353
  const val DECORATION_LINE = 354
  const val DECORATION_LINE_STATE = 355
  const val DECORATION_COLOR = 356 // u32 (356-359)
  const val DECORATION_COLOR_STATE = 360
  const val DECORATION_STYLE = 361
  const val DECORATION_STYLE_STATE = 362
  const val LETTER_SPACING = 363 // f32 (363-366)
  const val LETTER_SPACING_STATE = 367
  const val TEXT_WRAP = 368
  const val TEXT_WRAP_STATE = 369
  const val WHITE_SPACE = 370
  const val WHITE_SPACE_STATE = 371
  const val TEXT_TRANSFORM = 372
  const val TEXT_TRANSFORM_STATE = 373
  const val TEXT_ALIGN = 374
  const val TEXT_ALIGN_STATE = 375
  const val TEXT_JUSTIFY = 376
  const val TEXT_JUSTIFY_STATE = 377
  const val TEXT_INDENT = 378 // f32 (378-381)
  const val TEXT_INDENT_TYPE = 382 // 0 px, 1 %
  const val TEXT_INDENT_STATE = 383
  const val LINE_HEIGHT = 384 // f32 (384-387)
  const val LINE_HEIGHT_STATE = 388
  const val LINE_HEIGHT_TYPE = 389
  const val DECORATION_THICKNESS = 390 // f32 (390-393)
  const val DECORATION_THICKNESS_STATE = 394
  const val TEXT_SHADOW_STATE = 395
  const val TEXT_OVERFLOW = 396
  const val TEXT_OVERFLOW_STATE = 397

  // Which StateKeys a pseudo-class buffer sets explicitly (same bit layout).
  const val PSEUDO_SET_MASK_LOW = 398 // i64 (398-405)
  const val PSEUDO_SET_MASK_HIGH = 406 // i64 (406-413)

  const val GRID_LANES_DIRECTION = 414 // 0 normal, 1 row, 2 column
  const val FIT_TOLERANCE_TYPE = 415 // 0 normal (1em), 1 length, 2 percent, 3 infinite
  const val STACKING = 416 // STACKING_* bits
  const val CONTAIN = 417 // CONTAIN_* bits
  const val MIX_BLEND_MODE = 418 // index into the CSS blend mode list
  const val FONT_VARIANT_NUMERIC = 419 // bitmask
  const val FONT_VARIANT_NUMERIC_STATE = 420

  // Up to six inline transform ops, or a full matrix.
  const val TRANSFORM_COUNT = 422 // number of inline ops (0-6)
  const val TRANSFORM_FLAGS = 423 // bit 0 HAS_MATRIX, bit 1 IS_3D
  const val TRANSFORM_OP_0 = 424 // bytes(12) (424-435), type(u8) + pad(3) + a(f32) + b(f32)
  const val TRANSFORM_OP_1 = 436 // bytes(12) (436-447)
  const val TRANSFORM_OP_2 = 448 // bytes(12) (448-459)
  const val TRANSFORM_OP_3 = 460 // bytes(12) (460-471)
  const val TRANSFORM_OP_4 = 472 // bytes(12) (472-483)
  const val TRANSFORM_OP_5 = 484 // bytes(12) (484-495)
  const val TRANSFORM_MATRIX = 496 // bytes(64) (496-559), 16 x f32, 4x4 column-major

  const val OBJECT_POSITION_X_TYPE = 560 // 0 px, 1 %, 2 keyword
  const val OBJECT_POSITION_Y_TYPE = 561
  const val OBJECT_POSITION_X_VALUE = 562 // f32 (562-565)
  const val OBJECT_POSITION_Y_VALUE = 566 // f32 (566-569)
  const val OBJECT_POSITION_STATE = 570
  const val WRITING_MODE = 571
  const val WRITING_MODE_STATE = 572
  const val UNICODE_BIDI = 573
  const val UNICODE_BIDI_STATE = 574
  const val HYPHENS = 575
  const val HYPHENS_STATE = 576
  const val CARET_COLOR = 577 // u32 (577-580)
  const val CARET_COLOR_STATE = 581
  const val WORD_SPACING = 582 // f32 (582-585)
  const val WORD_SPACING_TYPE = 586 // 0 px, 1 %, 2 normal
  const val WORD_SPACING_STATE = 587
  const val FONT_STRETCH = 588 // i32 (588-591), percentage x 100
  const val FONT_STRETCH_STATE = 592
  const val LINE_CLAMP = 593 // i32 (593-596), max lines, 0 none
  const val LINE_CLAMP_STATE = 597
  const val TRANSFORM_ORIGIN_X_TYPE = 598 // 0 px, 1 %
  const val TRANSFORM_ORIGIN_Y_TYPE = 599
  const val TRANSFORM_ORIGIN_X_VALUE = 600 // f32 (600-603)
  const val TRANSFORM_ORIGIN_Y_VALUE = 604 // f32 (604-607)
  const val TRANSFORM_ORIGIN_STATE = 608
  const val TEXT_ORIENTATION = 609 // 0 mixed, 1 upright, 2 sideways
  const val TEXT_ORIENTATION_STATE = 610

  // CSS logical properties, mapped onto physical sides by the box's writing mode and direction.
  // A group's ORDER bytes are its physical slots (top, right, bottom, left; sizes: width, height,
  // min-width, min-height, max-width, max-height) then its logical ones in the order below: 0
  // never written, else the write's LOGICAL_SEQ stamp. A logical value applies to the side it
  // maps to when it was written after that side's physical one. Types are the physical group's.
  const val LOGICAL_SEQ = 611
  const val MARGIN_ORDER = 612 // bytes(8) (612-619)
  const val MARGIN_BLOCK_START_TYPE = 620
  const val MARGIN_INLINE_END_TYPE = 621
  const val MARGIN_BLOCK_END_TYPE = 622
  const val MARGIN_INLINE_START_TYPE = 623
  const val MARGIN_BLOCK_START_VALUE = 624 // f32 (624-627)
  const val MARGIN_INLINE_END_VALUE = 628 // f32 (628-631)
  const val MARGIN_BLOCK_END_VALUE = 632 // f32 (632-635)
  const val MARGIN_INLINE_START_VALUE = 636 // f32 (636-639)
  const val PADDING_ORDER = 640 // bytes(8) (640-647)
  const val PADDING_BLOCK_START_TYPE = 648
  const val PADDING_INLINE_END_TYPE = 649
  const val PADDING_BLOCK_END_TYPE = 650
  const val PADDING_INLINE_START_TYPE = 651
  const val PADDING_BLOCK_START_VALUE = 652 // f32 (652-655)
  const val PADDING_INLINE_END_VALUE = 656 // f32 (656-659)
  const val PADDING_BLOCK_END_VALUE = 660 // f32 (660-663)
  const val PADDING_INLINE_START_VALUE = 664 // f32 (664-667)
  const val INSET_ORDER = 668 // bytes(8) (668-675)
  const val INSET_BLOCK_START_TYPE = 676
  const val INSET_INLINE_END_TYPE = 677
  const val INSET_BLOCK_END_TYPE = 678
  const val INSET_INLINE_START_TYPE = 679
  const val INSET_BLOCK_START_VALUE = 680 // f32 (680-683)
  const val INSET_INLINE_END_VALUE = 684 // f32 (684-687)
  const val INSET_BLOCK_END_VALUE = 688 // f32 (688-691)
  const val INSET_INLINE_START_VALUE = 692 // f32 (692-695)
  const val SIZE_ORDER = 696 // bytes(12) (696-707)
  const val INLINE_SIZE_TYPE = 708
  const val BLOCK_SIZE_TYPE = 709
  const val MIN_INLINE_SIZE_TYPE = 710
  const val MIN_BLOCK_SIZE_TYPE = 711
  const val MAX_INLINE_SIZE_TYPE = 712
  const val MAX_BLOCK_SIZE_TYPE = 713
  const val INLINE_SIZE_VALUE = 714 // f32 (714-717)
  const val BLOCK_SIZE_VALUE = 718 // f32 (718-721)
  const val MIN_INLINE_SIZE_VALUE = 722 // f32 (722-725)
  const val MIN_BLOCK_SIZE_VALUE = 726 // f32 (726-729)
  const val MAX_INLINE_SIZE_VALUE = 730 // f32 (730-733)
  const val MAX_BLOCK_SIZE_VALUE = 734 // f32 (734-737)
  const val TEXT_COMBINE_UPRIGHT = 738 // 0 none, 1 all, 2-4 digits (that many)
  const val TEXT_COMBINE_UPRIGHT_STATE = 739
  const val TEXT_SPACING_TRIM = 740 // 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto
  const val TEXT_SPACING_TRIM_STATE = 741
  const val VISIBILITY = 742 // 0 visible, 1 hidden, 2 collapse

  // calc() mixing % with a length: the slot's type is CALC_TYPE, its VALUE the percent as a
  // fraction and this the length.
  const val INSET_LEFT_CALC_LENGTH = 744 // f32 (744-747)
  const val INSET_RIGHT_CALC_LENGTH = 748 // f32 (748-751)
  const val INSET_TOP_CALC_LENGTH = 752 // f32 (752-755)
  const val INSET_BOTTOM_CALC_LENGTH = 756 // f32 (756-759)
  const val MARGIN_LEFT_CALC_LENGTH = 760 // f32 (760-763)
  const val MARGIN_RIGHT_CALC_LENGTH = 764 // f32 (764-767)
  const val MARGIN_TOP_CALC_LENGTH = 768 // f32 (768-771)
  const val MARGIN_BOTTOM_CALC_LENGTH = 772 // f32 (772-775)
  const val PADDING_LEFT_CALC_LENGTH = 776 // f32 (776-779)
  const val PADDING_RIGHT_CALC_LENGTH = 780 // f32 (780-783)
  const val PADDING_TOP_CALC_LENGTH = 784 // f32 (784-787)
  const val PADDING_BOTTOM_CALC_LENGTH = 788 // f32 (788-791)
  const val FLEX_BASIS_CALC_LENGTH = 792 // f32 (792-795)
  const val WIDTH_CALC_LENGTH = 796 // f32 (796-799)
  const val HEIGHT_CALC_LENGTH = 800 // f32 (800-803)
  const val MIN_WIDTH_CALC_LENGTH = 804 // f32 (804-807)
  const val MIN_HEIGHT_CALC_LENGTH = 808 // f32 (808-811)
  const val MAX_WIDTH_CALC_LENGTH = 812 // f32 (812-815)
  const val MAX_HEIGHT_CALC_LENGTH = 816 // f32 (816-819)
  const val GAP_ROW_CALC_LENGTH = 820 // f32 (820-823)
  const val GAP_COLUMN_CALC_LENGTH = 824 // f32 (824-827)
  const val FIT_TOLERANCE_VALUE = 828 // f32 (828-831)
  const val ORDER = 832 // i32 (832-835)
  const val OUTLINE_WIDTH = 836 // f32 (836-839)
  const val OUTLINE_COLOR = 840 // u32 (840-843), the unset color follows the text
  const val OUTLINE_OFFSET = 844 // f32 (844-847)
  const val OUTLINE_STYLE = 848 // as BORDER_*_STYLE and OUTLINE_STYLE_*
  const val SCROLL_SNAP_TYPE = 849 // SCROLL_SNAP_* axis codes, | SCROLL_SNAP_MANDATORY
  const val SCROLL_SNAP_ALIGN = 850 // block in bits 0-1, inline in 2-3 (0 none, 1 start, 2 center, 3 end), 0x10 scroll-snap-stop: always
  const val SCROLL_PADDING_PERCENT = 851 // bit per side (top, right, bottom, left): its value is a fraction
  const val SCROLL_PADDING_TOP = 852 // f32 (852-855)
  const val SCROLL_PADDING_RIGHT = 856 // f32 (856-859)
  const val SCROLL_PADDING_BOTTOM = 860 // f32 (860-863)
  const val SCROLL_PADDING_LEFT = 864 // f32 (864-867)
  const val SCROLL_MARGIN_TOP = 868 // f32 (868-871)
  const val SCROLL_MARGIN_RIGHT = 872 // f32 (872-875)
  const val SCROLL_MARGIN_BOTTOM = 876 // f32 (876-879)
  const val SCROLL_MARGIN_LEFT = 880 // f32 (880-883)
  const val TABLE_FLAGS = 884 // TABLE_* bits
  const val COL_SPAN = 885 // 0 is 1
  const val ROW_SPAN = 886 // 0 is 1, 255 to the end of the row group
  const val BORDER_SPACING_X = 887 // f32 (887-890)
  const val BORDER_SPACING_Y = 891 // f32 (891-894)

  const val SPACE_3D = 895 // SPACE_* bits
  const val PERSPECTIVE = 896 // f32 (896-899), 0 none
  const val PERSPECTIVE_ORIGIN_X_TYPE = 900 // as TRANSFORM_ORIGIN, when SPACE_ORIGIN is set
  const val PERSPECTIVE_ORIGIN_Y_TYPE = 901
  const val PERSPECTIVE_ORIGIN_X_VALUE = 902 // f32 (902-905)
  const val PERSPECTIVE_ORIGIN_Y_VALUE = 906 // f32 (906-909)
  const val TRANSFORM_ORIGIN_Z = 910 // f32 (910-913)
  // </style-keys:offsets>
  const val TRANSFORM_OP_SIZE = 12
  const val MAX_INLINE_TRANSFORM_OPS = 6
  const val TRANSFORM_FLAG_HAS_MATRIX = 0x01
  const val TRANSFORM_FLAG_IS_3D = 0x02
}

object TransformOpType {
  const val NONE = 0
  const val TRANSLATE = 1
  const val TRANSLATE_X = 2
  const val TRANSLATE_Y = 3
  const val SCALE = 4
  const val SCALE_X = 5
  const val SCALE_Y = 6
  const val ROTATE = 7
  const val SKEW_X = 8
  const val SKEW_Y = 9
}

class StateKeys internal constructor(val low: Long, val high: Long) {
  companion object {
    @JvmStatic
    fun flag(n: Int): StateKeys =
      if (n < 64) StateKeys(1L shl n, 0L) else StateKeys(0L, 1L shl (n - 64))

    val NONE = StateKeys(0L, 0L)
    val INVALIDATE_TEXT = StateKeys(-1L, -1L)
    // <style-keys:state> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
    val DISPLAY = flag(0)
    val POSITION = flag(1)
    val DIRECTION = flag(2)
    val FLEX_DIRECTION = flag(3)
    val FLEX_WRAP = flag(4)
    val OVERFLOW_X = flag(5)
    val OVERFLOW_Y = flag(6)
    val ALIGN_ITEMS = flag(7)
    val ALIGN_SELF = flag(8)
    val ALIGN_CONTENT = flag(9)
    val JUSTIFY_ITEMS = flag(10)
    val JUSTIFY_SELF = flag(11)
    val JUSTIFY_CONTENT = flag(12)
    val INSET = flag(13)
    val MARGIN = flag(14)
    val PADDING = flag(15)
    val BORDER = flag(16)
    val FLEX_GROW = flag(17)
    val FLEX_SHRINK = flag(18)
    val FLEX_BASIS = flag(19)
    val SIZE = flag(20)
    val MIN_SIZE = flag(21)
    val MAX_SIZE = flag(22)
    val GAP = flag(23)
    val ASPECT_RATIO = flag(24)
    val GRID_AUTO_FLOW = flag(25)
    val GRID_COLUMN = flag(26)
    val GRID_ROW = flag(27)
    val SCROLLBAR_WIDTH = flag(28)
    val ALIGN = flag(29)
    val BOX_SIZING = flag(30)
    val OVERFLOW = flag(31)
    val TABLE_PART = flag(32)
    val ITEM_IS_REPLACED = flag(33)
    val DISPLAY_MODE = flag(34)
    val FORCE_INLINE = flag(35)
    val MIN_CONTENT_WIDTH = flag(36)
    val MIN_CONTENT_HEIGHT = flag(37)
    val MAX_CONTENT_WIDTH = flag(38)
    val MAX_CONTENT_HEIGHT = flag(39)
    val BORDER_STYLE = flag(40)
    val BORDER_RADIUS = flag(41)
    val BORDER_COLOR = flag(42)
    val FLOAT = flag(43)
    val CLEAR = flag(44)
    val OBJECT_FIT = flag(45)
    val Z_INDEX = flag(46)
    val LIST_STYLE_POSITION = flag(47)
    val LIST_STYLE_TYPE = flag(48)
    val FONT_COLOR = flag(50)
    val DECORATION_LINE = flag(51)
    val DECORATION_COLOR = flag(52)
    val TEXT_ALIGN = flag(53)
    val TEXT_JUSTIFY = flag(54)
    val BACKGROUND_COLOR = flag(55)
    val FONT_SIZE = flag(56)
    val TEXT_TRANSFORM = flag(57)
    val FONT_STYLE = flag(58)
    val FONT_STYLE_SLANT = flag(59)
    val TEXT_WRAP = flag(60)
    val TEXT_OVERFLOW = flag(61)
    val DECORATION_STYLE = flag(62)
    val WHITE_SPACE = flag(63)
    val FONT_WEIGHT = flag(64)
    val LINE_HEIGHT = flag(65)
    val VERTICAL_ALIGN = flag(66)
    val DECORATION_THICKNESS = flag(67)
    val TEXT_SHADOWS = flag(68)
    val FONT_FAMILY = flag(69)
    val LETTER_SPACING = flag(70)
    val FONT_VARIANT_NUMERIC = flag(71)
    val OBJECT_POSITION = flag(72)
    val WRITING_MODE = flag(73)
    val UNICODE_BIDI = flag(74)
    val HYPHENS = flag(75)
    val CARET_COLOR = flag(76)
    val WORD_SPACING = flag(77)
    val FONT_STRETCH = flag(78)
    val TEXT_INDENT = flag(79)
    val LINE_CLAMP = flag(80)
    val TRANSFORM_ORIGIN = flag(81)
    val TEXT_ORIENTATION = flag(82)
    val TEXT_COMBINE_UPRIGHT = flag(83)
    val TEXT_SPACING_TRIM = flag(84)
    val VISIBILITY = flag(85)
    val GRID_LANES_DIRECTION = flag(86)
    val FIT_TOLERANCE = flag(87)
    val ORDER = flag(88)
    val OUTLINE = flag(89)
    val SCROLL_SNAP = flag(90)
    val SPACE_3D = flag(91)
    // </style-keys:state>

    /**
     * Union of every text flag TextEngine reacts to; `dirty ∩ ALL_TEXT` is forwarded,
     * so an omitted key never relayouts/redraws. Keep in sync with TextEngine's
     * hasTextLayoutFlags / hasTextVisualFlags / onTextStyleChanged.
     */
    val ALL_TEXT: StateKeys = FONT_COLOR or FONT_SIZE or FONT_WEIGHT or FONT_STYLE or
      FONT_FAMILY or FONT_VARIANT_NUMERIC or TEXT_WRAP or WHITE_SPACE or
      TEXT_TRANSFORM or DECORATION_LINE or DECORATION_COLOR or DECORATION_STYLE or DECORATION_THICKNESS or
      LETTER_SPACING or TEXT_JUSTIFY or BACKGROUND_COLOR or LINE_HEIGHT or
      TEXT_ALIGN or TEXT_OVERFLOW or TEXT_SHADOWS or
      WORD_SPACING or DIRECTION or WRITING_MODE or UNICODE_BIDI or HYPHENS or FONT_STRETCH or
      TEXT_INDENT or LINE_CLAMP or TEXT_ORIENTATION or TEXT_COMBINE_UPRIGHT or TEXT_SPACING_TRIM

    /**
     * The text-affecting subset of [ALL_TEXT] that changes what the native
     * text measure function returns (line breaking, intrinsic width/height) —
     * mirrors TextEngine.hasTextLayoutFlags exactly; keep both in sync.
     */
    val TEXT_LAYOUT: StateKeys = FONT_SIZE or FONT_WEIGHT or FONT_STYLE or FONT_FAMILY or
      FONT_VARIANT_NUMERIC or TEXT_WRAP or WHITE_SPACE or TEXT_TRANSFORM or LETTER_SPACING or
      TEXT_JUSTIFY or LINE_HEIGHT or TEXT_ALIGN or TEXT_OVERFLOW or WORD_SPACING or
      DIRECTION or WRITING_MODE or UNICODE_BIDI or HYPHENS or FONT_STRETCH or TEXT_INDENT or LINE_CLAMP or
      TEXT_ORIENTATION or TEXT_COMBINE_UPRIGHT or TEXT_SPACING_TRIM

    /**
     * Properties whose change can affect this node's contribution to Taffy
     * layout (size, flex basis, intrinsic text size, etc.) — as opposed to
     * purely visual properties (colors, border-style/-radius, shadows,
     * decorations, list-style-type, object-fit, z-index, caret-color,
     * object-position) which only need a repaint. Used to gate
     * `invalidateLayout()` in `updateNativeStyle()`: a write outside this mask
     * can't change layout, so scheduling a native recompute + relayout for it
     * is pure waste (and, for animated visual properties, actively harmful —
     * it can shift sibling views every frame for no layout-relevant reason).
     *
     * When adding a new StateKeys flag: if it's unclear whether the property
     * affects layout, default to including it here — the cost of a false
     * positive is a skipped optimization, the cost of a false negative is a
     * stale layout.
     */
    val LAYOUT_MASK: StateKeys = DISPLAY or POSITION or DIRECTION or FLEX_DIRECTION or
      FLEX_WRAP or OVERFLOW_X or OVERFLOW_Y or ALIGN_ITEMS or ALIGN_SELF or ALIGN_CONTENT or
      JUSTIFY_ITEMS or JUSTIFY_SELF or JUSTIFY_CONTENT or INSET or MARGIN or PADDING or
      BORDER or FLEX_GROW or FLEX_SHRINK or FLEX_BASIS or SIZE or MIN_SIZE or MAX_SIZE or
      GAP or ASPECT_RATIO or GRID_AUTO_FLOW or GRID_COLUMN or GRID_ROW or SCROLLBAR_WIDTH or
      ALIGN or BOX_SIZING or OVERFLOW or TABLE_PART or ITEM_IS_REPLACED or DISPLAY_MODE or
      FORCE_INLINE or MIN_CONTENT_WIDTH or MIN_CONTENT_HEIGHT or MAX_CONTENT_WIDTH or
      MAX_CONTENT_HEIGHT or ORDER or FLOAT or CLEAR or LIST_STYLE_POSITION or VERTICAL_ALIGN or VISIBILITY or
      SCROLL_SNAP or SPACE_3D or TEXT_LAYOUT

    val TREE_HINTS: StateKeys = DIRECTION or FLOAT or DISPLAY_MODE or ORDER or OVERFLOW_X or OVERFLOW_Y or OVERFLOW or WRITING_MODE or
      TEXT_ORIENTATION or TEXT_COMBINE_UPRIGHT

    fun hasFlag(low: Long, high: Long, flag: StateKeys): Boolean =
      ((low and flag.low) != 0L) || ((high and flag.high) != 0L)

    fun hasFlag(low: Long, high: Long, otherLow: Long, otherHigh: Long): Boolean =
      ((low and otherLow) != 0L) || ((high and otherHigh) != 0L)
  }

  // compatibility: return low bits when code expects single 64-bit value
  val bits: Long get() = low

  infix fun or(other: StateKeys): StateKeys = StateKeys(low or other.low, high or other.high)
  infix fun and(other: StateKeys): StateKeys = StateKeys(low and other.low, high and other.high)
  infix fun hasFlag(flag: StateKeys): Boolean =
    ((low and flag.low) != 0L) || ((high and flag.high) != 0L)

  // `and`/`or` always allocate a new instance, so reference equality (the
  // default for a plain class) never matches StateKeys.NONE even when both
  // bit-fields are actually zero. Value equality is required for callers
  // that compare a masked result against StateKeys.NONE.
  override fun equals(other: Any?): Boolean =
    other is StateKeys && low == other.low && high == other.high

  override fun hashCode(): Int = 31 * low.hashCode() + high.hashCode()
}

@JvmInline
internal value class GridStateKeys internal constructor(val bits: Long) {
  companion object {
    val gridTemplateAreas = GridStateKeys(1L shl 0)
    val gridAutoRows = GridStateKeys(1L shl 1)
    val gridAutoColumns = GridStateKeys(1L shl 2)
    val gridRowStart = GridStateKeys(1L shl 3)
    val gridRowEnd = GridStateKeys(1L shl 4)
    val gridColumnStart = GridStateKeys(1L shl 5)
    val gridColumnEnd = GridStateKeys(1L shl 6)
    val gridTemplateRows = GridStateKeys(1L shl 7)
    val gridTemplateColumns = GridStateKeys(1L shl 8)
  }

  infix fun or(other: GridStateKeys): GridStateKeys = GridStateKeys(bits or other.bits)
  infix fun and(other: GridStateKeys): GridStateKeys = GridStateKeys(bits and other.bits)
  infix fun hasFlag(flag: GridStateKeys): Boolean = (bits and flag.bits) != 0L
}

internal class GridState {
  var gridArea: String? = null
  var gridTemplateAreas: String? = null
  var gridAutoRows: String? = null
  var gridAutoColumns: String? = null
  var gridRow: String? = null
  var gridRowStart: String? = null
  var gridRowEnd: String? = null
  var gridColumn: String? = null
  var gridColumnStart: String? = null
  var gridColumnEnd: String? = null
  var gridTemplateRows: String? = null
  var gridTemplateColumns: String? = null

  fun clear() {
    gridArea = null
    gridTemplateAreas = null
    gridAutoRows = null
    gridAutoColumns = null
    gridRow = null
    gridRowStart = null
    gridRowEnd = null
    gridColumn = null
    gridColumnStart = null
    gridColumnEnd = null
    gridTemplateRows = null
    gridTemplateColumns = null
  }

  override fun toString(): String {
    val props = buildList {
      gridArea?.let { add("gridArea=$it") }
      gridTemplateAreas?.let { add("gridTemplateAreas=$it") }
      gridAutoRows?.let { add("gridAutoRows=$it") }
      gridAutoColumns?.let { add("gridAutoColumns=$it") }
      gridRow?.let { add("gridRow=$it") }
      gridRowStart?.let { add("gridRowStart=$it") }
      gridRowEnd?.let { add("gridRowEnd=$it") }
      gridColumn?.let { add("gridColumn=$it") }
      gridColumnStart?.let { add("gridColumnStart=$it") }
      gridColumnEnd?.let { add("gridColumnEnd=$it") }
      gridTemplateRows?.let { add("gridTemplateRows=$it") }
      gridTemplateColumns?.let { add("gridTemplateColumns=$it") }
    }

    return if (props.isEmpty()) {
      "GridState(empty)"
    } else {
      "GridState(\n  ${props.joinToString(",\n  ")}\n)"
    }
  }
}

interface StyleChangeListener {
  fun onChange(low: Long, high: Long)
}

private const val DEFAULT_FONT_FAMILY = "sans-serif"

internal fun toAndroidLayoutDirection(direction: Direction): Int = when (direction) {
  Direction.LTR -> android.view.View.LAYOUT_DIRECTION_LTR
  Direction.RTL -> android.view.View.LAYOUT_DIRECTION_RTL
  Direction.Inherit -> android.view.View.LAYOUT_DIRECTION_INHERIT
}

internal object StyleState {
  const val INHERIT: Byte = 0
  const val SET: Byte = 1

  /** A value the element's surroundings gave it, not its own CSS. */
  const val INHERITED: Byte = 2
}


class Style internal constructor(@Transient internal var node: Node) {
  internal var isValueInitialized: Boolean = false
  private var mGridState: GridState? = null
  internal var gridState: GridState
    get() = mGridState ?: GridState().also { mGridState = it }
    set(value) {
      mGridState = value
    }

  internal var fontDirty = false
    private set(value) {
      field = value
      if (value) pendingMetricsStyles[this] = true
    }

  // Guard flag: true while inside Rust measure callback (read lock held, no buffer writes)
  @JvmField
  internal var inMeasure = false
  internal var pendingMetricsSync = false
    private set(value) {
      field = value
      if (value) pendingMetricsStyles[this] = true
    }

  // Published fontmanager fires reload listeners off the main thread.
  private var mReloadListener: ((FontFace, String?) -> Unit)? = null
  private val reloadListener: (FontFace, String?) -> Unit
    get() {
      mReloadListener?.let { return it }
      val listener: (FontFace, String?) -> Unit = { _, _ ->
        if (android.os.Looper.myLooper() === android.os.Looper.getMainLooper()) {
          syncFontMetrics()
        } else {
          android.os.Handler(android.os.Looper.getMainLooper()).post { syncFontMetrics() }
        }
      }
      mReloadListener = listener
      return listener
    }

  // Lazily constructed: FontFace's own constructor (fontmanager) spins up a
  // dedicated single-thread Executor with no way to shut it down, so eagerly
  // creating one per Style would leak an OS thread per node, including plain
  // layout divs that never touch a font property. Deferring construction
  // until font is actually read or written avoids that for the common case.
  private var _font: FontFace? = null

  // The app font file `_font` was built from (FontFace keeps its source private), when this
  // style built it; a face assigned from outside is used as given.
  private var fontSource: String? = null
  private var fontSourceKnown = false

  var font: FontFace
    get() {
      var current = _font
      if (current == null) {
        current = FontFace(DEFAULT_FONT_FAMILY).apply {
          addOnReloadListener(reloadListener)
        }
        _font = current
      }
      return current
    }
    set(value) {
      val old = _font
      if (old !== value) {
        _font = value
        fontSourceKnown = false
        old?.removeOnReloadListener(reloadListener)
        value.addOnReloadListener(reloadListener)
        invalidateResolvedFontFace()
      }
    }

  // Cached resolved font face - invalidated when font properties change
  private var _cachedResolvedFontFace: FontFace? = null
  private var _resolvedFontFaceDirty = true

  /**
   * Called when this node's place in the tree changes: `resolvedFontFace`
   * inherits through `node.parent`, and a face resolved while the subtree was
   * still unparented resolved against no inheritance at all.
   */
  internal fun invalidateInheritedTextCaches() {
    invalidateResolvedFontFace()
  }

  private fun invalidateResolvedFontFace() {
    _resolvedFontFaceDirty = true
    _cachedResolvedFontFace = null
    fontDirty = true
  }

  // FontFace.load queues a callback per call while loading; keep one per style.
  private var fontLoadPendingFor: FontFace? = null

  /**
   * A FontFace only gets a Typeface once something calls `load()`. The face
   * that ends up rendering text is often an *ancestor's* (font-family
   * inherits), and the ancestor is usually a plain layout div that never
   * measures text -- so nothing on its own side ever loads it. Kick the load
   * off from whoever actually resolved to it, and re-apply once it lands.
   */
  private fun ensureResolvedFontLoaded(face: FontFace) {
    if (face.font != null || fontLoadPendingFor === face) return
    val v = node.view as? android.view.View ?: return
    fontLoadPendingFor = face
    face.load(v.context) { _ ->
      v.post {
        if (fontLoadPendingFor === face) fontLoadPendingFor = null
        invalidateResolvedFontFace()
        val metricsChanged = syncFontMetrics()
        notifyTextStyleChanged(StateKeys.FONT_FAMILY)
        if (metricsChanged) {
          node.dirty()
          v.invalidate()
          v.requestLayout()
        }
      }
    }
  }

  data class FontMetrics(
    val ascent: Float,
    val descent: Float,
    val xHeight: Float,
    val leading: Float,
    val capHeight: Float
  ) {
    companion object {
      @JvmStatic
      fun from(style: Style): FontMetrics {
        return FontMetrics(
          style.values.getFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET),
          style.values.getFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET),
          style.values.getFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET),
          style.values.getFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET),
          style.values.getFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET)
        )
      }
    }
  }


  private var defaultPaint: TextPaint? = null

  internal val paint: TextPaint
    get() {
      return if (node.view is TextContainer) {
        (node.view as TextContainer).getPaint()
      } else {
        val p = defaultPaint ?: TextPaint().also { defaultPaint = it }
        p.textSize =
          Constants.DEFAULT_FONT_SIZE * ((node.view as? View)?.resources?.displayMetrics?.scaledDensity
            ?: Mason.shared.scale)
        p
      }
    }

  internal fun getFontMetrics(): FontMetrics {
    return FontMetrics.from(this)
  }

  private var xBounds: android.graphics.Rect? = null

  private var capBounds: android.graphics.Rect? = null


  /**
   * Update font metrics on a Mason node when font changes.
   * When called during a Rust measure callback (inMeasure == true),
   * write is deferred to avoid deadlocking the rwlock.
   */
  internal fun syncFontMetrics(): Boolean {
    if (!fontDirty) return false
    if (inMeasure) {
      pendingMetricsSync = true
      return false
    }
    return syncFontMetricsNow()
  }

  private fun syncFontMetricsNow(): Boolean {
    val m = sharedFontMetrics(
      paint,
      xBounds ?: android.graphics.Rect().also { xBounds = it },
      capBounds ?: android.graphics.Rect().also { capBounds = it }
    )
    val ascent = m[0]
    val descent = m[1]
    val leading = m[2]
    val xHeight = m[3]
    val capHeight = m[4]

    if (fmSynced && fmAscent == ascent && fmDescent == descent && fmXHeight == xHeight &&
      fmLeading == leading && fmCapHeight == capHeight
    ) {
      fontDirty = false
      return false
    }
    fmSynced = true
    fmAscent = ascent
    fmDescent = descent
    fmXHeight = xHeight
    fmLeading = leading
    fmCapHeight = capHeight

    prepareMut()
    values.putFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET, ascent)
    values.putFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET, descent)
    values.putFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, xHeight)
    values.putFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET, leading)
    values.putFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, capHeight)
    fontDirty = false
    return true
  }

  private var fmSynced = false
  private var fmAscent = 0f
  private var fmDescent = 0f
  private var fmXHeight = 0f
  private var fmLeading = 0f
  private var fmCapHeight = 0f

  /**
   * Flush deferred font metrics sync after measure callback returns.
   * Returns true only when the native metrics actually changed.
   */
  internal fun flushPendingMetricsSync(): Boolean {
    if (!pendingMetricsSync) return false
    pendingMetricsSync = false
    return syncFontMetricsNow()
  }

  /**
   * Clear metrics when node no longer has text
   */
  internal fun clearFontMetrics() {
    prepareMut()
    values.putFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET, 14f)
    values.putFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET, 4f)
    values.putFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, 7f)
    values.putFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET, 0f)
    values.putFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, 10f)
  }

  private var mPlaceholderBuffer: ByteBuffer? = null
  private val mPlaceholder: ByteBuffer
    get() = mPlaceholderBuffer ?: createPlaceholder().also { mPlaceholderBuffer = it }

  private fun createPlaceholder(): ByteBuffer {
    isValueInitialized = true
    // use the same capacity set in rust
    return ByteBuffer.allocateDirect(StyleKeys.STYLE_BUFFER_SIZE).apply {
      order(ByteOrder.nativeOrder())

      // default ratio to NAN
      putFloat(StyleKeys.ASPECT_RATIO, Float.NaN)
      // default shrink to 1
      putFloat(StyleKeys.FLEX_SHRINK, 1f)

      putFloat(StyleKeys.BORDER_RADIUS_TOP_LEFT_EXPONENT, 1f)
      putFloat(StyleKeys.BORDER_RADIUS_TOP_RIGHT_EXPONENT, 1f)
      putFloat(StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_EXPONENT, 1f)
      putFloat(StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT, 1f)


      // Default font metrics

      putFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET, 14f)
      putFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET, 4f)
      putFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, 7f)
      putFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET, 0f)
      putFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, 10f)

      putFloat(StyleKeys.FIRST_BASELINE_OFFSET, Float.NaN)

      put(StyleKeys.OBJECT_FIT, ObjectFit.Fill.value)
      put(StyleKeys.DISPLAY, Display.Block.value)

      // default Normal -> -1
      put(StyleKeys.ALIGN_ITEMS, -1)
      put(StyleKeys.ALIGN_SELF, -1)
      put(StyleKeys.ALIGN_CONTENT, -1)

      put(StyleKeys.JUSTIFY_ITEMS, -1)
      put(StyleKeys.JUSTIFY_SELF, -1)
      put(StyleKeys.JUSTIFY_CONTENT, -1)

      put(StyleKeys.MARGIN_LEFT_TYPE, 1)
      put(StyleKeys.MARGIN_TOP_TYPE, 1)
      put(StyleKeys.MARGIN_RIGHT_TYPE, 1)
      put(StyleKeys.MARGIN_BOTTOM_TYPE, 1)
      put(StyleKeys.REF_COUNT, 1)
    }
  }
  private var mValues: ByteBuffer? = null

  private var mWritableValue: ByteBuffer? = null

  // Bumped on every style write path so draw-time caches can skip re-reading the buffer.
  internal var styleVersion = 0
    set(value) {
      field = value
      writeEpoch++
    }

  fun prepareMut() {
    if (node.isPlaceholder) {
      return
    }
    styleVersion++

    // REF_COUNT is a u32 - must read the full width, not just the low byte,
    // or a shared count whose low byte happens to be 1 (257, 513, ...) looks
    // exclusively owned and the write corrupts every node sharing the buffer.
    val current = mWritableValue ?: mValues
    if (current != null && current.getInt(StyleKeys.REF_COUNT) == 1) {
      isValueInitialized = true
      if (mWritableValue == null) mWritableValue = current
      return
    }

    // Rust holds its lock during compute: write the current buffer and let updateNativeStyle sync it after.
    if (node.mason.inCompute) {
      isValueInitialized = true
      mWritableValue = values
      return
    }
    // Copying off a shared default restores that default in place for its other users.
    sharedBufferEpoch++
    val slot = nativePrepareStyleSlot(node.mason.nativePtr, node.nativePtr)
    isValueInitialized = true
    this.slot = slot
    mWritableValue = node.mason.styleSlot(slot) ?: error("Could not allocate style buffer")
  }

  /** The style slot this style owns, or -1 while it still shares a default. */
  internal var slot = -1
    private set

  /** Gives this style its own slot if it shares one; returns the slot index, or -1. */
  internal fun prepareSlot(): Int {
    if (node.isPlaceholder || node.mason.inCompute) return -1
    prepareMut()
    if (slot < 0) slot = nativePrepareStyleSlot(node.mason.nativePtr, node.nativePtr)
    return slot
  }

  val writableValue: ByteBuffer
    get() {
      if (node.isPlaceholder) {
        return mPlaceholder
      }
      prepareMut()

      return (mWritableValue)!!
    }

  val values: ByteBuffer
    get() {
      if (mWritableValue != null) return mWritableValue!!
      if (mValues != null) return mValues!!
      // During compute Rust holds the lock — use placeholder to avoid deadlock
      if (node.mason.inCompute) {
        return mPlaceholder
      }
      val buffer = node.mason.styleSlot(nativeStyleSlot(node.mason.nativePtr, node.nativePtr))
        ?: error("Could not read style buffer")
      mValues = buffer
      return buffer
    }

  internal var isDirty = -1L
  internal var isDirtyHigh = -1L
  private var isSlowDirty = false
    set(value) {
      field = value
      if (value && !inBatch) {
        node.dirty()
        updateNativeStyle()
      }
    }

  private fun isDirtyEmpty(): Boolean = (isDirty == -1L && isDirtyHigh == -1L)

  internal fun setOrAppendState(value: StateKeys) {
    clearLogicalSides(value)
    styleVersion++
    if (isDirtyEmpty()) {
      isDirty = value.low
      isDirtyHigh = value.high
    } else {
      isDirty = isDirty or value.low
      isDirtyHigh = isDirtyHigh or value.high
    }
    if (!inBatch) {
      updateNativeStyle()
    }
  }

  internal fun setOrAppendState(keys: Array<StateKeys>) {
    styleVersion++
    for (value in keys) {
      clearLogicalSides(value)
      if (isDirtyEmpty()) {
        isDirty = value.low
        isDirtyHigh = value.high
      } else {
        isDirty = isDirty or value.low
        isDirtyHigh = isDirtyHigh or value.high
      }
    }
    if (!inBatch) {
      updateNativeStyle()
    }
  }

  // CSS logical sides (see StyleKeys.LOGICAL_SEQ)

  /**
   * A native write of a box side is a physical declaration: the group's logical sides (the UA
   * margins) give way to it. The TypeScript layer stamps sides one by one instead.
   */
  private fun clearLogicalSides(value: StateKeys) {
    if (!(value hasFlag LOGICAL_STATE_KEYS)) return
    var prepared = false
    for (g in LOGICAL_GROUP_KEYS.indices) {
      if (!(value hasFlag LOGICAL_GROUP_KEYS[g])) continue
      val first = LOGICAL_GROUP_ORDERS[g] + LOGICAL_GROUP_HALVES[g]
      for (i in first until first + LOGICAL_GROUP_HALVES[g]) {
        if (values.get(i).toInt() == 0) continue
        // The buffer may be shared with other nodes.
        if (!prepared) {
          prepareMut()
          prepared = true
        }
        values.put(i, 0)
      }
    }
  }

  /** The next write stamp; at the counter's end every stamp is renumbered by rank, keeping their order. */
  private fun nextLogicalStamp(): Int {
    val buffer = values
    var seq = buffer.get(StyleKeys.LOGICAL_SEQ).toInt() and 0xFF
    if (seq == 255) {
      val used = BooleanArray(256)
      for (g in LOGICAL_GROUP_ORDERS.indices) {
        val order = LOGICAL_GROUP_ORDERS[g]
        for (i in order until order + LOGICAL_GROUP_HALVES[g] * 2) used[buffer.get(i).toInt() and 0xFF] = true
      }
      val rank = IntArray(256)
      var next = 0
      for (stamp in 1 until 256) if (used[stamp]) rank[stamp] = ++next
      for (g in LOGICAL_GROUP_ORDERS.indices) {
        val order = LOGICAL_GROUP_ORDERS[g]
        for (i in order until order + LOGICAL_GROUP_HALVES[g] * 2) buffer.put(i, rank[buffer.get(i).toInt() and 0xFF].toByte())
      }
      seq = next
    }
    buffer.put(StyleKeys.LOGICAL_SEQ, (seq + 1).toByte())
    return seq + 1
  }

  /**
   * Margins as logical sides, in device px, so a vertical box gets them on its block axis: a
   * block text element's UA margins (`margin-block`, `margin-inline`).
   */
  internal fun setLogicalMargin(blockStart: Float, inlineEnd: Float, blockEnd: Float, inlineStart: Float, blockEm: Boolean = false) {
    prepareMut()
    val buffer = values
    val sides = floatArrayOf(blockStart, inlineEnd, blockEnd, inlineStart)
    for (slot in 0 until 4) {
      buffer.put(StyleKeys.MARGIN_ORDER + 4 + slot, nextLogicalStamp().toByte())
      // Type 3: em of the element's own font size (times the density), resolved at layout.
      buffer.put(StyleKeys.MARGIN_BLOCK_START_TYPE + slot, (if (blockEm && slot % 2 == 0) 3 else 1).toByte())
      buffer.putFloat(StyleKeys.MARGIN_BLOCK_START_VALUE + slot * 4, sides[slot])
    }
    setStateFromHalves(StateKeys.MARGIN.low, StateKeys.MARGIN.high)
  }

  private fun updateTextStyle() {
    if (node.nativePtr == 0L) {
      return
    }

    if (!isDirtyEmpty()) {
      // Forward dirty ∩ ALL_TEXT: onTextStyleChanged picks the layout-vs-visual
      // branch from the exact flags, so it must carry every text key (a hand-picked
      // subset previously dropped font-size, letter-spacing, etc.). Mirrors iOS.
      val stateLow = isDirty and StateKeys.ALL_TEXT.low
      val stateHigh = isDirtyHigh and StateKeys.ALL_TEXT.high

      if (stateLow != 0L || stateHigh != 0L) {
        // Background needs its holder created before the change is dispatched.
        if ((stateLow and StateKeys.BACKGROUND_COLOR.low) != 0L ||
          (stateHigh and StateKeys.BACKGROUND_COLOR.high) != 0L
        ) {
          if (mBackground == null) {
            mBackground = Background(this)
          }
        }
        notifyTextStyleChanged(stateLow, stateHigh)
        // Repaint this node's own view: notifyTextStyleChanged routes to the
        // styleChangeListener (often an ancestor that can't target this view), so
        // visual-only changes like backgroundColor would otherwise not repaint.
        // Mirrors iOS MasonUIView.onStyleChange (unconditional setNeedsDisplay).
        (node.view as? android.view.View)?.invalidate()
      }
      return
    }
  }

  internal fun setStateFromHalves(low: Long, high: Long) {
    styleVersion++
    if (isDirtyEmpty()) {
      isDirty = low
      isDirtyHigh = high
    } else {
      isDirty = isDirty or low
      isDirtyHigh = isDirtyHigh or high
    }
    syncBufferStateSideEffects(low, high)
    if (!inBatch) {
      updateNativeStyle()
    }
  }

  private fun syncBufferStateSideEffects(low: Long, high: Long) {
    // Buffer-level font-face changes bypass Kotlin setters that normally invalidate
    // the cache, so without this resolvedFontFace returns a stale FontFace/Typeface.
    if (StateKeys.hasFlag(low, high, StateKeys.FONT_WEIGHT) ||
      StateKeys.hasFlag(low, high, StateKeys.FONT_STYLE) ||
      StateKeys.hasFlag(low, high, StateKeys.FONT_FAMILY)
    ) {
      invalidateResolvedFontFace()
    }
    if (StateKeys.hasFlag(low, high, StateKeys.DISPLAY)) {
      (node.view as? Input)?.enforceHiddenDisplay()
    }
    // Likewise for `display`: the setter hides the view, but buffer writes (JS or applyDeclarations)
    // bypass it, and a view laid out before going `display: none` keeps drawing unclipped children.
    if (StateKeys.hasFlag(low, high, StateKeys.DISPLAY) || StateKeys.hasFlag(low, high, StateKeys.VISIBILITY)) {
      (node.view as? View)?.let { view ->
        val visibility = if (display == Display.None || node.detailsHidden || hidesView) View.INVISIBLE else View.VISIBLE
        // GONE is `visibility: collapse` or a queued removal (NodeUtils); both outrank display.
        if (view.visibility != visibility && view.visibility != View.GONE) view.visibility = visibility
      }
      MasonPositioning.displayChanged(node)
    }
  }

  private fun resetState() {
    isDirty = -1
    isDirtyHigh = -1L
    isSlowDirty = false
    mGridState?.clear()
  }

  var inBatch: Boolean = false
    set(value) {
      val changed = field && !value
      field = value
      if (changed) {
        // updateNativeStyle() already calls updateTextStyle() internally —
        // calling it here too walked the text-style subtree twice per batch.
        updateNativeStyle()
      }
    }

  fun configure(block: (Style) -> Unit) {
    inBatch = true
    block(this)
    inBatch = false
  }

  private var styleChangeListener: StyleChangeListener? = null

  internal fun setStyleChangeListener(listener: StyleChangeListener?) {
    styleChangeListener = listener
  }

  @Suppress("NOTHING_TO_INLINE")
  private inline fun notifyTextStyleChanged(low: Long, high: Long) {
    styleChangeListener?.onChange(low, high)
  }

  @Suppress("NOTHING_TO_INLINE")
  private inline fun notifyTextStyleChanged(state: StateKeys) {
    styleChangeListener?.onChange(state.low, state.high)
  }

  private inline val isMutable: Boolean
    get() {
      return values.getInt(StyleKeys.REF_COUNT) == 1
    }

  // allow overriding of the display
  internal var forceInline: Boolean
    get() {
      return values.get(StyleKeys.FORCE_INLINE) != Constants.ZERO
    }
    set(value) {
      prepareMut()
      values.put(
        StyleKeys.FORCE_INLINE, if (value) {
          1
        } else {
          0
        }
      )
      setOrAppendState(StateKeys.FORCE_INLINE)
    }

  /** CSS `order`: where a flex or grid item goes among its siblings. */
  var order: Int
    get() = values.getInt(StyleKeys.ORDER)
    set(value) {
      prepareMut()
      values.putInt(StyleKeys.ORDER, value)
      setOrAppendState(StateKeys.ORDER)
    }

  var zIndex: Int
    get() {
      val base = values.getInt(StyleKeys.Z_INDEX)
      return resolvePseudo(StateKeys.Z_INDEX, base) { buf -> buf.getInt(StyleKeys.Z_INDEX) }
    }
    set(value) {
      prepareMut()
      values.putInt(StyleKeys.Z_INDEX, value)
      values.put(StyleKeys.STACKING, (values.get(StyleKeys.STACKING).toInt() or StyleKeys.STACKING_Z_INDEX.toInt()).toByte())
      setOrAppendState(StateKeys.Z_INDEX)
    }


  var objectFit: ObjectFit
    get() {
      val base = ObjectFit.from(values.get(StyleKeys.OBJECT_FIT))
      return resolvePseudo(
        StateKeys.OBJECT_FIT,
        base
      ) { buf -> ObjectFit.from(buf.get(StyleKeys.OBJECT_FIT)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.OBJECT_FIT, value.value)
      setOrAppendState(StateKeys.OBJECT_FIT)
    }


  var float: org.nativescript.mason.masonkit.enums.Float
    get() {
      val base = org.nativescript.mason.masonkit.enums.Float.from(values.get(StyleKeys.FLOAT))
      return resolvePseudo(
        StateKeys.FLOAT,
        base
      ) { buf -> org.nativescript.mason.masonkit.enums.Float.from(buf.get(StyleKeys.FLOAT)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.FLOAT, value.value)
      setOrAppendState(StateKeys.FLOAT)
      // Tells the native tree it now has floats, also for nodes without a view.
      node.dirty()
    }

  var clear: Clear
    get() {
      val base = Clear.from(values.get(StyleKeys.CLEAR))
      return resolvePseudo(
        StateKeys.CLEAR,
        base
      ) { buf -> Clear.from(buf.get(StyleKeys.CLEAR)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.CLEAR, value.value)
      setOrAppendState(StateKeys.CLEAR)
    }

  internal var mFilter: CSSFilters.CSSFilter? = null

  var filter: String = ""
    set(value) {
      // Whether inline text is merged into its parent's depends on the filter.
      if (value.isEmpty() != field.isEmpty()) {
        (node.parent?.view as? TextView)?.engine?.invalidateInlineSegments()
      }
      field = value
      val hadFilters = mFilter?.filters?.isNotEmpty() ?: false
      mFilter = CSSFilters.parse(value, resolvedColor)
      if (mFilter?.filters?.isNotEmpty() == true || (value.isEmpty() && hadFilters)) {
        (node.view as? View)?.invalidate()
      }
    }

  // Transform

  internal var mTransformRaw: String = ""
  internal var mTransformFns: List<TransformFn> = emptyList()

  /** The part of the transform view properties can't hold (see [decompose]); drawn by [beginMask]. */
  internal var transformShear = 0f
    private set

  /** An invalid value is ignored, as a browser drops the declaration. */
  var transform: String
    get() = mTransformRaw
    set(value) {
      val fns = parseTransformList(value) ?: return
      mTransformRaw = value
      mTransformFns = fns
      markTransformed(fns.isNotEmpty())
      applyTransformToView()
    }

  // Such a box holds the absolutely positioned ones in it.
  private fun markTransformed(value: Boolean) {
    val bit = StyleKeys.SPACE_TRANSFORMED.toInt()
    val bits = values.get(StyleKeys.SPACE_3D).toInt()
    if ((bits and bit != 0) == value) return
    prepareMut()
    values.put(StyleKeys.SPACE_3D, (if (value) bits or bit else bits and bit.inv()).toByte())
  }

  private val hasCssTransform: Boolean
    get() = mTransformFns.isNotEmpty()

  /**
   * Sets the pivot from transform-origin (device px from the left/top edge, or % of the size).
   * Without one, a transformed view pivots at its centre and others keep theirs unless [reset].
   * A writing-mode turn alone pivots at the centre.
   */
  private fun applyPivot(v: View, hasTransform: Boolean, reset: Boolean = false) {
    val w = v.width
    val h = v.height
    val originSet = values.get(StyleKeys.TRANSFORM_ORIGIN_STATE) != StyleState.INHERIT
    if (!originSet || (!hasTransform && node.inlineTurn != 0f)) {
      if (reset && android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.P) {
        v.resetPivot()
      } else if ((hasTransform || reset || originSet) && w > 0 && h > 0) {
        v.pivotX = w / 2f; v.pivotY = h / 2f
      }
      return
    }
    val xPercent = values.get(StyleKeys.TRANSFORM_ORIGIN_X_TYPE).toInt() == 1
    val yPercent = values.get(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE).toInt() == 1
    // A percentage needs the size; onSizeChanged applies it once known.
    if ((xPercent || yPercent) && (w <= 0 || h <= 0)) return
    val x = values.getFloat(StyleKeys.TRANSFORM_ORIGIN_X_VALUE)
    val y = values.getFloat(StyleKeys.TRANSFORM_ORIGIN_Y_VALUE)
    v.pivotX = if (xPercent) x / 100f * w else x
    v.pivotY = if (yPercent) y / 100f * h else y
  }

  // A pivot set in pixels does not follow the size, so a set origin is re-applied on resize.
  internal fun onViewSizeChanged(v: View) {
    // translate() percentages are of the box.
    if (hasCssTransform) {
      applyTransformToView()
      return
    }
    if (values.get(StyleKeys.TRANSFORM_ORIGIN_STATE) != StyleState.INHERIT) {
      applyPivot(v, hasCssTransform)
    }
  }

  // Without a CSS transform the view's transform properties are left alone,
  // so transforms set on the view directly (e.g. animations) survive a resize.
  internal fun onElementSizeChanged(v: View) {
    if (hasCssTransform || node.inlineTurn != 0f) {
      applyTransformToView()
    } else {
      onViewSizeChanged(v)
    }
  }

  internal fun applyTransformToView() {
    val v = node.view as? View ?: return
    val fns = mTransformFns
    if (usesOutline) outlineChanged()
    MasonStacking.syncOrder(node, v)

    if (MasonSpace.transformChanged(node) || fns.isEmpty()) {
      applyPivot(v, false)
      v.translationX = 0f; v.translationY = 0f
      v.scaleX = 1f; v.scaleY = 1f; v.rotation = node.inlineTurn
      if (transformShear != 0f) transformShear = 0f
      v.invalidate()
      return
    }

    // Percentages in translate() are of the border box, so this reruns on resize.
    val t = decompose(projectAffine(fns, v.width.toFloat(), v.height.toFloat(), LengthContext.forStyle(this)))
    applyPivot(v, true)
    v.translationX = t.translationX; v.translationY = t.translationY
    v.rotation = t.rotation + node.inlineTurn; v.scaleX = t.scaleX; v.scaleY = t.scaleY
    transformShear = t.shear
    // The shear is drawn in draw(), which a ViewGroup with willNotDraw skips.
    if (t.shear != 0f && v is android.view.ViewGroup) v.setWillNotDraw(false)
    v.invalidate()
  }

  /**
   * Resolve filter string with pseudo-aware cascade. Returns the active
   * pseudo's filter string according to PSEUDO_CSS_ORDER, or the base `filter` if none set.
   */
  internal val resolvedFilterString: String
    get() = resolvePseudoString("filter", filter)

  private fun resolvePseudoString(key: String, base: String): String {
    for (i in PSEUDO_CSS_ORDER.indices.reversed()) {
      val state = PSEUDO_CSS_ORDER[i]
      if (node.hasPseudo(state)) {
        node.getPseudoString(state.mask, key)?.let { s ->
          if (s.isNotEmpty()) return s
        }
      }
    }
    return base
  }

  internal var mBackground: Background? = null

  private fun ensureBackground(): Background {
    return mBackground ?: Background(this).also { mBackground = it }
  }

  private fun setBackgroundProperty(property: Int, value: String) {
    val b = ParseScratch.parse { nativeSetBackground(node.mason.nativePtr, node.nativePtr, property, value, it) } ?: return
    val bg = ensureBackground()
    bg.apply(BackgroundBufferReader.decode(b))
    if (property == BackgroundBuffer.Property.SHORTHAND && value.isBlank()) bg.color = null
    isValueInitialized = true
  }

  private fun backgroundCss(property: Int): String =
    if (mBackground == null) "" else nativeGetBackgroundCss(node.mason.nativePtr, node.nativePtr, property) ?: ""

  var background: String
    get() = backgroundCss(BackgroundBuffer.Property.SHORTHAND)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.SHORTHAND, value)

  var backgroundImage: String
    get() = backgroundCss(BackgroundBuffer.Property.IMAGE)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.IMAGE, value)

  var backgroundRepeat: String
    get() = backgroundCss(BackgroundBuffer.Property.REPEAT)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.REPEAT, value)

  var backgroundPosition: String
    get() = backgroundCss(BackgroundBuffer.Property.POSITION)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.POSITION, value)

  var backgroundPositionX: String
    get() = backgroundCss(BackgroundBuffer.Property.POSITION_X)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.POSITION_X, value)

  var backgroundPositionY: String
    get() = backgroundCss(BackgroundBuffer.Property.POSITION_Y)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.POSITION_Y, value)

  var backgroundSize: String
    get() = backgroundCss(BackgroundBuffer.Property.SIZE)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.SIZE, value)

  var backgroundClip: String
    get() = backgroundCss(BackgroundBuffer.Property.CLIP)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.CLIP, value)

  var backgroundOrigin: String
    get() = backgroundCss(BackgroundBuffer.Property.ORIGIN)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.ORIGIN, value)

  var backgroundAttachment: String
    get() = backgroundCss(BackgroundBuffer.Property.ATTACHMENT)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.ATTACHMENT, value)

  var backgroundBlendMode: String
    get() = backgroundCss(BackgroundBuffer.Property.BLEND_MODE)
    set(value) = setBackgroundProperty(BackgroundBuffer.Property.BLEND_MODE, value)

  fun setBackgroundColor(value: String) {
    parseColor(value)?.let {
      backgroundColor = it
    }
  }

  var textJustify: TextJustify
    get() {
      return TextJustify.from(values.get(StyleKeys.TEXT_JUSTIFY))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.TEXT_JUSTIFY, value.value)
      values.put(StyleKeys.TEXT_JUSTIFY_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.TEXT_JUSTIFY)
      } else {
        notifyTextStyleChanged(StateKeys.TEXT_JUSTIFY)
      }
    }

  var color: Int
    get() = values.getInt(StyleKeys.FONT_COLOR)
    set(value) {
      prepareMut()
      values.putInt(StyleKeys.FONT_COLOR, value)
      values.put(StyleKeys.FONT_COLOR_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.FONT_COLOR)
      } else {
        notifyTextStyleChanged(StateKeys.FONT_COLOR)
      }
    }

  fun setColor(value: String) {
    parseColor(value)?.let {
      color = it
    }
  }

  var fontFamily: String
    get() {
      return font.fontFamily
    }
    set(value) {
      prepareMut()
      val oldFamily = font.fontFamily
      if (oldFamily != value) {
        val oldFont = font
        // Create new font with updated family
        font.removeOnReloadListener(reloadListener)
        val ctx = (node.view as? android.view.View)?.context
        val source = AppFonts.resolve(value, oldFont.weight.weight, oldFont.style is FontStyle.Italic, ctx)
        font = FontFace(value, source).apply {
          weight = oldFont.weight
          style = oldFont.style
          display = oldFont.display
          addOnReloadListener(reloadListener)
        }
        fontSource = source
        fontSourceKnown = true

        values.put(StyleKeys.FONT_FAMILY_STATE, StyleState.SET)
        if (inBatch) {
          setOrAppendState(StateKeys.FONT_FAMILY)
        } else {
          notifyTextStyleChanged(StateKeys.FONT_FAMILY)
        }
      }
    }

  var fontVariant: String
    get() {
      return font.variationSettings
    }
    set(value) {
      font.variationSettings = value
      notifyTextStyleChanged(StateKeys.INVALIDATE_TEXT)
    }

  var fontStretch: String
    get() {
      return font.stretch
    }
    set(value) {
      font.stretch = value
      notifyTextStyleChanged(StateKeys.INVALIDATE_TEXT)
    }

  var fontFeatureSettings: String
    get() {
      return font.featureSettings
    }
    set(value) {
      font.featureSettings = value
      notifyTextStyleChanged(StateKeys.INVALIDATE_TEXT)
    }

  var fontKerning: String
    get() {
      return font.kerning
    }
    set(value) {
      font.kerning = value
      notifyTextStyleChanged(StateKeys.INVALIDATE_TEXT)
    }

  var fontVariantLigatures: String
    get() {
      return font.variantLigatures
    }
    set(value) {
      font.variantLigatures = value
      notifyTextStyleChanged(StateKeys.INVALIDATE_TEXT)
    }


  var fontSize: Float
    get() {
      return values.getFloat(StyleKeys.FONT_SIZE)
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.FONT_SIZE, value)
      values.put(StyleKeys.FONT_SIZE_TYPE, 0)
      values.put(StyleKeys.FONT_SIZE_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.FONT_SIZE)
      } else {
        notifyTextStyleChanged(StateKeys.FONT_SIZE)
      }
    }

  /** Font size as a percentage of the parent's (`1.5em` is 150). */
  fun setFontSizePercent(percent: Float) {
    prepareMut()
    values.putFloat(StyleKeys.FONT_SIZE, percent)
    values.put(StyleKeys.FONT_SIZE_TYPE, 1)
    values.put(StyleKeys.FONT_SIZE_STATE, StyleState.SET)
    if (inBatch) {
      setOrAppendState(StateKeys.FONT_SIZE)
    } else {
      notifyTextStyleChanged(StateKeys.FONT_SIZE)
    }
  }

  var fontWeight: FontWeight
    get() {
      val weight = values.getInt(StyleKeys.FONT_WEIGHT)
      return FontWeight.from(weight)
    }
    set(value) {
      prepareMut()
      val old = fontWeight
      if (value != old || values.get(StyleKeys.FONT_WEIGHT_STATE) != StyleState.SET) {
        values.putInt(StyleKeys.FONT_WEIGHT, value.weight)
        values.put(StyleKeys.FONT_WEIGHT_STATE, StyleState.SET)
        // Weight lives in the buffer; only a face this style already owns needs it.
        _font?.weight = value
        invalidateResolvedFontFace()
        if (inBatch) {
          setOrAppendState(StateKeys.FONT_WEIGHT)
        } else {
          notifyTextStyleChanged(StateKeys.FONT_WEIGHT)
        }
      }
    }

  var fontStyle: FontStyle
    set(value) {
      prepareMut()
      val previous = fontStyle
      if (previous != value || values.get(StyleKeys.FONT_STYLE_STATE) != StyleState.SET) {
        // Buffer encoding: 0 normal, 1 italic, 2 oblique.
        val encoded: Byte = when (value) {
          FontStyle.Normal -> 0
          FontStyle.Italic -> 1
          is FontStyle.Oblique -> 2
        }
        values.put(StyleKeys.FONT_STYLE_TYPE, encoded)
        values.put(StyleKeys.FONT_STYLE_STATE, StyleState.SET)
        _font?.style = value
        invalidateResolvedFontFace()
        if (inBatch) {
          setOrAppendState(StateKeys.FONT_STYLE)
        } else {
          notifyTextStyleChanged(StateKeys.FONT_STYLE)
        }
      }
    }
    get() {
      val style = values.get(StyleKeys.FONT_STYLE_TYPE)
      when (style) {
        0.toByte() -> {
          return FontStyle.Normal
        }

        1.toByte() -> {
          return FontStyle.Italic
        }

        2.toByte() -> {
          return FontStyle.Oblique()
        }

        else -> {
          return FontStyle.Normal
        }
      }
    }


  var letterSpacing: Float
    get() {
      return values.getFloat(StyleKeys.LETTER_SPACING)
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.LETTER_SPACING, value)
      values.put(StyleKeys.LETTER_SPACING_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.LETTER_SPACING)
      } else {
        notifyTextStyleChanged(StateKeys.LETTER_SPACING)
      }
    }

  var fontVariantNumeric: Int
    get() {
      return values.get(StyleKeys.FONT_VARIANT_NUMERIC).toInt() and 0xFF
    }
    set(value) {
      prepareMut()
      val old = values.get(StyleKeys.FONT_VARIANT_NUMERIC).toInt() and 0xFF
      if (value != old) {
        values.put(StyleKeys.FONT_VARIANT_NUMERIC, value.toByte())
        values.put(StyleKeys.FONT_VARIANT_NUMERIC_STATE, StyleState.SET)
        if (inBatch) {
          setOrAppendState(StateKeys.FONT_VARIANT_NUMERIC)
        } else {
          notifyTextStyleChanged(StateKeys.FONT_VARIANT_NUMERIC)
        }
      }
    }

  var fontVariantNumericString: String
    get() = FontVariantNumeric.toCssString(fontVariantNumeric)
    set(value) {
      applyStyle(StyleWrite.Property.FONT_VARIANT_NUMERIC, value)
    }

  var textWrap: TextWrap
    get() {
      return TextWrap.from(values.get(StyleKeys.TEXT_WRAP))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.TEXT_WRAP, value.value)
      values.put(StyleKeys.TEXT_WRAP_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.TEXT_WRAP)
      } else {
        notifyTextStyleChanged(StateKeys.TEXT_WRAP)
      }
    }

  var whiteSpace: Styles.WhiteSpace
    get() {
      return Styles.WhiteSpace.from(values.get(StyleKeys.WHITE_SPACE))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.WHITE_SPACE, value.value)
      values.put(StyleKeys.WHITE_SPACE_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.WHITE_SPACE)
      } else {
        notifyTextStyleChanged(StateKeys.WHITE_SPACE)
      }
    }

  var textTransform: Styles.TextTransform
    get() {
      return Styles.TextTransform.from(values.get(StyleKeys.TEXT_TRANSFORM))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.TEXT_TRANSFORM, value.value)
      values.put(StyleKeys.TEXT_TRANSFORM_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.TEXT_TRANSFORM)
      } else {
        notifyTextStyleChanged(StateKeys.TEXT_TRANSFORM)
      }
    }

  var verticalAlign: VerticalAlign
    get() {
      return VerticalAlign.fromStyle(this)
    }
    set(value) {
      when (value) {
        VerticalAlign.Length -> {
          prepareMut()
          values.put(StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET, 0)
          values.put(StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, 0)
          values.putFloat(StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET, value.value)
        }

        VerticalAlign.Percent -> {
          prepareMut()
          values.put(StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET, 0)
          values.put(StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, 1)
          values.putFloat(StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET, value.value)
        }

        else -> {
          prepareMut()
          values.put(StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET, value.type)
          values.put(StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, 0)
          values.putFloat(StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET, 0f)
        }
      }

      if (inBatch) {
        setOrAppendState(StateKeys.VERTICAL_ALIGN)
      } else {
        notifyTextStyleChanged(StateKeys.VERTICAL_ALIGN)
      }
    }


  var backgroundColor: Int
    get() {
      return values.getInt(StyleKeys.BACKGROUND_COLOR)
    }
    set(value) {
      prepareMut()
      values.putInt(StyleKeys.BACKGROUND_COLOR, value)
      values.put(StyleKeys.BACKGROUND_COLOR_STATE, StyleState.SET)
      values.put(StyleKeys.BACKGROUND_COLOR_TYPE, 1)
      if (mBackground == null) {
        mBackground = Background(this)
      }
      setOrAppendState(StateKeys.BACKGROUND_COLOR)
    }

  var decorationLine: Styles.DecorationLine
    get() {
      return Styles.DecorationLine.from(values.get(StyleKeys.DECORATION_LINE))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.DECORATION_LINE, value.value)
      values.put(StyleKeys.DECORATION_LINE_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.DECORATION_LINE)
      } else {
        notifyTextStyleChanged(StateKeys.DECORATION_LINE)
      }
    }

  /** `text-decoration-line` as CSS text. */
  var textDecorationLine: String
    get() = decorationLine.cssValue
    set(value) {
      applyStyle(StyleWrite.Property.TEXT_DECORATION_LINE, value)
    }

  /** `text-decoration-style` as CSS text. */
  var textDecorationStyle: String
    get() = decorationStyle.cssValue
    set(value) {
      applyStyle(StyleWrite.Property.TEXT_DECORATION_STYLE, value)
    }

  /** `text-decoration-color` as CSS text. */
  var textDecorationColor: String
    get() {
      val c = decorationColor
      return if (c == Constants.UNSET_COLOR.toInt()) "currentcolor" else c.argbToCssHex()
    }
    set(value) {
      applyStyle(StyleWrite.Property.TEXT_DECORATION_COLOR, value)
    }

  /**
   * `text-decoration` shorthand: line keywords, a style, a color and a thickness
   * in any order. Omitted longhands reset, as on the web.
   */
  fun setTextDecoration(css: String) {
    applyStyle(StyleWrite.Property.TEXT_DECORATION, css)
  }

  var decorationColor: Int
    get() {
      return values.getInt(StyleKeys.DECORATION_COLOR)
    }
    set(value) {
      prepareMut()
      values.putInt(StyleKeys.DECORATION_COLOR, value)
      values.put(StyleKeys.DECORATION_COLOR_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.DECORATION_COLOR)
      } else {
        notifyTextStyleChanged(StateKeys.DECORATION_COLOR)
      }
    }

  var decorationStyle: Styles.DecorationStyle
    get() {
      return Styles.DecorationStyle.from(
        values.get(StyleKeys.DECORATION_STYLE)
      )
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.DECORATION_STYLE, value.value)
      values.put(StyleKeys.DECORATION_STYLE_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.DECORATION_STYLE)
      } else {
        notifyTextStyleChanged(StateKeys.DECORATION_STYLE)
      }
    }


  var decorationThickness: Float
    get() {
      return values.getFloat(StyleKeys.DECORATION_THICKNESS)
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.DECORATION_THICKNESS, value)
      values.put(StyleKeys.DECORATION_THICKNESS_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.DECORATION_THICKNESS)
      } else {
        notifyTextStyleChanged(StateKeys.DECORATION_THICKNESS)
      }
    }

  var lineHeight: Float
    get() {
      return values.getFloat(StyleKeys.LINE_HEIGHT)
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.LINE_HEIGHT, value)
      values.put(StyleKeys.LINE_HEIGHT_STATE, StyleState.SET)
      values.put(StyleKeys.LINE_HEIGHT_TYPE, 0)
      if (inBatch) {
        setOrAppendState(StateKeys.LINE_HEIGHT)
      } else {
        notifyTextStyleChanged(StateKeys.LINE_HEIGHT)
      }
    }

  fun setLineHeight(value: Float, isRelative: Boolean) {
    prepareMut()
    values.putFloat(StyleKeys.LINE_HEIGHT, value)
    values.put(StyleKeys.LINE_HEIGHT_STATE, StyleState.SET)
    if (!isRelative) {
      values.put(StyleKeys.LINE_HEIGHT_TYPE, 1)
    } else {
      values.put(StyleKeys.LINE_HEIGHT_TYPE, 0)
    }
    if (inBatch) {
      setOrAppendState(StateKeys.LINE_HEIGHT)
    } else {
      notifyTextStyleChanged(StateKeys.LINE_HEIGHT)
    }
  }


  /** text-indent: [value] in CSS px, or a percentage of the line length when [isPercent]. */
  fun setTextIndent(value: Float, isPercent: Boolean) {
    prepareMut()
    values.putFloat(StyleKeys.TEXT_INDENT, if (isPercent) value else value * node.mason.scale)
    values.put(StyleKeys.TEXT_INDENT_TYPE, (if (isPercent) 1 else 0).toByte())
    values.put(StyleKeys.TEXT_INDENT_STATE, StyleState.SET)
    setOrAppendState(StateKeys.TEXT_INDENT)
  }

  /** CSS text-indent, e.g. `2em`, `24px` or `10%`. `each-line` and `hanging` are ignored. */
  var textIndent: String
    get() {
      if (values.get(StyleKeys.TEXT_INDENT_STATE) == StyleState.INHERIT) return "0px"
      val value = values.getFloat(StyleKeys.TEXT_INDENT)
      return if (values.get(StyleKeys.TEXT_INDENT_TYPE).toInt() == 1) "${cssNumber(value)}%"
      else "${cssNumber(value / node.mason.scale)}px"
    }
    set(value) {
      applyStyle(StyleWrite.Property.TEXT_INDENT, value)
    }

  /** line-clamp: at most this many lines, the last one ending in an ellipsis. 0 for none. */
  var lineClamp: Int
    get() = if (values.get(StyleKeys.LINE_CLAMP_STATE) == StyleState.INHERIT) 0 else values.getInt(StyleKeys.LINE_CLAMP)
    set(value) {
      prepareMut()
      values.putInt(StyleKeys.LINE_CLAMP, value.coerceAtLeast(0))
      values.put(StyleKeys.LINE_CLAMP_STATE, StyleState.SET)
      setOrAppendState(StateKeys.LINE_CLAMP)
    }

  /** transform-origin: each axis in CSS px from the left/top edge, or a percentage of the size. */
  fun setTransformOrigin(x: Float, xIsPercent: Boolean, y: Float, yIsPercent: Boolean) {
    prepareMut()
    val scale = node.mason.scale
    values.put(StyleKeys.TRANSFORM_ORIGIN_X_TYPE, (if (xIsPercent) 1 else 0).toByte())
    values.put(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, (if (yIsPercent) 1 else 0).toByte())
    values.putFloat(StyleKeys.TRANSFORM_ORIGIN_X_VALUE, if (xIsPercent) x else x * scale)
    values.putFloat(StyleKeys.TRANSFORM_ORIGIN_Y_VALUE, if (yIsPercent) y else y * scale)
    values.putFloat(StyleKeys.TRANSFORM_ORIGIN_Z, 0f)
    values.put(StyleKeys.TRANSFORM_ORIGIN_STATE, StyleState.SET)
    setOrAppendState(StateKeys.TRANSFORM_ORIGIN)
  }

  /** CSS transform-origin, e.g. `left top`, `20px 50%` or `left top 10px`. */
  var transformOrigin: String
    get() {
      if (values.get(StyleKeys.TRANSFORM_ORIGIN_STATE) == StyleState.INHERIT) return "50% 50%"
      val scale = node.mason.scale
      fun side(typeKey: Int, valueKey: Int): String {
        val v = values.getFloat(valueKey)
        return if (values.get(typeKey).toInt() == 1) "${cssNumber(v)}%" else "${cssNumber(v / scale)}px"
      }
      val z = values.getFloat(StyleKeys.TRANSFORM_ORIGIN_Z)
      return "${side(StyleKeys.TRANSFORM_ORIGIN_X_TYPE, StyleKeys.TRANSFORM_ORIGIN_X_VALUE)} " +
        side(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, StyleKeys.TRANSFORM_ORIGIN_Y_VALUE) +
        if (z == 0f) "" else " ${cssNumber(z / scale)}px"
    }
    set(value) {
      applyStyle(StyleWrite.Property.TRANSFORM_ORIGIN, value)
    }


  /** CSS `perspective`, `perspective-origin`, `transform-style` and `backface-visibility`. */
  fun setPerspective(value: String) = applyStyle(StyleWrite.Property.PERSPECTIVE, value)

  fun setPerspectiveOrigin(value: String) = applyStyle(StyleWrite.Property.PERSPECTIVE_ORIGIN, value)

  fun setTransformStyle(value: String) = applyStyle(StyleWrite.Property.TRANSFORM_STYLE, value)

  fun setBackfaceVisibility(value: String) = applyStyle(StyleWrite.Property.BACKFACE_VISIBILITY, value)

  private fun cssNumber(v: Float): String =
    if (v == v.toLong().toFloat()) v.toLong().toString() else v.toString()

  var textOverflow: Styles.TextOverflow = Styles.TextOverflow.Clip
    set(value) {
      prepareMut()
      field = value
      values.put(StyleKeys.TEXT_OVERFLOW, value.value)
      values.put(StyleKeys.TEXT_OVERFLOW_STATE, StyleState.SET)
      if (inBatch) {
        setOrAppendState(StateKeys.TEXT_OVERFLOW)
      } else {
        notifyTextStyleChanged(StateKeys.TEXT_OVERFLOW)
      }
    }


  private fun readDisplayFrom(buf: ByteBuffer): Display {
    val mode = DisplayMode.from(buf.get(StyleKeys.DISPLAY_MODE))
    return when (mode) {
      DisplayMode.None -> Display.from(buf.get(StyleKeys.DISPLAY))
      DisplayMode.Inline -> Display.Inline
      DisplayMode.ListItem -> Display.ListItem
      DisplayMode.Contents -> Display.Contents
      DisplayMode.Box -> {
        when (Display.from(buf.get(StyleKeys.DISPLAY))) {
          Display.Flex -> Display.InlineFlex
          Display.Grid -> Display.InlineGrid
          Display.Block -> Display.InlineBlock
          Display.GridLanes -> Display.InlineGridLanes
          else -> throw IllegalStateException("Display cannot be anything other than 1, 2, 3 or 8 when mode is set")
        }
      }
    }
  }

  /** A row, a row group or a column of a table. */
  internal val isTableTrack: Boolean
    get() = isValueInitialized && when (values.get(StyleKeys.TABLE_PART)) {
      0.toByte(), StyleKeys.TABLE_PART_TABLE, StyleKeys.TABLE_PART_CELL, StyleKeys.TABLE_PART_CAPTION -> false
      else -> true
    }

  /**
   * Where a row, a row group or a column paints its background when its table has space between the
   * cells: x, y, width and height for each. Null when it paints all of its box.
   */
  internal fun tableBackdrop(): FloatArray? {
    if (!isTableTrack || node.nativePtr == 0L) return null
    return NativeHelpers.nativeNodeTableBackdrop(node.mason.nativePtr, node.nativePtr)
  }

  /** The columns and rows a cell takes; 255 rows are all that are left in its group. */
  internal fun setCellSpan(columns: Int, rows: Int) {
    if (values.get(StyleKeys.COL_SPAN) == columns.toByte() && values.get(StyleKeys.ROW_SPAN) == rows.toByte()) return
    val buffer = writableValue
    buffer.put(StyleKeys.COL_SPAN, columns.toByte())
    buffer.put(StyleKeys.ROW_SPAN, rows.toByte())
    setOrAppendState(StateKeys.TABLE_PART)
  }

  /** Centres the cells without a `vertical-align` of their own, as an HTML table does. */
  internal fun centerCells() {
    val buffer = writableValue
    buffer.put(StyleKeys.TABLE_FLAGS, (buffer.get(StyleKeys.TABLE_FLAGS).toInt() or StyleKeys.TABLE_CELLS_MIDDLE.toInt()).toByte())
    setOrAppendState(StateKeys.TABLE_PART)
  }

  /** `display: contents`: no box, so nothing of its own is drawn, clipped or hit. */
  internal val isContents: Boolean
    get() = isValueInitialized && values.get(StyleKeys.DISPLAY_MODE) == DisplayMode.Contents.value

  var display: Display
    get() {
      if (values.get(StyleKeys.VISIBILITY) == VISIBILITY_COLLAPSE) return Display.None
      val base = readDisplayFrom(values)
      return resolvePseudo(StateKeys.DISPLAY, base) { buf -> readDisplayFrom(buf) }
    }
    set(value) {
      if ((node.view as? Input)?.interceptDisplayWhileHidden(value) == true) {
        return
      }
      var displayMode = DisplayMode.None
      val display = when (value) {
        Display.None, Display.Flex, Display.Grid, Display.Block, Display.GridLanes -> value.value
        Display.Inline -> {
          displayMode = DisplayMode.Inline
          Display.Block.value
        }

        Display.InlineBlock -> {
          displayMode = DisplayMode.Box
          Display.Block.value
        }

        Display.InlineFlex -> {
          displayMode = DisplayMode.Box
          Display.Flex.value
        }

        Display.InlineGrid -> {
          displayMode = DisplayMode.Box
          Display.Grid.value
        }

        Display.InlineGridLanes -> {
          displayMode = DisplayMode.Box
          Display.GridLanes.value
        }

        Display.ListItem -> {
          displayMode = DisplayMode.ListItem
          Display.Block.value
        }

        Display.Contents -> {
          // Text draws in its own element: without a box it lays out as inline.
          displayMode = if (node.view is TextContainer) DisplayMode.Inline else DisplayMode.Contents
          Display.Block.value
        }
      }

      prepareMut()
      values.put(StyleKeys.DISPLAY_MODE, displayMode.value)
      values.put(StyleKeys.DISPLAY, display)
      values.put(StyleKeys.TABLE_PART, 0)

      setOrAppendState(StateKeys.DISPLAY.or(StateKeys.DISPLAY_MODE))

      // `display: none` gives the subtree a zero-sized layout, but a
      // zero-sized View still draws unclipped. INVISIBLE rather than GONE:
      // Mason positions children itself, and GONE is `visibility: collapse`.
      (node.view as? View)?.visibility =
        if (value == Display.None || node.detailsHidden || hidesView) View.INVISIBLE else View.VISIBLE
      MasonPositioning.displayChanged(node)
    }

  // `visibility: hidden` or `collapse`: the view isn't drawn, though a hidden one keeps its box.
  internal val hidesView: Boolean
    get() = values.get(StyleKeys.VISIBILITY) != 0.toByte()

  var position: Position
    get() {
      val base = Position.from(values.get(StyleKeys.POSITION))
      return resolvePseudo(
        StateKeys.POSITION,
        base
      ) { buf -> Position.from(buf.get(StyleKeys.POSITION)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.POSITION, value.value)
      setOrAppendState(StateKeys.POSITION)
    }

  var direction: Direction
    get() {
      val base = Direction.from(values.get(StyleKeys.DIRECTION))
      return resolvePseudo(
        StateKeys.DIRECTION,
        base
      ) { buf -> Direction.from(buf.get(StyleKeys.DIRECTION)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.DIRECTION, value.value)
      setOrAppendState(StateKeys.DIRECTION)
    }

  var flexDirection: FlexDirection
    get() {
      val base = FlexDirection.from(values.get(StyleKeys.FLEX_DIRECTION))
      return resolvePseudo(StateKeys.FLEX_DIRECTION, base) { buf ->
        FlexDirection.from(
          buf.get(
            StyleKeys.FLEX_DIRECTION
          )
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.FLEX_DIRECTION, value.value)
      setOrAppendState(StateKeys.FLEX_DIRECTION)
    }

  var flexWrap: FlexWrap
    get() {
      val base = FlexWrap.from(values.get(StyleKeys.FLEX_WRAP))
      return resolvePseudo(
        StateKeys.FLEX_WRAP,
        base
      ) { buf -> FlexWrap.from(buf.get(StyleKeys.FLEX_WRAP)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.FLEX_WRAP, value.value)
      setOrAppendState(StateKeys.FLEX_WRAP)
    }

  var overflow: Point<Overflow>
    get() {
      val baseX = Overflow.from(values.get(StyleKeys.OVERFLOW_X))
      val baseY = Overflow.from(values.get(StyleKeys.OVERFLOW_Y))
      val x = resolvePseudo(
        StateKeys.OVERFLOW_X,
        baseX
      ) { buf -> Overflow.from(buf.get(StyleKeys.OVERFLOW_X)) }
      val y = resolvePseudo(
        StateKeys.OVERFLOW_Y,
        baseY
      ) { buf -> Overflow.from(buf.get(StyleKeys.OVERFLOW_Y)) }
      return Point(x, y)
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.OVERFLOW_X, value.x.value)
      values.put(StyleKeys.OVERFLOW_Y, value.y.value)
      setOrAppendState(arrayOf(StateKeys.OVERFLOW_X, StateKeys.OVERFLOW_Y))
    }

  var overflowX: Overflow
    get() {
      val base = Overflow.from(values.get(StyleKeys.OVERFLOW_X))
      return resolvePseudo(
        StateKeys.OVERFLOW_X,
        base
      ) { buf -> Overflow.from(buf.get(StyleKeys.OVERFLOW_X)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.OVERFLOW_X, value.value)
      setOrAppendState(StateKeys.OVERFLOW_X)
    }

  var overflowY: Overflow
    get() {
      val base = Overflow.from(values.get(StyleKeys.OVERFLOW_Y))
      return resolvePseudo(
        StateKeys.OVERFLOW_Y,
        base
      ) { buf -> Overflow.from(buf.get(StyleKeys.OVERFLOW_Y)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.OVERFLOW_Y, value.value)
      setOrAppendState(StateKeys.OVERFLOW_Y)
    }

  var alignItems: AlignItems
    get() {
      val base = AlignItems.from(values.get(StyleKeys.ALIGN_ITEMS))
      return resolvePseudo(
        StateKeys.ALIGN_ITEMS,
        base
      ) { buf -> AlignItems.from(buf.get(StyleKeys.ALIGN_ITEMS)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.ALIGN_ITEMS, value.value)
      setOrAppendState(StateKeys.ALIGN_ITEMS)
    }

  var alignSelf: AlignSelf
    get() {
      val base = AlignSelf.from(values.get(StyleKeys.ALIGN_SELF))
      return resolvePseudo(
        StateKeys.ALIGN_SELF,
        base
      ) { buf -> AlignSelf.from(buf.get(StyleKeys.ALIGN_SELF)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.ALIGN_SELF, value.value)
      setOrAppendState(StateKeys.ALIGN_SELF)
    }

  var alignContent: AlignContent
    get() {
      val base = AlignContent.from(values.get(StyleKeys.ALIGN_CONTENT))
      return resolvePseudo(StateKeys.ALIGN_CONTENT, base) { buf ->
        AlignContent.from(
          buf.get(
            StyleKeys.ALIGN_CONTENT
          )
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.ALIGN_CONTENT, value.value)
      setOrAppendState(StateKeys.ALIGN_CONTENT)
    }


  var justifyItems: JustifyItems
    get() {
      val base = JustifyItems.from(values.get(StyleKeys.JUSTIFY_ITEMS))
      return resolvePseudo(StateKeys.JUSTIFY_ITEMS, base) { buf ->
        JustifyItems.from(
          buf.get(
            StyleKeys.JUSTIFY_ITEMS
          )
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.JUSTIFY_ITEMS, value.value)
      setOrAppendState(StateKeys.JUSTIFY_ITEMS)
    }


  var justifySelf: JustifySelf
    get() {
      val base = JustifySelf.from(values.get(StyleKeys.JUSTIFY_SELF))
      return resolvePseudo(
        StateKeys.JUSTIFY_SELF,
        base
      ) { buf -> JustifySelf.from(buf.get(StyleKeys.JUSTIFY_SELF)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.JUSTIFY_SELF, value.value)
      setOrAppendState(StateKeys.JUSTIFY_SELF)
    }

  var justifyContent: JustifyContent
    get() {
      val base = JustifyContent.from(values.get(StyleKeys.JUSTIFY_CONTENT))
      return resolvePseudo(StateKeys.JUSTIFY_CONTENT, base) { buf ->
        JustifyContent.from(
          buf.get(
            StyleKeys.JUSTIFY_CONTENT
          )
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.JUSTIFY_CONTENT, value.value)
      setOrAppendState(StateKeys.JUSTIFY_CONTENT)
    }


  var align: Align
    get() {
      val base = Align.from(values.get(StyleKeys.ALIGN))
      return resolvePseudo(StateKeys.ALIGN, base) { buf -> Align.from(buf.get(StyleKeys.ALIGN)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.ALIGN, value.value)
      setOrAppendState(StateKeys.ALIGN)
    }

  var textAlign: TextAlign
    get() {
      return TextAlign.from(values.get(StyleKeys.TEXT_ALIGN))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.TEXT_ALIGN, value.value)
      values.put(StyleKeys.TEXT_ALIGN_STATE, StyleState.SET)
      setOrAppendState(StateKeys.TEXT_ALIGN)
    }

  var boxSizing: BoxSizing
    get() {
      val base = BoxSizing.from(values.get(StyleKeys.BOX_SIZING))
      return resolvePseudo(
        StateKeys.BOX_SIZING,
        base
      ) { buf -> BoxSizing.from(buf.get(StyleKeys.BOX_SIZING)) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.BOX_SIZING, value.value)
      setOrAppendState(StateKeys.BOX_SIZING)
    }


  private fun readInsetFrom(buf: ByteBuffer): Rect<LengthPercentageAuto> {
    return Rect(
      left = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.INSET_LEFT_TYPE),
        buf.getFloat(StyleKeys.INSET_LEFT_VALUE)
      )!!,
      top = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.INSET_TOP_TYPE),
        buf.getFloat(StyleKeys.INSET_TOP_VALUE)
      )!!,
      right = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.INSET_RIGHT_TYPE),
        buf.getFloat(StyleKeys.INSET_RIGHT_VALUE)
      )!!,
      bottom = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.INSET_BOTTOM_TYPE),
        buf.getFloat(StyleKeys.INSET_BOTTOM_VALUE)
      )!!
    )
  }

  var inset: Rect<LengthPercentageAuto>
    get() {
      val base = readInsetFrom(values)
      return resolvePseudo(StateKeys.INSET, base) { buf -> readInsetFrom(buf) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.INSET_LEFT_TYPE, value.left.type)
      values.putFloat(StyleKeys.INSET_LEFT_VALUE, value.left.value)

      values.put(StyleKeys.INSET_RIGHT_TYPE, value.right.type)
      values.putFloat(StyleKeys.INSET_RIGHT_VALUE, value.right.value)

      values.put(StyleKeys.INSET_TOP_TYPE, value.top.type)
      values.putFloat(StyleKeys.INSET_TOP_VALUE, value.top.value)

      values.put(StyleKeys.INSET_BOTTOM_TYPE, value.bottom.type)
      values.putFloat(StyleKeys.INSET_BOTTOM_VALUE, value.bottom.value)

      setOrAppendState(StateKeys.INSET)
    }

  fun setInsetLeft(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.INSET_LEFT_TYPE, type)
      values.putFloat(StyleKeys.INSET_LEFT_VALUE, value)
      setOrAppendState(StateKeys.INSET)
    }
  }

  fun setInsetRight(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.INSET_RIGHT_TYPE, type)
      values.putFloat(StyleKeys.INSET_RIGHT_VALUE, value)
      setOrAppendState(StateKeys.INSET)
    }
  }

  fun setInsetTop(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.INSET_TOP_TYPE, type)
      values.putFloat(StyleKeys.INSET_TOP_VALUE, value)
      setOrAppendState(StateKeys.INSET)
    }
  }

  fun setInsetBottom(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.INSET_BOTTOM_TYPE, type)
      values.putFloat(StyleKeys.INSET_BOTTOM_VALUE, value)
      setOrAppendState(StateKeys.INSET)
    }
  }

  fun setInsetWithValueType(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.INSET_LEFT_TYPE, type)
      values.putFloat(StyleKeys.INSET_LEFT_VALUE, value)

      values.put(StyleKeys.INSET_RIGHT_TYPE, type)
      values.putFloat(StyleKeys.INSET_RIGHT_VALUE, value)

      values.put(StyleKeys.INSET_TOP_TYPE, type)
      values.putFloat(StyleKeys.INSET_TOP_VALUE, value)

      values.put(StyleKeys.INSET_BOTTOM_TYPE, type)
      values.putFloat(StyleKeys.INSET_BOTTOM_VALUE, value)
      setOrAppendState(StateKeys.INSET)
    }
  }

  private fun readMarginFrom(buf: ByteBuffer): Rect<LengthPercentageAuto> {
    return Rect(
      left = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.MARGIN_LEFT_TYPE),
        buf.getFloat(StyleKeys.MARGIN_LEFT_VALUE)
      )!!,
      top = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.MARGIN_TOP_TYPE),
        buf.getFloat(StyleKeys.MARGIN_TOP_VALUE)
      )!!,
      right = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.MARGIN_RIGHT_TYPE),
        buf.getFloat(StyleKeys.MARGIN_RIGHT_VALUE)
      )!!,
      bottom = LengthPercentageAuto.fromTypeValue(
        buf.get(StyleKeys.MARGIN_BOTTOM_TYPE),
        buf.getFloat(StyleKeys.MARGIN_BOTTOM_VALUE)
      )!!
    )
  }

  var margin: Rect<LengthPercentageAuto>
    get() {
      val base = readMarginFrom(values)
      return resolvePseudo(StateKeys.MARGIN, base) { buf -> readMarginFrom(buf) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MARGIN_LEFT_TYPE, value.left.type)
      values.putFloat(StyleKeys.MARGIN_LEFT_VALUE, value.left.value)

      values.put(StyleKeys.MARGIN_RIGHT_TYPE, value.right.type)
      values.putFloat(StyleKeys.MARGIN_RIGHT_VALUE, value.right.value)

      values.put(StyleKeys.MARGIN_TOP_TYPE, value.top.type)
      values.putFloat(StyleKeys.MARGIN_TOP_VALUE, value.top.value)

      values.put(StyleKeys.MARGIN_BOTTOM_TYPE, value.bottom.type)
      values.putFloat(StyleKeys.MARGIN_BOTTOM_VALUE, value.bottom.value)

      setOrAppendState(StateKeys.MARGIN)
    }

  fun setMargin(left: Float, top: Float, right: Float, bottom: Float) {
    margin = Rect(
      LengthPercentageAuto.Points(
        top
      ),
      LengthPercentageAuto.Points(
        right
      ),
      LengthPercentageAuto.Points(
        bottom
      ),
      LengthPercentageAuto.Points(
        left
      ),
    )
  }

  fun setMargin(left: Int, top: Int, right: Int, bottom: Int) {
    margin = Rect(
      LengthPercentageAuto.Points(
        top.toFloat()
      ),
      LengthPercentageAuto.Points(
        right.toFloat()
      ),
      LengthPercentageAuto.Points(
        bottom.toFloat()
      ),
      LengthPercentageAuto.Points(
        left.toFloat()
      )
    )
  }

  fun setMarginLeft(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MARGIN_LEFT_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_LEFT_VALUE, value)
      setOrAppendState(StateKeys.MARGIN)
    }
  }

  fun setMarginRight(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MARGIN_RIGHT_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_RIGHT_VALUE, value)
      setOrAppendState(StateKeys.MARGIN)
    }
  }

  fun setMarginTop(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MARGIN_TOP_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_TOP_VALUE, value)
      setOrAppendState(StateKeys.MARGIN)
    }
  }

  fun setMarginBottom(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MARGIN_BOTTOM_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_BOTTOM_VALUE, value)
      setOrAppendState(StateKeys.MARGIN)
    }
  }

  fun setMarginWithValueType(value: Float, type: Byte) {
    if (LengthPercentageAuto.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MARGIN_LEFT_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_LEFT_VALUE, value)

      values.put(StyleKeys.MARGIN_RIGHT_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_RIGHT_VALUE, value)

      values.put(StyleKeys.MARGIN_TOP_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_TOP_VALUE, value)

      values.put(StyleKeys.MARGIN_BOTTOM_TYPE, type)
      values.putFloat(StyleKeys.MARGIN_BOTTOM_VALUE, value)
      setOrAppendState(StateKeys.MARGIN)
    }
  }


  var marginTop: LengthPercentageAuto
    get() {
      return LengthPercentageAuto.fromTypeValue(
        values.get(StyleKeys.MARGIN_TOP_TYPE), values.getFloat(StyleKeys.MARGIN_TOP_VALUE)
      )!!
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MARGIN_TOP_TYPE, value.type)
      values.putFloat(StyleKeys.MARGIN_TOP_VALUE, value.value)
      setOrAppendState(StateKeys.MARGIN)
    }


  var marginRight: LengthPercentageAuto
    get() {
      return LengthPercentageAuto.fromTypeValue(
        values.get(StyleKeys.MARGIN_RIGHT_TYPE), values.getFloat(StyleKeys.MARGIN_RIGHT_VALUE)
      )!!
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MARGIN_RIGHT_TYPE, value.type)
      values.putFloat(StyleKeys.MARGIN_RIGHT_VALUE, value.value)
      setOrAppendState(StateKeys.MARGIN)
    }

  var marginBottom: LengthPercentageAuto
    get() {
      return LengthPercentageAuto.fromTypeValue(
        values.get(StyleKeys.MARGIN_BOTTOM_TYPE), values.getFloat(StyleKeys.MARGIN_BOTTOM_VALUE)
      )!!
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MARGIN_BOTTOM_TYPE, value.type)
      values.putFloat(StyleKeys.MARGIN_BOTTOM_VALUE, value.value)
      setOrAppendState(StateKeys.MARGIN)
    }

  var marginLeft: LengthPercentageAuto
    get() {
      return LengthPercentageAuto.fromTypeValue(
        values.get(StyleKeys.MARGIN_LEFT_TYPE), values.getFloat(StyleKeys.MARGIN_LEFT_VALUE)
      )!!
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MARGIN_LEFT_TYPE, value.type)
      values.putFloat(StyleKeys.MARGIN_LEFT_VALUE, value.value)
      setOrAppendState(StateKeys.MARGIN)
    }


  private fun readPaddingFrom(buf: ByteBuffer): Rect<LengthPercentage> {
    return Rect(
      top = LengthPercentage.fromTypeValue(
        buf.get(StyleKeys.PADDING_TOP_TYPE),
        buf.getFloat(StyleKeys.PADDING_TOP_VALUE)
      )!!,
      right = LengthPercentage.fromTypeValue(
        buf.get(StyleKeys.PADDING_RIGHT_TYPE),
        buf.getFloat(StyleKeys.PADDING_RIGHT_VALUE)
      )!!,
      bottom = LengthPercentage.fromTypeValue(
        buf.get(StyleKeys.PADDING_BOTTOM_TYPE),
        buf.getFloat(StyleKeys.PADDING_BOTTOM_VALUE)
      )!!,
      left = LengthPercentage.fromTypeValue(
        buf.get(StyleKeys.PADDING_LEFT_TYPE),
        buf.getFloat(StyleKeys.PADDING_LEFT_VALUE)
      )!!
    )
  }

  var padding: Rect<LengthPercentage>
    get() {
      val base = readPaddingFrom(values)
      return resolvePseudo(StateKeys.PADDING, base) { buf -> readPaddingFrom(buf) }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.PADDING_TOP_TYPE, value.top.type)
      values.putFloat(StyleKeys.PADDING_TOP_VALUE, value.top.value)

      values.put(StyleKeys.PADDING_RIGHT_TYPE, value.right.type)
      values.putFloat(StyleKeys.PADDING_RIGHT_VALUE, value.right.value)

      values.put(StyleKeys.PADDING_BOTTOM_TYPE, value.bottom.type)
      values.putFloat(StyleKeys.PADDING_BOTTOM_VALUE, value.bottom.value)

      values.put(StyleKeys.PADDING_LEFT_TYPE, value.left.type)
      values.putFloat(StyleKeys.PADDING_LEFT_VALUE, value.left.value)

      setOrAppendState(StateKeys.PADDING)
    }

  fun setPadding(left: Float, top: Float, right: Float, bottom: Float) {
    padding = Rect(
      LengthPercentage.Points(
        top
      ),
      LengthPercentage.Points(
        right
      ),
      LengthPercentage.Points(
        bottom
      ),
      LengthPercentage.Points(
        left
      )
    )
  }

  fun setPadding(left: Int, top: Int, right: Int, bottom: Int) {
    padding = Rect(
      LengthPercentage.Points(
        top.toFloat()
      ),
      LengthPercentage.Points(
        right.toFloat()
      ),
      LengthPercentage.Points(
        bottom.toFloat()
      ),
      LengthPercentage.Points(
        left.toFloat()
      )
    )
  }

  fun setPaddingLeft(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.PADDING_LEFT_TYPE, type)
      values.putFloat(StyleKeys.PADDING_LEFT_VALUE, value)
      setOrAppendState(StateKeys.PADDING)
    }
  }

  fun setPaddingRight(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.PADDING_RIGHT_TYPE, type)
      values.putFloat(StyleKeys.PADDING_RIGHT_VALUE, value)
      setOrAppendState(StateKeys.PADDING)
    }
  }

  fun setPaddingTop(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.PADDING_TOP_TYPE, type)
      values.putFloat(StyleKeys.PADDING_TOP_VALUE, value)
      setOrAppendState(StateKeys.PADDING)
    }
  }

  fun setPaddingBottom(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.PADDING_BOTTOM_TYPE, type)
      values.putFloat(StyleKeys.PADDING_BOTTOM_VALUE, value)
      setOrAppendState(StateKeys.PADDING)
    }
  }

  fun setPaddingWithValueType(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.PADDING_LEFT_TYPE, type)
      values.putFloat(StyleKeys.PADDING_LEFT_VALUE, value)

      values.put(StyleKeys.PADDING_RIGHT_TYPE, type)
      values.putFloat(StyleKeys.PADDING_RIGHT_VALUE, value)

      values.put(StyleKeys.PADDING_TOP_TYPE, type)
      values.putFloat(StyleKeys.PADDING_TOP_VALUE, value)

      values.put(StyleKeys.PADDING_BOTTOM_TYPE, type)
      values.putFloat(StyleKeys.PADDING_BOTTOM_VALUE, value)
      setOrAppendState(StateKeys.PADDING)
    }
  }

  internal var boxShadows: List<Shadow.BoxShadow> = listOf()
  private var mHasOutsetBoxShadow = false

  /** Fast check used in draw paths to avoid `.filter { !it.inset }` allocations. */
  fun hasOutsetBoxShadow(): Boolean = mHasOutsetBoxShadow

  internal fun outsetShadowReach(): Float = boxShadows.maxOfOrNull {
    if (it.inset) 0f
    else it.blurRadius * 3f + it.spreadRadius.coerceAtLeast(0f) + maxOf(abs(it.offsetX), abs(it.offsetY)) + 1f
  } ?: 0f

  private var mBoxShadowRaw: String = ""
  private var mBoxShadowRendererOrNull: BoxShadowRenderer? = null
  internal val mBoxShadowRenderer: BoxShadowRenderer
    get() = mBoxShadowRendererOrNull ?: BoxShadowRenderer(this).also { mBoxShadowRendererOrNull = it }

  // Computed once per write in the boxShadow setter; readers (renderer cache
  // keys, filtered-list checks) call boxShadowsHash() on every draw.
  private var mBoxShadowsHash = 0

  private fun computeBoxShadowsHash(list: List<Shadow.BoxShadow>): Int {
    var result = 1
    for (s in list) {
      result = 31 * result + s.offsetX.hashCode()
      result = 31 * result + s.offsetY.hashCode()
      result = 31 * result + s.blurRadius.hashCode()
      result = 31 * result + s.spreadRadius.hashCode()
      result = 31 * result + s.color
      result = 31 * result + if (s.inset) 1 else 0
    }
    return result
  }

  fun boxShadowsHash(): Int = mBoxShadowsHash

  var boxShadow: String
    get() = mBoxShadowRaw
    set(value) {
      mBoxShadowRaw = value
      boxShadows = Shadow.parseBoxShadow(this, value)
      mHasOutsetBoxShadow = boxShadows.any { !it.inset }
      mBoxShadowRenderer.invalidate()
      val view = node.view as? android.view.View
      if (view != null) {
        view.invalidate()
        if (mHasOutsetBoxShadow) {
          (view.parent as? android.view.View)?.invalidate()
        }
      }
    }

  internal var textShadows: List<Shadow.TextShadow> = listOf()
  var textShadow: String = ""
    set(value) {
      prepareMut()
      field = value
      textShadows = Shadow.parseTextShadow(this, value)
      if (textShadows.isEmpty() && value.trim() != "none") {
        values.put(StyleKeys.TEXT_SHADOW_STATE, StyleState.INHERIT)
      } else {
        values.put(StyleKeys.TEXT_SHADOW_STATE, StyleState.SET)
      }
      notifyTextStyleChanged(StateKeys.TEXT_SHADOWS)
    }

  internal var mBorder: String = ""
  private var mBorderRendererOrNull: BorderRenderer? = null
  internal val mBorderRenderer: BorderRenderer
    get() = mBorderRendererOrNull ?: BorderRenderer(this).also { mBorderRendererOrNull = it }

  internal fun invalidateBorderRenderer() {
    mBorderRendererOrNull?.invalidate()
  }

  internal val mBorderRendererExists: Boolean
    get() = mBorderRendererOrNull != null

  // Any non-zero border width or radius in the buffer (bit patterns, so -0 counts too).
  internal fun mayHaveBorderOrRadius(): Boolean {
    if (node.pseudoMask != 0) return true
    val v = values
    return v.getLong(StyleKeys.BORDER_LEFT_VALUE) != 0L ||
      v.getLong(StyleKeys.BORDER_LEFT_VALUE + 8) != 0L ||
      v.getLong(StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE) != 0L ||
      v.getLong(StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE + 8) != 0L ||
      v.getLong(StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE + 16) != 0L ||
      v.getLong(StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE + 24) != 0L
  }

  internal fun invalidateBorderRendererSize() {
    mBorderRendererOrNull?.invalidateSize()
  }
  private var mBorderLeftOrNull: Border? = null
  internal val mBorderLeft: Border
    get() = mBorderLeftOrNull ?: Border(this, Border.Side.Left).also { mBorderLeftOrNull = it }

  private var mBorderTopOrNull: Border? = null
  internal val mBorderTop: Border
    get() = mBorderTopOrNull ?: Border(this, Border.Side.Top).also { mBorderTopOrNull = it }

  private var mBorderRightOrNull: Border? = null
  internal val mBorderRight: Border
    get() = mBorderRightOrNull ?: Border(this, Border.Side.Right).also { mBorderRightOrNull = it }

  private var mBorderBottomOrNull: Border? = null
  internal val mBorderBottom: Border
    get() = mBorderBottomOrNull ?: Border(this, Border.Side.Bottom).also { mBorderBottomOrNull = it }


  /**
   * Parses a box shorthand in mason-core, which writes it straight into this style's buffer.
   * False when the value is invalid; the buffer is then unchanged.
   */
  internal fun applyStyle(property: Int, value: String): Boolean {
    if (!writeStyle(writableValue, property, value)) return false
    when (property) {
      StyleWrite.Property.PADDING -> setOrAppendState(StateKeys.PADDING)
      StyleWrite.Property.MARGIN -> setOrAppendState(StateKeys.MARGIN)
      StyleWrite.Property.INSET -> setOrAppendState(StateKeys.INSET)
      in StyleWrite.Property.BORDER..StyleWrite.Property.BORDER_BOTTOM -> {
        setOrAppendState(BORDER_STATES)
        invalidateBorderRenderer()
      }
      StyleWrite.Property.BORDER_COLOR -> {
        setOrAppendState(StateKeys.BORDER_COLOR)
        invalidateBorderRenderer()
      }
      StyleWrite.Property.BORDER_STYLE -> {
        setOrAppendState(StateKeys.BORDER_STYLE)
        invalidateBorderRenderer()
      }
      StyleWrite.Property.BORDER_WIDTH -> {
        setOrAppendState(StateKeys.BORDER)
        invalidateBorderRenderer()
      }
      StyleWrite.Property.TEXT_DECORATION -> DECORATION_STATES.forEach { decorationChanged(it) }
      StyleWrite.Property.TEXT_DECORATION_LINE -> decorationChanged(StateKeys.DECORATION_LINE)
      StyleWrite.Property.TEXT_DECORATION_STYLE -> decorationChanged(StateKeys.DECORATION_STYLE)
      StyleWrite.Property.TEXT_DECORATION_COLOR -> decorationChanged(StateKeys.DECORATION_COLOR)
      StyleWrite.Property.TEXT_DECORATION_THICKNESS -> decorationChanged(StateKeys.DECORATION_THICKNESS)
      StyleWrite.Property.TRANSFORM_ORIGIN -> setOrAppendState(StateKeys.TRANSFORM_ORIGIN)
      in StyleWrite.Property.PERSPECTIVE..StyleWrite.Property.BACKFACE_VISIBILITY -> setOrAppendState(StateKeys.SPACE_3D)
      StyleWrite.Property.OBJECT_POSITION -> setOrAppendState(StateKeys.OBJECT_POSITION)
      StyleWrite.Property.TEXT_INDENT -> setOrAppendState(StateKeys.TEXT_INDENT)
      StyleWrite.Property.WORD_SPACING -> decorationChanged(StateKeys.WORD_SPACING)
      StyleWrite.Property.FONT_STRETCH -> decorationChanged(StateKeys.FONT_STRETCH)
      StyleWrite.Property.FONT_VARIANT_NUMERIC -> decorationChanged(StateKeys.FONT_VARIANT_NUMERIC)
      StyleWrite.Property.FIT_TOLERANCE -> setOrAppendState(StateKeys.FIT_TOLERANCE)
      StyleWrite.Property.WIDTH, StyleWrite.Property.HEIGHT -> setOrAppendState(StateKeys.SIZE)
      StyleWrite.Property.MIN_WIDTH, StyleWrite.Property.MIN_HEIGHT -> setOrAppendState(StateKeys.MIN_SIZE)
      StyleWrite.Property.MAX_WIDTH, StyleWrite.Property.MAX_HEIGHT -> setOrAppendState(StateKeys.MAX_SIZE)
      in StyleWrite.Property.TOP..StyleWrite.Property.LEFT -> setOrAppendState(StateKeys.INSET)
      in StyleWrite.Property.MARGIN_TOP..StyleWrite.Property.MARGIN_LEFT -> setOrAppendState(StateKeys.MARGIN)
      in StyleWrite.Property.PADDING_TOP..StyleWrite.Property.PADDING_LEFT -> setOrAppendState(StateKeys.PADDING)
      StyleWrite.Property.ROW_GAP, StyleWrite.Property.COLUMN_GAP -> setOrAppendState(StateKeys.GAP)
      StyleWrite.Property.FLEX_BASIS -> setOrAppendState(StateKeys.FLEX_BASIS)
      in StyleWrite.Property.OUTLINE..StyleWrite.Property.OUTLINE_OFFSET -> outlineChanged()
      in StyleWrite.Property.SCROLL_SNAP_TYPE..StyleWrite.Property.SCROLL_MARGIN_LEFT -> setOrAppendState(StateKeys.SCROLL_SNAP)
      in StyleWrite.Property.BORDER_COLLAPSE..StyleWrite.Property.TABLE_LAYOUT -> setOrAppendState(StateKeys.TABLE_PART)
      else -> {
        setOrAppendState(StateKeys.BORDER_RADIUS)
        invalidateBorderRenderer()
      }
    }
    return true
  }

  /** Set once the element or one of its pseudo-classes has an `outline`. */
  internal var usesOutline = false
    set(value) {
      field = value
      if (value) Outline.used = true
    }
  internal var pendingOutlines: ArrayList<View>? = null

  internal fun outlineChanged() {
    usesOutline = true
    ((node.view as? View)?.parent as? View)?.invalidate()
  }

  internal fun outlineByte(): Int =
    resolvePseudoByte(StyleKeys.OUTLINE_STYLE, StyleKeys.OUTLINE_STYLE, values.get(StyleKeys.OUTLINE_STYLE), StateKeys.OUTLINE).toInt()

  internal fun outlineInt(key: Int): Int = resolvePseudoInt(key, key, values.getInt(key), StateKeys.OUTLINE)

  internal fun outlineFloat(key: Int): Float = resolvePseudoFloat(key, key, values.getFloat(key), StateKeys.OUTLINE)

  /** Parses [value] in mason-core into [buffer]: this style's or one of its pseudo-class buffers. */
  internal fun writeStyle(buffer: ByteBuffer, property: Int, value: String): Boolean {
    val mason = node.mason
    // Only the units a value names need their basis, which can walk the tree.
    val em = if (value.contains("em")) resolvedFontSize else 0f
    val viewport = value.contains('v')
    val current = if (value.contains("urrent", ignoreCase = true)) resolvedColor else 0
    return nativeApplyStyle(
      buffer, property, value, em, mason.rootFontSize,
      if (viewport) mason.viewportWidth else 0f, if (viewport) mason.viewportHeight else 0f,
      mason.scale, current
    )
  }

  /**
   * A `style` attribute's declarations: mason-core writes the ones stored in this style's buffer
   * and the state is committed here; the rest come back for the caller's setters.
   */
  internal fun applyDeclarations(block: String): List<Pair<String, String>> {
    val buffer = writableValue
    val mason = node.mason
    val em = if (block.contains("em")) resolvedFontSize else 0f
    val viewport = block.contains('v')
    val current = if (block.contains("urrent", ignoreCase = true)) resolvedColor else 0
    val state = LongArray(2)
    val rest = nativeApplyDeclarations(
      buffer, block, em, mason.rootFontSize,
      if (viewport) mason.viewportWidth else 0f, if (viewport) mason.viewportHeight else 0f,
      mason.scale, current, state
    )
    if (state[0] != 0L || state[1] != 0L) {
      setOrAppendState(StateKeys(state[0], state[1]))
      syncBufferStateSideEffects(state[0], state[1])
      invalidateBorderRenderer()
      if (state[1] and StateKeys.OUTLINE.high != 0L) outlineChanged()
    }
    if (rest.isNullOrEmpty()) return emptyList()
    return rest.split(RECORD_SEPARATOR).mapNotNull { declaration ->
      val at = declaration.indexOf(UNIT_SEPARATOR)
      if (at < 0) null else declaration.substring(0, at) to declaration.substring(at + 1)
    }
  }

  /** Text style changes reach the text engine directly outside a batch, as the setters do. */
  private fun decorationChanged(state: StateKeys) {
    if (inBatch) setOrAppendState(state) else notifyTextStyleChanged(state)
  }

  var border: String
    get() {
      return mBorder
    }
    set(value) {
      if (applyStyle(StyleWrite.Property.BORDER, value)) mBorder = value
    }

  var borderLeft: String = ""
    set(value) {
      field = value
      applyStyle(StyleWrite.Property.BORDER_LEFT, value)
    }

  var borderTop: String = ""
    set(value) {
      field = value
      applyStyle(StyleWrite.Property.BORDER_TOP, value)
    }

  var borderRight: String = ""
    set(value) {
      field = value
      applyStyle(StyleWrite.Property.BORDER_RIGHT, value)
    }

  var borderBottom: String = ""
    set(value) {
      field = value
      applyStyle(StyleWrite.Property.BORDER_BOTTOM, value)
    }

  var borderRadius: String = ""
    set(value) {
      field = value
      applyStyle(StyleWrite.Property.BORDER_RADIUS, value)
    }

  var paddingCss: String
    get() = padding.cssValue
    set(value) {
      applyStyle(StyleWrite.Property.PADDING, value)
    }

  var marginCss: String
    get() = margin.cssValue
    set(value) {
      applyStyle(StyleWrite.Property.MARGIN, value)
    }

  var insetCss: String
    get() = inset.cssValue
    set(value) {
      applyStyle(StyleWrite.Property.INSET, value)
    }

  var cornerShape: String = ""
    set(value) {
      field = value
      applyStyle(StyleWrite.Property.CORNER_SHAPE, value)
    }

  var cornerShapeTopLeft: String
    get() = exponentToCornerShapeToken(mBorderTop.corner1Exponent)
    set(value) {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_TOP_LEFT, value)
    }

  var cornerShapeTopRight: String
    get() = exponentToCornerShapeToken(mBorderTop.corner2Exponent)
    set(value) {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_TOP_RIGHT, value)
    }

  var cornerShapeBottomRight: String
    get() = exponentToCornerShapeToken(mBorderBottom.corner2Exponent)
    set(value) {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_BOTTOM_RIGHT, value)
    }

  var cornerShapeBottomLeft: String
    get() = exponentToCornerShapeToken(mBorderBottom.corner1Exponent)
    set(value) {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_BOTTOM_LEFT, value)
    }

  // ============================================================
  // border-image (string-based)
  // ============================================================
  var borderImage: String = ""
    set(value) {
      field = value
      // Parsed once here; null (nothing drawn, the normal border shows) for `none` or invalid.
      mBorderImage = parseBorderImage(value)?.let { spec ->
        mBorderImage?.takeIf { it.spec == spec } ?: BorderImage(spec)
      }
      (node.view as? android.view.View)?.invalidate()
    }

  internal var mBorderImage: BorderImage? = null

  // ============================================================
  // backdrop-filter (string-based)
  // ============================================================
  internal var mBackdropFilter: CSSFilters.CSSFilter? = null

  // Filters content BEHIND the view; unlike setRenderEffect, children stay sharp.
  internal var mBackdropHelper: BackdropHelper? = null

  var backdropFilter: String = ""
    set(value) {
      field = value
      updateBackdropFilter()
    }

  internal var hasPseudoBackdrop = false
  private var appliedBackdrop = ""

  internal fun pseudoBackdropChanged() {
    if (resolvePseudoString("backdrop-filter", backdropFilter) != appliedBackdrop) updateBackdropFilter()
  }

  private fun updateBackdropFilter() {
    val value = resolvePseudoString("backdrop-filter", backdropFilter)
    appliedBackdrop = value
    mBackdropFilter = if (value.isNotEmpty() && value != "none") {
      CSSFilters.parse(value, resolvedColor)
    } else {
      null
    }
    applyBackdropFilter()
  }

  private fun applyBackdropFilter() {
    val view = node.view as? android.view.View ?: return

    // Never apply the filter to the view's OWN output: that blurs children.
    if (android.os.Build.VERSION.SDK_INT >= 31) view.setRenderEffect(null)

    val filter = mBackdropFilter
    if (filter == null || filter.filters.isEmpty()) {
      mBackdropHelper?.disable()
      mBackdropHelper = null
      view.invalidate()
      return
    }

    val helper = mBackdropHelper ?: BackdropHelper(view).also { mBackdropHelper = it }
    helper.setFilter(filter)
    view.invalidate()
  }

  // ============================================================
  // mask-* (string-based; see Mask.kt)
  // ============================================================
  // Created on first write, so unmasked elements pay one null check per draw.
  internal var mMask: Mask? = null

  internal fun ensureMask(): Mask = mMask ?: Mask(this).also { mMask = it }

  private fun setMaskLonghand(index: Int, value: String) {
    if (mMask == null && value.isBlank()) return
    ensureMask().set(index, value)
  }

  var maskImage: String
    get() = mMask?.get(Mask.IMAGE) ?: ""
    set(value) = setMaskLonghand(Mask.IMAGE, value)

  var maskSize: String
    get() = mMask?.get(Mask.SIZE) ?: ""
    set(value) = setMaskLonghand(Mask.SIZE, value)

  var maskPosition: String
    get() = mMask?.get(Mask.POSITION) ?: ""
    set(value) = setMaskLonghand(Mask.POSITION, value)

  var maskRepeat: String
    get() = mMask?.get(Mask.REPEAT) ?: ""
    set(value) = setMaskLonghand(Mask.REPEAT, value)

  var maskOrigin: String
    get() = mMask?.get(Mask.ORIGIN) ?: ""
    set(value) = setMaskLonghand(Mask.ORIGIN, value)

  var maskClip: String
    get() = mMask?.get(Mask.CLIP) ?: ""
    set(value) = setMaskLonghand(Mask.CLIP, value)

  var maskMode: String
    get() = mMask?.get(Mask.MODE) ?: ""
    set(value) = setMaskLonghand(Mask.MODE, value)

  var maskComposite: String
    get() = mMask?.get(Mask.COMPOSITE) ?: ""
    set(value) = setMaskLonghand(Mask.COMPOSITE, value)

  // mask-border-* (the shorthand is split in JS); composed into the mask by Mask.kt.
  var maskBorderSource: String
    get() = mMask?.get(Mask.BORDER_SOURCE) ?: ""
    set(value) = setMaskLonghand(Mask.BORDER_SOURCE, value)

  var maskBorderSlice: String
    get() = mMask?.get(Mask.BORDER_SLICE) ?: ""
    set(value) = setMaskLonghand(Mask.BORDER_SLICE, value)

  var maskBorderWidth: String
    get() = mMask?.get(Mask.BORDER_WIDTH) ?: ""
    set(value) = setMaskLonghand(Mask.BORDER_WIDTH, value)

  var maskBorderOutset: String
    get() = mMask?.get(Mask.BORDER_OUTSET) ?: ""
    set(value) = setMaskLonghand(Mask.BORDER_OUTSET, value)

  var maskBorderRepeat: String
    get() = mMask?.get(Mask.BORDER_REPEAT) ?: ""
    set(value) = setMaskLonghand(Mask.BORDER_REPEAT, value)

  var maskBorderMode: String
    get() = mMask?.get(Mask.BORDER_MODE) ?: ""
    set(value) = setMaskLonghand(Mask.BORDER_MODE, value)

  // ============================================================
  // clip-path (string-based; see ClipPath.kt)
  // ============================================================
  // Created on first write, so unclipped elements pay one null check per draw.
  internal var mClipPath: ClipPath? = null

  internal fun ensureClipPath(): ClipPath = mClipPath ?: ClipPath(this).also { mClipPath = it }

  var clipPath: String
    get() = mClipPath?.get() ?: ""
    set(value) {
      if (mClipPath == null && value.isBlank()) return
      ensureClipPath().set(value)
    }


  internal fun getRadiusPoint(keys: IKeyCorner): Point<LengthPercentage> {
    val x = LengthPercentage.fromTypeValue(
      values.get(keys.xType), values.getFloat(keys.xValue)
    )!!
    val y = LengthPercentage.fromTypeValue(
      values.get(keys.yType), values.getFloat(keys.yValue)
    )!!
    return Point(x, y)
  }

  internal fun setRadiusPoint(keys: IKeyCorner, value: Point<LengthPercentage>) {
    prepareMut()
    values.put(keys.xType, value.x.type)
    values.putFloat(keys.xValue, value.x.value)
    values.put(keys.yType, value.y.type)
    values.putFloat(keys.yValue, value.y.value)
    setOrAppendState(StateKeys.BORDER_RADIUS)
  }

  fun setBorderStyle(value: BorderStyle) {
    mBorderLeft.apply {
      setState = false
      style = value
      setState = true
    }

    mBorderTop.apply {
      setState = false
      style = value
      setState = true
    }

    mBorderRight.apply {
      setState = false
      style = value
      setState = true
    }

    mBorderBottom.apply {
      setState = false
      style = value
      setState = true
    }

    setOrAppendState(StateKeys.BORDER_STYLE)
  }

  var borderStyle: Rect<BorderStyle>
    get() {
      return Rect(
        mBorderTop.style,
        mBorderRight.style,
        mBorderBottom.style,
        mBorderLeft.style
      )
    }
    set(value) {
      mBorderLeft.apply {
        setState = false
        style = value.left
        setState = true
      }

      mBorderTop.apply {
        setState = false
        style = value.top
        setState = true
      }

      mBorderRight.apply {
        setState = false
        style = value.right
        setState = true
      }

      mBorderBottom.apply {
        setState = false
        style = value.bottom
        setState = true
      }

      setOrAppendState(StateKeys.BORDER_STYLE)
    }


  var borderLeftStyle: BorderStyle
    get() {
      return mBorderLeft.style
    }
    set(value) {
      mBorderLeft.style = value
    }


  var borderTopStyle: BorderStyle
    get() {
      return mBorderTop.style
    }
    set(value) {
      mBorderTop.style = value
    }


  var borderRightStyle: BorderStyle
    get() {
      return mBorderRight.style
    }
    set(value) {
      mBorderRight.style = value
    }

  var borderBottomStyle: BorderStyle
    get() {
      return mBorderBottom.style
    }
    set(value) {
      mBorderBottom.style = value
    }


  var borderTopLeftRadius: Point<LengthPercentage>
    get() = getRadiusPoint(Border.cornerTopLeftKeys)
    set(value) = setRadiusPoint(Border.cornerTopLeftKeys, value)

  var borderTopRightRadius: Point<LengthPercentage>
    get() = getRadiusPoint(Border.cornerTopRightKeys)
    set(value) = setRadiusPoint(Border.cornerTopRightKeys, value)

  var borderBottomRightRadius: Point<LengthPercentage>
    get() = getRadiusPoint(Border.cornerBottomRightKeys)
    set(value) = setRadiusPoint(Border.cornerBottomRightKeys, value)

  var borderBottomLeftRadius: Point<LengthPercentage>
    get() = getRadiusPoint(Border.cornerBottomLeftKeys)
    set(value) = setRadiusPoint(Border.cornerBottomLeftKeys, value)


  var borderColor: Rect<Int>
    get() {
      return Rect(
        left = mBorderLeft.color,
        right = mBorderRight.color,
        top = mBorderTop.color,
        bottom = mBorderBottom.color
      )
    }
    set(value) {
      mBorderLeft.apply {
        setState = false
        color = value.left
        setState = true
      }

      mBorderTop.apply {
        setState = false
        color = value.top
        setState = true
      }

      mBorderRight.apply {
        setState = false
        color = value.right
        setState = true
      }

      mBorderBottom.apply {
        setState = false
        color = value.bottom
        setState = true
      }

      setOrAppendState(StateKeys.BORDER_COLOR)
    }

  fun setBorderColor(value: Int) {
    mBorderLeft.apply {
      setState = false
      color = value
      setState = true
    }

    mBorderTop.apply {
      setState = false
      color = value
      setState = true
    }

    mBorderRight.apply {
      setState = false
      color = value
      setState = true
    }

    mBorderBottom.apply {
      setState = false
      color = value
      setState = true
    }
    setOrAppendState(StateKeys.BORDER_COLOR)
  }

  var borderWidth: Rect<LengthPercentage>
    get() {
      return Rect(
        right = mBorderRight.width,
        top = mBorderTop.width,
        bottom = mBorderBottom.width,
        left = mBorderLeft.width,
      )
    }
    set(value) {
      mBorderLeft.apply {
        setState = false
        width = value.left
        setState = true
      }

      mBorderTop.apply {
        setState = false
        width = value.top
        setState = true
      }

      mBorderRight.apply {
        setState = false
        width = value.right
        setState = true
      }

      mBorderBottom.apply {
        setState = false
        width = value.bottom
        setState = true
      }
      setOrAppendState(StateKeys.BORDER)
    }

  var borderLeftWidth: LengthPercentage
    get() {
      return mBorderLeft.width
    }
    set(value) {
      mBorderLeft.width = value
    }

  var borderTopWidth: LengthPercentage
    get() {
      return mBorderTop.width
    }
    set(value) {
      mBorderTop.width = value
    }

  var borderRightWidth: LengthPercentage
    get() {
      return mBorderRight.width
    }
    set(value) {
      mBorderRight.width = value
    }

  var borderBottomWidth: LengthPercentage
    get() {
      return mBorderBottom.width
    }
    set(value) {
      mBorderBottom.width = value
    }

  fun setBorderLeftWidth(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      mBorderLeft.width = LengthPercentage.fromTypeValue(type, value)!!
    }
  }

  fun setBorderRightWidth(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      mBorderRight.width = LengthPercentage.fromTypeValue(type, value)!!
    }
  }

  fun setBorderTopWidth(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      mBorderTop.width = LengthPercentage.fromTypeValue(type, value)!!
    }
  }

  fun setBorderBottomWidth(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      mBorderBottom.width = LengthPercentage.fromTypeValue(type, value)!!
    }
  }

  fun setBorderWidth(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      val it = LengthPercentage.fromTypeValue(type, value)!!
      mBorderLeft.apply {
        setState = false
        width = it
        setState = true
      }

      mBorderTop.apply {
        setState = false
        width = it
        setState = true
      }

      mBorderRight.apply {
        setState = false
        width = it
        setState = true
      }

      mBorderBottom.apply {
        setState = false
        width = it
        setState = true
      }
    }
  }

  var flexGrow: Float
    get() {
      val base = values.getFloat(StyleKeys.FLEX_GROW)
      return resolvePseudo(StateKeys.FLEX_GROW, base) { buf -> buf.getFloat(StyleKeys.FLEX_GROW) }
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.FLEX_GROW, value)
      setOrAppendState(StateKeys.FLEX_GROW)
    }

  var flexShrink: Float
    get() {
      val base = values.getFloat(StyleKeys.FLEX_SHRINK)
      return resolvePseudo(
        StateKeys.FLEX_SHRINK,
        base
      ) { buf -> buf.getFloat(StyleKeys.FLEX_SHRINK) }
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.FLEX_SHRINK, value)
      setOrAppendState(StateKeys.FLEX_SHRINK)
    }

  var flexBasis: Dimension
    get() {
      val base = Dimension.fromTypeValue(
        values.get(StyleKeys.FLEX_BASIS_TYPE),
        values.getFloat(StyleKeys.FLEX_BASIS_VALUE)
      )!!
      return resolvePseudo(StateKeys.FLEX_BASIS, base) { buf ->
        Dimension.fromTypeValue(
          buf.get(
            StyleKeys.FLEX_BASIS_TYPE
          ), buf.getFloat(StyleKeys.FLEX_BASIS_VALUE)
        )!!
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.FLEX_BASIS_TYPE, value.type)
      values.putFloat(StyleKeys.FLEX_BASIS_VALUE, value.value)
      setOrAppendState(StateKeys.FLEX_BASIS)
    }


  var scrollBarWidth: Float
    get() {
      val base = values.getFloat(StyleKeys.SCROLLBAR_WIDTH)
      return resolvePseudo(
        StateKeys.SCROLLBAR_WIDTH,
        base
      ) { buf -> buf.getFloat(StyleKeys.SCROLLBAR_WIDTH) }
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.SCROLLBAR_WIDTH, value)
      setOrAppendState(StateKeys.SCROLLBAR_WIDTH)
    }


  fun setFlexBasis(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.FLEX_BASIS_TYPE, type)
      values.putFloat(StyleKeys.FLEX_BASIS_VALUE, value)
      setOrAppendState(StateKeys.FLEX_BASIS)
    }
  }

  var minSize: Size<Dimension>
    get() {
      val base = Size(
        Dimension.fromTypeValue(
          values.get(StyleKeys.MIN_WIDTH_TYPE),
          values.getFloat(StyleKeys.MIN_WIDTH_VALUE)
        )!!,
        Dimension.fromTypeValue(
          values.get(StyleKeys.MIN_HEIGHT_TYPE),
          values.getFloat(StyleKeys.MIN_HEIGHT_VALUE)
        )!!
      )
      return resolvePseudo(StateKeys.MIN_SIZE, base) { buf ->
        Size(
          Dimension.fromTypeValue(
            buf.get(StyleKeys.MIN_WIDTH_TYPE),
            buf.getFloat(StyleKeys.MIN_WIDTH_VALUE)
          )!!,
          Dimension.fromTypeValue(
            buf.get(StyleKeys.MIN_HEIGHT_TYPE),
            buf.getFloat(StyleKeys.MIN_HEIGHT_VALUE)
          )!!
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MIN_WIDTH_TYPE, value.width.type)
      values.putFloat(StyleKeys.MIN_WIDTH_VALUE, value.width.value)
      values.put(StyleKeys.MIN_HEIGHT_TYPE, value.height.type)
      values.putFloat(StyleKeys.MIN_HEIGHT_VALUE, value.height.value)
      setOrAppendState(StateKeys.MIN_SIZE)
    }

  fun setMinSizeWidth(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MIN_WIDTH_TYPE, type)
      values.putFloat(StyleKeys.MIN_WIDTH_VALUE, value)
      setOrAppendState(StateKeys.MIN_SIZE)
    }
  }

  fun setMinSizeHeight(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MIN_HEIGHT_TYPE, type)
      values.putFloat(StyleKeys.MIN_HEIGHT_VALUE, value)
      setOrAppendState(StateKeys.MIN_SIZE)
    }
  }

  fun setMinSizeWidth(value: Dimension) {
    prepareMut()
    values.put(StyleKeys.MIN_WIDTH_TYPE, value.type)
    values.putFloat(StyleKeys.MIN_WIDTH_VALUE, value.value)
    setOrAppendState(StateKeys.MIN_SIZE)
  }

  fun setMinSizeHeight(value: Dimension) {
    prepareMut()
    values.put(StyleKeys.MIN_HEIGHT_TYPE, value.type)
    values.putFloat(StyleKeys.MIN_HEIGHT_VALUE, value.value)
    setOrAppendState(StateKeys.MIN_SIZE)
  }


  var minWidth: Dimension
    set(value) {
      prepareMut()
      values.put(StyleKeys.MIN_WIDTH_TYPE, value.type)
      values.putFloat(StyleKeys.MIN_WIDTH_VALUE, value.value)
      setOrAppendState(StateKeys.MIN_SIZE)
    }
    get() {
      val base = Dimension.fromTypeValue(
        values.get(StyleKeys.MIN_WIDTH_TYPE),
        values.getFloat(StyleKeys.MIN_WIDTH_VALUE)
      )!!
      return resolvePseudo(StateKeys.MIN_SIZE, base) { buf ->
        Dimension.fromTypeValue(
          buf.get(
            StyleKeys.MIN_WIDTH_TYPE
          ), buf.getFloat(StyleKeys.MIN_WIDTH_VALUE)
        )!!
      }
    }

  var minHeight: Dimension
    set(value) {
      prepareMut()
      values.put(StyleKeys.MIN_HEIGHT_TYPE, value.type)
      values.putFloat(StyleKeys.MIN_HEIGHT_VALUE, value.value)
      setOrAppendState(StateKeys.MIN_SIZE)
    }
    get() {
      val base = Dimension.fromTypeValue(
        values.get(StyleKeys.MIN_HEIGHT_TYPE),
        values.getFloat(StyleKeys.MIN_HEIGHT_VALUE)
      )!!
      return resolvePseudo(StateKeys.MIN_SIZE, base) { buf ->
        Dimension.fromTypeValue(
          buf.get(
            StyleKeys.MIN_HEIGHT_TYPE
          ), buf.getFloat(StyleKeys.MIN_HEIGHT_VALUE)
        )!!
      }
    }


  internal val isSizeAuto: Boolean
    get() {
      return values.get(StyleKeys.WIDTH_TYPE) == Constants.ZERO
        && values.get(StyleKeys.HEIGHT_TYPE) == Constants.ZERO
    }

  internal fun setSize(width: Int, height: Int) {
    prepareMut()
    values.put(StyleKeys.WIDTH_TYPE, 1)
    values.putFloat(StyleKeys.WIDTH_VALUE, width.toFloat())

    values.put(StyleKeys.HEIGHT_TYPE, 1)
    values.putFloat(StyleKeys.HEIGHT_VALUE, height.toFloat())
    setOrAppendState(StateKeys.SIZE)
  }

  var size: Size<Dimension>
    get() {
      val base = Size(
        Dimension.fromTypeValue(
          values.get(StyleKeys.WIDTH_TYPE),
          values.getFloat(StyleKeys.WIDTH_VALUE)
        )!!,
        Dimension.fromTypeValue(
          values.get(StyleKeys.HEIGHT_TYPE),
          values.getFloat(StyleKeys.HEIGHT_VALUE)
        )!!
      )
      return resolvePseudo(StateKeys.SIZE, base) { buf ->
        Size(
          Dimension.fromTypeValue(
            buf.get(StyleKeys.WIDTH_TYPE),
            buf.getFloat(StyleKeys.WIDTH_VALUE)
          )!!,
          Dimension.fromTypeValue(
            buf.get(StyleKeys.HEIGHT_TYPE),
            buf.getFloat(StyleKeys.HEIGHT_VALUE)
          )!!
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.WIDTH_TYPE, value.width.type)
      values.putFloat(StyleKeys.WIDTH_VALUE, value.width.value)

      values.put(StyleKeys.HEIGHT_TYPE, value.height.type)
      values.putFloat(StyleKeys.HEIGHT_VALUE, value.height.value)
      setOrAppendState(StateKeys.SIZE)
    }

  fun setSizePoints(width: Float, height: Float) {
    prepareMut()
    values.put(StyleKeys.WIDTH_TYPE, Dimension.Kind.Points.value)
    values.putFloat(StyleKeys.WIDTH_VALUE, width)

    values.put(StyleKeys.HEIGHT_TYPE, Dimension.Kind.Points.value)
    values.putFloat(StyleKeys.HEIGHT_VALUE, height)
    setOrAppendState(StateKeys.SIZE)
  }


  fun setSizeWidth(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.WIDTH_TYPE, type)
      values.putFloat(StyleKeys.WIDTH_VALUE, value)
      setOrAppendState(StateKeys.SIZE)
    }
  }

  fun setSizeWidth(value: Dimension) {
    prepareMut()
    values.put(StyleKeys.WIDTH_TYPE, value.type)
    values.putFloat(StyleKeys.WIDTH_VALUE, value.value)
    setOrAppendState(StateKeys.SIZE)
  }

  fun setSizeHeight(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.HEIGHT_TYPE, type)
      values.putFloat(StyleKeys.HEIGHT_VALUE, value)
      setOrAppendState(StateKeys.SIZE)
    }
  }

  fun setSizeHeight(value: Dimension) {
    prepareMut()
    values.put(StyleKeys.HEIGHT_TYPE, value.type)
    values.putFloat(StyleKeys.HEIGHT_VALUE, value.value)
    setOrAppendState(StateKeys.SIZE)
  }

  var maxSize: Size<Dimension>
    get() {
      val base = Size(
        Dimension.fromTypeValue(
          values.get(StyleKeys.MAX_WIDTH_TYPE),
          values.getFloat(StyleKeys.MAX_WIDTH_VALUE)
        )!!,
        Dimension.fromTypeValue(
          values.get(StyleKeys.MAX_HEIGHT_TYPE),
          values.getFloat(StyleKeys.MAX_HEIGHT_VALUE)
        )!!
      )
      return resolvePseudo(StateKeys.MAX_SIZE, base) { buf ->
        Size(
          Dimension.fromTypeValue(
            buf.get(StyleKeys.MAX_WIDTH_TYPE),
            buf.getFloat(StyleKeys.MAX_WIDTH_VALUE)
          )!!,
          Dimension.fromTypeValue(
            buf.get(StyleKeys.MAX_HEIGHT_TYPE),
            buf.getFloat(StyleKeys.MAX_HEIGHT_VALUE)
          )!!
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.MAX_WIDTH_TYPE, value.width.type)
      values.putFloat(StyleKeys.MAX_WIDTH_VALUE, value.width.value)
      values.put(StyleKeys.MAX_HEIGHT_TYPE, value.height.type)
      values.putFloat(StyleKeys.MAX_HEIGHT_VALUE, value.height.value)
      setOrAppendState(StateKeys.MAX_SIZE)
    }

  fun setMaxSizeWidth(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MAX_WIDTH_TYPE, type)
      values.putFloat(StyleKeys.MAX_WIDTH_VALUE, value)
      setOrAppendState(StateKeys.MAX_SIZE)
    }
  }

  fun setMaxSizeHeight(value: Float, type: Byte) {
    if (Dimension.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.MAX_HEIGHT_TYPE, type)
      values.putFloat(StyleKeys.MAX_HEIGHT_VALUE, value)
      setOrAppendState(StateKeys.MAX_SIZE)
    }
  }

  fun setMaxSizeWidth(value: Dimension) {
    prepareMut()
    values.put(StyleKeys.MAX_WIDTH_TYPE, value.type)
    values.putFloat(StyleKeys.MAX_WIDTH_VALUE, value.value)
    setOrAppendState(StateKeys.MAX_SIZE)
  }

  fun setMaxSizeHeight(value: Dimension) {
    prepareMut()
    values.put(StyleKeys.MAX_HEIGHT_TYPE, value.type)
    values.putFloat(StyleKeys.MAX_HEIGHT_VALUE, value.value)
    setOrAppendState(StateKeys.MAX_SIZE)
  }

  var maxWidth: Dimension
    set(value) {
      prepareMut()
      values.put(StyleKeys.MAX_WIDTH_TYPE, value.type)
      values.putFloat(StyleKeys.MAX_WIDTH_VALUE, value.value)
      setOrAppendState(StateKeys.MAX_SIZE)
    }
    get() {
      val base = Dimension.fromTypeValue(
        values.get(StyleKeys.MAX_WIDTH_TYPE),
        values.getFloat(StyleKeys.MAX_WIDTH_VALUE)
      )!!
      return resolvePseudo(StateKeys.MAX_SIZE, base) { buf ->
        Dimension.fromTypeValue(
          buf.get(
            StyleKeys.MAX_WIDTH_TYPE
          ), buf.getFloat(StyleKeys.MAX_WIDTH_VALUE)
        )!!
      }
    }

  var maxHeight: Dimension
    set(value) {
      prepareMut()
      values.put(StyleKeys.MAX_HEIGHT_TYPE, value.type)
      values.putFloat(StyleKeys.MAX_HEIGHT_VALUE, value.value)
      setOrAppendState(StateKeys.MAX_SIZE)
    }
    get() {
      val base = Dimension.fromTypeValue(
        values.get(StyleKeys.MAX_HEIGHT_TYPE),
        values.getFloat(StyleKeys.MAX_HEIGHT_VALUE)
      )!!
      return resolvePseudo(StateKeys.MAX_SIZE, base) { buf ->
        Dimension.fromTypeValue(
          buf.get(
            StyleKeys.MAX_HEIGHT_TYPE
          ), buf.getFloat(StyleKeys.MAX_HEIGHT_VALUE)
        )!!
      }
    }

  /** 0 is `normal`, which a subgrid takes from its parent; a gap of zero is stored as -0. */
  private fun authoredGap(value: Float) = if (value == 0f) -0f else value

  var gap: Size<LengthPercentage>
    get() {
      val base = Size(
        LengthPercentage.fromTypeValue(
          values.get(StyleKeys.GAP_ROW_TYPE),
          values.getFloat(StyleKeys.GAP_ROW_VALUE)
        )!!,
        LengthPercentage.fromTypeValue(
          values.get(StyleKeys.GAP_COLUMN_TYPE),
          values.getFloat(StyleKeys.GAP_COLUMN_VALUE)
        )!!
      )
      return resolvePseudo(StateKeys.GAP, base) { buf ->
        Size(
          LengthPercentage.fromTypeValue(
            buf.get(StyleKeys.GAP_ROW_TYPE),
            buf.getFloat(StyleKeys.GAP_ROW_VALUE)
          )!!,
          LengthPercentage.fromTypeValue(
            buf.get(StyleKeys.GAP_COLUMN_TYPE),
            buf.getFloat(StyleKeys.GAP_COLUMN_VALUE)
          )!!
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.GAP_ROW_TYPE, value.width.type)
      values.putFloat(StyleKeys.GAP_ROW_VALUE, authoredGap(value.width.value))
      values.put(StyleKeys.GAP_COLUMN_TYPE, value.height.type)
      values.putFloat(StyleKeys.GAP_COLUMN_VALUE, authoredGap(value.height.value))
      setOrAppendState(StateKeys.GAP)
    }

  fun setGap(widthValue: Float, widthType: Byte, heightValue: Float, heightType: Byte) {
    if (LengthPercentage.isValid(widthType, widthValue) && LengthPercentage.isValid(
        heightType,
        heightValue
      )
    ) {
      prepareMut()
      values.put(StyleKeys.GAP_ROW_TYPE, widthType)
      values.putFloat(StyleKeys.GAP_ROW_VALUE, authoredGap(widthValue))
      values.put(StyleKeys.GAP_COLUMN_TYPE, heightType)
      values.putFloat(StyleKeys.GAP_COLUMN_VALUE, authoredGap(heightValue))
      setOrAppendState(StateKeys.GAP)
    }
  }

  fun setGapRow(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.GAP_ROW_TYPE, type)
      values.putFloat(StyleKeys.GAP_ROW_VALUE, authoredGap(value))
      setOrAppendState(StateKeys.GAP)
    }
  }

  fun setGapColumn(value: Float, type: Byte) {
    if (LengthPercentage.isValid(type, value)) {
      prepareMut()
      values.put(StyleKeys.GAP_COLUMN_TYPE, type)
      values.putFloat(StyleKeys.GAP_COLUMN_VALUE, authoredGap(value))
      setOrAppendState(StateKeys.GAP)
    }
  }

  var aspectRatio: Float?
    get() {
      val raw = values.getFloat(StyleKeys.ASPECT_RATIO)
      val base: Float? = if (raw.isNaN()) null else raw
      return resolvePseudo(StateKeys.ASPECT_RATIO, base) { buf ->
        val v = buf.getFloat(StyleKeys.ASPECT_RATIO)
        if (v.isNaN()) null else v
      }
    }
    set(value) {
      prepareMut()
      values.putFloat(StyleKeys.ASPECT_RATIO, value ?: Float.NaN)
      setOrAppendState(StateKeys.ASPECT_RATIO)
    }


  /* legacy helpers */
  fun setGridAutoRows(value: Array<MinMax>) {
    gridAutoRows = value.cssValue
  }

  fun setGridAutoColumns(value: Array<MinMax>) {
    gridAutoColumns = value.cssValue
  }

  fun setGridColumn(value: Line<GridPlacement>) {
    gridColumn = value.cssValue
  }

  fun setGridColumnStart(value: GridPlacement) {
    gridColumnStart = value.cssValue
  }

  fun setGridRow(value: Line<GridPlacement>) {
    gridRow = value.cssValue
  }

  fun setGridTemplateRows(value: Array<GridTemplate>) {
    gridTemplateRows = value.cssValue
  }

  fun setGridTemplateColumns(value: Array<GridTemplate>) {
    gridTemplateColumns = value.cssValue
  }

  /* legacy helpers */

  private fun <T> lazyCache(getCache: () -> T?, setCache: (T?) -> Unit, fetch: () -> T): T? {
    val cached = getCache()
    return cached ?: fetch().also { setCache(it) }
  }

  private var _gridArea: String? = null
  var gridArea: String
    get() {
      return lazyCache({ _gridArea }, { _gridArea = it }) {
        nativeGetGridArea(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridArea = value
      _gridArea = null
      _gridColumnStart = null
      _gridColumnEnd = null
      _gridRowStart = null
      _gridRowEnd = null
      isSlowDirty = true
    }

  private var _gridTemplateAreas: String? = null
  var gridTemplateAreas: String
    get() {
      return lazyCache({ _gridTemplateAreas }, { _gridTemplateAreas = it }) {
        nativeGetGridTemplateAreas(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridTemplateAreas = value
      _gridTemplateAreas = null
      isSlowDirty = true
    }

  private var _gridAutoRows: String? = null
  var gridAutoRows: String
    get() {
      return lazyCache({ _gridAutoRows }, { _gridAutoRows = it }) {
        nativeGetGridAutoRows(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridAutoRows = value
      _gridAutoRows = null
      isSlowDirty = true
    }

  private var _gridAutoColumns: String? = null
  var gridAutoColumns: String
    get() {
      return lazyCache({ _gridAutoColumns }, { _gridAutoColumns = it }) {
        nativeGetGridAutoColumns(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridAutoColumns = value
      _gridAutoColumns = null
      isSlowDirty = true
    }

  var gridLanesDirection: GridLanesDirection
    get() {
      val base = GridLanesDirection.from(values.get(StyleKeys.GRID_LANES_DIRECTION))
      return resolvePseudo(StateKeys.GRID_LANES_DIRECTION, base) { buf ->
        GridLanesDirection.from(buf.get(StyleKeys.GRID_LANES_DIRECTION))
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.GRID_LANES_DIRECTION, value.value)
      setOrAppendState(StateKeys.GRID_LANES_DIRECTION)
    }

  /** CSS fit-tolerance: `normal` (1em), `infinite`, a length or a percentage. */
  var fitTolerance: String
    get() {
      val value = values.getFloat(StyleKeys.FIT_TOLERANCE_VALUE)
      return when (values.get(StyleKeys.FIT_TOLERANCE_TYPE).toInt()) {
        1 -> "${cssNumber(value / node.mason.scale)}px"
        2 -> "${cssNumber(value * 100)}%"
        3 -> "infinite"
        else -> "normal"
      }
    }
    set(value) {
      applyStyle(StyleWrite.Property.FIT_TOLERANCE, value)
    }

  var gridAutoFlow: GridAutoFlow
    get() {
      val base = GridAutoFlow.from(values.get(StyleKeys.GRID_AUTO_FLOW))
      return resolvePseudo(StateKeys.GRID_AUTO_FLOW, base) { buf ->
        GridAutoFlow.from(
          buf.get(
            StyleKeys.GRID_AUTO_FLOW
          )
        )
      }
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.GRID_AUTO_FLOW, value.value)
      setOrAppendState(StateKeys.GRID_AUTO_FLOW)
    }

  private var _gridColumn: String? = null
  var gridColumn: String
    get() {
      return lazyCache({ _gridColumn }, { _gridColumn = it }) {
        nativeGetGridColumn(node.mason.nativePtr, node.nativePtr) ?: ""
      } ?: ""
    }
    set(value) {
      gridState.gridColumn = value
      _gridColumn = null
      isSlowDirty = true
    }

  private var _gridColumnStart: String? = null
  var gridColumnStart: String
    get() {
      return lazyCache({
        _gridColumnStart
      }, {
        _gridColumnStart = it
      }) {
        nativeGetGridColumnStart(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridColumnStart = value
      _gridColumnStart = null
      _gridColumn = null
      isSlowDirty = true
    }

  private var _gridColumnEnd: String? = null
  var gridColumnEnd: String
    get() {
      return lazyCache({
        _gridColumnEnd
      }, {
        _gridColumnEnd = it
      }) {
        nativeGetGridColumnEnd(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridColumnEnd = value
      _gridColumnEnd = null
      _gridColumn = null
      isSlowDirty = true
    }

  private var _gridRow: String? = null
  var gridRow: String
    get() {
      return lazyCache({ _gridRow }, { _gridRow = it }) {
        nativeGetGridRow(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridRow = value
      _gridRow = null
      isSlowDirty = true
    }

  private var _gridRowStart: String? = null
  var gridRowStart: String
    get() {
      return lazyCache({
        _gridRowStart
      }, {
        _gridRowStart = it
      }) {
        nativeGetGridRowStart(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridRowStart = value
      _gridRowStart = null
      _gridRow = null
      isSlowDirty = true
    }

  private var _gridRowEnd: String? = null
  var gridRowEnd: String
    get() {
      return lazyCache({
        _gridRowEnd
      }, {
        _gridRowEnd = it
      }) {
        nativeGetGridRowEnd(node.mason.nativePtr, node.nativePtr)
      } ?: ""
    }
    set(value) {
      gridState.gridRowEnd = value
      _gridRowEnd = null
      _gridRow = null
      isSlowDirty = true
    }


  private var _gridTemplateRows: String? = null
  var gridTemplateRows: String
    get() {
      return lazyCache({ _gridTemplateRows }, { _gridTemplateRows = it }) {
        nativeGetGridTemplateRows(
          node.mason.nativePtr, node.nativePtr
        )
      } ?: ""
    }
    set(value) {
      gridState.gridTemplateRows = value
      _gridTemplateRows = null
      isSlowDirty = true
    }

  private var _gridTemplateColumns: String? = null
  var gridTemplateColumns: String
    get() {
      return lazyCache({ _gridTemplateColumns }, { _gridTemplateColumns = it }) {
        nativeGetGridTemplateColumns(
          node.mason.nativePtr, node.nativePtr
        )
      } ?: ""
    }
    set(value) {
      gridState.gridTemplateColumns = value
      _gridTemplateColumns = null
      isSlowDirty = true
    }

  /** Whether a min or max size is a sizing keyword (`min-content`...). */
  private fun hasKeywordLimits(): Boolean {
    if (!StateKeys.hasFlag(isDirty, isDirtyHigh, StateKeys.MIN_SIZE) &&
      !StateKeys.hasFlag(isDirty, isDirtyHigh, StateKeys.MAX_SIZE)
    ) return false
    fun keyword(key: Int) = values.get(key).let { it > 2 && it != StyleKeys.CALC_TYPE }
    return keyword(StyleKeys.MIN_WIDTH_TYPE) || keyword(StyleKeys.MIN_HEIGHT_TYPE) ||
      keyword(StyleKeys.MAX_WIDTH_TYPE) || keyword(StyleKeys.MAX_HEIGHT_TYPE)
  }

  internal fun updateNativeStyle() {
    if (node.nativePtr == 0L) {
      return
    }

    // During compute Rust holds the lock — defer native style sync to avoid deadlock
    if (node.mason.inCompute) {
      return
    }

    // Mark the style as initialized so ViewUtils.render() draws
    // backgrounds, borders, etc. This is the first point where TS-driven
    // style writes reach Kotlin (via syncStyle → setStateFromHalves).
    val firstSync = !isValueInitialized
    isValueInitialized = true

    updateTextStyle()

    val stateKeys = StateKeys(isDirty, isDirtyHigh)
    // A first sync counts too: until then display reads as unset, whatever its value.
    val flowChanged = firstSync || stateKeys.hasFlag(StateKeys.DISPLAY) || stateKeys.hasFlag(StateKeys.DISPLAY_MODE) ||
      stateKeys.hasFlag(StateKeys.POSITION) || stateKeys.hasFlag(StateKeys.FLOAT)
    if (flowChanged) {
      node.onFlowTypeChanged(firstSync)
    }
    // These decide whether an inline element is a box of its own and the room it takes.
    if (!firstSync && !node.isAnonymous && stateKeys.hasFlag(INLINE_BOX_STATES)) {
      node.layoutParent?.textHost?.engine?.invalidateInlineSegments()
    }
    val directionDirty = stateKeys.hasFlag(StateKeys.DIRECTION)
    if (directionDirty) {
      val androidView = node.view as? android.view.View
      androidView?.layoutDirection = toAndroidLayoutDirection(direction)
    }
    if (flowChanged || directionDirty || stateKeys.hasFlag(StateKeys.MAX_SIZE)) {
      TextEngine.recheckPreparedTextAround(node, stateKeys.hasFlag(StateKeys.FLOAT))
    }

    val borderState = (isDirty and StateKeys.BORDER.low) or (isDirtyHigh and StateKeys.BORDER.high)
    val borderRadius =
      (isDirty and StateKeys.BORDER_RADIUS.low) or (isDirtyHigh and StateKeys.BORDER_RADIUS.high)
    val borderStyle =
      (isDirty and StateKeys.BORDER_STYLE.low) or (isDirtyHigh and StateKeys.BORDER_STYLE.high)
    val borderColor =
      (isDirty and StateKeys.BORDER_COLOR.low) or (isDirtyHigh and StateKeys.BORDER_COLOR.high)
    val zIndex = (isDirty and StateKeys.Z_INDEX.low) or (isDirtyHigh and StateKeys.Z_INDEX.high)

    if (borderState != 0L || borderRadius != 0L || borderStyle != 0L || borderColor != 0L) {
      invalidateBorderRenderer()
    }

    // Dispatch caret-color to input views
    val caretColorDirty = stateKeys.hasFlag(StateKeys.CARET_COLOR)
    if (caretColorDirty) {
      notifyTextStyleChanged(StateKeys.CARET_COLOR)
    }

    if (stateKeys.hasFlag(StateKeys.TRANSFORM_ORIGIN)) {
      (node.view as? View)?.takeIf { it is Element }?.let { applyPivot(it, hasCssTransform, reset = true) }
    }
    if (stateKeys.hasFlag(StateKeys.SPACE_3D) || stateKeys.hasFlag(StateKeys.TRANSFORM_ORIGIN)) MasonSpace.changed(node)
    if (stateKeys.hasFlag(StateKeys.SPACE_3D)) (node.view as? View)?.let { MasonStacking.syncOrder(node, it) }

    // Dispatch object-position to image views
    val objectPositionDirty = stateKeys.hasFlag(StateKeys.OBJECT_POSITION)
    if (objectPositionDirty) {
      (node.view as? android.widget.ImageView)?.invalidate()
    }

    if (isSlowDirty) {
      if (isDirtyEmpty()) {
        nativeNonBufferData(
          node.mason.nativePtr,
          node.nativePtr,
          0,
          gridState.gridAutoRows,
          gridState.gridAutoColumns,
          gridState.gridColumn,
          gridState.gridColumnStart,
          gridState.gridColumnEnd,
          gridState.gridRow,
          gridState.gridRowStart,
          gridState.gridRowEnd,
          gridState.gridTemplateRows,
          gridState.gridTemplateColumns,
          gridState.gridArea,
          gridState.gridTemplateAreas
        )
        resetState()
        (node.view as? Element)?.invalidateLayout()
        // A CSS-class match can commit visual properties (border-radius,
        // background, ...) alongside a layout-affecting one in the same
        // batch. invalidateLayout() only guarantees a relayout, not a
        // repaint — if bounds don't change, Android never re-runs onDraw.
        (node.view as? View)?.invalidate()
        return
      }

      nativeUpdateWithValues(
        node.mason.nativePtr,
        node.nativePtr,
        display.value,
        position.value,
        direction.value,
        flexDirection.value,
        flexWrap.value,
        0,
        alignItems.value,
        alignSelf.value,
        alignContent.value,
        justifyItems.value,
        justifySelf.value,
        justifyContent.value,

        inset.left.type,
        inset.left.value,
        inset.right.type,
        inset.right.value,
        inset.top.type,
        inset.top.value,
        inset.bottom.type,
        inset.bottom.value,

        margin.left.type,
        margin.left.value,
        margin.right.type,
        margin.right.value,
        margin.top.type,
        margin.top.value,
        margin.bottom.type,
        margin.bottom.value,


        padding.left.type,
        padding.left.value,
        padding.right.type,
        padding.right.value,
        padding.top.type,
        padding.top.value,
        padding.bottom.type,
        padding.bottom.value,


        mBorderLeft.width.type,
        mBorderLeft.width.value,
        mBorderRight.width.type,
        mBorderRight.width.value,
        mBorderTop.width.type,
        mBorderTop.width.value,
        mBorderBottom.width.type,
        mBorderBottom.width.value,
        flexGrow,
        flexShrink,
        flexBasis.type,
        flexBasis.value,

        size.width.type,
        size.width.value,
        size.height.type,
        size.height.value,


        minSize.width.type,
        minSize.width.value,
        minSize.height.type,
        minSize.height.value,

        maxSize.width.type,
        maxSize.width.value,
        maxSize.height.type,
        maxSize.height.value,

        gap.width.type,
        gap.width.value,
        gap.height.type,
        gap.height.value,
        aspectRatio ?: Float.NaN,
        gridState.gridAutoRows,
        gridState.gridAutoColumns,
        gridAutoFlow.value,
        gridState.gridColumn,
        gridState.gridColumnStart,
        gridState.gridColumnEnd,
        gridState.gridRow,
        gridState.gridRowStart,
        gridState.gridRowEnd,
        gridState.gridTemplateRows,
        gridState.gridTemplateColumns,
        overflowX.value,
        overflowY.value,
        scrollBarWidth,
        textAlign.value,
        boxSizing.value,
        gridState.gridArea,
        gridState.gridTemplateAreas
      )

      if (zIndex != 0L) {
        MasonStacking.zIndexChanged(node)
      }

      resetState()
      (node.view as? Element)?.invalidateLayout()
      // Same reasoning as the sibling `isDirtyEmpty()` branch above: force the
      // repaint since an unchanged-bounds relayout won't trigger one on its own.
      (node.view as? View)?.invalidate()
      return
    }

    if (isDirty != -1L) {
      // Purely-visual writes (colors, border-style/-radius, shadows,
      // decorations, list-style-type, object-fit, z-index, caret-color,
      // object-position, ...) can't change this node's contribution to Taffy
      // layout — their own targeted repaint already happened above (border
      // renderer, caret/object-position dispatch) or happens via the fallback
      // View.invalidate() below, so skip the native recompute + relayout.
      val layoutAffecting = (isDirty and StateKeys.LAYOUT_MASK.low) != 0L ||
        (isDirtyHigh and StateKeys.LAYOUT_MASK.high) != 0L

      if (zIndex != 0L) {
        MasonStacking.zIndexChanged(node)
      }

      // Rust sets its tree hints (floats, order, sizing keywords...) only in a native mark, so this one must not dedup.
      if (StateKeys.hasFlag(isDirty, isDirtyHigh, StateKeys.TREE_HINTS) || hasKeywordLimits()) node.dirty(force = true)
      resetState()
      if (layoutAffecting) {
        (node.view as? Element)?.invalidateLayout()
      } else {
        (node.view as? View)?.invalidate()
      }
      return
    }
  }

  fun getNativeMargins(): Rect<LengthPercentageAuto> {

    var marginLeft: LengthPercentageAuto = LengthPercentageAuto.Auto
    var marginRight: LengthPercentageAuto = LengthPercentageAuto.Auto
    var marginTop: LengthPercentageAuto = LengthPercentageAuto.Auto
    var marginBottom: LengthPercentageAuto = LengthPercentageAuto.Auto

    LengthPercentageAuto.fromTypeValue(
      values.get(StyleKeys.MARGIN_LEFT_TYPE), values.getFloat(StyleKeys.MARGIN_LEFT_VALUE)
    )?.let {
      marginLeft = it
    }

    LengthPercentageAuto.fromTypeValue(
      values.get(StyleKeys.MARGIN_RIGHT_TYPE), values.getFloat(StyleKeys.MARGIN_RIGHT_VALUE)
    )?.let {
      marginRight = it
    }

    LengthPercentageAuto.fromTypeValue(
      values.get(StyleKeys.MARGIN_TOP_TYPE), values.getFloat(StyleKeys.MARGIN_TOP_VALUE)
    )?.let {
      marginTop = it
    }

    LengthPercentageAuto.fromTypeValue(
      values.get(StyleKeys.MARGIN_BOTTOM_TYPE), values.getFloat(StyleKeys.MARGIN_BOTTOM_VALUE)
    )?.let {
      marginBottom = it
    }

    return Rect(marginTop, marginRight, marginBottom, marginLeft)
  }

  fun getNativeSize(): Size<Dimension> {
    val width = Dimension.fromTypeValue(
      values.get(StyleKeys.WIDTH_TYPE), values.getFloat(StyleKeys.WIDTH_VALUE)
    )
    val height = Dimension.fromTypeValue(
      values.get(StyleKeys.HEIGHT_TYPE), values.getFloat(StyleKeys.HEIGHT_VALUE)
    )
    return Size(width as Dimension, height as Dimension)
  }

  var listStylePosition: ListStylePosition
    get() {
      return ListStylePosition.from(values.get(StyleKeys.LIST_STYLE_POSITION))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.LIST_STYLE_POSITION, value.value)
      values.put(StyleKeys.LIST_STYLE_POSITION_STATE, StyleState.SET)
      setOrAppendState(StateKeys.LIST_STYLE_POSITION)
    }


  var listStyleType: ListStyleType
    get() {
      return ListStyleType.from(values.get(StyleKeys.LIST_STYLE_TYPE))
    }
    set(value) {
      prepareMut()
      values.put(StyleKeys.LIST_STYLE_TYPE, value.value)
      values.put(StyleKeys.LIST_STYLE_TYPE_STATE, StyleState.SET)
      setOrAppendState(StateKeys.LIST_STYLE_TYPE)
      // A summary's marker is text in its first child, built before this rule may have arrived.
      if (node.detailsRole == Details.SUMMARY) Details.refreshMarker(node)
    }

  override fun toString(): String {
    var ret = "(MasonStyle)("
    ret += "display: ${display.cssValue}, \n"
    ret += "position: ${position.cssValue}, \n"
    ret += "inset: ${inset.cssValue}, \n"
    ret += "flexDirection: ${flexDirection.cssValue}, \n"
    ret += "flexWrap: ${flexWrap.cssValue}, \n"
    ret += "overflow: ${overflow.cssValue}, \n"
    ret += "alignItems: ${alignItems.cssValue}, \n"
    ret += "alignSelf: ${alignSelf.cssValue}, \n"
    ret += "alignContent: ${alignContent.cssValue}, \n"
    ret += "justifyItems: ${justifyItems.cssValue}, \n"
    ret += "justifySelf: ${justifySelf.cssValue}, \n"
    ret += "justifyContent: ${justifyContent.cssValue}, \n"
    ret += "margin: ${margin.cssValue}, \n"
    ret += "padding: ${padding.cssValue}, \n"
    ret += "border: ${borderWidth.cssValue}, \n"
    ret += "gap: ${gap.cssValue}, \n"
    ret += "flexGrow: ${flexGrow}, \n"
    ret += "flexShrink: ${flexShrink}, \n"
    ret += "flexBasis: ${flexBasis.cssValue}, \n"
    ret += "size: ${size.cssValue}, \n"
    ret += "minSize: ${minSize.cssValue}, \n"
    ret += "maxSize: ${maxSize.cssValue}, \n"
    ret += "aspectRatio: ${
      if (aspectRatio == null) {
        "undefined"
      } else {
        aspectRatio
      }
    }, \n"
    ret += "gridAutoRows: $gridAutoRows, \n"
    ret += "gridAutoColumns: $gridAutoColumns, \n"
    ret += "gridColumn: $gridColumn, \n"
    ret += "gridRow: $gridRow, \n"
    ret += "gridTemplateRows: $gridTemplateRows, \n"
    ret += "gridTemplateColumns: $gridTemplateColumns \n"

    ret += "overflowX: ${overflowX.cssValue} \n"
    ret += "overflowY: ${overflowY.cssValue} \n"
    ret += "scrollBarWidth: $scrollBarWidth \n"
    ret += "textAlign: ${textAlign.cssValue} \n"
    ret += "boxSizing: ${boxSizing.cssValue} \n"
    ret += ")"

    return ret
  }


  /* Resolved Styles */

  private val parentStyleWithValues: Style?
    get() {
      var parent = node.parent
      while (parent != null) {
        // Check if parent has text values initialized
        if (parent.style.isValueInitialized) {
          return parent.style
        }
        parent = parent.parent
      }
      return null
    }

  // Resolved text attributes cached for one TextDefaultAttributes.batch.
  internal var batchAttrs: TextDefaultAttributes? = null
  internal var batchAttrsStamp = 0

  // Inherited values read while measuring, memoized for one batch (a bit per value).
  private var memoStamp = 0
  private var memoMask = 0
  private var memoWritingMode: Byte = 0
  private var memoDirection = Direction.Inherit
  private var memoUnicodeBidi: Byte = 0
  private var memoHyphens: Byte = 0
  private var memoTextOrientation: Byte = 0
  private var memoTextCombine: Byte = 0
  private var memoTextSpacingTrim: Byte = 0
  private var memoTextIndent = 0f
  private var memoTextIndentType: Byte = 0
  private var memoLineClamp = 0
  private lateinit var memoTextAlign: TextAlign

  private fun memoHas(bit: Int): Boolean {
    val stamp = TextDefaultAttributes.activeBatchStamp
    if (stamp == 0) return false
    if (stamp != memoStamp) {
      memoStamp = stamp
      memoMask = 0
      return false
    }
    return memoMask and bit != 0
  }

  private fun memoPut(bit: Int) {
    val stamp = TextDefaultAttributes.activeBatchStamp
    if (stamp != 0 && stamp == memoStamp) memoMask = memoMask or bit
  }

  // Parent's style for inherited text properties. Must NOT gate on
  // isValueInitialized: that flag lags JS style writes by a microtask, but
  // the underlying buffer is already correct, so gating on it can find no
  // "initialized" ancestor and silently fall back to unset (0) values.
  private val parentStyleWithTextValues: Style?
    get() = node.parent?.style

  // Store the resolved FontFace - cached and invalidated when font properties change
  internal val resolvedFontFace: FontFace
    get() {
      if (!_resolvedFontFaceDirty && _cachedResolvedFontFace != null) {
        return _cachedResolvedFontFace!!.also { ensureResolvedFontLoaded(it) }
      }

      val familyState = values.get(StyleKeys.FONT_FAMILY_STATE)
      val weightState = values.get(StyleKeys.FONT_WEIGHT_STATE)
      val styleState = values.get(StyleKeys.FONT_STYLE_STATE)

      // If all font properties are inherited, use parent's font face
      val parentFace = parentStyleWithTextValues?.resolvedFontFace
      if (familyState == StyleState.INHERIT && weightState == StyleState.INHERIT && styleState == StyleState.INHERIT && (parentFace != null || _font != null)) {
        val result = parentFace ?: font
        _cachedResolvedFontFace = result
        _resolvedFontFaceDirty = false
        ensureResolvedFontLoaded(result)
        return result
      }

      // If family is inherited but weight/style are set, need to create a new FontFace
      // Reading `font` would build a private FontFace per node; the shared cache covers plain descriptors.
      val ownFamily = _font?.fontFamily ?: DEFAULT_FONT_FAMILY
      val baseFamily = if (familyState == StyleState.INHERIT) {
        parentFace?.fontFamily ?: ownFamily
      } else {
        ownFamily
      }

      val resolvedWeight = if (weightState == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontWeight
          ?: FontWeight.from(values.getInt(StyleKeys.FONT_WEIGHT))
      } else {
        FontWeight.from(values.getInt(StyleKeys.FONT_WEIGHT))
      }

      val resolvedStyle = if (styleState == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontStyle ?: fontStyle
      } else {
        fontStyle
      }

      // If everything matches current font, return it
      val own = _font
      val italic = resolvedStyle is FontStyle.Italic
      val context = (node.view as? View)?.context
      if (own != null && own.fontFamily == baseFamily && own.weight == resolvedWeight && own.style == resolvedStyle &&
        // Its file was picked for the weight and style it had then.
        (!fontSourceKnown || AppFonts.resolve(baseFamily, resolvedWeight.weight, italic, context).let { it == null || it == fontSource })
      ) {
        _cachedResolvedFontFace = font
        _resolvedFontFaceDirty = false
        ensureResolvedFontLoaded(font)
        return font
      }

      // Nothing here has customized feature-settings/kerning/etc. yet, so this
      // (family, weight, style) descriptor can safely be resolved from the
      // shared cache instead of paying its own private load() round-trip.
      val view = node.view as? View
      val resolvedFont = if (view != null) {
        sharedFontFace(baseFamily, resolvedWeight, resolvedStyle, view.context) {
          view.post {
            fontDirty = true
            // Flattened spans were built into the parent before this face loaded.
            (node.view as? TextContainer)?.engine?.invalidateInlineSegments()
            val metricsChanged = syncFontMetrics()
            if (metricsChanged) {
              node.dirty()
              view.invalidate()
              view.requestLayout()
            }
          }
        }.also {
          if (it.font != null) fontDirty = true
        }
      } else {
        FontFace(baseFamily, AppFonts.resolve(baseFamily, resolvedWeight.weight, italic, null)).apply {
          weight = resolvedWeight
          style = resolvedStyle
        }
      }

      _cachedResolvedFontFace = resolvedFont
      _resolvedFontFaceDirty = false
      ensureResolvedFontLoaded(resolvedFont)
      return resolvedFont
    }

  // Resolve an Int property with pseudo-state overlay.
  // Uses PSEUDO_SET_MASK bitmask to determine if the property was explicitly set
  // in the pseudo buffer (pseudo buffers are cloned from base, so state bytes alone
  // are unreliable).
  internal fun resolvePseudoInt(valueKey: Int, stateKey: Int, base: Int, key: StateKeys): Int {
    val mask = node.pseudoMask
    if (mask == 0) return base
    var result = base
    for (state in PSEUDO_CSS_ORDER) {
      if (mask and state.mask != 0) {
        val buf = node.getPseudoBuffer(state.mask)
        if (buf.capacity() >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
          val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
          val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
          if ((setLow and key.low) != 0L || (setHigh and key.high) != 0L) {
            result = buf.getInt(valueKey)
          }
        }
      }
    }
    return result
  }

  // Resolve a Byte property with pseudo-state overlay.
  private fun resolvePseudoByte(valueKey: Int, stateKey: Int, base: Byte, key: StateKeys): Byte {
    val mask = node.pseudoMask
    if (mask == 0) return base
    var result = base
    for (state in PSEUDO_CSS_ORDER) {
      if (mask and state.mask != 0) {
        val buf = node.getPseudoBuffer(state.mask)
        if (buf.capacity() >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
          val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
          val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
          if ((setLow and key.low) != 0L || (setHigh and key.high) != 0L) {
            result = buf.get(valueKey)
          }
        }
      }
    }
    return result
  }

  // Resolve a Float property with pseudo-state overlay.
  private fun resolvePseudoFloat(valueKey: Int, stateKey: Int, base: Float, key: StateKeys): Float {
    val mask = node.pseudoMask
    if (mask == 0) return base
    var result = base
    for (state in PSEUDO_CSS_ORDER) {
      if (mask and state.mask != 0) {
        val buf = node.getPseudoBuffer(state.mask)
        if (buf.capacity() >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
          val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
          val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
          if ((setLow and key.low) != 0L || (setHigh and key.high) != 0L) {
            result = buf.getFloat(valueKey)
          }
        }
      }
    }
    return result
  }

  /**
   * Generic pseudo resolution using the bitmask. Works for ANY property
   * (layout or visual) — checks the PSEUDO_SET_MASK bits in the pseudo buffer.
   * Use this for properties that don't have _STATE bytes.
   */
  internal inline fun <T> resolvePseudo(key: StateKeys, base: T, getter: (ByteBuffer) -> T): T {
    val mask = node.pseudoMask
    if (mask == 0) return base
    var result = base
    for (state in PSEUDO_CSS_ORDER) {
      if (mask and state.mask != 0) {
        val buf = node.getPseudoBuffer(state.mask)
        if (buf.capacity() >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
          val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
          val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
          if ((setLow and key.low) != 0L || (setHigh and key.high) != 0L) {
            result = getter(buf)
          }
        }
      }
    }
    return result
  }

  // Resolved properties that handle inheritance
  internal val resolvedColor: Int
    get() {
      val state = values.get(StyleKeys.FONT_COLOR_STATE)
      val base = when {
        state == StyleState.SET -> values.getInt(StyleKeys.FONT_COLOR)
        node.isButton -> node.dimmed(android.graphics.Color.BLACK)
        state == StyleState.INHERITED -> node.dimmed(values.getInt(StyleKeys.FONT_COLOR))
        else -> node.dimmed(parentStyleWithTextValues?.resolvedColor ?: values.getInt(StyleKeys.FONT_COLOR))
      }
      return resolvePseudoInt(
        StyleKeys.FONT_COLOR,
        StyleKeys.FONT_COLOR_STATE,
        base,
        StateKeys.FONT_COLOR
      )
    }

  internal val resolvedFontSize: Float
    get() {
      val state = values.get(StyleKeys.FONT_SIZE_STATE)
      val type = values.get(StyleKeys.FONT_SIZE_TYPE)
      // PERCENT == 1
      if (type == StyleState.SET) {
        val parentFontSize =
          node.parent?.takeIf { it.style.isValueInitialized }?.style?.resolvedFontSize
            ?: Constants.DEFAULT_FONT_SIZE
        val base = resolvePercentageFontSize(parentFontSize)
        return resolvePseudoFloat(
          StyleKeys.FONT_SIZE,
          StyleKeys.FONT_SIZE_STATE,
          base,
          StateKeys.FONT_SIZE
        )
      }
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontSize ?: values.getFloat(StyleKeys.FONT_SIZE)
      } else {
        values.getFloat(StyleKeys.FONT_SIZE)
      }
      return resolvePseudoFloat(
        StyleKeys.FONT_SIZE,
        StyleKeys.FONT_SIZE_STATE,
        base,
        StateKeys.FONT_SIZE
      )
    }

  internal fun resolvePercentageFontSize(parentFontSize: Float): Float {
    val percent = values.getFloat(StyleKeys.FONT_SIZE) / 100f
    return (parentFontSize * percent).coerceAtLeast(0f)
  }

  internal val resolvedFontWeight: FontWeight
    get() {
      val state = values.get(StyleKeys.FONT_WEIGHT_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontWeight
          ?: FontWeight.from(values.getInt(StyleKeys.FONT_WEIGHT))
      } else {
        FontWeight.from(values.getInt(StyleKeys.FONT_WEIGHT))
      }
      val pseudoRaw = resolvePseudoInt(
        StyleKeys.FONT_WEIGHT,
        StyleKeys.FONT_WEIGHT_STATE,
        values.getInt(StyleKeys.FONT_WEIGHT),
        StateKeys.FONT_WEIGHT
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.getInt(StyleKeys.FONT_WEIGHT)) {
        FontWeight.from(pseudoRaw)
      } else {
        base
      }
    }

  internal val resolvedFontStyle: FontStyle
    get() {
      val state = values.get(StyleKeys.FONT_STYLE_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontStyle ?: fontStyle
      } else {
        fontStyle
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.FONT_STYLE_TYPE,
        StyleKeys.FONT_STYLE_STATE,
        values.get(StyleKeys.FONT_STYLE_TYPE),
        StateKeys.FONT_STYLE
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.FONT_STYLE_TYPE)) {
        when (pseudoRaw) {
          2.toByte() -> FontStyle.Oblique()
          1.toByte() -> FontStyle.Italic
          else -> FontStyle.Normal
        }
      } else {
        base
      }
    }

  val resolvedBackgroundColor: Int
    get() {
      // background-color is NOT inherited in CSS - each element has its own.
      val state = values.get(StyleKeys.BACKGROUND_COLOR_STATE)
      val base = if (state == StyleState.SET) {
        values.getInt(StyleKeys.BACKGROUND_COLOR)
      } else {
        0 // transparent - do not inherit from parent
      }
      return resolvePseudoInt(
        StyleKeys.BACKGROUND_COLOR,
        StyleKeys.BACKGROUND_COLOR_STATE,
        base,
        StateKeys.BACKGROUND_COLOR
      )
    }

  internal val resolvedDecorationLine: Styles.DecorationLine
    get() {
      val state = values.get(StyleKeys.DECORATION_LINE_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedDecorationLine ?: Styles.DecorationLine.from(
          values.get(StyleKeys.DECORATION_LINE)
        )
      } else {
        Styles.DecorationLine.from(values.get(StyleKeys.DECORATION_LINE))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.DECORATION_LINE,
        StyleKeys.DECORATION_LINE_STATE,
        values.get(StyleKeys.DECORATION_LINE),
        StateKeys.DECORATION_LINE
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.DECORATION_LINE)) {
        Styles.DecorationLine.from(pseudoRaw)
      } else {
        base
      }
    }

  internal val resolvedDecorationColor: Int
    get() {
      val state = values.get(StyleKeys.DECORATION_COLOR_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedDecorationColor
          ?: values.getInt(StyleKeys.DECORATION_COLOR)
      } else {
        values.getInt(StyleKeys.DECORATION_COLOR)
      }
      return resolvePseudoInt(
        StyleKeys.DECORATION_COLOR,
        StyleKeys.DECORATION_COLOR_STATE,
        base,
        StateKeys.DECORATION_COLOR
      )
    }

  internal val resolvedDecorationStyle: Styles.DecorationStyle
    get() {
      val state = values.get(StyleKeys.DECORATION_STYLE_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedDecorationStyle ?: Styles.DecorationStyle.from(
          values.get(StyleKeys.DECORATION_STYLE)
        )
      } else {
        Styles.DecorationStyle.from(values.get(StyleKeys.DECORATION_STYLE))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.DECORATION_STYLE,
        StyleKeys.DECORATION_STYLE_STATE,
        values.get(StyleKeys.DECORATION_STYLE),
        StateKeys.DECORATION_STYLE
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.DECORATION_STYLE)) {
        Styles.DecorationStyle.from(pseudoRaw)
      } else {
        base
      }
    }


  internal val resolvedDecorationThickness: Float
    get() {
      val state = values.get(StyleKeys.DECORATION_THICKNESS_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedDecorationThickness
          ?: values.getFloat(StyleKeys.DECORATION_THICKNESS)
      } else {
        values.getFloat(StyleKeys.DECORATION_THICKNESS)
      }
      return resolvePseudoFloat(
        StyleKeys.DECORATION_THICKNESS,
        StyleKeys.DECORATION_THICKNESS_STATE,
        base,
        StateKeys.DECORATION_THICKNESS
      )
    }


  internal val resolvedLetterSpacing: Float
    get() {
      val state = values.get(StyleKeys.LETTER_SPACING_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedLetterSpacing
          ?: values.getFloat(StyleKeys.LETTER_SPACING)
      } else {
        values.getFloat(StyleKeys.LETTER_SPACING)
      }
      return resolvePseudoFloat(
        StyleKeys.LETTER_SPACING,
        StyleKeys.LETTER_SPACING_STATE,
        base,
        StateKeys.LETTER_SPACING
      )
    }

  internal val resolvedFontVariantNumeric: Int
    get() {
      val state = values.get(StyleKeys.FONT_VARIANT_NUMERIC_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontVariantNumeric?.toByte()
          ?: values.get(StyleKeys.FONT_VARIANT_NUMERIC)
      } else {
        values.get(StyleKeys.FONT_VARIANT_NUMERIC)
      }
      return resolvePseudoByte(
        StyleKeys.FONT_VARIANT_NUMERIC,
        StyleKeys.FONT_VARIANT_NUMERIC_STATE,
        base,
        StateKeys.FONT_VARIANT_NUMERIC
      ).toInt() and 0xFF
    }

  internal val resolvedTextWrap: TextWrap
    get() {
      val state = values.get(StyleKeys.TEXT_WRAP_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextWrap ?: TextWrap.from(
          values.get(
            StyleKeys.TEXT_WRAP
          )
        )
      } else {
        TextWrap.from(values.get(StyleKeys.TEXT_WRAP))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.TEXT_WRAP,
        StyleKeys.TEXT_WRAP_STATE,
        values.get(StyleKeys.TEXT_WRAP),
        StateKeys.TEXT_WRAP
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.TEXT_WRAP)) {
        TextWrap.from(pseudoRaw)
      } else {
        base
      }
    }

  internal val resolvedWhiteSpace: Styles.WhiteSpace
    get() {
      val state = values.get(StyleKeys.WHITE_SPACE_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedWhiteSpace
          ?: Styles.WhiteSpace.from(values.get(StyleKeys.WHITE_SPACE))
      } else {
        Styles.WhiteSpace.from(values.get(StyleKeys.WHITE_SPACE))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.WHITE_SPACE,
        StyleKeys.WHITE_SPACE_STATE,
        values.get(StyleKeys.WHITE_SPACE),
        StateKeys.WHITE_SPACE
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.WHITE_SPACE)) {
        Styles.WhiteSpace.from(pseudoRaw)
      } else {
        base
      }
    }

  internal val resolvedTextTransform: Styles.TextTransform
    get() {
      val state = values.get(StyleKeys.TEXT_TRANSFORM_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextTransform
          ?: Styles.TextTransform.from(values.get(StyleKeys.TEXT_TRANSFORM))
      } else {
        Styles.TextTransform.from(values.get(StyleKeys.TEXT_TRANSFORM))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.TEXT_TRANSFORM,
        StyleKeys.TEXT_TRANSFORM_STATE,
        values.get(StyleKeys.TEXT_TRANSFORM),
        StateKeys.TEXT_TRANSFORM
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.TEXT_TRANSFORM)) {
        Styles.TextTransform.from(pseudoRaw)
      } else {
        base
      }
    }

  internal val resolvedTextAlign: TextAlign
    get() {
      if (memoHas(MEMO_TEXT_ALIGN)) return memoTextAlign
      val state = values.get(StyleKeys.TEXT_ALIGN_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextAlign ?: TextAlign.from(
          values.get(
            StyleKeys.TEXT_ALIGN
          )
        )
      } else {
        TextAlign.from(values.get(StyleKeys.TEXT_ALIGN))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.TEXT_ALIGN,
        StyleKeys.TEXT_ALIGN_STATE,
        values.get(StyleKeys.TEXT_ALIGN),
        StateKeys.TEXT_ALIGN
      )
      val value = if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.TEXT_ALIGN)) {
        TextAlign.from(pseudoRaw)
      } else {
        base
      }
      memoTextAlign = value
      memoPut(MEMO_TEXT_ALIGN)
      return value
    }

  internal val resolvedTextJustify: TextJustify
    get() {
      val state = values.get(StyleKeys.TEXT_JUSTIFY_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextJustify ?: TextJustify.from(
          values.get(
            StyleKeys.TEXT_JUSTIFY
          )
        )
      } else {
        TextJustify.from(values.get(StyleKeys.TEXT_JUSTIFY))
      }
      val pseudoRaw = resolvePseudoByte(
        StyleKeys.TEXT_JUSTIFY,
        StyleKeys.TEXT_JUSTIFY_STATE,
        values.get(StyleKeys.TEXT_JUSTIFY),
        StateKeys.TEXT_JUSTIFY
      )
      return if (node.pseudoMask != 0 && pseudoRaw != values.get(StyleKeys.TEXT_JUSTIFY)) {
        TextJustify.from(pseudoRaw)
      } else {
        base
      }
    }

  internal val resolvedLineHeight: Float
    get() {
      val state = values.get(StyleKeys.LINE_HEIGHT_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedLineHeight
          ?: values.getFloat(StyleKeys.LINE_HEIGHT)
      } else {
        values.getFloat(StyleKeys.LINE_HEIGHT)
      }
      return resolvePseudoFloat(
        StyleKeys.LINE_HEIGHT,
        StyleKeys.LINE_HEIGHT_STATE,
        base,
        StateKeys.LINE_HEIGHT
      )
    }

  internal val resolvedLineHeightType: Byte
    get() {
      val state = values.get(StyleKeys.LINE_HEIGHT_STATE)
      val base = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedLineHeightType
          ?: values.get(StyleKeys.LINE_HEIGHT_TYPE)
      } else {
        values.get(StyleKeys.LINE_HEIGHT_TYPE)
      }
      return resolvePseudoByte(
        StyleKeys.LINE_HEIGHT_TYPE,
        StyleKeys.LINE_HEIGHT_STATE,
        base,
        StateKeys.LINE_HEIGHT
      )
    }


  internal val resolvedTextShadow: List<Shadow.TextShadow>
    get() {
      val state = values.get(StyleKeys.TEXT_SHADOW_STATE)
      return if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextShadow ?: textShadows
      } else {
        textShadows
      }
    }

  // Reset methods
  fun resetFontFamilyToInherit() {
    prepareMut()
    values.put(StyleKeys.FONT_FAMILY_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.FONT_FAMILY)
  }

  fun resetFontWeightToInherit() {
    prepareMut()
    values.put(StyleKeys.FONT_WEIGHT_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.FONT_WEIGHT)
  }

  fun resetFontStyleToInherit() {
    prepareMut()
    values.put(StyleKeys.FONT_STYLE_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.FONT_STYLE)
  }

  internal val resolvedListStyleType: ListStyleType
    get() {
      return parentStyleWithTextValues?.resolvedListStyleType ?: ListStyleType.from(
        values.get(
          StyleKeys.LIST_STYLE_TYPE
        )
      )
    }

  internal val resolvedListStyleTypeRaw: Byte
    get() {
      return parentStyleWithTextValues?.resolvedListStyleTypeRaw ?: values.get(
        StyleKeys.LIST_STYLE_TYPE
      )
    }

  internal val resolvedListStylePosition: ListStylePosition
    get() {
      return parentStyleWithTextValues?.resolvedListStylePosition ?: ListStylePosition.from(
        values.get(StyleKeys.LIST_STYLE_POSITION)
      )
    }

  // caret-color inherits, but `auto` (the initial value) inherits as `auto` and means this element's
  // own currentColor - not the color of whichever ancestor the inheritance chain ends at.
  internal val resolvedCaretColor: Int
    get() = explicitCaretColor ?: resolvedColor

  // The nearest explicit caret-color, here or inherited. The JS setter stores `auto` as SET with 0.
  private val explicitCaretColor: Int?
    get() {
      if (values.get(StyleKeys.CARET_COLOR_STATE) == StyleState.SET) {
        return values.getInt(StyleKeys.CARET_COLOR).takeIf { it != 0 }
      }
      return parentStyleWithTextValues?.explicitCaretColor
    }

  internal val resolvedWordSpacing: Float
    get() {
      val state = values.get(StyleKeys.WORD_SPACING_STATE)
      return if (state == StyleState.SET || state == StyleState.INHERIT) {
        if (state == StyleState.INHERIT) {
          parentStyleWithTextValues?.resolvedWordSpacing ?: values.getFloat(StyleKeys.WORD_SPACING)
        } else {
          values.getFloat(StyleKeys.WORD_SPACING)
        }
      } else {
        0f
      }
    }

  internal val resolvedWordSpacingType: Byte
    get() = values.get(StyleKeys.WORD_SPACING_TYPE)

  /** The element's direction: its own, else the nearest ancestor's. Inherit when none sets one. */
  internal val resolvedDirection: Direction
    get() {
      if (memoHas(MEMO_DIRECTION)) return memoDirection
      val own = direction
      val value = if (own == Direction.Inherit) parentStyleWithTextValues?.resolvedDirection ?: own else own
      memoDirection = value
      memoPut(MEMO_DIRECTION)
      return value
    }

  internal val isRightToLeft: Boolean
    get() = resolvedDirection == Direction.RTL

  /** Whether the box's content starts at its right and scrolls to the left. */
  internal val scrollsFromRight: Boolean
    get() = resolvedWritingMode.toInt().let { if (it == 0) isRightToLeft else it == 1 }

  /** The direction of a control's text; its first strong character decides when no element sets one. */
  internal val controlTextDirection: Int
    get() = when (resolvedDirection) {
      Direction.RTL -> android.view.View.TEXT_DIRECTION_RTL
      Direction.LTR -> android.view.View.TEXT_DIRECTION_LTR
      else -> android.view.View.TEXT_DIRECTION_FIRST_STRONG
    }

  /** The side a control's text starts at, as a horizontal gravity. */
  internal val controlGravity: Int
    get() {
      val start = if (isRightToLeft) android.view.Gravity.RIGHT else android.view.Gravity.START
      val end = if (isRightToLeft) android.view.Gravity.LEFT else android.view.Gravity.END
      return when (resolvedTextAlign) {
        TextAlign.Center -> android.view.Gravity.CENTER_HORIZONTAL
        TextAlign.Left -> if (isRightToLeft) end else start
        TextAlign.Right -> if (isRightToLeft) start else end
        TextAlign.End -> end
        else -> start
      }
    }

  /** text-align as StaticLayout takes it: relative to the paragraph's direction. */
  internal val layoutAlignment: android.text.Layout.Alignment
    get() = when (resolvedTextAlign) {
      TextAlign.Left -> if (isRightToLeft) android.text.Layout.Alignment.ALIGN_OPPOSITE else android.text.Layout.Alignment.ALIGN_NORMAL
      TextAlign.Right -> if (isRightToLeft) android.text.Layout.Alignment.ALIGN_NORMAL else android.text.Layout.Alignment.ALIGN_OPPOSITE
      TextAlign.End -> android.text.Layout.Alignment.ALIGN_OPPOSITE
      TextAlign.Center -> android.text.Layout.Alignment.ALIGN_CENTER
      else -> android.text.Layout.Alignment.ALIGN_NORMAL
    }

  internal val resolvedWritingMode: Byte
    get() {
      if (memoHas(MEMO_WRITING_MODE)) return memoWritingMode
      val state = values.get(StyleKeys.WRITING_MODE_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedWritingMode ?: values.get(StyleKeys.WRITING_MODE)
      } else {
        values.get(StyleKeys.WRITING_MODE)
      }
      memoWritingMode = value
      memoPut(MEMO_WRITING_MODE)
      return value
    }

  /** text-orientation: 0 mixed, 1 upright, 2 sideways. */
  internal val resolvedTextOrientation: Byte
    get() {
      if (memoHas(MEMO_TEXT_ORIENTATION)) return memoTextOrientation
      val state = values.get(StyleKeys.TEXT_ORIENTATION_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextOrientation ?: values.get(StyleKeys.TEXT_ORIENTATION)
      } else {
        values.get(StyleKeys.TEXT_ORIENTATION)
      }
      memoTextOrientation = value
      memoPut(MEMO_TEXT_ORIENTATION)
      return value
    }

  /** text-spacing-trim: 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto. */
  internal val resolvedTextSpacingTrim: Byte
    get() {
      if (memoHas(MEMO_TEXT_SPACING_TRIM)) return memoTextSpacingTrim
      val state = values.get(StyleKeys.TEXT_SPACING_TRIM_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextSpacingTrim ?: values.get(StyleKeys.TEXT_SPACING_TRIM)
      } else {
        values.get(StyleKeys.TEXT_SPACING_TRIM)
      }
      memoTextSpacingTrim = value
      memoPut(MEMO_TEXT_SPACING_TRIM)
      return value
    }

  /** text-combine-upright: 0 none, 1 all, 2-4 digits (that many). */
  internal val resolvedTextCombineUpright: Byte
    get() {
      if (memoHas(MEMO_TEXT_COMBINE)) return memoTextCombine
      val state = values.get(StyleKeys.TEXT_COMBINE_UPRIGHT_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedTextCombineUpright ?: values.get(StyleKeys.TEXT_COMBINE_UPRIGHT)
      } else {
        values.get(StyleKeys.TEXT_COMBINE_UPRIGHT)
      }
      memoTextCombine = value
      memoPut(MEMO_TEXT_COMBINE)
      return value
    }

  internal val resolvedUnicodeBidi: Byte
    get() {
      if (memoHas(MEMO_UNICODE_BIDI)) return memoUnicodeBidi
      val state = values.get(StyleKeys.UNICODE_BIDI_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedUnicodeBidi ?: values.get(StyleKeys.UNICODE_BIDI)
      } else {
        values.get(StyleKeys.UNICODE_BIDI)
      }
      memoUnicodeBidi = value
      memoPut(MEMO_UNICODE_BIDI)
      return value
    }

  internal val resolvedHyphens: Byte
    get() {
      if (memoHas(MEMO_HYPHENS)) return memoHyphens
      val state = values.get(StyleKeys.HYPHENS_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedHyphens ?: values.get(StyleKeys.HYPHENS)
      } else {
        values.get(StyleKeys.HYPHENS)
      }
      memoHyphens = value
      memoPut(MEMO_HYPHENS)
      return value
    }

  internal val resolvedFontStretch: Int
    get() {
      val state = values.get(StyleKeys.FONT_STRETCH_STATE)
      return if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedFontStretch ?: values.getInt(StyleKeys.FONT_STRETCH)
      } else {
        values.getInt(StyleKeys.FONT_STRETCH)
      }
    }

  // text-indent: device px, or percent (0..100) when the type is 1.
  internal val resolvedTextIndent: Float
    get() {
      resolveTextIndent()
      return memoTextIndent
    }

  internal val resolvedTextIndentIsPercent: Boolean
    get() {
      resolveTextIndent()
      return memoTextIndentType.toInt() == 1
    }

  // Value and type come from the same style, so resolve them together.
  private fun resolveTextIndent() {
    if (memoHas(MEMO_TEXT_INDENT)) return
    val parent = if (values.get(StyleKeys.TEXT_INDENT_STATE) == StyleState.INHERIT) parentStyleWithTextValues else null
    if (parent != null) {
      parent.resolveTextIndent()
      memoTextIndent = parent.memoTextIndent
      memoTextIndentType = parent.memoTextIndentType
    } else {
      memoTextIndent = values.getFloat(StyleKeys.TEXT_INDENT)
      memoTextIndentType = values.get(StyleKeys.TEXT_INDENT_TYPE)
    }
    memoPut(MEMO_TEXT_INDENT)
  }

  // Max visible lines, 0 for none. Resolved like an inherited text property.
  internal val resolvedLineClamp: Int
    get() {
      if (memoHas(MEMO_LINE_CLAMP)) return memoLineClamp
      val state = values.get(StyleKeys.LINE_CLAMP_STATE)
      val value = if (state == StyleState.INHERIT) {
        parentStyleWithTextValues?.resolvedLineClamp ?: values.getInt(StyleKeys.LINE_CLAMP)
      } else {
        values.getInt(StyleKeys.LINE_CLAMP)
      }
      memoLineClamp = value
      memoPut(MEMO_LINE_CLAMP)
      return value
    }

  // text-overflow as written to the buffer (the typed property only tracks Kotlin writes).
  internal val textOverflowEllipsis: Boolean
    get() = values.get(StyleKeys.TEXT_OVERFLOW) != Styles.TextOverflow.Clip.value


  /* Resolved Styles */

  companion object {
    init {
      Mason.initLib()
    }

    private const val VISIBILITY_COLLAPSE: Byte = 2

    private val pendingMetricsStyles = java.util.WeakHashMap<Style, Boolean>()

    internal var sharedBufferEpoch = 0

    // Bumped with any style's styleVersion, for caches that depend on more than one node's style.
    internal var writeEpoch = 0L

    @JvmStatic
    internal fun flushPendingMetrics(forRoot: Node) {
      if (pendingMetricsStyles.isEmpty()) return
      val it = pendingMetricsStyles.entries.iterator()
      while (it.hasNext()) {
        val e = it.next()
        val s = e.key
        if (s == null || (!s.fontDirty && !s.pendingMetricsSync)) {
          it.remove()
          continue
        }
        if ((s.node.getRootNode() ?: s.node) !== forRoot) continue
        it.remove()
        val changed = if (s.pendingMetricsSync) s.flushPendingMetricsSync() else s.syncFontMetrics()
        if (changed) {
          s.node.dirty()
        }
      }
    }

    // Shared per (family, weight, style): constructing a FontFace always hops
    // through its own single-thread Executor before `.font` is non-null, so
    // sharing one instance across nodes with the same descriptor avoids
    // paying that load round-trip more than once.
    private val sharedFontFaces = java.util.concurrent.ConcurrentHashMap<String, FontFace>()

    private fun fontFaceCacheKey(family: String, weight: FontWeight, style: FontStyle): String {
      val italic = style is FontStyle.Italic
      return "$family|${weight.weight}|$italic"
    }

    /**
     * Returns a shared FontFace for (family, weight, style), constructing and
     * kicking off its load only the first time. Safe only for a freshly
     * resolved descriptor that nothing has customized yet (feature-settings,
     * kerning, ...) -- callers that later mutate those on the returned
     * instance would leak the change to every other sharer.
     */
    internal fun sharedFontFace(
      family: String,
      weight: FontWeight,
      style: FontStyle,
      context: android.content.Context,
      onReady: () -> Unit
    ): FontFace {
      val key = fontFaceCacheKey(family, weight, style)
      sharedFontFaces[key]?.let { return it }
      val face = FontFace(family, AppFonts.resolve(family, weight.weight, style is FontStyle.Italic, context)).apply {
        this.weight = weight
        this.style = style
      }
      val winner = sharedFontFaces.putIfAbsent(key, face) ?: face
      if (winner.font == null) {
        winner.load(context) { _ -> onReady() }
      }
      return winner
    }

    private data class FontMetricsKey(val typeface: Typeface?, val textSize: Float, val variation: String?)

    private val fontMetricsCache = HashMap<FontMetricsKey, FloatArray>()

    private fun sharedFontMetrics(
      paint: Paint,
      xBounds: android.graphics.Rect,
      capBounds: android.graphics.Rect
    ): FloatArray {
      val variation = if (android.os.Build.VERSION.SDK_INT >= 26) paint.fontVariationSettings else null
      val key = FontMetricsKey(paint.typeface, paint.textSize, variation)
      fontMetricsCache[key]?.let { return it }
      val fm = paint.fontMetrics

      // Use absolute ascent (Android reports negative ascent); sanitize tiny/NaN values
      var ascent = abs(fm.ascent)
      var descent = fm.descent
      val EPS = 1e-6f
      if (ascent.isNaN() || ascent < EPS) {
        ascent = 14f
      }
      if (descent.isNaN() || descent < 0f || descent < EPS) {
        descent = 4f
      }

      // Android doesn't directly expose x-height or cap-height
      // We approximate them based on the font
      val xHeight = getXHeight(paint, xBounds) ?: (ascent * 0.5f)
      val capHeight = getCapHeight(paint, capBounds) ?: (ascent * 0.7f)
      val values = floatArrayOf(ascent, descent, fm.leading, xHeight, capHeight)
      if (fontMetricsCache.size >= 64) fontMetricsCache.clear()
      fontMetricsCache[key] = values
      return values
    }

    /**
     * Get x-height by measuring lowercase 'x'
     */
    internal fun getXHeight(paint: Paint, xBounds: android.graphics.Rect): Float? {
      paint.getTextBounds("x", 0, 1, xBounds)
      return if (xBounds.height() > 0) xBounds.height().toFloat() else null
    }

    /**
     * Get cap-height by measuring uppercase 'H'
     */
    internal fun getCapHeight(paint: Paint, capBounds: android.graphics.Rect): Float? {
      paint.getTextBounds("H", 0, 1, capBounds)
      return if (capBounds.height() > 0) capBounds.height().toFloat() else null
    }

    // width/height parameters come from the actual view bounds.  using
    // node.computedWidth/Height could be stale (zero during initial layout),
    // which would result in a 0×0 clip and prevent any background from
    // painting.  callers should supply the measured view dimensions.
    internal fun applyClip(
      canvas: Canvas,
      clip: BackgroundClip,
      style: Style,
      width: Float,
      height: Float
    ) {
      val node = style.node
      // fall back to computed dimensions only if the passed values are <= 0
      val w = if (width > 0f) width else node.computedWidth
      val h = if (height > 0f) height else node.computedHeight

      val borderLeft = node.computedBorderLeft
      val borderTop = node.computedBorderTop
      val borderRight = node.computedBorderRight
      val borderBottom = node.computedBorderBottom

      val paddingLeft = node.computedPaddingLeft
      val paddingTop = node.computedPaddingTop
      val paddingRight = node.computedPaddingRight
      val paddingBottom = node.computedPaddingBottom

      when (clip) {
        // Text-clipped layers paint through the glyphs (TextView); elsewhere as border-box.
        BackgroundClip.BORDER_BOX, BackgroundClip.TEXT -> {
          // Border box = full view bounds
          val p = style.mBorderRenderer.getOuterClipPath(w, h)
          canvas.clipPath(p)
        }

        BackgroundClip.PADDING_BOX -> {
          // Padding box = inset by border widths
          val p = style.mBorderRenderer.getClipPath(w, h)
          canvas.clipPath(p)
        }

        BackgroundClip.CONTENT_BOX -> {
          // Content box = inset by border + padding
          canvas.clipRect(
            borderLeft + paddingLeft,
            borderTop + paddingTop,
            w - borderRight - paddingRight,
            h - borderBottom - paddingBottom
          )
        }
      }
    }

    internal fun applyOverflowClip(
      style: Style,
      canvas: Canvas,
      node: Node,
      widthOverride: Float = node.computedWidth,
      heightOverride: Float = node.computedHeight,
      includeBorderRadius: Boolean = false
    ) {
      val overflowX = style.values.get(StyleKeys.OVERFLOW_X)
      val overflowY = style.values.get(StyleKeys.OVERFLOW_Y)

      // Nothing to do if both axes are visible
      if (overflowX == Overflow.Visible.value && overflowY == Overflow.Visible.value) return

      val width = if (widthOverride > 0f) widthOverride else node.computedWidth
      val height = if (heightOverride > 0f) heightOverride else node.computedHeight

      // Clip to the padding box, per the CSS overflow spec:
      // Hidden(1), Scroll(2), Clip(3) → always clip
      // Auto(4) → clip only when content overflows
      // Visible(0) → never clip
      val clipX = when (overflowX.toInt()) {
        1, 2, 3 -> true
        4 -> style.node.overflowWidth > width
        else -> false
      }

      val clipY = when (overflowY.toInt()) {
        1, 2, 3 -> true
        4 -> style.node.overflowHeight > height
        else -> false
      }

      if (!clipX && !clipY) return

      val scroll = node.view as? Scroll

      // For Scroll views the canvas has already been translated by
      // -scrollX/-scrollY (Android applies the scroll offset in
      // View.draw(Canvas, ViewGroup, long) before dispatchDraw is called).
      // Offset the clip rect so it tracks the scrolled viewport.
      val scrollOX = scroll?.scrollX?.toFloat() ?: 0f
      val scrollOY = scroll?.scrollY?.toFloat() ?: 0f

      val clipLeft = (if (clipX) node.computedBorderLeft else 0f) + scrollOX
      val clipTop = (if (clipY) node.computedBorderTop else 0f) + scrollOY
      val clipRight = (if (clipX) width - node.computedBorderRight else width) + scrollOX
      val clipBottom = (if (clipY) height - node.computedBorderBottom else height) + scrollOY

      // Defensive guard: if computed clip rect is inverted or degenerate, skip clipping
      if (clipRight > clipLeft && clipBottom > clipTop) {
        if (includeBorderRadius) {
          style.mBorderRenderer.updateCache(width, height)
          if (style.mBorderRenderer.hasRadii()) {
            style.mBorderRenderer.clipToScrolledPaddingBox(canvas, width, height, scrollOX, scrollOY)
          }
        }
        canvas.clipRect(clipLeft, clipTop, clipRight, clipBottom)
      }

    }

    @CriticalNative
    @JvmStatic
    external fun nativeStyleSlot(
      mason: Long,
      node: Long,
    ): Int

    @CriticalNative
    @JvmStatic
    external fun nativePseudoStyleSlot(
      mason: Long,
      node: Long,
      flags: Int,
    ): Int

    @CriticalNative
    @JvmStatic
    external fun nativePreparePseudoSlot(
      mason: Long,
      node: Long,
      flags: Int,
    ): Int

    @CriticalNative
    @JvmStatic
    external fun nativePrepareStyleSlot(
      mason: Long,
      node: Long,
    ): Int

    /** A calc slot's value and `*_CALC_LENGTH` against [basis]. */
    @CriticalNative
    @JvmStatic
    external fun nativeResolveCalc(value: Float, length: Float, basis: Float): Float

    @JvmStatic
    external fun nativeStyleChunk(
      mason: Long,
      chunk: Int,
    ): ByteBuffer?


    @JvmStatic
    external fun nativeSetBackground(mason: Long, node: Long, property: Int, value: String, out: ByteBuffer): Int

    @JvmStatic
    external fun nativeGetBackgroundCss(mason: Long, node: Long, property: Int): String?

    @JvmStatic
    external fun nativeParseImages(value: String, out: ByteBuffer): Int

    @JvmStatic
    external fun nativeParseMask(
      image: String?, size: String?, position: String?, repeat: String?,
      origin: String?, clip: String?, mode: String?, composite: String?, out: ByteBuffer,
    ): Int

    @JvmStatic
    external fun nativeParseClipPath(value: String, out: ByteBuffer): Int

    @JvmStatic
    external fun nativeParseNineSlice(
      source: String?, slice: String?, width: String?, outset: String?, repeat: String?, mode: String?, mask: Boolean,
      out: ByteBuffer,
    ): Int

    @JvmStatic
    external fun nativeParseNineSliceShorthand(value: String, mask: Boolean, out: ByteBuffer): Int

    @JvmStatic
    external fun nativeSplitNineSlice(value: String, mask: Boolean): String?

    @JvmStatic
    external fun nativeParseFilter(value: String, out: ByteBuffer): Int

    @JvmStatic
    external fun nativeParseShadows(value: String, text: Boolean, out: ByteBuffer): Int

    @JvmStatic
    external fun nativeParseTransform(value: String, out: ByteBuffer): Int

    /** `1 << 32 | argb`, `2 << 32` for `currentColor`, 0 when invalid. */
    @JvmStatic
    external fun nativeParseColor(value: String): Long

    @JvmStatic
    external fun nativeApplyStyle(
      buffer: ByteBuffer, property: Int, value: String, em: Float, rem: Float,
      viewportWidth: Float, viewportHeight: Float, scale: Float, currentArgb: Int
    ): Boolean

    @JvmStatic
    external fun nativeApplyDeclarations(
      buffer: ByteBuffer, block: String, em: Float, rem: Float,
      viewportWidth: Float, viewportHeight: Float, scale: Float, currentArgb: Int, state: LongArray
    ): String?

    private const val UNIT_SEPARATOR = '\u001f'
    private const val RECORD_SEPARATOR = '\u001e'

    private val BORDER_STATES = arrayOf(StateKeys.BORDER, StateKeys.BORDER_STYLE, StateKeys.BORDER_COLOR)
    private val DECORATION_STATES = arrayOf(
      StateKeys.DECORATION_LINE, StateKeys.DECORATION_STYLE, StateKeys.DECORATION_COLOR, StateKeys.DECORATION_THICKNESS
    )

    @JvmStatic
    external fun nativeNonBufferData(
      mason: Long,
      node: Long,
      flags: Int,
      gridAutoRows: String?,
      gridAutoColumns: String?,
      gridColumn: String?,
      gridColumnStart: String?,
      gridColumnEnd: String?,
      gridRow: String?,
      gridRowStart: String?,
      gridRowEnd: String?,
      gridTemplateRows: String?,
      gridTemplateColumns: String?,
      gridArea: String?,
      gridTemplateAreas: String?,
    )


    @JvmStatic
    external fun nativeGetGridArea(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridTemplateAreas(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridAutoRows(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridAutoColumns(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridColumn(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridColumnStart(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridColumnEnd(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridRow(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridRowStart(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridRowEnd(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridTemplateRows(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeGetGridTemplateColumns(
      mason: Long, node: Long
    ): String?

    @JvmStatic
    external fun nativeUpdateWithValues(
      mason: Long,
      node: Long,
      display: Byte,
      position: Byte,
      direction: Byte,
      flexDirection: Byte,
      flexWrap: Byte,
      overflow: Byte,
      alignItems: Byte,
      alignSelf: Byte,
      alignContent: Byte,
      justifyItems: Byte,
      justifySelf: Byte,
      justifyContent: Byte,

      insetLeftType: Byte,
      insetLeftValue: Float,
      insetRightType: Byte,
      insetRightValue: Float,
      insetTopType: Byte,
      insetTopValue: Float,
      insetBottomType: Byte,
      insetBottomValue: Float,

      marginLeftType: Byte,
      marginLeftValue: Float,
      marginRightType: Byte,
      marginRightValue: Float,
      marginTopType: Byte,
      marginTopValue: Float,
      marginBottomType: Byte,
      marginBottomValue: Float,

      paddingLeftType: Byte,
      paddingLeftValue: Float,
      paddingRightType: Byte,
      paddingRightValue: Float,
      paddingTopType: Byte,
      paddingTopValue: Float,
      paddingBottomType: Byte,
      paddingBottomValue: Float,

      borderLeftType: Byte,
      borderLeftValue: Float,
      borderRightType: Byte,
      borderRightValue: Float,
      borderTopType: Byte,
      borderTopValue: Float,
      borderBottomType: Byte,
      borderBottomValue: Float,

      flexGrow: Float,
      flexShrink: Float,

      flexBasisType: Byte,
      flexBasisValue: Float,

      widthType: Byte,
      widthValue: Float,
      heightType: Byte,
      heightValue: Float,

      minWidthType: Byte,
      minWidthValue: Float,
      minHeightType: Byte,
      minHeightValue: Float,

      maxWidthType: Byte,
      maxWidthValue: Float,
      maxHeightType: Byte,
      maxHeightValue: Float,

      gapRowType: Byte,
      gapRowValue: Float,
      gapColumnType: Byte,
      gapColumnValue: Float,

      aspectRatio: Float,

      gridAutoRows: String?,
      gridAutoColumns: String?,
      gridAutoFlow: Byte,
      gridColumn: String?,
      gridColumnStart: String?,
      gridColumnEnd: String?,
      gridRow: String?,
      gridRowStart: String?,
      gridRowEnd: String?,
      gridTemplateRows: String?,
      gridTemplateColumns: String?,
      overflowX: Byte,
      overflowY: Byte,
      scrollbarWidth: Float,
      textAlign: Byte,
      boxSizing: Byte,
      gridArea: String?,
      gridTemplateAreas: String?,
    )
  }
}

private const val MEMO_WRITING_MODE = 1
private const val MEMO_UNICODE_BIDI = 2
private const val MEMO_HYPHENS = 4
private const val MEMO_TEXT_ALIGN = 8
private const val MEMO_TEXT_INDENT = 16
private const val MEMO_LINE_CLAMP = 32
private const val MEMO_TEXT_ORIENTATION = 64
private const val MEMO_TEXT_COMBINE = 128
private const val MEMO_TEXT_SPACING_TRIM = 256
private const val MEMO_DIRECTION = 512

// Logical side groups: their state key, ORDER offset and logical slot count (see StyleKeys.LOGICAL_SEQ).
private val INLINE_BOX_STATES = StateKeys.MARGIN or StateKeys.PADDING or StateKeys.BORDER or StateKeys.SIZE

private val LOGICAL_GROUP_KEYS = arrayOf(
  StateKeys.MARGIN, StateKeys.PADDING, StateKeys.INSET, StateKeys.SIZE or StateKeys.MIN_SIZE or StateKeys.MAX_SIZE,
)
private val LOGICAL_GROUP_ORDERS = intArrayOf(StyleKeys.MARGIN_ORDER, StyleKeys.PADDING_ORDER, StyleKeys.INSET_ORDER, StyleKeys.SIZE_ORDER)
private val LOGICAL_GROUP_HALVES = intArrayOf(4, 4, 4, 6)
private val LOGICAL_STATE_KEYS = LOGICAL_GROUP_KEYS.reduce { a, b -> a or b }
