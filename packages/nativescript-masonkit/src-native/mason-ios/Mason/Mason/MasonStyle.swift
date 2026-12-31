//
//  MasonStyle.swift
//  Mason
//
//  Created by Osei Fortune on 28/11/2022.
//

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import QuartzCore
import FontManager

private func getDimension(_ value: Float,_ type: Int) -> MasonDimension? {
  return MasonDimension.fromValueType(value, type)
}

private func getLengthPercentageAuto(_ value: Float,_ type: Int) -> MasonLengthPercentageAuto? {
  switch (type) {
  case 0: return .Auto
  case 1: return .Points(value)
  case 2: return .Percent(value)
  default:
    return nil
  }
}

private func getLengthPercentage(_ value: Float,_ type: Int) -> MasonLengthPercentage? {
  switch (type) {
  case 0: return .Points(value)
  case 1: return .Percent(value)
  default:
    return nil
  }
}


public struct StyleKeys {
  // <style-keys:offsets> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  public static let STYLE_BUFFER_SIZE = 920

  public static let CALC_TYPE: Int8 = 10 // calc() mixing % with a length: VALUE is the percent (a fraction), *_CALC_LENGTH the length
  public static let DISPLAY_MODE_CONTENTS: Int8 = 4 // display: contents
  public static let TABLE_PART_TABLE: Int8 = 1
  public static let TABLE_PART_HEADER_GROUP: Int8 = 2
  public static let TABLE_PART_ROW_GROUP: Int8 = 3
  public static let TABLE_PART_FOOTER_GROUP: Int8 = 4
  public static let TABLE_PART_ROW: Int8 = 5
  public static let TABLE_PART_CELL: Int8 = 6
  public static let TABLE_PART_CAPTION: Int8 = 7
  public static let TABLE_PART_COLUMN: Int8 = 8
  public static let TABLE_PART_COLUMN_GROUP: Int8 = 9
  public static let TABLE_COLLAPSE: Int8 = 1 // border-collapse: collapse
  public static let TABLE_CAPTION_BOTTOM: Int8 = 2 // caption-side: bottom
  public static let TABLE_FIXED: Int8 = 4 // table-layout: fixed
  public static let TABLE_CELLS_MIDDLE: Int8 = 8 // cells without a vertical-align are centred, as in an HTML table
  public static let OUTLINE_STYLE_AUTO: Int8 = 1
  public static let OUTLINE_STYLE_NONE: Int8 = 10 // written by the author; 0 is unset and keeps the focus ring
  public static let SCROLL_SNAP_X: Int8 = 1
  public static let SCROLL_SNAP_Y: Int8 = 2
  public static let SCROLL_SNAP_BOTH: Int8 = 3
  public static let SCROLL_SNAP_BLOCK: Int8 = 4
  public static let SCROLL_SNAP_INLINE: Int8 = 5
  public static let SCROLL_SNAP_MANDATORY: Int8 = 16
  public static let STACKING_Z_INDEX: Int8 = 1 // a z-index other than auto
  public static let STACKING_ISOLATE: Int8 = 2 // isolation: isolate
  public static let CONTAIN_INLINE_SIZE: Int8 = 1 // its content doesn't set its width
  public static let CONTAIN_BLOCK_SIZE: Int8 = 2 // nor its height
  public static let SPACE_PRESERVE: Int8 = 1 // transform-style: preserve-3d
  public static let SPACE_HIDDEN_BACK: Int8 = 2 // backface-visibility: hidden
  public static let SPACE_ORIGIN: Int8 = 4 // perspective-origin is set
  public static let SPACE_TRANSFORMED: Int8 = 8 // has a transform, set by the platform

  public static let DISPLAY = 0
  public static let POSITION = 1
  public static let DIRECTION = 2
  public static let FLEX_DIRECTION = 3
  public static let FLEX_WRAP = 4
  public static let OVERFLOW_X = 5
  public static let OVERFLOW_Y = 6

  public static let ALIGN_ITEMS = 7
  public static let ALIGN_SELF = 8
  public static let ALIGN_CONTENT = 9

  public static let JUSTIFY_ITEMS = 10
  public static let JUSTIFY_SELF = 11
  public static let JUSTIFY_CONTENT = 12

  // Each box side group: four types, then four values.
  public static let INSET_LEFT_TYPE = 13
  public static let INSET_RIGHT_TYPE = 14
  public static let INSET_TOP_TYPE = 15
  public static let INSET_BOTTOM_TYPE = 16
  public static let INSET_LEFT_VALUE = 17 // f32 (17-20)
  public static let INSET_RIGHT_VALUE = 21 // f32 (21-24)
  public static let INSET_TOP_VALUE = 25 // f32 (25-28)
  public static let INSET_BOTTOM_VALUE = 29 // f32 (29-32)

  public static let MARGIN_LEFT_TYPE = 33
  public static let MARGIN_RIGHT_TYPE = 34
  public static let MARGIN_TOP_TYPE = 35
  public static let MARGIN_BOTTOM_TYPE = 36
  public static let MARGIN_LEFT_VALUE = 37 // f32 (37-40)
  public static let MARGIN_RIGHT_VALUE = 41 // f32 (41-44)
  public static let MARGIN_TOP_VALUE = 45 // f32 (45-48)
  public static let MARGIN_BOTTOM_VALUE = 49 // f32 (49-52)

  public static let PADDING_LEFT_TYPE = 53
  public static let PADDING_RIGHT_TYPE = 54
  public static let PADDING_TOP_TYPE = 55
  public static let PADDING_BOTTOM_TYPE = 56
  public static let PADDING_LEFT_VALUE = 57 // f32 (57-60)
  public static let PADDING_RIGHT_VALUE = 61 // f32 (61-64)
  public static let PADDING_TOP_VALUE = 65 // f32 (65-68)
  public static let PADDING_BOTTOM_VALUE = 69 // f32 (69-72)

  public static let BORDER_LEFT_TYPE = 73
  public static let BORDER_RIGHT_TYPE = 74
  public static let BORDER_TOP_TYPE = 75
  public static let BORDER_BOTTOM_TYPE = 76
  public static let BORDER_LEFT_VALUE = 77 // f32 (77-80)
  public static let BORDER_RIGHT_VALUE = 81 // f32 (81-84)
  public static let BORDER_TOP_VALUE = 85 // f32 (85-88)
  public static let BORDER_BOTTOM_VALUE = 89 // f32 (89-92)

  public static let FLEX_GROW = 93 // f32 (93-96)
  public static let FLEX_SHRINK = 97 // f32 (97-100)

  public static let FLEX_BASIS_TYPE = 101
  public static let FLEX_BASIS_VALUE = 102 // f32 (102-105)

  public static let WIDTH_TYPE = 106
  public static let HEIGHT_TYPE = 107
  public static let WIDTH_VALUE = 108 // f32 (108-111)
  public static let HEIGHT_VALUE = 112 // f32 (112-115)

  public static let MIN_WIDTH_TYPE = 116
  public static let MIN_HEIGHT_TYPE = 117
  public static let MIN_WIDTH_VALUE = 118 // f32 (118-121)
  public static let MIN_HEIGHT_VALUE = 122 // f32 (122-125)

  public static let MAX_WIDTH_TYPE = 126
  public static let MAX_HEIGHT_TYPE = 127
  public static let MAX_WIDTH_VALUE = 128 // f32 (128-131)
  public static let MAX_HEIGHT_VALUE = 132 // f32 (132-135)

  public static let GAP_ROW_TYPE = 136
  public static let GAP_COLUMN_TYPE = 137
  public static let GAP_ROW_VALUE = 138 // f32 (138-141)
  public static let GAP_COLUMN_VALUE = 142 // f32 (142-145)

  public static let ASPECT_RATIO = 146 // f32 (146-149)
  public static let GRID_AUTO_FLOW = 150
  public static let GRID_COLUMN_START_TYPE = 151
  public static let GRID_COLUMN_END_TYPE = 152
  public static let GRID_ROW_START_TYPE = 153
  public static let GRID_ROW_END_TYPE = 154
  public static let GRID_COLUMN_START_VALUE = 155 // f32 (155-158)
  public static let GRID_COLUMN_END_VALUE = 159 // f32 (159-162)
  public static let GRID_ROW_START_VALUE = 163 // f32 (163-166)
  public static let GRID_ROW_END_VALUE = 167 // f32 (167-170)
  public static let SCROLLBAR_WIDTH = 171 // f32 (171-174)
  public static let ALIGN = 175
  public static let BOX_SIZING = 176
  public static let OVERFLOW = 177
  public static let TABLE_PART = 178 // TABLE_PART_*, with a display of block
  public static let ITEM_IS_REPLACED = 179
  public static let DISPLAY_MODE = 180
  public static let FORCE_INLINE = 181
  public static let MIN_CONTENT_WIDTH = 182 // f32 (182-185)
  public static let MIN_CONTENT_HEIGHT = 186 // f32 (186-189)
  public static let MAX_CONTENT_WIDTH = 190 // f32 (190-193)
  public static let MAX_CONTENT_HEIGHT = 194 // f32 (194-197)

  public static let BORDER_LEFT_STYLE = 198
  public static let BORDER_RIGHT_STYLE = 199
  public static let BORDER_TOP_STYLE = 200
  public static let BORDER_BOTTOM_STYLE = 201

  public static let BORDER_LEFT_COLOR = 202 // u32 (202-205)
  public static let BORDER_RIGHT_COLOR = 206 // u32 (206-209)
  public static let BORDER_TOP_COLOR = 210 // u32 (210-213)
  public static let BORDER_BOTTOM_COLOR = 214 // u32 (214-217)

  // Elliptical radii: eight types, eight values, then four squircle exponents.
  public static let BORDER_RADIUS_TOP_LEFT_X_TYPE = 218
  public static let BORDER_RADIUS_TOP_LEFT_Y_TYPE = 219
  public static let BORDER_RADIUS_TOP_RIGHT_X_TYPE = 220
  public static let BORDER_RADIUS_TOP_RIGHT_Y_TYPE = 221
  public static let BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE = 222
  public static let BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE = 223
  public static let BORDER_RADIUS_BOTTOM_LEFT_X_TYPE = 224
  public static let BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE = 225
  public static let BORDER_RADIUS_TOP_LEFT_X_VALUE = 226 // f32 (226-229)
  public static let BORDER_RADIUS_TOP_LEFT_Y_VALUE = 230 // f32 (230-233)
  public static let BORDER_RADIUS_TOP_RIGHT_X_VALUE = 234 // f32 (234-237)
  public static let BORDER_RADIUS_TOP_RIGHT_Y_VALUE = 238 // f32 (238-241)
  public static let BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE = 242 // f32 (242-245)
  public static let BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE = 246 // f32 (246-249)
  public static let BORDER_RADIUS_BOTTOM_LEFT_X_VALUE = 250 // f32 (250-253)
  public static let BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE = 254 // f32 (254-257)
  public static let BORDER_RADIUS_TOP_LEFT_EXPONENT = 258 // f32 (258-261)
  public static let BORDER_RADIUS_TOP_RIGHT_EXPONENT = 262 // f32 (262-265)
  public static let BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT = 266 // f32 (266-269)
  public static let BORDER_RADIUS_BOTTOM_LEFT_EXPONENT = 270 // f32 (270-273)

  public static let FLOAT = 274
  public static let CLEAR = 275
  public static let OBJECT_FIT = 276

  public static let FONT_METRICS_ASCENT_OFFSET = 277 // f32 (277-280)
  public static let FONT_METRICS_DESCENT_OFFSET = 281 // f32 (281-284)
  public static let FONT_METRICS_X_HEIGHT_OFFSET = 285 // f32 (285-288)
  public static let FONT_METRICS_LEADING_OFFSET = 289 // f32 (289-292)
  public static let FONT_METRICS_CAP_HEIGHT_OFFSET = 293 // f32 (293-296)
  public static let VERTICAL_ALIGN_OFFSET_OFFSET = 297 // f32 (297-300)
  public static let VERTICAL_ALIGN_IS_PERCENT_OFFSET = 301
  public static let VERTICAL_ALIGN_ENUM_OFFSET = 302
  public static let VERTICAL_ALIGN_SET = 303 // written by the author
  public static let FIRST_BASELINE_OFFSET = 306 // f32 (306-309)
  public static let Z_INDEX = 310 // i32 (310-313)
  public static let ITEM_IS_LIST = 314
  public static let ITEM_IS_LIST_ITEM = 315
  public static let LIST_STYLE_POSITION = 316
  public static let LIST_STYLE_TYPE = 317
  public static let LIST_STYLE_POSITION_STATE = 318
  public static let LIST_STYLE_TYPE_STATE = 319
  public static let REF_COUNT = 320 // u32 (320-323), copy-on-write share count

  // Inherited text fields. A *_STATE byte is nonzero once the node sets the field.
  public static let FONT_COLOR = 324 // u32 (324-327)
  public static let FONT_COLOR_STATE = 328
  public static let FONT_SIZE = 329 // f32 (329-332)
  public static let FONT_SIZE_TYPE = 333
  public static let FONT_SIZE_STATE = 334
  public static let FONT_WEIGHT = 335 // i32 (335-338)
  public static let FONT_WEIGHT_STATE = 339
  public static let FONT_STYLE_SLANT = 340 // i32 (340-343)
  public static let FONT_STYLE_TYPE = 344
  public static let FONT_STYLE_STATE = 345
  public static let FONT_FAMILY_STATE = 346
  public static let FONT_RESOLVED_DIRTY = 347
  public static let BACKGROUND_COLOR = 348 // u32 (348-351)
  public static let BACKGROUND_COLOR_STATE = 352
  public static let BACKGROUND_COLOR_TYPE = 353
  public static let DECORATION_LINE = 354
  public static let DECORATION_LINE_STATE = 355
  public static let DECORATION_COLOR = 356 // u32 (356-359)
  public static let DECORATION_COLOR_STATE = 360
  public static let DECORATION_STYLE = 361
  public static let DECORATION_STYLE_STATE = 362
  public static let LETTER_SPACING = 363 // f32 (363-366)
  public static let LETTER_SPACING_STATE = 367
  public static let TEXT_WRAP = 368
  public static let TEXT_WRAP_STATE = 369
  public static let WHITE_SPACE = 370
  public static let WHITE_SPACE_STATE = 371
  public static let TEXT_TRANSFORM = 372
  public static let TEXT_TRANSFORM_STATE = 373
  public static let TEXT_ALIGN = 374
  public static let TEXT_ALIGN_STATE = 375
  public static let TEXT_JUSTIFY = 376
  public static let TEXT_JUSTIFY_STATE = 377
  public static let TEXT_INDENT = 378 // f32 (378-381)
  public static let TEXT_INDENT_TYPE = 382 // 0 px, 1 %
  public static let TEXT_INDENT_STATE = 383
  public static let LINE_HEIGHT = 384 // f32 (384-387)
  public static let LINE_HEIGHT_STATE = 388
  public static let LINE_HEIGHT_TYPE = 389
  public static let DECORATION_THICKNESS = 390 // f32 (390-393)
  public static let DECORATION_THICKNESS_STATE = 394
  public static let TEXT_SHADOW_STATE = 395
  public static let TEXT_OVERFLOW = 396
  public static let TEXT_OVERFLOW_STATE = 397

  // Which StateKeys a pseudo-class buffer sets explicitly (same bit layout).
  public static let PSEUDO_SET_MASK_LOW = 398 // i64 (398-405)
  public static let PSEUDO_SET_MASK_HIGH = 406 // i64 (406-413)

  public static let GRID_LANES_DIRECTION = 414 // 0 normal, 1 row, 2 column
  public static let FIT_TOLERANCE_TYPE = 415 // 0 normal (1em), 1 length, 2 percent, 3 infinite
  public static let STACKING = 416 // STACKING_* bits
  public static let CONTAIN = 417 // CONTAIN_* bits
  public static let MIX_BLEND_MODE = 418 // index into the CSS blend mode list
  public static let FONT_VARIANT_NUMERIC = 419 // bitmask
  public static let FONT_VARIANT_NUMERIC_STATE = 420

  // Up to six inline transform ops, or a full matrix.
  public static let TRANSFORM_COUNT = 422 // number of inline ops (0-6)
  public static let TRANSFORM_FLAGS = 423 // bit 0 HAS_MATRIX, bit 1 IS_3D
  public static let TRANSFORM_OP_0 = 424 // bytes(12) (424-435), type(u8) + pad(3) + a(f32) + b(f32)
  public static let TRANSFORM_OP_1 = 436 // bytes(12) (436-447)
  public static let TRANSFORM_OP_2 = 448 // bytes(12) (448-459)
  public static let TRANSFORM_OP_3 = 460 // bytes(12) (460-471)
  public static let TRANSFORM_OP_4 = 472 // bytes(12) (472-483)
  public static let TRANSFORM_OP_5 = 484 // bytes(12) (484-495)
  public static let TRANSFORM_MATRIX = 496 // bytes(64) (496-559), 16 x f32, 4x4 column-major

  public static let OBJECT_POSITION_X_TYPE = 560 // 0 px, 1 %, 2 keyword
  public static let OBJECT_POSITION_Y_TYPE = 561
  public static let OBJECT_POSITION_X_VALUE = 562 // f32 (562-565)
  public static let OBJECT_POSITION_Y_VALUE = 566 // f32 (566-569)
  public static let OBJECT_POSITION_STATE = 570
  public static let WRITING_MODE = 571
  public static let WRITING_MODE_STATE = 572
  public static let UNICODE_BIDI = 573
  public static let UNICODE_BIDI_STATE = 574
  public static let HYPHENS = 575
  public static let HYPHENS_STATE = 576
  public static let CARET_COLOR = 577 // u32 (577-580)
  public static let CARET_COLOR_STATE = 581
  public static let WORD_SPACING = 582 // f32 (582-585)
  public static let WORD_SPACING_TYPE = 586 // 0 px, 1 %, 2 normal
  public static let WORD_SPACING_STATE = 587
  public static let FONT_STRETCH = 588 // i32 (588-591), percentage x 100
  public static let FONT_STRETCH_STATE = 592
  public static let LINE_CLAMP = 593 // i32 (593-596), max lines, 0 none
  public static let LINE_CLAMP_STATE = 597
  public static let TRANSFORM_ORIGIN_X_TYPE = 598 // 0 px, 1 %
  public static let TRANSFORM_ORIGIN_Y_TYPE = 599
  public static let TRANSFORM_ORIGIN_X_VALUE = 600 // f32 (600-603)
  public static let TRANSFORM_ORIGIN_Y_VALUE = 604 // f32 (604-607)
  public static let TRANSFORM_ORIGIN_STATE = 608
  public static let TEXT_ORIENTATION = 609 // 0 mixed, 1 upright, 2 sideways
  public static let TEXT_ORIENTATION_STATE = 610

  // CSS logical properties, mapped onto physical sides by the box's writing mode and direction.
  // A group's ORDER bytes are its physical slots (top, right, bottom, left; sizes: width, height,
  // min-width, min-height, max-width, max-height) then its logical ones in the order below: 0
  // never written, else the write's LOGICAL_SEQ stamp. A logical value applies to the side it
  // maps to when it was written after that side's physical one. Types are the physical group's.
  public static let LOGICAL_SEQ = 611
  public static let MARGIN_ORDER = 612 // bytes(8) (612-619)
  public static let MARGIN_BLOCK_START_TYPE = 620
  public static let MARGIN_INLINE_END_TYPE = 621
  public static let MARGIN_BLOCK_END_TYPE = 622
  public static let MARGIN_INLINE_START_TYPE = 623
  public static let MARGIN_BLOCK_START_VALUE = 624 // f32 (624-627)
  public static let MARGIN_INLINE_END_VALUE = 628 // f32 (628-631)
  public static let MARGIN_BLOCK_END_VALUE = 632 // f32 (632-635)
  public static let MARGIN_INLINE_START_VALUE = 636 // f32 (636-639)
  public static let PADDING_ORDER = 640 // bytes(8) (640-647)
  public static let PADDING_BLOCK_START_TYPE = 648
  public static let PADDING_INLINE_END_TYPE = 649
  public static let PADDING_BLOCK_END_TYPE = 650
  public static let PADDING_INLINE_START_TYPE = 651
  public static let PADDING_BLOCK_START_VALUE = 652 // f32 (652-655)
  public static let PADDING_INLINE_END_VALUE = 656 // f32 (656-659)
  public static let PADDING_BLOCK_END_VALUE = 660 // f32 (660-663)
  public static let PADDING_INLINE_START_VALUE = 664 // f32 (664-667)
  public static let INSET_ORDER = 668 // bytes(8) (668-675)
  public static let INSET_BLOCK_START_TYPE = 676
  public static let INSET_INLINE_END_TYPE = 677
  public static let INSET_BLOCK_END_TYPE = 678
  public static let INSET_INLINE_START_TYPE = 679
  public static let INSET_BLOCK_START_VALUE = 680 // f32 (680-683)
  public static let INSET_INLINE_END_VALUE = 684 // f32 (684-687)
  public static let INSET_BLOCK_END_VALUE = 688 // f32 (688-691)
  public static let INSET_INLINE_START_VALUE = 692 // f32 (692-695)
  public static let SIZE_ORDER = 696 // bytes(12) (696-707)
  public static let INLINE_SIZE_TYPE = 708
  public static let BLOCK_SIZE_TYPE = 709
  public static let MIN_INLINE_SIZE_TYPE = 710
  public static let MIN_BLOCK_SIZE_TYPE = 711
  public static let MAX_INLINE_SIZE_TYPE = 712
  public static let MAX_BLOCK_SIZE_TYPE = 713
  public static let INLINE_SIZE_VALUE = 714 // f32 (714-717)
  public static let BLOCK_SIZE_VALUE = 718 // f32 (718-721)
  public static let MIN_INLINE_SIZE_VALUE = 722 // f32 (722-725)
  public static let MIN_BLOCK_SIZE_VALUE = 726 // f32 (726-729)
  public static let MAX_INLINE_SIZE_VALUE = 730 // f32 (730-733)
  public static let MAX_BLOCK_SIZE_VALUE = 734 // f32 (734-737)
  public static let TEXT_COMBINE_UPRIGHT = 738 // 0 none, 1 all, 2-4 digits (that many)
  public static let TEXT_COMBINE_UPRIGHT_STATE = 739
  public static let TEXT_SPACING_TRIM = 740 // 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto
  public static let TEXT_SPACING_TRIM_STATE = 741
  public static let VISIBILITY = 742 // 0 visible, 1 hidden, 2 collapse

  // calc() mixing % with a length: the slot's type is CALC_TYPE, its VALUE the percent as a
  // fraction and this the length.
  public static let INSET_LEFT_CALC_LENGTH = 744 // f32 (744-747)
  public static let INSET_RIGHT_CALC_LENGTH = 748 // f32 (748-751)
  public static let INSET_TOP_CALC_LENGTH = 752 // f32 (752-755)
  public static let INSET_BOTTOM_CALC_LENGTH = 756 // f32 (756-759)
  public static let MARGIN_LEFT_CALC_LENGTH = 760 // f32 (760-763)
  public static let MARGIN_RIGHT_CALC_LENGTH = 764 // f32 (764-767)
  public static let MARGIN_TOP_CALC_LENGTH = 768 // f32 (768-771)
  public static let MARGIN_BOTTOM_CALC_LENGTH = 772 // f32 (772-775)
  public static let PADDING_LEFT_CALC_LENGTH = 776 // f32 (776-779)
  public static let PADDING_RIGHT_CALC_LENGTH = 780 // f32 (780-783)
  public static let PADDING_TOP_CALC_LENGTH = 784 // f32 (784-787)
  public static let PADDING_BOTTOM_CALC_LENGTH = 788 // f32 (788-791)
  public static let FLEX_BASIS_CALC_LENGTH = 792 // f32 (792-795)
  public static let WIDTH_CALC_LENGTH = 796 // f32 (796-799)
  public static let HEIGHT_CALC_LENGTH = 800 // f32 (800-803)
  public static let MIN_WIDTH_CALC_LENGTH = 804 // f32 (804-807)
  public static let MIN_HEIGHT_CALC_LENGTH = 808 // f32 (808-811)
  public static let MAX_WIDTH_CALC_LENGTH = 812 // f32 (812-815)
  public static let MAX_HEIGHT_CALC_LENGTH = 816 // f32 (816-819)
  public static let GAP_ROW_CALC_LENGTH = 820 // f32 (820-823)
  public static let GAP_COLUMN_CALC_LENGTH = 824 // f32 (824-827)
  public static let FIT_TOLERANCE_VALUE = 828 // f32 (828-831)
  public static let ORDER = 832 // i32 (832-835)
  public static let OUTLINE_WIDTH = 836 // f32 (836-839)
  public static let OUTLINE_COLOR = 840 // u32 (840-843), the unset color follows the text
  public static let OUTLINE_OFFSET = 844 // f32 (844-847)
  public static let OUTLINE_STYLE = 848 // as BORDER_*_STYLE and OUTLINE_STYLE_*
  public static let SCROLL_SNAP_TYPE = 849 // SCROLL_SNAP_* axis codes, | SCROLL_SNAP_MANDATORY
  public static let SCROLL_SNAP_ALIGN = 850 // block in bits 0-1, inline in 2-3 (0 none, 1 start, 2 center, 3 end), 0x10 scroll-snap-stop: always
  public static let SCROLL_PADDING_PERCENT = 851 // bit per side (top, right, bottom, left): its value is a fraction
  public static let SCROLL_PADDING_TOP = 852 // f32 (852-855)
  public static let SCROLL_PADDING_RIGHT = 856 // f32 (856-859)
  public static let SCROLL_PADDING_BOTTOM = 860 // f32 (860-863)
  public static let SCROLL_PADDING_LEFT = 864 // f32 (864-867)
  public static let SCROLL_MARGIN_TOP = 868 // f32 (868-871)
  public static let SCROLL_MARGIN_RIGHT = 872 // f32 (872-875)
  public static let SCROLL_MARGIN_BOTTOM = 876 // f32 (876-879)
  public static let SCROLL_MARGIN_LEFT = 880 // f32 (880-883)
  public static let TABLE_FLAGS = 884 // TABLE_* bits
  public static let COL_SPAN = 885 // 0 is 1
  public static let ROW_SPAN = 886 // 0 is 1, 255 to the end of the row group
  public static let BORDER_SPACING_X = 887 // f32 (887-890)
  public static let BORDER_SPACING_Y = 891 // f32 (891-894)

  public static let SPACE_3D = 895 // SPACE_* bits
  public static let PERSPECTIVE = 896 // f32 (896-899), 0 none
  public static let PERSPECTIVE_ORIGIN_X_TYPE = 900 // as TRANSFORM_ORIGIN, when SPACE_ORIGIN is set
  public static let PERSPECTIVE_ORIGIN_Y_TYPE = 901
  public static let PERSPECTIVE_ORIGIN_X_VALUE = 902 // f32 (902-905)
  public static let PERSPECTIVE_ORIGIN_Y_VALUE = 906 // f32 (906-909)
  public static let TRANSFORM_ORIGIN_Z = 910 // f32 (910-913)
  // </style-keys:offsets>
  public static let TRANSFORM_OP_SIZE = 12
  public static let MAX_INLINE_TRANSFORM_OPS = 6
  public static let TRANSFORM_FLAG_HAS_MATRIX: UInt8 = 0x01
  public static let TRANSFORM_FLAG_IS_3D: UInt8 = 0x02
  /// An inline op holds a percentage, resolved against the border box when applied.
  public static let TRANSFORM_FLAG_HAS_PERCENT: UInt8 = 0x04
  /// Per-op byte 1: which of `a` / `b` are percentages.
  public static let TRANSFORM_OP_A_PERCENT: UInt8 = 0x01
  public static let TRANSFORM_OP_B_PERCENT: UInt8 = 0x02
}

@objc public enum TransformOpType: UInt8 {
  case none = 0
  case translate = 1
  case translateX = 2
  case translateY = 3
  case scale = 4
  case scaleX = 5
  case scaleY = 6
  case rotate = 7
  case skewX = 8
  case skewY = 9
}


public struct StateKeys: Equatable {
  public let low: UInt64
  public let high: UInt64
  
  public init(low: UInt64, high: UInt64){
    self.low = low
    self.high = high
  }
  
  public init(_ value: UInt64) {
    if(value < 64){
      self.low = 1 << value
      self.high = 0
    }else {
      self.low = 0
      self.high = 1 << (value - 64)
    }
  }
  
  public func contains(_ other: StateKeys) -> Bool {
      return (low & other.low) != 0 ||
             (high & other.high) != 0
  }
  
  public func union(_ other: StateKeys) -> StateKeys {
    return StateKeys(low: self.low | other.low, high: self.high | other.high)
  }
  
  public static let none = StateKeys(low: 0, high: 0)
  // <style-keys:state> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  public static let display = StateKeys(0)
  public static let position = StateKeys(1)
  public static let direction = StateKeys(2)
  public static let flexDirection = StateKeys(3)
  public static let flexWrap = StateKeys(4)
  public static let overflowX = StateKeys(5)
  public static let overflowY = StateKeys(6)
  public static let alignItems = StateKeys(7)
  public static let alignSelf = StateKeys(8)
  public static let alignContent = StateKeys(9)
  public static let justifyItems = StateKeys(10)
  public static let justifySelf = StateKeys(11)
  public static let justifyContent = StateKeys(12)
  public static let inset = StateKeys(13)
  public static let margin = StateKeys(14)
  public static let padding = StateKeys(15)
  public static let border = StateKeys(16)
  public static let flexGrow = StateKeys(17)
  public static let flexShrink = StateKeys(18)
  public static let flexBasis = StateKeys(19)
  public static let size = StateKeys(20)
  public static let minSize = StateKeys(21)
  public static let maxSize = StateKeys(22)
  public static let gap = StateKeys(23)
  public static let aspectRatio = StateKeys(24)
  public static let gridAutoFlow = StateKeys(25)
  public static let gridColumn = StateKeys(26)
  public static let gridRow = StateKeys(27)
  public static let scrollbarWidth = StateKeys(28)
  public static let align = StateKeys(29)
  public static let boxSizing = StateKeys(30)
  public static let overflow = StateKeys(31)
  public static let tablePart = StateKeys(32)
  public static let itemIsReplaced = StateKeys(33)
  public static let displayMode = StateKeys(34)
  public static let forceInline = StateKeys(35)
  public static let minContentWidth = StateKeys(36)
  public static let minContentHeight = StateKeys(37)
  public static let maxContentWidth = StateKeys(38)
  public static let maxContentHeight = StateKeys(39)
  public static let borderStyle = StateKeys(40)
  public static let borderRadius = StateKeys(41)
  public static let borderColor = StateKeys(42)
  public static let float = StateKeys(43)
  public static let clear = StateKeys(44)
  public static let objectFit = StateKeys(45)
  public static let zIndex = StateKeys(46)
  public static let listStylePosition = StateKeys(47)
  public static let listStyleType = StateKeys(48)
  public static let invalidateText = StateKeys(49) // Kotlin's INVALIDATE_TEXT is every bit
  public static let color = StateKeys(50)
  public static let decorationLine = StateKeys(51)
  public static let decorationColor = StateKeys(52)
  public static let textAlign = StateKeys(53)
  public static let textJustify = StateKeys(54)
  public static let backgroundColor = StateKeys(55)
  public static let fontSize = StateKeys(56)
  public static let textTransform = StateKeys(57)
  public static let fontStyle = StateKeys(58)
  public static let fontStyleSlant = StateKeys(59)
  public static let textWrap = StateKeys(60)
  public static let textOverflow = StateKeys(61)
  public static let decorationStyle = StateKeys(62)
  public static let whiteSpace = StateKeys(63)
  public static let fontWeight = StateKeys(64)
  public static let lineHeight = StateKeys(65)
  public static let verticalAlign = StateKeys(66)
  public static let decorationThinkness = StateKeys(67)
  public static let textShadow = StateKeys(68)
  public static let fontFamily = StateKeys(69)
  public static let letterSpacing = StateKeys(70)
  public static let fontVariantNumeric = StateKeys(71)
  public static let objectPosition = StateKeys(72)
  public static let writingMode = StateKeys(73)
  public static let unicodeBidi = StateKeys(74)
  public static let hyphens = StateKeys(75)
  public static let caretColor = StateKeys(76)
  public static let wordSpacing = StateKeys(77)
  public static let fontStretch = StateKeys(78)
  public static let textIndent = StateKeys(79)
  public static let lineClamp = StateKeys(80)
  public static let transformOrigin = StateKeys(81)
  public static let textOrientation = StateKeys(82)
  public static let textCombineUpright = StateKeys(83)
  public static let textSpacingTrim = StateKeys(84)
  public static let visibility = StateKeys(85)
  public static let gridLanesDirection = StateKeys(86)
  public static let fitTolerance = StateKeys(87)
  public static let order = StateKeys(88)
  public static let outline = StateKeys(89)
  public static let scrollSnap = StateKeys(90)
  public static let space3d = StateKeys(91)
  // </style-keys:state>

  /// Union of all text-relevant keys that may differ in a pseudo buffer.
  public static let pseudoText = StateKeys(
    low: color.low
      | fontSize.low
      | fontWeight.low
      | fontStyle.low
      | fontFamily.low
      | textWrap.low
      | whiteSpace.low
      | textTransform.low
      | decorationLine.low
      | decorationColor.low
      | decorationStyle.low
      | decorationThinkness.low
      | letterSpacing.low
      | textJustify.low
      | backgroundColor.low
      | lineHeight.low
      | textAlign.low
      | textOverflow.low
      | textShadow.low
      | verticalAlign.low,
    high: color.high
      | fontSize.high
      | fontWeight.high
      | fontStyle.high
      | fontFamily.high
      | fontVariantNumeric.high
      | textWrap.high
      | whiteSpace.high
      | textTransform.high
      | decorationLine.high
      | decorationColor.high
      | decorationStyle.high
      | decorationThinkness.high
      | letterSpacing.high
      | textJustify.high
      | backgroundColor.high
      | lineHeight.high
      | textAlign.high
      | textOverflow.high
      | textShadow.high
      | verticalAlign.high
  )
}


protocol StyleChangeListener: AnyObject {
  func onStyleChange(_ low: UInt64, _ high: UInt64)
}

internal struct StyleState {
  static let INHERIT: UInt8 = 0
  static let SET: UInt8 = 1
  /// A value the element's surroundings gave it, not its own CSS.
  static let INHERITED: UInt8 = 2
}


internal struct GridState {
  var gridArea: String? = nil
  var gridTemplateAreas: String? = nil
  var gridAutoRows: String? = nil
  var gridAutoColumns: String? = nil
  var gridRow: String? = nil
  var gridRowStart: String? = nil
  var gridRowEnd: String? = nil
  var gridColumn: String? = nil
  var gridColumnStart: String? = nil
  var gridColumnEnd: String? = nil
  var gridTemplateRows: String? = nil
  var gridTemplateColumns: String? = nil
  
  mutating func clear() {
    gridArea = nil
    gridTemplateAreas = nil
    gridAutoRows = nil
    gridAutoColumns = nil
    gridRow = nil
    gridRowStart = nil
    gridRowEnd = nil
    gridColumn = nil
    gridColumnStart = nil
    gridColumnEnd = nil
    gridTemplateRows = nil
    gridTemplateColumns = nil
  }
}

struct FontMetrics {
  /// Distance from baseline to top of tallest glyph (positive value)
  let ascent: Float
  /// Distance from baseline to bottom of lowest glyph (positive value)
  let descent: Float
  /// Height of lowercase 'x' (used for middle alignment)
  let x_height: Float
  /// Leading (extra space between lines)
  let leading: Float
  /// Cap height (height of capital letters)
  let cap_height: Float
}

@objc(MasonStyle)
@objcMembers
public class MasonStyle: NSObject {
  fileprivate static let visibilityCollapse: UInt8 = 2

  public internal(set) var font: NSCFontFace!
  private var _cachedResolvedFont: NSCFontFace? = nil
  private var _resolvedFontKey: UInt64 = 0
  internal var fontMetrics: FontMetrics {
    get {
      return FontMetrics(ascent:  getFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET), descent:  getFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET), x_height: getFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET), leading: getFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET), cap_height: getFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET))
    }
    
    set {
      prepareMut()
      setFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET, newValue.ascent)
      setFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET, newValue.descent)
      setFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, newValue.x_height)
      setFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET, newValue.leading)
      setFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, newValue.cap_height)
    }
  }
  
  /// Update font metrics on a Mason node when font changes.
  /// When called during a Rust measure callback (inMeasure == true),
  /// the write is deferred to avoid deadlocking the rwlock.
  internal func syncFontMetrics(){
    if inMeasure {
      pendingMetricsSync = true
      return
    }
    syncFontMetricsNow()
  }
  
  /// Writes the current font's metrics into the style buffer.
  ///
  /// Returns whether any of them actually changed, so a deferred flush knows
  /// whether to dirty the node and ask for another layout pass — re-resolving
  /// the same font must not, or measure/flush/relayout loops forever.
  @discardableResult
  private func syncFontMetricsNow() -> Bool {
    guard let baseFont = font.uiFont else {return false}

    // `font.uiFont` is built at a fixed size; size it to the actual fontSize so
    // metrics feed the correct line-box height (else font-size doesn't relayout).
    let size = CGFloat(textSize)
    let font = size > 0 ? baseFont.withSize(size) : baseFont

    let scale = NSCMason.scale
    let ascent = Float(font.ascender) * scale
    let descent = Float(-font.descender) * scale  // Make it positive
    // let lineHeight = Float(font.lineHeight) * scale
    let xHeight = Float(font.xHeight) * scale
    let capHeight = Float(font.capHeight) * scale
    let leading = Float(font.leading) * scale

    var changed = false
    func write(_ offset: Int, _ value: Float) {
      if getFloat(offset) != value {
        setFloat(offset, value)
        changed = true
      }
    }

    write(StyleKeys.FONT_METRICS_ASCENT_OFFSET, ascent)
    write(StyleKeys.FONT_METRICS_DESCENT_OFFSET, descent)
    write(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, xHeight)
    write(StyleKeys.FONT_METRICS_LEADING_OFFSET, leading)
    write(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, capHeight)
    return changed
  }
  
  /// Flush deferred font metrics sync after measure callback returns.
  /// Returns true if the flush actually changed the metrics (caller should
  /// mark the node dirty). A pending flush that resolves to the same numbers
  /// returns false — see `syncFontMetricsNow()`.
  internal func flushPendingMetricsSync() -> Bool {
    if !pendingMetricsSync { return false }
    pendingMetricsSync = false
    return syncFontMetricsNow()
  }
  
  
  private var gridState = GridState()
  
  // Weight tracking
  internal var weight = UIFont.Weight.regular
  private var weightName = "normal"
  
  
  // Guard flag: true while inside Rust measure callback (read lock held, no buffer writes)
  internal var inMeasure = false
  internal var pendingMetricsSync = false
  
  internal var isDirty: UInt64 = 0
  // high 64-bit half for expanded 128-bit state keys
  internal var isDirtyHigh: UInt64 = 0
  /// Monotonically increasing counter bumped on every style sync.
  /// Used by MasonNode to invalidate cached getDefaultAttributes().
  internal private(set) var styleVersion: UInt64 = 0 {
    didSet { MasonStyle.resolveEpoch &+= 1 }
  }

  /// Changes on any style write, style sync or tree change, which clears every `resolvedMemo`.
  internal static var resolveEpoch: UInt64 = 1
  internal var resolvedMemo = ResolvedMemo()

  internal var isSlowDirty = false {
    didSet {
      if (!inBatch) {
        if(!pendingInvalidation.contains(.invalidating)){
          pendingInvalidation = pendingInvalidation.union(.pending)
        }
        updateNativeStyle()
      }
    }
  }
  unowned(unsafe) let node: MasonNode
  var inBatch = false {
    didSet {
      if (!inBatch) {
        if((isDirty != 0 || isDirtyHigh != 0) && !pendingInvalidation.contains(.invalidating)){
          pendingInvalidation = pendingInvalidation.union(.pending)
        }
        updateNativeStyle()
      }
    }
  }
  
  internal var isValueInitialized: Bool  = false
  
  private weak var styleChangeListener: StyleChangeListener? = nil
  
  internal func setStyleChangeListener(listener: StyleChangeListener?) {
    styleChangeListener = listener
  }
  
  
  internal func notifyTextStyleChanged(_ low: UInt64, _ high: UInt64) {
    styleVersion &+= 1
    styleChangeListener?.onStyleChange(low, high)
  }
  
  internal func notifyTextStyleChanged(_ state: StateKeys) {
    styleVersion &+= 1
    styleChangeListener?.onStyleChange(state.low, state.high)
  }
  
  public func prepareMut() {
    // Every native style write passes here: the next layout pass re-applies this view.
    node.appliedStyleVersion = .max
    MasonStyle.resolveEpoch &+= 1
    if (node.isPlaceholder) {
      return
    }
    
    if cachedBytes != nil && getInt32(StyleKeys.REF_COUNT) == 1 {
      isValueInitialized = true
      if writableValue == nil { writableValue = readableValue }
      return
    }

    let slot = mason_style_prepare_slot(node.mason.nativePtr, node.nativePtr)
    guard slot >= 0 else {
      fatalError("Could not allocate style buffer")
    }
    isValueInitialized = true
    self.slot = slot
    writableValue = MasonSlotData(node.mason.styleSlotBytes(slot), StyleKeys.STYLE_BUFFER_SIZE, owner: node.mason)
  }

  /// The style slot this style owns, or -1 while it still shares a default.
  internal private(set) var slot: Int32 = -1

  /// Gives this style its own slot if it shares one; returns the slot index, or -1.
  internal func prepareSlot() -> Int32 {
    prepareMut()
    if slot < 0 { slot = mason_style_prepare_slot(node.mason.nativePtr, node.nativePtr) }
    return slot
  }
  
  private lazy var placeHolderValue: NSMutableData = {
    // Rust's STYLE_BUFFER_SIZE: every StyleKeys offset must be readable.
    let buffer = NSMutableData(length: StyleKeys.STYLE_BUFFER_SIZE)
    
    
    setFloat(StyleKeys.ASPECT_RATIO, Float.nan, buffer: buffer)
    // default shrink to 1
    setFloat(StyleKeys.FLEX_SHRINK, 1, buffer: buffer)
    
    setFloat(StyleKeys.BORDER_RADIUS_TOP_LEFT_EXPONENT, 1, buffer: buffer)
    setFloat(StyleKeys.BORDER_RADIUS_TOP_RIGHT_EXPONENT, 1, buffer: buffer)
    setFloat(StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_EXPONENT, 1, buffer: buffer)
    setFloat(StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT, 1, buffer: buffer)
    
    
    // Default font metrics
    
    setFloat(StyleKeys.FONT_METRICS_ASCENT_OFFSET, 14, buffer: buffer)
    setFloat(StyleKeys.FONT_METRICS_DESCENT_OFFSET, 4, buffer: buffer)
    setFloat(StyleKeys.FONT_METRICS_X_HEIGHT_OFFSET, 7, buffer: buffer)
    setFloat(StyleKeys.FONT_METRICS_LEADING_OFFSET, 0, buffer: buffer)
    setFloat(StyleKeys.FONT_METRICS_CAP_HEIGHT_OFFSET, 10, buffer: buffer)
    
    setFloat(StyleKeys.FIRST_BASELINE_OFFSET, Float.nan, buffer: buffer)
    
    
    
    
    setInt8(StyleKeys.OBJECT_FIT, ObjectFit.Fill.rawValue, buffer: buffer)
    setInt8(StyleKeys.DISPLAY, Display.Block.rawValue, buffer: buffer)
    
    // default Normal -> -1
    setInt8(StyleKeys.ALIGN_ITEMS, -1, buffer: buffer)
    setInt8(StyleKeys.ALIGN_SELF, -1, buffer: buffer)
    setInt8(StyleKeys.ALIGN_CONTENT, -1, buffer: buffer)
    
    setInt8(StyleKeys.JUSTIFY_ITEMS, -1, buffer: buffer)
    setInt8(StyleKeys.JUSTIFY_SELF, -1, buffer: buffer)
    setInt8(StyleKeys.JUSTIFY_CONTENT, -1, buffer: buffer)
    
    setInt8(StyleKeys.MARGIN_LEFT_TYPE, 1, buffer: buffer)
    setInt8(StyleKeys.MARGIN_TOP_TYPE, 1, buffer: buffer)
    setInt8(StyleKeys.MARGIN_RIGHT_TYPE, 1, buffer: buffer)
    setInt8(StyleKeys.MARGIN_BOTTOM_TYPE, 1, buffer: buffer)
    
    setInt32(StyleKeys.REF_COUNT, 1)
    
    
    guard let buffer else {
      // todo
      fatalError("Could not allocate style buffer")
    }
    
    isValueInitialized = true
    return buffer
  }()
  
  private var writableValue: NSMutableData? = nil { didSet { refreshBytes() } }
  private var readableValue: NSMutableData? = nil { didSet { refreshBytes() } }
  private var cachedBytes: UnsafeRawPointer? = nil

  private func refreshBytes() {
    cachedBytes = (writableValue ?? readableValue).map { UnsafeRawPointer($0.bytes) }
  }

  @inline(__always) private var readBytes: UnsafeRawPointer {
    if let bytes = cachedBytes { return bytes }
    return values.bytes
  }
  
  
  public var values: NSMutableData {
    get {
      if(node.isPlaceholder){
        return placeHolderValue
      }
      
      let value = writableValue ?? readableValue
      
      guard let value = value else {
        
        var length = 0
        guard let bytes = mason_style_get_style_data(node.mason.nativePtr, node.nativePtr, &length), length > 0 else {
          fatalError("Could not allocate style buffer")
        }
        
        isValueInitialized = true
        
        readableValue = MasonSlotData(UnsafeMutableRawPointer(mutating: bytes), length, owner: node.mason)
        
        return readableValue!
        
      }
      return value
    }
  }
  
  public init(node: MasonNode) {
    self.node = node
    super.init()
    font =  NSCFontFace(family: "sans-serif")
    mBackground = Background(style: self)
  }
  
  internal func invalidateStyle(_ state: Int64) {
    if state == 0 {
      return
    }
    
    if (isDirty > 0) {
      (node.view as? MasonElement)?.invalidateLayout()
    }
  }
  
  internal func setOrAppendState(_ value: StateKeys) {
    clearLogicalSides(value)
    setStateFromHalves(value.low, value.high)
  }

  // MARK: CSS logical sides (see StyleKeys.LOGICAL_SEQ)

  private static let logicalStamps: [(order: Int, length: Int)] = [
    (StyleKeys.MARGIN_ORDER, 8), (StyleKeys.PADDING_ORDER, 8), (StyleKeys.INSET_ORDER, 8), (StyleKeys.SIZE_ORDER, 12),
  ]
  private static let logicalGroups: [(key: StateKeys, order: Int, half: Int)] = [
    (.margin, StyleKeys.MARGIN_ORDER, 4), (.padding, StyleKeys.PADDING_ORDER, 4), (.inset, StyleKeys.INSET_ORDER, 4),
    (StateKeys.size.union(.minSize).union(.maxSize), StyleKeys.SIZE_ORDER, 6),
  ]
  private static let logicalKeys = logicalGroups.reduce(StateKeys(low: 0, high: 0)) { $0.union($1.key) }

  /// A native write of a box side is a physical declaration: the group's logical sides (the
  /// UA margins) give way to it. The TypeScript layer stamps sides one by one instead.
  private func clearLogicalSides(_ value: StateKeys) {
    if !value.contains(MasonStyle.logicalKeys) { return }
    var prepared = false
    for (key, order, half) in MasonStyle.logicalGroups where value.contains(key) {
      for i in 0..<half where getUInt8(order + half + i) != 0 {
        // The buffer may be shared with other nodes.
        if !prepared {
          prepareMut()
          prepared = true
        }
        setUInt8(order + half + i, 0)
      }
    }
  }

  /// The next write stamp; at the counter's end every stamp is renumbered by rank, keeping their order.
  private func nextLogicalStamp() -> UInt8 {
    var seq = getUInt8(StyleKeys.LOGICAL_SEQ)
    if seq == UInt8.max {
      var used = [Bool](repeating: false, count: 256)
      for (order, length) in MasonStyle.logicalStamps {
        for i in 0..<length { used[Int(getUInt8(order + i))] = true }
      }
      var rank = [UInt8](repeating: 0, count: 256)
      var next: UInt8 = 0
      for stamp in 1..<256 where used[stamp] {
        next += 1
        rank[stamp] = next
      }
      for (order, length) in MasonStyle.logicalStamps {
        for i in 0..<length { setUInt8(order + i, rank[Int(getUInt8(order + i))]) }
      }
      seq = next
    }
    setUInt8(StyleKeys.LOGICAL_SEQ, seq + 1)
    return seq + 1
  }

  /// Margins as logical sides, in device px, so a vertical box gets them on its block axis:
  /// a block text element's UA margins (`margin-block`, `margin-inline`).
  internal func setLogicalMargin(blockStart: Float, inlineEnd: Float, blockEnd: Float, inlineStart: Float, blockEm: Bool = false) {
    prepareMut()
    for (slot, value) in [blockStart, inlineEnd, blockEnd, inlineStart].enumerated() {
      setUInt8(StyleKeys.MARGIN_ORDER + 4 + slot, nextLogicalStamp())
      // Type 3: em of the element's own font size (times the scale), resolved at layout.
      setInt8(StyleKeys.MARGIN_BLOCK_START_TYPE + slot, blockEm && slot % 2 == 0 ? 3 : 1)
      setFloat(StyleKeys.MARGIN_BLOCK_START_VALUE + slot * 4, value)
    }
    setStateFromHalves(StateKeys.margin.low, StateKeys.margin.high)
  }

  // Helpers to set full 128-bit masks (low/high halves)
  internal func setStateFromHalves(_ low: UInt64, _ high: UInt64) {
    let changed = StateKeys(low: low, high: high)
    if changed.contains(.display) {
      (node.view as? MasonInput)?.enforceHiddenDisplay()
    }
    if isDirty == 0 && isDirtyHigh == 0 {
      isDirty = low
      isDirtyHigh = high
    } else {
      isDirty |= low
      isDirtyHigh |= high
    }
    if (!inBatch) {
      if((isDirty != 0 || isDirtyHigh != 0) && !pendingInvalidation.contains(.invalidating)){
        pendingInvalidation = pendingInvalidation.union(.pending)
      }
      updateNativeStyle()
    }
    if changed.contains(StateKeys.display.union(.displayMode).union(.position).union(.float).union(.visibility)) {
      node.onFlowTypeChanged()
      (node.view as? MasonUIView)?.invalidateDrawFlags()
    }
    // These decide whether an inline element is a box of its own and the room it takes.
    if changed.contains(MasonStyle.inlineBoxStates), !node.isAnonymous, let host = node.layoutParent?.textHost {
      host.engine.invalidateInlineSegments()
    }
  }

  private static let inlineBoxStates = StateKeys.margin.union(.padding).union(.border).union(.size)

  private struct InvalidationState {
      let rawValue: UInt64
     
     init(rawValue: UInt64) {
       self.rawValue = rawValue
     }
     
     init() {
       self.rawValue = 0
     }
    
    static let none = InvalidationState()
    static let pending = InvalidationState(rawValue: 1 << 0)
    static let invalidating = InvalidationState(rawValue: 1 << 1)
    
    func contains(_ other: InvalidationState) -> Bool{
      return (self.rawValue & other.rawValue) != 0
    }
    
    func union(_ other: InvalidationState) -> InvalidationState {
      return InvalidationState(rawValue: self.rawValue | other.rawValue)
    }
  }
  
  private var pendingInvalidation: InvalidationState = .none
  
  // All text-relevant keys that TextEngine.onStyleChange checks.
  private static let textStateMask: StateKeys = [
    StateKeys.color, .fontSize, .fontWeight, .fontStyle, .fontFamily,
    .textTransform, .textWrap, .whiteSpace, .textOverflow,
    .backgroundColor, .decorationColor, .decorationLine, .decorationStyle,
    .letterSpacing, .lineHeight, .textAlign, .textJustify,
    .verticalAlign, .textShadow, .fontVariantNumeric,
    .hyphens, .wordSpacing, .direction, .writingMode, .textOrientation, .textCombineUpright, .textSpacingTrim, .unicodeBidi, .fontStretch,
    .decorationThinkness, .listStylePosition, .listStyleType,
    .textIndent, .lineClamp
  ].reduce(StateKeys.none) { $0.union($1) }

  private func updateTextStyle() {
    if (node.nativePtr == nil) {
      return
    }
    
    let lowDirty = isDirty
    let highDirty = isDirtyHigh
    if (lowDirty > 0 || highDirty > 0) {
      // Forward the intersection of dirty flags and text keys so the
      // engine takes the correct layout vs visual-only branch.
      let mask = MasonStyle.textStateMask
      let state = StateKeys(low: lowDirty & mask.low, high: highDirty & mask.high)

      if (state != .none) {
        pendingInvalidation = pendingInvalidation.union(.pending)
        notifyTextStyleChanged(state)
      }
    }
  }

  // Transform (buffer-backed)

  /// mason-core parses the value and lays out the buffer's transform region: up to six 2D ops
  /// (percent translations stay ops for the box), else a matrix. An invalid value clears it.
  private func writeTransformToBuffer(_ input: String) {
    prepareMut()
    // viewportSize walks the scenes' windows, so only viewport units read it.
    let units = CssUnitScan(input)
    let viewport = units.viewport ? NSCMason.viewportSize : .zero
    let start = StyleKeys.TRANSFORM_COUNT
    let written = BackgroundBufferReader.read(
      mason_css_transform_style_region(input, units.em ? resolvedFontSize : 0, NSCMason.rootFontSize, Float(viewport.width), Float(viewport.height))
    ) { raw -> Bool in
      // One copy: each setUInt8 would fetch mutableBytes again.
      if let src = raw.baseAddress { memcpy(values.mutableBytes.advanced(by: start), src, raw.count) }
      return true
    } ?? false
    if !written {
      setUInt8(StyleKeys.TRANSFORM_COUNT, 0)
      setUInt8(StyleKeys.TRANSFORM_FLAGS, 0)
    }
    // Such a box holds the absolutely positioned ones in it.
    let bit = UInt8(StyleKeys.SPACE_TRANSFORMED)
    let bits = getUInt8(StyleKeys.SPACE_3D) & ~bit
    let isTransformed = getUInt8(StyleKeys.TRANSFORM_COUNT) != 0 || getUInt8(StyleKeys.TRANSFORM_FLAGS) & StyleKeys.TRANSFORM_FLAG_HAS_MATRIX != 0
    setUInt8(StyleKeys.SPACE_3D, isTransformed ? bits | bit : bits)
  }

  // A transform is applied a turn late, unless another came since.
  private var transformChange = 0

  internal func applyTransformFromBuffer() {
    guard let view = node.view else { return }
    transformChange &+= 1
    MasonStacking.syncOrder(node, view)
    let count = Int(getUInt8(StyleKeys.TRANSFORM_COUNT))
    let flags = getUInt8(StyleKeys.TRANSFORM_FLAGS)

    if MasonSpace.transformChanged(node) { return }
    let turn = node.inlineTurn
    if count == 0 && (flags & StyleKeys.TRANSFORM_FLAG_HAS_MATRIX) == 0 {
      if turn != 0 {
        view.backingLayer.transform = CATransform3DIdentity
        view.transform = CGAffineTransform(rotationAngle: turn)
        return
      }
      // Only reset if currently transformed
      if view.transform != .identity || !CATransform3DIsIdentity(view.backingLayer.transform) {
        if Thread.isMainThread {
          view.transform = .identity; view.backingLayer.transform = CATransform3DIdentity
          updateShadowLayer(for: view.bounds)
        } else {
          DispatchQueue.main.async { [weak self] in
            view.transform = .identity; view.backingLayer.transform = CATransform3DIdentity
            self?.updateShadowLayer(for: view.bounds)
          }
        }
      }
      return
    }

    let compose: (CGSize) -> CGAffineTransform
    if (flags & StyleKeys.TRANSFORM_FLAG_HAS_MATRIX) != 0 {
      // 2D affine embedded in 4x4
      func at(_ index: Int) -> CGFloat { CGFloat(getFloat(StyleKeys.TRANSFORM_MATRIX + index * 4)) }
      let affine = CGAffineTransform(a: at(0), b: at(1), c: at(4), d: at(5), tx: at(12), ty: at(13))
      compose = { _ in affine }
    } else {
      // Compose inline ops; percentages resolve against the size on the main thread.
      let ops: [(type: TransformOpType, percent: UInt8, a: CGFloat, b: CGFloat)] = (0..<count).map { i in
        let opBase = StyleKeys.TRANSFORM_OP_0 + i * StyleKeys.TRANSFORM_OP_SIZE
        return (TransformOpType(rawValue: getUInt8(opBase)) ?? .none, getUInt8(opBase + 1),
                CGFloat(getFloat(opBase + 4)), CGFloat(getFloat(opBase + 8)))
      }
      compose = { MasonStyle.composeTransformOps(ops, size: $0) }
    }
    let change = transformChange
    DispatchQueue.main.async { [weak self] in
      guard let self = self, change == self.transformChange else { return }
      view.transform = self.aboutTransformOrigin(compose(view.bounds.size), view.bounds.size).rotated(by: turn)
      self.updateShadowLayer(for: view.bounds)
    }
  }

  static func composeTransformOps(_ ops: [(type: TransformOpType, percent: UInt8, a: CGFloat, b: CGFloat)], size: CGSize) -> CGAffineTransform {
      var affine = CGAffineTransform.identity
      for op in ops {
        let type = op.type
        var a = op.a
        var b = op.b
        if op.percent & StyleKeys.TRANSFORM_OP_A_PERCENT != 0 { a = a / 100 * size.width }
        if op.percent & StyleKeys.TRANSFORM_OP_B_PERCENT != 0 { b = b / 100 * size.height }
        switch type {
        case .translate: affine = affine.translatedBy(x: a, y: b)
        case .translateX: affine = affine.translatedBy(x: a, y: 0)
        case .translateY: affine = affine.translatedBy(x: 0, y: b)
        case .scale: affine = affine.scaledBy(x: a, y: b)
        case .scaleX: affine = affine.scaledBy(x: a, y: 1)
        case .scaleY: affine = affine.scaledBy(x: 1, y: b)
        case .rotate: affine = affine.rotated(by: a * .pi / 180.0)
        case .skewX:
          let t = tan(a * .pi / 180.0)
          affine = CGAffineTransform(a: 1, b: 0, c: t, d: 1, tx: 0, ty: 0).concatenating(affine)
        case .skewY:
          let t = tan(a * .pi / 180.0)
          affine = CGAffineTransform(a: 1, b: t, c: 0, d: 1, tx: 0, ty: 0).concatenating(affine)
        case .none: break
        }
      }
      return affine
  }

  // UIKit transforms about the centre (the layer's anchor, which Mason's frames rely on),
  // so a transform-origin elsewhere is applied by moving it to the centre and back.
  private func transformOriginOffset(_ size: CGSize) -> CGPoint {
    guard hasTransformOrigin else { return .zero }
    func side(_ type: Int, _ value: Int, _ length: CGFloat) -> CGFloat {
      let v = CGFloat(getFloat(value))
      return (getUInt8(type) == 1 ? length * v / 100 : v / CGFloat(NSCMason.scale)) - length / 2
    }
    return CGPoint(x: side(StyleKeys.TRANSFORM_ORIGIN_X_TYPE, StyleKeys.TRANSFORM_ORIGIN_X_VALUE, size.width),
                   y: side(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, StyleKeys.TRANSFORM_ORIGIN_Y_VALUE, size.height))
  }

  internal func aboutTransformOrigin(_ t: CGAffineTransform, _ size: CGSize) -> CGAffineTransform {
    let d = transformOriginOffset(size)
    if d == .zero { return t }
    return CGAffineTransform(translationX: -d.x, y: -d.y).concatenating(t).concatenating(CGAffineTransform(translationX: d.x, y: d.y))
  }

  /// A translate length in CSS px, or a percentage of the border box (`percent`).


  
  
  internal func getUInt8(_ index: Int) -> UInt8 {
    return readBytes.advanced(by: index).assumingMemoryBound(to: UInt8.self).pointee
  }
  
  internal func setUInt8(_ index: Int, _ value: UInt8, buffer: NSMutableData? = nil) {
    if let buffer = buffer {
      buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: UInt8.self).pointee = value
      return
    }
    values.mutableBytes.advanced(by: index).assumingMemoryBound(to: UInt8.self).pointee = value
  }
  
  
  internal func getInt8(_ index: Int) -> Int8 {
    return readBytes.advanced(by: index).assumingMemoryBound(to: Int8.self).pointee
  }
  
  internal func setInt8(_ index: Int, _ value: Int8, buffer: NSMutableData? = nil) {
    if let buffer = buffer {
      buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int8.self).pointee = value
      return
    }
    values.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int8.self).pointee = value
  }
  
  
  internal func getInt16(_ index: Int) -> Int16 {
    return readBytes.advanced(by: index).assumingMemoryBound(to: Int16.self).pointee
  }
  
  private func setInt16(_ index: Int, _ value: Int16) {
    values.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int16.self).pointee = value
  }
  
  
  internal func getUInt32(_ index: Int) -> UInt32 {
    return readBytes.advanced(by: index).assumingMemoryBound(to: UInt32.self).pointee
  }
  
  internal func setUInt32(_ index: Int, _ value: UInt32, buffer: NSMutableData? = nil) {
    if let buffer = buffer {
      buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: UInt32.self).pointee = value
      return
    }
    values.mutableBytes.advanced(by: index).assumingMemoryBound(to: UInt32.self).pointee = value
  }
  
  internal func getInt32(_ index: Int) -> Int32 {
    return readBytes.advanced(by: index).assumingMemoryBound(to: Int32.self).pointee
  }
  
  internal func setInt32(_ index: Int, _ value: Int32, buffer: NSMutableData? = nil) {
    if let buffer = buffer {
      buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int32.self).pointee = value
      return
    }
    values.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int32.self).pointee = value
  }
  
  internal func getFloat(_ index: Int) -> Float {
    return readBytes.advanced(by: index).assumingMemoryBound(to: Float.self).pointee
  }
  
  internal func setFloat(_ index: Int, _ value: Float, buffer: NSMutableData? = nil) {
    if let buffer = buffer {
      buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Float.self).pointee = value
      return
    }
    values.mutableBytes.advanced(by: index).assumingMemoryBound(to: Float.self).pointee = value
  }
  
  private func updateIntField(offset: Int, value: Int8, state: StateKeys){
    prepareMut()
    setInt8(offset, value)
    setOrAppendState(state)
  }
  
  private func updateFloatField(offset: Int, value: Float, state: StateKeys){
    prepareMut()
    setFloat(offset, value)
    setOrAppendState(state)
  }
  
  
  static func getUInt8(_ index: Int, _ buffer: NSData) -> UInt8 {
    return buffer.bytes.advanced(by: index).assumingMemoryBound(to: UInt8.self).pointee
  }
  
  static func setUInt8(_ index: Int, _ value: UInt8, _ buffer: NSMutableData) {
    buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: UInt8.self).pointee = value
  }
  
  static func getInt8(_ index: Int, _ buffer: NSData) -> Int8 {
    buffer.bytes.advanced(by: index).assumingMemoryBound(to: Int8.self).pointee
  }
  
  static func setInt8(_ index: Int, _ value: Int8, _ buffer: NSMutableData) {
    buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int8.self).pointee = value
  }
  
  
  static func getInt16(_ index: Int, _ buffer: NSData) -> Int16 {
    buffer.bytes.advanced(by: index).assumingMemoryBound(to: Int16.self).pointee
  }
  
  static func setInt16(_ index: Int, _ value: Int16, _ buffer: NSMutableData) {
    buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int16.self).pointee = value
  }
  
  static func getUInt32(_ index: Int, _ buffer: NSData) -> UInt32 {
    buffer.bytes.advanced(by: index).assumingMemoryBound(to: UInt32.self).pointee
  }
  
  static func setUInt32(_ index: Int, _ value: UInt32, _ buffer: NSMutableData) {
    buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: UInt32.self).pointee = value
  }
  
  static func getInt32(_ index: Int, _ buffer: NSData) -> Int32 {
    buffer.bytes.advanced(by: index).assumingMemoryBound(to: Int32.self).pointee
  }
  
  static func setInt32(_ index: Int, _ value: Int32, _ buffer: NSMutableData) {
    buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Int32.self).pointee = value
  }
  
  static func getFloat(_ index: Int, _ buffer: NSData) -> Float {
    buffer.bytes.advanced(by: index).assumingMemoryBound(to: Float.self).pointee
  }
  
  static func setFloat(_ index: Int, _ value: Float, _ buffer: NSMutableData) {
    buffer.mutableBytes.advanced(by: index).assumingMemoryBound(to: Float.self).pointee = value
  }
  
  
  // Mark: - resetAllBorders
  
  internal func resetAllBorders(){
    mBorderRender.resetAllBorders()
  }
  
  
  public var listStylePosition: ListStylePosition {
    get {
      return ListStylePosition(rawValue: getInt8(StyleKeys.LIST_STYLE_POSITION))!
    }
    set {
      prepareMut()
      setUInt8(StyleKeys.LIST_STYLE_POSITION, UInt8(newValue.rawValue))
      setUInt8(StyleKeys.LIST_STYLE_POSITION_STATE, StyleState.SET)
      setOrAppendState(.listStylePosition)
    }
  }
  
  
  public var listStyleType: ListStyleType {
    get {
      return ListStyleType(rawValue: getInt8(StyleKeys.LIST_STYLE_TYPE))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.LIST_STYLE_TYPE, newValue.rawValue)
      setInt8(StyleKeys.LIST_STYLE_TYPE_STATE, Int8(StyleState.SET))
      setOrAppendState(.listStyleType)
      // A summary's marker is text in its first child, built before this rule may have arrived.
      if node.detailsRole == MasonDetails.summary { MasonDetails.refreshMarker(node) }
    }
  }
  
  
  /// CSS `order`: where a flex or grid item goes among its siblings.
  public var order: Int32 {
    get { getInt32(StyleKeys.ORDER) }
    set {
      prepareMut()
      setInt32(StyleKeys.ORDER, newValue)
      setOrAppendState(.order)
    }
  }

  // MARK: - zIndex
  
  public var zIndex: Int32 {
    get {
      return getInt32(StyleKeys.Z_INDEX)
    }
    set {
      prepareMut()
      setInt32(StyleKeys.Z_INDEX, newValue)
      setUInt8(StyleKeys.STACKING, getUInt8(StyleKeys.STACKING) | UInt8(StyleKeys.STACKING_Z_INDEX))
      setOrAppendState(.zIndex)
    }
  }
  
  
  // MARK: - VerticalAlign
  public var verticalAlign: MasonVerticalAlignValue {
    get {
      return MasonVerticalAlignValue(style: self)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET, newValue.offset)
      setUInt8(StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET, UInt8(newValue.align.rawValue))
      
      if(newValue.isPercent){
        setUInt8(StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, 1)
      }else {
        setUInt8(StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, 0)
      }

      
      if(inBatch){
        setOrAppendState(StateKeys.verticalAlign)
      }else {
        notifyTextStyleChanged(StateKeys.verticalAlign)
      }
    }
  }
  
  
  // MARK: - ObjectFit
  public var objectFit: ObjectFit {
    get {
      return ObjectFit(rawValue: getInt8(StyleKeys.OBJECT_FIT))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.OBJECT_FIT, newValue.rawValue)
      setOrAppendState(.objectFit)
    }
  }
  
  
  // MARK: - Float
  public var float: MasonFloat {
    get {
      return MasonFloat(rawValue: getInt8(StyleKeys.FLOAT))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.FLOAT, newValue.rawValue)
      setOrAppendState(.float)
    }
  }
  
  
  public var clear: Clear {
    get {
      return Clear(rawValue: getInt8(StyleKeys.CLEAR))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.CLEAR, newValue.rawValue)
      setOrAppendState(.clear)
    }
  }
  
  
  // MARK: - Text Style Properties
  public var color: UInt32 {
    get {
      return getUInt32(StyleKeys.FONT_COLOR)
    }
    set {
      prepareMut()
      setUInt32(StyleKeys.FONT_COLOR, newValue)
      setUInt8(StyleKeys.FONT_COLOR_STATE, StyleState.SET)
      if(inBatch){
        setOrAppendState(StateKeys.color)
      }else {
        notifyTextStyleChanged(StateKeys.color)
      }
    }
  }
  
  public func setColor(ui color: UIColor) {
    self.color = color.toUInt32()
  }
  
  public func setColor(css color: String) {
    guard let argb = cssColorARGB(color) else { return }
    self.color = argb
  }
  
  
  // Created on first parse: views without a filter shouldn't pay for one.
  private var mFilterStorage: CSSFilters.CSSFilter?
  var mFilter: CSSFilters.CSSFilter {
    if let filter = mFilterStorage { return filter }
    let filter = CSSFilters.CSSFilter()
    mFilterStorage = filter
    return filter
  }
  
  public var filter: String = "" {
    didSet {
      // Whether inline text is merged into its parent's depends on the filter.
      if filter.isEmpty != oldValue.isEmpty, let parent = node.parent?.view as? MasonText {
        parent.requestLayout()
      }
      if filter.isEmpty {
        if let current = mFilterStorage, !current.filters.isEmpty { current.reset() }
        return
      }
      
      mFilter.parse(css: filter, currentColor: UIColor.colorFromARGB(resolvedColor))
      
      if(!mFilter.filters.isEmpty){
        if let view = node.view {
          mFilter.apply(to: view)
        }
      }
    }
  }

  /// Resolve filter string with pseudo-aware cascade. Returns the active pseudo's filter string
  /// according to PSEUDO_CSS_ORDER, or the base `filter` if none set.
  internal var resolvedFilterString: String {
    // read once - pseudoMask is a fresh FFI round-trip on every access
    let mask = node.pseudoMask
    // Check pseudo string storage on node (Swift-side) using cascade order
    for state in PSEUDO_CSS_ORDER.reversed() {
      let isActive = state == .default ? (mask == 0) : (mask & state.rawValue) != 0
      if isActive {
        if let s = node.getPseudoString(state.rawValue,"filter"), !s.isEmpty {
          return s
        }
      }
    }
    return filter
  }

  /// Apply the resolved CSS filter to the given context/view.
  /// Call at the END of an element's draw(_:) so the filter covers
  /// background, text, and border uniformly (matching CSS semantics).
  internal func applyResolvedFilter(in context: CGContext, rect: CGRect, view: UIView? = nil) {
    let css = resolvedFilterString
    if css.isEmpty {
      if let current = mFilterStorage, !current.filters.isEmpty { current.reset() }
      return
    }
    mFilter.parse(css: css, currentColor: UIColor.colorFromARGB(resolvedColor))
    guard !mFilter.filters.isEmpty else { return }

    if let view = view {
      mFilter.apply(to: view)
    }
  }

  internal var mBackground: Background!

  public var background: String {
    set { mBackground.set(BackgroundBuffer.Property.SHORTHAND, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.SHORTHAND) }
  }

  public var backgroundImage: String {
    set { mBackground.set(BackgroundBuffer.Property.IMAGE, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.IMAGE) }
  }

  public var backgroundRepeat: String {
    set { mBackground.set(BackgroundBuffer.Property.REPEAT, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.REPEAT) }
  }

  public var backgroundPosition: String {
    set { mBackground.set(BackgroundBuffer.Property.POSITION, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.POSITION) }
  }

  public var backgroundSize: String {
    set { mBackground.set(BackgroundBuffer.Property.SIZE, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.SIZE) }
  }

  public var backgroundClip: String {
    set { mBackground.set(BackgroundBuffer.Property.CLIP, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.CLIP) }
  }

  public var backgroundPositionX: String {
    set { mBackground.set(BackgroundBuffer.Property.POSITION_X, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.POSITION_X) }
  }

  public var backgroundPositionY: String {
    set { mBackground.set(BackgroundBuffer.Property.POSITION_Y, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.POSITION_Y) }
  }

  public var backgroundOrigin: String {
    set { mBackground.set(BackgroundBuffer.Property.ORIGIN, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.ORIGIN) }
  }

  public var backgroundAttachment: String {
    set { mBackground.set(BackgroundBuffer.Property.ATTACHMENT, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.ATTACHMENT) }
  }

  public var backgroundBlendMode: String {
    set { mBackground.set(BackgroundBuffer.Property.BLEND_MODE, newValue) }
    get { mBackground.css(BackgroundBuffer.Property.BLEND_MODE) }
  }

  public var backgroundColor: UInt32 {
    get {
      return getUInt32(StyleKeys.BACKGROUND_COLOR)
    }
    set {
      prepareMut()
      setUInt32(StyleKeys.BACKGROUND_COLOR, newValue)
      setUInt8(StyleKeys.BACKGROUND_COLOR_STATE, StyleState.SET)
      setUInt8(StyleKeys.BACKGROUND_COLOR_TYPE, 0)
      // change view as well ??
      // node.view?.backgroundColor = UIColor.colorFromARGB(newValue)
 
      if(inBatch){
        setOrAppendState(StateKeys.backgroundColor)
      }else {
        notifyTextStyleChanged(StateKeys.backgroundColor)
      }
    }
  }
  
  public func getBackgroundColor() -> String {
    if(getUInt8(StyleKeys.BACKGROUND_COLOR_STATE) != StyleState.SET){
      return ""
    }
    return backgroundColor.rgbaToHexCSS()
  }
  
  public func setBackgroundColor(string color: String) {
    guard let color = parseColor(color) else {return}
    mBackground.color = color
  }
  
  public func setBackgroundColor(ui color: UIColor) {
    backgroundColor = color.toUInt32()
  }
  
  
  public func setLineHeight(_ value: Float, _ isRelative: Bool){
    prepareMut()
    setFloat(StyleKeys.LINE_HEIGHT, value)
    setUInt8(StyleKeys.LINE_HEIGHT_STATE, StyleState.SET)
    if(!isRelative){
      setUInt8(StyleKeys.LINE_HEIGHT_TYPE, 1)
    }else {
      setUInt8(StyleKeys.LINE_HEIGHT_TYPE, 0)
    }
    
    if(inBatch){
      setOrAppendState(StateKeys.lineHeight)
    }else {
      notifyTextStyleChanged(StateKeys.lineHeight)
    }
  }
  
  
  public var lineHeight: Float {
    get {
      return getFloat(StyleKeys.LINE_HEIGHT)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.LINE_HEIGHT, newValue)
      setUInt8(StyleKeys.LINE_HEIGHT_STATE, StyleState.SET)
      setUInt8(StyleKeys.LINE_HEIGHT_TYPE, 0)

      if(inBatch){
        setOrAppendState(StateKeys.lineHeight)
      }else {
        notifyTextStyleChanged(StateKeys.lineHeight)
      }
    }
  }
  
  public var letterSpacing: Float {
    get {
      return getFloat(StyleKeys.LETTER_SPACING)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.LETTER_SPACING, newValue)
      setUInt8(StyleKeys.LETTER_SPACING_STATE, StyleState.SET)
      
      if(inBatch){
        setOrAppendState(StateKeys.letterSpacing)
      }else {
        notifyTextStyleChanged(StateKeys.letterSpacing)
      }
    }
  }

  /// text-indent: `.Points` in device px, `.Percent` as a fraction of the line's width.
  public var textIndent: MasonLengthPercentage {
    get {
      let value = getFloat(StyleKeys.TEXT_INDENT)
      return getUInt8(StyleKeys.TEXT_INDENT_TYPE) == 1 ? .Percent(value / 100) : .Points(value)
    }
    set {
      prepareMut()
      switch newValue {
      case .Points(let value):
        setFloat(StyleKeys.TEXT_INDENT, value)
        setUInt8(StyleKeys.TEXT_INDENT_TYPE, 0)
      case .Percent(let value):
        setFloat(StyleKeys.TEXT_INDENT, value * 100)
        setUInt8(StyleKeys.TEXT_INDENT_TYPE, 1)
      case .Zero:
        setFloat(StyleKeys.TEXT_INDENT, 0)
        setUInt8(StyleKeys.TEXT_INDENT_TYPE, 0)
      }
      setUInt8(StyleKeys.TEXT_INDENT_STATE, StyleState.SET)

      if(inBatch){
        setOrAppendState(StateKeys.textIndent)
      }else {
        notifyTextStyleChanged(StateKeys.textIndent)
      }
    }
  }

  /// line-clamp: the most lines a text shows, 0 for none.
  public var lineClamp: Int32 {
    get {
      return getInt32(StyleKeys.LINE_CLAMP)
    }
    set {
      prepareMut()
      setInt32(StyleKeys.LINE_CLAMP, max(0, newValue))
      setUInt8(StyleKeys.LINE_CLAMP_STATE, StyleState.SET)

      if(inBatch){
        setOrAppendState(StateKeys.lineClamp)
      }else {
        notifyTextStyleChanged(StateKeys.lineClamp)
      }
    }
  }

  public var fontVariantNumeric: FontVariantNumeric {
    get {
      return FontVariantNumeric(rawValue: getUInt8(StyleKeys.FONT_VARIANT_NUMERIC))
    }
    set {
      prepareMut()
      let old = getUInt8(StyleKeys.FONT_VARIANT_NUMERIC)
      if newValue.rawValue != old {
        setUInt8(StyleKeys.FONT_VARIANT_NUMERIC, newValue.rawValue)
        setUInt8(StyleKeys.FONT_VARIANT_NUMERIC_STATE, StyleState.SET)
    
        if(inBatch){
          setOrAppendState(StateKeys.fontVariantNumeric)
        }else {
          notifyTextStyleChanged(StateKeys.fontVariantNumeric)
        }
      }
    }
  }

  public var fontVariantNumericString: String {
    get { fontVariantNumeric.cssValue }
    set { applyStyle(StyleWrite.Property.FONT_VARIANT_NUMERIC, newValue) }
  }

  public var decorationColor: UInt32 {
    get {
      return getUInt32(StyleKeys.DECORATION_COLOR)
    }
    set {
      prepareMut()
      setUInt32(StyleKeys.DECORATION_COLOR, newValue)
      setUInt8(StyleKeys.DECORATION_COLOR_STATE, StyleState.SET)
      
      if(inBatch){
        setOrAppendState(StateKeys.decorationColor)
      }else {
        notifyTextStyleChanged(StateKeys.decorationColor)
      }
    }
  }
  
  public func setDecorationColor(ui color: UIColor) {
    decorationColor = color.toUInt32()
  }
  
  public func setDecorationColor(css color: String) {
    guard let argb = cssColorARGB(color) else { return }
    decorationColor = argb
  }
  
  
  
  public var decorationLine: DecorationLine {
    get {
      return DecorationLine(rawValue: getInt8(StyleKeys.DECORATION_LINE)) ?? .None
    }
    set {
      prepareMut()
      setInt8(StyleKeys.DECORATION_LINE, newValue.rawValue)
      setUInt8(StyleKeys.DECORATION_LINE_STATE, StyleState.SET)
      
      if(inBatch){
        setOrAppendState(StateKeys.decorationLine)
      }else {
        notifyTextStyleChanged(StateKeys.decorationLine)
      }
    }
  }

  public var decorationStyle: DecorationStyle {
    get {
      return DecorationStyle(rawValue: getInt8(StyleKeys.DECORATION_STYLE)) ?? .Solid
    }
    set {
      prepareMut()
      setInt8(StyleKeys.DECORATION_STYLE, newValue.rawValue)
      setUInt8(StyleKeys.DECORATION_STYLE_STATE, StyleState.SET)
      if(inBatch){
        setOrAppendState(StateKeys.decorationStyle)
      }else {
        notifyTextStyleChanged(StateKeys.decorationStyle)
      }
    }
  }

  /// Device px; 0 is `auto` (the font's underline thickness).
  public var decorationThickness: Float {
    get {
      return getFloat(StyleKeys.DECORATION_THICKNESS)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.DECORATION_THICKNESS, newValue)
      setUInt8(StyleKeys.DECORATION_THICKNESS_STATE, StyleState.SET)
      if(inBatch){
        setOrAppendState(StateKeys.decorationThinkness)
      }else {
        notifyTextStyleChanged(StateKeys.decorationThinkness)
      }
    }
  }

  public var textDecorationLine: String {
    get { decorationLine.cssValue }
    set {
      applyStyle(StyleWrite.Property.TEXT_DECORATION_LINE, newValue)
    }
  }

  public var textDecorationStyle: String {
    get { decorationStyle.cssValue }
    set {
      applyStyle(StyleWrite.Property.TEXT_DECORATION_STYLE, newValue)
    }
  }

  public var textDecorationColor: String {
    get {
      let c = decorationColor
      return c == Constants.UNSET_COLOR ? "currentcolor" : c.rgbaToHexCSS()
    }
    set {
      applyStyle(StyleWrite.Property.TEXT_DECORATION_COLOR, newValue)
    }
  }

  /// `text-decoration` shorthand: line keywords, a style, a color and a
  /// thickness in any order. Omitted longhands reset, as on the web.
  public func setTextDecoration(_ css: String) {
    applyStyle(StyleWrite.Property.TEXT_DECORATION, css)
  }

  public func setBorderColor(_ css: String) {
    applyStyle(StyleWrite.Property.BORDER_COLOR, css)
  }

  public func applyListStyleType(_ css: String) {
    let v = css.trimmingCharacters(in: .whitespaces).lowercased()
    let type: ListStyleType
    switch v {
    case "none": type = .None
    case "disc": type = .Disc
    case "circle": type = .Circle
    case "square": type = .Square
    case "decimal": type = .Decimal
    case "decimal-leading-zero": type = .DecimalLeadingZero
    case "lower-alpha", "lower-latin": type = .LowerAlpha
    case "upper-alpha", "upper-latin": type = .UpperAlpha
    case "lower-roman": type = .LowerRoman
    case "upper-roman": type = .UpperRoman
    case "lower-greek": type = .LowerGreek
    default: return
    }
    listStyleType = type
  }

  public func applyListStylePosition(_ css: String) {
    let v = css.trimmingCharacters(in: .whitespaces).lowercased()
    let pos: ListStylePosition
    switch v {
    case "inside": pos = .Inside
    case "outside": pos = .Outside
    default: return
    }
    listStylePosition = pos
  }

  public var fontSize: Float {
    get {
      return getFloat(StyleKeys.FONT_SIZE)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.FONT_SIZE, newValue)
      setUInt8(StyleKeys.FONT_SIZE_TYPE, 0)
      setUInt8(StyleKeys.FONT_SIZE_STATE, StyleState.SET)

      if(inBatch){
        setOrAppendState(StateKeys.fontSize)
      }else {
        notifyTextStyleChanged(StateKeys.fontSize)
      }

      syncFontMetrics()
    }
  }

  /// Font size as a percentage of the parent's (`1.5em` is 150).
  public func setFontSizePercent(_ percent: Float) {
    prepareMut()
    setFloat(StyleKeys.FONT_SIZE, percent)
    setUInt8(StyleKeys.FONT_SIZE_TYPE, 1)
    setUInt8(StyleKeys.FONT_SIZE_STATE, StyleState.SET)

    if(inBatch){
      setOrAppendState(StateKeys.fontSize)
    }else {
      notifyTextStyleChanged(StateKeys.fontSize)
    }

    syncFontMetrics()
  }
  
  public func setFontStyle(_ style: FontStyle, _ slant: Int32){
    prepareMut()
    // slant ignored unless it's oblique
    
    let previous = fontStyle
    if(previous != style){
      
      setInt8(StyleKeys.FONT_STYLE_TYPE, style.rawValue)
      setUInt8(StyleKeys.FONT_STYLE_STATE, StyleState.SET)
      
      switch style {
      case .Normal:
        font.style = .normal()
        setInt32(StyleKeys.FONT_STYLE_SLANT, 0)
        break
      case .Italic:
        font.style = .italic()
        setInt32(StyleKeys.FONT_STYLE_SLANT, 0)
        break
      case .Oblique:
        font.style = .oblique(withAngle: 0)
        setInt32(StyleKeys.FONT_STYLE_SLANT, slant)
        break
      }
      
      if(inBatch){
        setOrAppendState(StateKeys.fontStyle)
      }else {
        notifyTextStyleChanged(StateKeys.fontStyle)
      }
    
    }
  }
  
  public var textJustify: TextJustify {
    get {
      return TextJustify(rawValue: getInt8(StyleKeys.TEXT_JUSTIFY)) ?? .Auto
    }
    set {
      prepareMut()
      let previous = textJustify
      if(previous != newValue){
        
        setInt8(StyleKeys.TEXT_JUSTIFY, newValue.rawValue)
        setUInt8(StyleKeys.TEXT_JUSTIFY_STATE, StyleState.SET)
        
        if(inBatch){
          setOrAppendState(StateKeys.textJustify)
        }else {
          notifyTextStyleChanged(StateKeys.textJustify)
        }
        
      }
    }
  }
  
  internal var internalFontStyle: NSCFontStyle {
    let type = getInt8(StyleKeys.FONT_STYLE_TYPE)
    switch(type){
    case 0:
      return .normal()
    case 1:
      return .italic()
    case 2:
      let slant = getInt32(StyleKeys.FONT_STYLE_SLANT)
      if(slant > 0){
        return .oblique(withAngle: Int(slant))
      }else {
        return .oblique(withAngle: 0)
      }
    default:
      // todo handle invalid cases
      return font.fontDescriptors.style
    }
  }
  
  
  public var fontStyle: FontStyle {
    get {
      switch(getInt8(StyleKeys.FONT_STYLE_TYPE)){
      case 0:
        return .Normal
      case 1:
        return .Italic
      case 2:
        return .Oblique
      default:
        break
      }
      
      // Invalid font style
      switch(font.fontDescriptors.style.type){
      case .normal:
        return .Normal
      case .italic:
        return .Italic
      case .oblique:
        return .Oblique
      @unknown default:
        return .Normal
      }
      
    }
    set {
      prepareMut()
      let previous = fontStyle
      if previous != newValue || getUInt8(StyleKeys.FONT_STYLE_STATE) != StyleState.SET {
        setInt8(StyleKeys.FONT_STYLE_TYPE, newValue.rawValue)
        setUInt8(StyleKeys.FONT_STYLE_STATE, StyleState.SET)
        // reset to slant 0
        setInt32(StyleKeys.FONT_STYLE_SLANT, 0)
        
        switch newValue {
        case .Normal:
          font.style = .normal()
          break
        case .Italic:
          font.style = .italic()
          break
        case .Oblique:
          font.style = .oblique(withAngle: 0)
          break
        }
        invalidateResolvedFontCache()
        if(inBatch){
          setOrAppendState(StateKeys.fontStyle)
        }else {
          notifyTextStyleChanged(StateKeys.fontStyle)
        }
        syncFontMetrics()
      }
    }
  }
  
  internal func toFontWeight(weight: Int) -> (String, UIFont.Weight, NSCFontWeight) {
    if weight >= 100 && weight <= 1000 {
      switch weight {
      case 100..<200:
        return ("thin", .thin, .thin)
      case 200..<300:
        return ("extraLight", .ultraLight, .extraLight)
      case 300..<400:
        return ("light", .light, .light)
      case 400..<500:
        return ("normal", .regular, .normal)
      case 500..<600:
        return ("medium", .medium, .medium)
      case 600..<700:
        return ("semiBold", .semibold, .semiBold)
      case 700..<800:
        return ("bold", .bold, .bold)
      case 800..<900:
        return ("extraBold", .heavy, .extraBold)
      case 900..<1000:
        return ("black", .black, .black)
      default:
        break
      }
    }
    return ("thin", .thin, .thin)
  }
  
  internal func setFontWeight(_ weight: Int,_ name: String?){
    prepareMut()
    var newWeight: NSCFontWeight? = nil
    if weight >= 100 && weight <= 1000 {
      var newWeightName: String? = name
      switch weight {
      case 100..<200:
        self.weight = .thin
        newWeight = .thin
        newWeightName = "100"
      case 200..<300:
        self.weight = .ultraLight
        newWeight = .extraLight
        newWeightName = "200"
      case 300..<400:
        self.weight = .light
        newWeight = .light
        newWeightName = "300"
      case 400..<500:
        self.weight = .regular
        newWeight = .normal
        newWeightName = "400"
      case 500..<600:
        self.weight = .medium
        newWeight = .medium
        newWeightName = "500"
      case 600..<700:
        self.weight = .semibold
        newWeight = .semiBold
        newWeightName = "600"
      case 700..<800:
        self.weight = .bold
        newWeight = .bold
        newWeightName = "700"
      case 800..<900:
        self.weight = .heavy
        newWeight = .extraBold
        newWeightName = "800"
      case 900..<1000:
        self.weight = .black
        newWeight = .black
        newWeightName = "900"
      default:
        break
      }
      if let name = newWeightName {
        weightName = name
      }
      
      if let newWeight = newWeight {
        node.style.setInt32(StyleKeys.FONT_WEIGHT, Int32(newWeight.rawValue) )
        setUInt8(StyleKeys.FONT_WEIGHT_STATE, StyleState.SET)
        font.weight = newWeight
      }
    }
  }
  
  public var fontFamily: String {
    get {
      return font.family
    }
    set {
      prepareMut()
      let oldFamily = font.family
      if (oldFamily != newValue) {
        guard let oldFont = font else {return}
        // Create new font with updated family
        font = NSCFontFace(family: newValue)
        font.weight = oldFont.weight
        font.style = oldFont.style
        font.fontDescriptors.display = oldFont.fontDescriptors.display
        
        font.loadSync(nil)
        
        syncFontMetrics()
        
        setUInt8(StyleKeys.FONT_FAMILY_STATE, StyleState.SET)
        invalidateResolvedFontCache()
        
        if(inBatch){
          setOrAppendState(StateKeys.fontFamily)
        }else {
          notifyTextStyleChanged(StateKeys.fontFamily)
        }
      }
    }
  }
  
  public var fontWeight: String {
    get {
      return weightName
    }
    set {
      prepareMut()
      let previous = weightName
      switch newValue {
      case "thin":
        weight = .thin
        weightName = "thin"
        font.weight = .thin
      case "ultralight":
        weight = .ultraLight
        weightName = "ultralight"
        font.weight = .extraLight
      case "light":
        weight = .light
        weightName = "light"
        font.weight = .light
      case "normal":
        weight = .regular
        weightName = "normal"
        font.weight = .normal
      case "medium":
        weight = .medium
        weightName = "medium"
        font.weight = .medium
      case "semibold":
        weight = .semibold
        weightName = "semibold"
        font.weight = .semiBold
      case "bold":
        weight = .bold
        weightName = "bold"
        font.weight = .bold
      case "heavy":
        weight = .heavy
        weightName = "heavy"
        font.weight = .extraBold
      case "black":
        weight = .black
        weightName = "black"
        font.weight = .black
      default:
        if let weight = Int(newValue, radix: 10) {
          setFontWeight(weight, nil)
        }
      }
      if previous != weightName || getUInt8(StyleKeys.FONT_WEIGHT_STATE) != StyleState.SET {
        setInt32(StyleKeys.FONT_WEIGHT, Int32(font.weight.rawValue))
        setUInt8(StyleKeys.FONT_WEIGHT_STATE, StyleState.SET)
        invalidateResolvedFontCache()
        if(inBatch){
          setOrAppendState(StateKeys.fontWeight)
        }else {
          notifyTextStyleChanged(StateKeys.fontWeight)
        }
        syncFontMetrics()
      }
    }
  }
  
  
  
  // Text overflow
  // The kind lives in the buffer, where TS writes it; only a custom token is kept here.
  private var textOverflowToken: String? = nil

  public var textOverflow: TextOverflow {
    get {
      switch getUInt8(StyleKeys.TEXT_OVERFLOW) {
      case 1: return .Ellipse(nil)
      case 2: return .Ellipse(textOverflowToken)
      case 3: return .Custom(textOverflowToken ?? "")
      default: return .Clip
      }
    }
    set {
      switch newValue {
      case .Ellipse(let token): textOverflowToken = token
      case .Custom(let token): textOverflowToken = token
      case .Clip: textOverflowToken = nil
      }
      prepareMut()
      setUInt8(StyleKeys.TEXT_OVERFLOW, UInt8(newValue.rawValue))
      setUInt8(StyleKeys.TEXT_OVERFLOW_STATE, StyleState.SET)
      // Text overflow only affects rendering, not measurement
      if(inBatch){
        setOrAppendState(StateKeys.textOverflow)
      }else {
        notifyTextStyleChanged(StateKeys.textOverflow)
      }
    }
  }
  
  public func setTextOverflow(_ flow: TextOverflow, _ value: String){}
  
  public var textOverflowCompat: TextOverflowCompat {
    get {
      return TextOverflowCompat(flow: textOverflow)
    }
    set {
      textOverflow = newValue.flow
    }
  }
  
  public var textTransform: TextTransform {
    get {
      return TextTransform(rawValue: getInt8(StyleKeys.TEXT_TRANSFORM))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.TEXT_TRANSFORM, newValue.rawValue)
      setUInt8(StyleKeys.TEXT_TRANSFORM_STATE, StyleState.SET)
      if(inBatch){
        setOrAppendState(StateKeys.textTransform)
      }else {
        notifyTextStyleChanged(StateKeys.textTransform)
      }
    }
  }
  
  public var whiteSpace: WhiteSpace {
    get {
      return WhiteSpace(rawValue: getInt8(StyleKeys.WHITE_SPACE))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.WHITE_SPACE, newValue.rawValue)
      setUInt8(StyleKeys.WHITE_SPACE_STATE, StyleState.SET)
      if(inBatch){
        setOrAppendState(StateKeys.whiteSpace)
      }else {
        notifyTextStyleChanged(StateKeys.whiteSpace)
      }
    }
  }
  
  public var textWrap: TextWrap {
    get {
      return TextWrap(rawValue: getInt8(StyleKeys.TEXT_WRAP))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.TEXT_WRAP, newValue.rawValue)
      setUInt8(StyleKeys.TEXT_WRAP_STATE, StyleState.SET)
      if(inBatch){
        setOrAppendState(StateKeys.textWrap)
      }else {
        notifyTextStyleChanged(StateKeys.textWrap)
      }
    }
  }
  
  
  public var display: Display {
    get {
      if getUInt8(StyleKeys.VISIBILITY) == MasonStyle.visibilityCollapse { return .None }
      let mode = DisplayMode(rawValue: getInt8(StyleKeys.DISPLAY_MODE))!
      switch mode {
      case .None, .ListItem:
        return Display(rawValue: getInt8(StyleKeys.DISPLAY))!
      case .Inline:
        return .Inline
      case .Contents:
        return .Contents
      case .Box:
        switch Display(rawValue: getInt8(StyleKeys.DISPLAY))! {
        case .Flex:
          return .InlineFlex
        case .Grid:
          return .InlineGrid
        case .Block:
          return .InlineBlock
        case .GridLanes:
          return .InlineGridLanes
        default:
          fatalError("Display cannot be anything other than 1, 2, 3 or 8 when mode is set")
        }
      }
    }
    set {
      if let input = node.view as? MasonInput, input.interceptDisplayWhileHidden(newValue) {
        return
      }
      var displayMode = DisplayMode.None
      var value: Int8
      switch (newValue){
      case .None, .Flex, .Grid , .Block, .GridLanes:
        value = newValue.rawValue
      case .Inline:
        displayMode = .Inline
        value = Display.Block.rawValue
      case .InlineBlock:
        displayMode = .Box
        value = Display.Block.rawValue
      case .InlineFlex:
        displayMode = .Box
        value = Display.Flex.rawValue
      case .InlineGrid:
        displayMode = .Box
        value = Display.Grid.rawValue
      case .InlineGridLanes:
        displayMode = .Box
        value = Display.GridLanes.rawValue
      case .Contents:
        // Text draws in its own element: without a box it lays out as inline.
        displayMode = MasonViewKind.isTextContainer(node.view) ? .Inline : .Contents
        value = Display.Block.rawValue
      }
      prepareMut()
      setInt8(StyleKeys.DISPLAY, value)
      setInt8(StyleKeys.DISPLAY_MODE, displayMode.rawValue)
      setInt8(StyleKeys.TABLE_PART, 0)
      setOrAppendState(StateKeys.display.union(StateKeys.displayMode))

      // `display: none` gives the subtree a zero-sized layout, but a
      // zero-sized UIView still draws unclipped. Take it out of the render
      // tree to match.
      node.view?.isHidden = display == .None || hidesView || MasonDetails.isHidden(node)
    }
  }

  /// `display: contents`: no box, so nothing of its own is drawn, clipped or hit.
  internal var isContents: Bool {
    getInt8(StyleKeys.DISPLAY_MODE) == StyleKeys.DISPLAY_MODE_CONTENTS
  }

  /// `visibility: hidden` or `collapse`: the view isn't drawn, though a hidden one keeps its box.
  internal var hidesView: Bool {
    return getUInt8(StyleKeys.VISIBILITY) != 0
  }
  
  public var position: Position {
    get {
      return Position(rawValue: getInt8(StyleKeys.POSITION))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.POSITION, newValue.rawValue)
      
      setOrAppendState(StateKeys.position)
    }
  }
  public var direction: Direction{
    get {
      return Direction(rawValue: getInt8(StyleKeys.DIRECTION))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.DIRECTION, newValue.rawValue)
      
      setOrAppendState(StateKeys.direction)
      
    }
  }
  
  public var flexDirection: FlexDirection {
    get {
      return FlexDirection(rawValue: getInt8(StyleKeys.FLEX_DIRECTION))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.FLEX_DIRECTION, newValue.rawValue)
      
      setOrAppendState(StateKeys.flexDirection)
    }
  }
  
  
  public var flexWrap: FlexWrap{
    get {
      return FlexWrap(rawValue: getInt8(StyleKeys.FLEX_WRAP))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.FLEX_WRAP, newValue.rawValue)
      setOrAppendState(.flexWrap)
    }
  }
  
  public var overflowCompat: MasonOverflowPointCompat {
    get {
      return MasonOverflowPointCompat(Overflow(rawValue: getInt8(StyleKeys.OVERFLOW_X))!, Overflow(rawValue: getInt8(StyleKeys.OVERFLOW_Y))!)
    }
    set {
      prepareMut()
      updateIntField(offset: StyleKeys.OVERFLOW_X, value:  newValue.x.rawValue, state: .overflowX)
      updateIntField(offset: StyleKeys.OVERFLOW_Y, value:  newValue.y.rawValue, state: .overflowY)
    }
  }
  
  public var overflow: MasonPoint<Overflow> {
    get {
      return MasonPoint(Overflow(rawValue: getInt8(StyleKeys.OVERFLOW_X))!, Overflow(rawValue: getInt8(StyleKeys.OVERFLOW_Y))!)
    }
    set {
      prepareMut()
      updateIntField(offset: StyleKeys.OVERFLOW_X, value:  newValue.x.rawValue, state: .overflowX)
      updateIntField(offset: StyleKeys.OVERFLOW_Y, value:  newValue.y.rawValue, state: .overflowY)
    }
  }
  
  public var overflowX: Overflow{
    get {
      return Overflow(rawValue: getInt8(StyleKeys.OVERFLOW_X))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.OVERFLOW_X, newValue.rawValue)
      setOrAppendState(.overflowX)
    }
  }
  
  public var overflowY: Overflow{
    get {
      return Overflow(rawValue: getInt8(StyleKeys.OVERFLOW_Y))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.OVERFLOW_Y, newValue.rawValue)
      setOrAppendState(.overflowY)
    }
  }
  
  public var alignItems: AlignItems {
    get {
      return AlignItems(rawValue: getInt8(StyleKeys.ALIGN_ITEMS))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.ALIGN_ITEMS, newValue.rawValue)
      setOrAppendState(.alignItems)
    }
  }
  
  public var alignSelf: AlignSelf  {
    get {
      return AlignSelf(rawValue: getInt8(StyleKeys.ALIGN_SELF))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.ALIGN_SELF, newValue.rawValue)
      setOrAppendState(.alignSelf)
    }
  }
  
  public var alignContent: AlignContent {
    get {
      return AlignContent(rawValue: getInt8(StyleKeys.ALIGN_CONTENT))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.ALIGN_CONTENT, newValue.rawValue)
      setOrAppendState(.alignContent)
    }
  }
  
  public var justifyItems: JustifyItems {
    get {
      return JustifyItems(rawValue: getInt8(StyleKeys.JUSTIFY_ITEMS))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.JUSTIFY_ITEMS, newValue.rawValue)
      setOrAppendState(.justifyItems)
    }
  }
  
  public var justifySelf:  JustifySelf {
    get {
      return JustifySelf(rawValue: getInt8(StyleKeys.JUSTIFY_SELF))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.JUSTIFY_SELF, newValue.rawValue)
      setOrAppendState(.justifySelf)
    }
  }
  
  public var justifyContent: JustifyContent {
    get {
      return JustifyContent(rawValue: getInt8(StyleKeys.JUSTIFY_CONTENT))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.JUSTIFY_CONTENT, newValue.rawValue)
      setOrAppendState(.justifyContent)
    }
  }
  
  public var inset: MasonRect<MasonLengthPercentageAuto>{
    get{
      var type = getInt8(StyleKeys.INSET_LEFT_TYPE)
      var value = getFloat(StyleKeys.INSET_LEFT_VALUE)
      
      let left = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.INSET_RIGHT_TYPE)
      value = getFloat(StyleKeys.INSET_RIGHT_VALUE)
      
      let right = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.INSET_TOP_TYPE)
      value = getFloat(StyleKeys.INSET_TOP_VALUE)
      
      let top = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.INSET_BOTTOM_TYPE)
      value = getFloat(StyleKeys.INSET_BOTTOM_VALUE)
      
      let bottom = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      
      return MasonRect(top, right, bottom, left)
    }
    set {
      prepareMut()
      setInt8(StyleKeys.INSET_LEFT_TYPE, newValue.left.type)
      setFloat(StyleKeys.INSET_LEFT_VALUE, newValue.left.value)
      
      setInt8(StyleKeys.INSET_RIGHT_TYPE, newValue.right.type)
      setFloat(StyleKeys.INSET_RIGHT_VALUE, newValue.right.value)
      
      setInt8(StyleKeys.INSET_TOP_TYPE, newValue.top.type)
      setFloat(StyleKeys.INSET_TOP_VALUE, newValue.top.value)
      
      setInt8(StyleKeys.INSET_BOTTOM_TYPE, newValue.bottom.type)
      setFloat(StyleKeys.INSET_BOTTOM_VALUE, newValue.bottom.value)
      
      setOrAppendState(.inset)
    }
  }
  
  
  public var insetCompat: MasonLengthPercentageAutoRectCompat {
    get {
      guard let inset = inset.compatLengthAuto else {
        let compat = MasonLengthPercentageAutoRectCompat(inset)
        inset.compatLengthAuto = compat
        return compat
      }
      
      return inset
    }
    set {
      inset = newValue.intoMasonRect()
    }
  }
  
  
  public func setInsetLeft(_ value: Float, _ type: Int) {
    guard let left = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.INSET_LEFT_TYPE, left.type)
    setFloat(StyleKeys.INSET_LEFT_VALUE, left.value)
    
    
    setOrAppendState(.inset)
  }
  
  public var leftInset: MasonLengthPercentageAuto {
    get {
      return inset.left
    }
    set {
      prepareMut()
      setInt8(StyleKeys.INSET_LEFT_TYPE, newValue.type)
      setFloat(StyleKeys.INSET_LEFT_VALUE, newValue.value)
      
      setOrAppendState(.inset)
    }
  }
  
  public func setInsetRight(_ value: Float, _ type: Int) {
    guard let right = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.INSET_RIGHT_TYPE, right.type)
    setFloat(StyleKeys.INSET_RIGHT_VALUE, right.value)
    
    setOrAppendState(.inset)
  }
  
  public var rightInset: MasonLengthPercentageAuto {
    get {
      return inset.right
    }
    set {
      prepareMut()
      setInt8(StyleKeys.INSET_RIGHT_TYPE, newValue.type)
      setFloat(StyleKeys.INSET_RIGHT_VALUE, newValue.value)
      
      setOrAppendState(.inset)
    }
  }
  
  public func setInsetTop(_ value: Float, _ type: Int) {
    guard let top = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.INSET_TOP_TYPE, top.type)
    setFloat(StyleKeys.INSET_TOP_VALUE, top.value)
    
    setOrAppendState(.inset)
  }
  
  public var topInset: MasonLengthPercentageAuto {
    get {
      return inset.top
    }
    set {
      prepareMut()
      setInt8(StyleKeys.INSET_TOP_TYPE, newValue.type)
      setFloat(StyleKeys.INSET_TOP_VALUE, newValue.value)
      
      setOrAppendState(.inset)
    }
  }
  
  public func setInsetBottom(_ value: Float, _ type: Int) {
    guard let bottom = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.INSET_BOTTOM_TYPE, bottom.type)
    setFloat(StyleKeys.INSET_BOTTOM_VALUE, bottom.value)
    
    setOrAppendState(.inset)
  }
  
  public var bottomInset: MasonLengthPercentageAuto {
    get {
      return inset.bottom
    }
    set {
      prepareMut()
      setInt8(StyleKeys.INSET_BOTTOM_TYPE, newValue.type)
      setFloat(StyleKeys.INSET_BOTTOM_VALUE, newValue.value)
      
      setOrAppendState(.inset)
    }
  }
  
  public func setInsetWithValueType(_ value: Float, _ type: Int) {
    guard let inset = getLengthPercentageAuto(value, type) else {return}
    self.inset = MasonRect(uniform: inset)
  }
  
  
  public var margin: MasonRect<MasonLengthPercentageAuto> {
    get{
      var type = getInt8(StyleKeys.MARGIN_LEFT_TYPE)
      var value = getFloat(StyleKeys.MARGIN_LEFT_VALUE)
      
      let left = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      
      type = getInt8(StyleKeys.MARGIN_RIGHT_TYPE)
      value =  getFloat(StyleKeys.MARGIN_RIGHT_VALUE)
      
      let right = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      
      type = getInt8(StyleKeys.MARGIN_TOP_TYPE)
      value =  getFloat(StyleKeys.MARGIN_TOP_VALUE)
      
      let top = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.MARGIN_BOTTOM_TYPE)
      value =  getFloat(StyleKeys.MARGIN_BOTTOM_VALUE)
      
      let bottom = MasonLengthPercentageAuto.fromValueType(value, type)!
      
      return MasonRect(top, right, bottom, left)
    }
    set {
      prepareMut()
      setInt8(Int(StyleKeys.MARGIN_LEFT_TYPE), newValue.left.type)
      setFloat(Int(StyleKeys.MARGIN_LEFT_VALUE), newValue.left.value)
      
      setInt8(Int(StyleKeys.MARGIN_RIGHT_TYPE), newValue.right.type)
      setFloat(Int(StyleKeys.MARGIN_RIGHT_VALUE), newValue.right.value)
      
      setInt8(Int(StyleKeys.MARGIN_TOP_TYPE), newValue.top.type)
      setFloat(Int(StyleKeys.MARGIN_TOP_VALUE), newValue.top.value)
      
      setInt8(Int(StyleKeys.MARGIN_BOTTOM_TYPE), newValue.bottom.type)
      setFloat(Int(StyleKeys.MARGIN_BOTTOM_VALUE), newValue.bottom.value)
      
      setOrAppendState(.margin)
    }
  }
  
  
  public var marginLeft: MasonLengthPercentageAuto {
    get{
      let type = getInt8(StyleKeys.MARGIN_LEFT_TYPE)
      let value = getFloat(StyleKeys.MARGIN_LEFT_VALUE)
      
      return MasonLengthPercentageAuto.fromValueType(value, type)!
    }
    set {
      prepareMut()
      setInt8(Int(StyleKeys.MARGIN_LEFT_TYPE), newValue.type)
      setFloat(Int(StyleKeys.MARGIN_LEFT_VALUE), newValue.value)
      setOrAppendState(.margin)
    }
  }
  
  public var marginTop: MasonLengthPercentageAuto {
    get{
      let type = getInt8(StyleKeys.MARGIN_TOP_TYPE)
      let value = getFloat(StyleKeys.MARGIN_TOP_VALUE)
      
      return MasonLengthPercentageAuto.fromValueType(value, type)!
    }
    set {
      prepareMut()
      setInt8(Int(StyleKeys.MARGIN_TOP_TYPE), newValue.type)
      setFloat(Int(StyleKeys.MARGIN_TOP_VALUE), newValue.value)
      setOrAppendState(.margin)
    }
  }
  
  public var marginRight: MasonLengthPercentageAuto {
    get{
      let type = getInt8(StyleKeys.MARGIN_RIGHT_TYPE)
      let value = getFloat(StyleKeys.MARGIN_RIGHT_VALUE)
      
      return MasonLengthPercentageAuto.fromValueType(value, type)!
    }
    set {
      prepareMut()
      setInt8(Int(StyleKeys.MARGIN_RIGHT_TYPE), newValue.type)
      setFloat(Int(StyleKeys.MARGIN_RIGHT_VALUE), newValue.value)
      setOrAppendState(.margin)
    }
  }
  
  public var marginBottom: MasonLengthPercentageAuto {
    get{
      let type = getInt8(StyleKeys.MARGIN_BOTTOM_TYPE)
      let value = getFloat(StyleKeys.MARGIN_BOTTOM_VALUE)
      
      return MasonLengthPercentageAuto.fromValueType(value, type)!
    }
    set {
      prepareMut()
      setInt8(Int(StyleKeys.MARGIN_BOTTOM_TYPE), newValue.type)
      setFloat(Int(StyleKeys.MARGIN_BOTTOM_VALUE), newValue.value)
      setOrAppendState(.margin)
    }
  }
  
  
  public var marginCompat: MasonLengthPercentageAutoRectCompat {
    get {
      guard let margin = margin.compatLengthAuto else {
        let compat = MasonLengthPercentageAutoRectCompat(margin)
        margin.compatLengthAuto = compat
        return compat
      }
      
      return margin
    }
    
    set {
      margin = newValue.intoMasonRect()
    }
  }
  
  public func setMarginLeft(_ value: Float, _ type: Int) {
    guard let left = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(Int(StyleKeys.MARGIN_LEFT_TYPE), left.type)
    setFloat(Int(StyleKeys.MARGIN_LEFT_VALUE), left.value)
    
    setOrAppendState(.margin)
  }
  
  public func setMarginRight(_ value: Float, _ type: Int) {
    guard let right = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(Int(StyleKeys.MARGIN_RIGHT_TYPE), right.type)
    setFloat(Int(StyleKeys.MARGIN_RIGHT_VALUE), right.value)
    
    setOrAppendState(.margin)
  }
  
  public func setMarginTop(_ value: Float, _ type: Int) {
    guard let top = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.MARGIN_TOP_TYPE, top.type)
    setFloat(StyleKeys.MARGIN_TOP_VALUE, top.value)
    
    setOrAppendState(.margin)
  }
  
  public func setMarginBottom(_ value: Float, _ type: Int) {
    guard let bottom = getLengthPercentageAuto(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.MARGIN_BOTTOM_TYPE, bottom.type)
    setFloat(StyleKeys.MARGIN_BOTTOM_VALUE, bottom.value)
    
    setOrAppendState(.margin)
  }
  
  public func setMarginWithValueType(_ value: Float, _ type: Int) {
    guard let margin = getLengthPercentageAuto(value, type) else {return}
    
    self.margin = MasonRect(margin, margin, margin, margin)
  }
  
  
  public var padding: MasonRect<MasonLengthPercentage> {
    get{
      var type = getInt8(StyleKeys.PADDING_LEFT_TYPE)
      var value = getFloat(StyleKeys.PADDING_LEFT_VALUE)
      
      let left = MasonLengthPercentage.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.PADDING_RIGHT_TYPE)
      value = getFloat(StyleKeys.PADDING_RIGHT_VALUE)
      
      let right = MasonLengthPercentage.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.PADDING_TOP_TYPE)
      value = getFloat(StyleKeys.PADDING_TOP_VALUE)
      
      let top = MasonLengthPercentage.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.PADDING_BOTTOM_TYPE)
      value = getFloat(StyleKeys.PADDING_BOTTOM_VALUE)
      
      let bottom = MasonLengthPercentage.fromValueType(value, type)!
      
      
      return MasonRect(top, right, bottom, left)
    }
    set {
      prepareMut()
      setInt8(StyleKeys.PADDING_LEFT_TYPE, newValue.left.type)
      setFloat(StyleKeys.PADDING_LEFT_VALUE, newValue.left.value)
      
      setInt8(StyleKeys.PADDING_RIGHT_TYPE, newValue.right.type)
      setFloat(StyleKeys.PADDING_RIGHT_VALUE, newValue.right.value)
      
      setInt8(StyleKeys.PADDING_TOP_TYPE, newValue.top.type)
      setFloat(StyleKeys.PADDING_TOP_VALUE, newValue.top.value)
      
      setInt8(StyleKeys.PADDING_BOTTOM_TYPE, newValue.bottom.type)
      setFloat(StyleKeys.PADDING_BOTTOM_VALUE, newValue.bottom.value)
      
      setOrAppendState(.padding)
    }
  }
  
  
  public var paddingCompat: MasonLengthPercentageRectCompat {
    get {
      guard let padding = padding.compatLength else {
        let compat = MasonLengthPercentageRectCompat(padding)
        padding.compatLength = compat
        return compat
      }
      
      return padding
    }
    
    set {
      padding = newValue.intoMasonRect()
    }
  }
  
  
  public var paddingLeft: MasonLengthPercentage {
    get {
      return MasonLengthPercentage.fromValueType(getFloat(StyleKeys.PADDING_LEFT_VALUE), getInt8(StyleKeys.PADDING_LEFT_TYPE))!
    }
    set {
      setPaddingLeft(newValue.value, Int(newValue.type))
    }
  }
  
  public var paddingTop: MasonLengthPercentage {
    get {
      return MasonLengthPercentage.fromValueType(getFloat(StyleKeys.PADDING_TOP_VALUE), getInt8(StyleKeys.PADDING_TOP_TYPE))!
    }
    set {
      setPaddingTop(newValue.value, Int(newValue.type))
    }
  }
  
  public var paddingRight: MasonLengthPercentage {
    get {
      return MasonLengthPercentage.fromValueType(getFloat(StyleKeys.PADDING_RIGHT_VALUE), getInt8(StyleKeys.PADDING_RIGHT_TYPE))!
    }
    set {
      setPaddingRight(newValue.value, Int(newValue.type))
    }
  }
  
  public var paddingBottom: MasonLengthPercentage {
    get {
      return MasonLengthPercentage.fromValueType(getFloat(StyleKeys.PADDING_BOTTOM_VALUE), getInt8(StyleKeys.PADDING_BOTTOM_TYPE))!
    }
    set {
      setPaddingBottom(newValue.value, Int(newValue.type))
    }
  }
  
  public func setPaddingLeft(_ value: Float, _ type: Int) {
    guard let left = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.PADDING_LEFT_TYPE, left.type)
    setFloat(StyleKeys.PADDING_LEFT_VALUE, left.value)
    
    setOrAppendState(.padding)
  }
  
  public func setPaddingRight(_ value: Float, _ type: Int) {
    guard let right = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.PADDING_RIGHT_TYPE, right.type)
    setFloat(StyleKeys.PADDING_RIGHT_VALUE, right.value)
    
    setOrAppendState(.padding)
  }
  
  public func setPaddingTop(_ value: Float, _ type: Int) {
    guard let top = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.PADDING_TOP_TYPE, top.type)
    setFloat(StyleKeys.PADDING_TOP_VALUE, top.value)
    
    setOrAppendState(.padding)
  }
  
  public func setPaddingBottom(_ value: Float, _ type: Int) {
    guard let bottom = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.PADDING_BOTTOM_TYPE, bottom.type)
    setFloat(StyleKeys.PADDING_BOTTOM_VALUE, bottom.value)
    
    setOrAppendState(.padding)
  }
  
  public func setPaddingWithValueType(_ value: Float, _ type: Int) {
    guard let padding = getLengthPercentage(value, type) else {return}
    
    self.padding = MasonRect(padding, padding, padding, padding)
  }
  
  internal var textShadows: [TextShadow] = []
  public var textShadow: String = "" {
    didSet {
      prepareMut()
      textShadows = ShadowParser.parseTextShadow(style: self, value: textShadow)
      
      if(textShadows.isEmpty && textShadow.trimmingCharacters(in: .whitespaces) != "none"){
        setUInt8(StyleKeys.TEXT_SHADOW_STATE, StyleState.INHERIT)
      }else {
        setUInt8(StyleKeys.TEXT_SHADOW_STATE, StyleState.SET)
      }
      
      notifyTextStyleChanged(StateKeys.textShadow)
    }
  }

  internal var resolvedTextShadows: [TextShadow] {
    guard getUInt8(StyleKeys.TEXT_SHADOW_STATE) == StyleState.INHERIT else { return textShadows }
    return parentStyleWithTextValues?.resolvedTextShadows ?? textShadows
  }

  internal var boxShadows: [BoxShadow] = []
  internal lazy var mBoxShadowRenderer: BoxShadowRenderer = {
    BoxShadowRenderer(style: self)
  }()
  
  /// Shadow layer for rendering outset shadows outside view bounds
  internal lazy var mShadowLayer: MasonShadowLayer = {
    MasonShadowLayer(style: self)
  }()
  private var shadowLayerAdded = false
  private weak var shadowLayerParent: CALayer?

  /// An opaque color fills the whole border box, hiding whatever lies under the element.
  internal var paintsOpaqueBorderBox: Bool {
    guard (resolvedBackgroundColor >> 24) == 0xFF, filter.isEmpty else { return false }
    return (mBackground?.layers.last?.clip ?? .borderBox) == .borderBox
  }

  /// Background or opacity changed without a relayout: re-decide how the shadow is drawn.
  internal func refreshShadowMode(_ viewLayer: CALayer) {
    if shadowLayerAdded && !mShadowLayer.isHidden { mShadowLayer.updateMode(viewLayer: viewLayer) }
  }

  /// The element's opacity or transform changed: the shadow and outline beside it follow.
  internal func followLayer(_ layer: CALayer) {
    if shadowLayerAdded {
      mShadowLayer.opacity = layer.opacity
      mShadowLayer.transform = layer.transform
      if !mShadowLayer.isHidden { mShadowLayer.updateMode(viewLayer: layer) }
    }
    outlineLayer?.opacity = layer.opacity
    outlineLayer?.transform = layer.transform
  }

  internal func followAnimation(_ animation: CAAnimation, forKey key: String?) {
    guard shadowLayerAdded || outlineLayer != nil, let path = (animation as? CAPropertyAnimation)?.keyPath,
          path == "opacity" || path == "position" || path.hasPrefix("transform"),
          let copy = animation.copy() as? CAAnimation else { return }
    copy.delegate = nil
    if shadowLayerAdded { mShadowLayer.add(copy, forKey: key) }
    outlineLayer?.add(copy, forKey: key)
  }

  internal func followRemoval(ofAnimation key: String) {
    if shadowLayerAdded { mShadowLayer.removeAnimation(forKey: key) }
    outlineLayer?.removeAnimation(forKey: key)
  }
  
  public var boxShadow: String = "" {
    didSet {
      boxShadows = ShadowParser.parseBoxShadow(style: self, value: boxShadow)
      if let view = node.view {
        syncShadowLayer(view, viewBounds: view.bounds)

        // Invalidate draw flags so _cachedHasBoxShadow is recalculated
        // before the next draw() pass — prevents stale early-out.
        if let masonView = view as? MasonUIView {
          masonView.invalidateDrawFlags()
        } else {
          view.setNeedsDisplay()
        }
      }
    }
  }

  /// Attach + position the outset box-shadow layer in the SUPERVIEW's layer,
  /// below the child, so it paints beyond the child's bounds and sits behind it
  /// (hosting it in the child's own layer renders the opaque fill as black wedges
  /// over the child's transparent rounded corners).
  private func syncShadowLayer(_ view: UIView, viewBounds: CGRect) {
    let hasOutsetShadows = boxShadows.contains { !$0.inset }
    // A mask clips everything outside the element's box, and the shadow lies wholly outside
    // it; hosted in the superview it would escape the mask, so it is hidden instead.
    guard hasOutsetShadows, !isMasked, !isContents else {
      if shadowLayerAdded { mShadowLayer.isHidden = true }
      return
    }
    mShadowLayer.isHidden = false

    guard let superview = view.superview else { return }
    let host = superview.backingLayer

    if !shadowLayerAdded || shadowLayerParent !== host {
      mShadowLayer.removeFromSuperlayer()
      if let childLayer = view.backingLayer as CALayer?, superview.backingLayer.sublayers?.contains(childLayer) == true {
        superview.backingLayer.insertSublayer(mShadowLayer, below: childLayer)
      } else {
        superview.backingLayer.insertSublayer(mShadowLayer, at: 0)
      }
      shadowLayerAdded = true
      shadowLayerParent = host
    }

    mShadowLayer.zPosition = view.backingLayer.zPosition
    if node.blendMode != 0 { mShadowLayer.compositingFilter = view.backingLayer.compositingFilter }
    mShadowLayer.updateBounds(viewBounds: viewBounds, viewLayer: view.backingLayer)
  }
  
  /// Detach the outset-shadow layer (it lives in the superview's layer, so
  /// removing the child alone leaves a ghost shadow). Call on view removal.
  internal func removeShadowLayer() {
    if shadowLayerAdded {
      mShadowLayer.removeFromSuperlayer()
      shadowLayerAdded = false
      shadowLayerParent = nil
    }
    outlineLayer?.removeFromSuperlayer()
    mFilterStorage?.layer.removeFromSuperlayer()
  }

  /// Set once the element or one of its pseudo-classes has an `outline`.
  internal var usesOutline = false
  internal var outlineLayer: MasonOutlineLayer?

  /// Reset shadow-layer bookkeeping when the layer was pulled externally.
  /// Idempotent; does NOT touch the layer (the caller already removed it).
  internal func markShadowLayerDetached() {
    shadowLayerAdded = false
    shadowLayerParent = nil
  }

  /// Layers beside the element that paint with it.
  internal func syncSiblingLayers(_ zPosition: CGFloat) {
    if shadowLayerAdded { mShadowLayer.zPosition = zPosition }
    outlineLayer?.zPosition = zPosition
  }

  internal func syncSiblingBlend(_ layer: CALayer) {
    if shadowLayerAdded {
      mShadowLayer.compositingFilter = layer.compositingFilter
      mShadowLayer.updateMode(viewLayer: layer)
    }
    outlineLayer?.compositingFilter = layer.compositingFilter
  }

  /// Call this from layoutSubviews to update shadow layer bounds
  internal func updateShadowLayer(for bounds: CGRect) {
    guard let view = node.view else { return }
    syncShadowLayer(view, viewBounds: bounds)
    syncOutline(view)
    mFilterStorage?.syncOutputGeometry()
  }
  
  internal lazy var mBorderRender: CSSBorderRenderer  = {
    CSSBorderRenderer(style: self)
  }()
  
  
  /// Parses a box shorthand in mason-core, which writes it straight into this style's buffer.
  /// False when the value is invalid; the buffer is then unchanged.
  @discardableResult
  internal func applyStyle(_ property: UInt8, _ value: String) -> Bool {
    prepareMut()
    let buffer = values
    guard writeStyle(buffer.mutableBytes.assumingMemoryBound(to: UInt8.self), buffer.length, property, value) else {
      return false
    }
    switch property {
    case StyleWrite.Property.PADDING: setOrAppendState(.padding)
    case StyleWrite.Property.MARGIN: setOrAppendState(.margin)
    case StyleWrite.Property.INSET: setOrAppendState(.inset)
    case StyleWrite.Property.BORDER...StyleWrite.Property.BORDER_BOTTOM:
      mBorderRender.invalidateCache()
      setOrAppendState(MasonStyle.borderStates)
    case StyleWrite.Property.BORDER_RADIUS:
      CSSBorderRenderer.syncBorderRadiusFromBuffer(self)
      setOrAppendState(.borderRadius)
    case StyleWrite.Property.BORDER_COLOR:
      mBorderRender.invalidateCache()
      setOrAppendState(.borderColor)
    case StyleWrite.Property.BORDER_STYLE:
      mBorderRender.invalidateCache()
      setOrAppendState(.borderStyle)
    case StyleWrite.Property.BORDER_WIDTH:
      mBorderRender.invalidateCache()
      setOrAppendState(.border)
    case StyleWrite.Property.TEXT_DECORATION:
      for state in MasonStyle.decorationStates { decorationChanged(state) }
      return true
    case StyleWrite.Property.TEXT_DECORATION_LINE: decorationChanged(.decorationLine); return true
    case StyleWrite.Property.TEXT_DECORATION_STYLE: decorationChanged(.decorationStyle); return true
    case StyleWrite.Property.TEXT_DECORATION_COLOR: decorationChanged(.decorationColor); return true
    case StyleWrite.Property.TEXT_DECORATION_THICKNESS: decorationChanged(.decorationThinkness); return true
    case StyleWrite.Property.TRANSFORM_ORIGIN:
      if inBatch { setOrAppendState(.transformOrigin) } else if transformDependsOnOrigin { applyTransformFromBuffer() }
      return true
    case StyleWrite.Property.PERSPECTIVE...StyleWrite.Property.BACKFACE_VISIBILITY: setOrAppendState(.space3d); return true
    case StyleWrite.Property.OBJECT_POSITION: setOrAppendState(.objectPosition); return true
    case StyleWrite.Property.TEXT_INDENT: decorationChanged(.textIndent); return true
    case StyleWrite.Property.WORD_SPACING: decorationChanged(.wordSpacing); return true
    case StyleWrite.Property.FONT_STRETCH: decorationChanged(.fontStretch); return true
    case StyleWrite.Property.FONT_VARIANT_NUMERIC: decorationChanged(.fontVariantNumeric); return true
    case StyleWrite.Property.FIT_TOLERANCE: setOrAppendState(.fitTolerance); return true
    case StyleWrite.Property.WIDTH, StyleWrite.Property.HEIGHT: setOrAppendState(.size); return true
    case StyleWrite.Property.MIN_WIDTH, StyleWrite.Property.MIN_HEIGHT: setOrAppendState(.minSize); return true
    case StyleWrite.Property.MAX_WIDTH, StyleWrite.Property.MAX_HEIGHT: setOrAppendState(.maxSize); return true
    case StyleWrite.Property.TOP...StyleWrite.Property.LEFT: setOrAppendState(.inset); return true
    case StyleWrite.Property.MARGIN_TOP...StyleWrite.Property.MARGIN_LEFT: setOrAppendState(.margin); return true
    case StyleWrite.Property.PADDING_TOP...StyleWrite.Property.PADDING_LEFT: setOrAppendState(.padding); return true
    case StyleWrite.Property.ROW_GAP, StyleWrite.Property.COLUMN_GAP: setOrAppendState(.gap); return true
    case StyleWrite.Property.FLEX_BASIS: setOrAppendState(.flexBasis); return true
    case StyleWrite.Property.OUTLINE...StyleWrite.Property.OUTLINE_OFFSET: outlineChanged(); return true
    case StyleWrite.Property.SCROLL_SNAP_TYPE...StyleWrite.Property.SCROLL_MARGIN_LEFT: setOrAppendState(.scrollSnap); return true
    case StyleWrite.Property.BORDER_COLLAPSE...StyleWrite.Property.TABLE_LAYOUT: setOrAppendState(.tablePart); return true
    default:
      // corner-shape writes only the exponents.
      var radius = mBorderRender.radius
      radius.topLeft.exponent = CGFloat(getFloat(StyleKeys.BORDER_RADIUS_TOP_LEFT_EXPONENT))
      radius.topRight.exponent = CGFloat(getFloat(StyleKeys.BORDER_RADIUS_TOP_RIGHT_EXPONENT))
      radius.bottomRight.exponent = CGFloat(getFloat(StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT))
      radius.bottomLeft.exponent = CGFloat(getFloat(StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_EXPONENT))
      mBorderRender.radius = radius
      mBorderRender.invalidateCache()
      setOrAppendState(.borderRadius)
    }
    // Radius-dependent drawing (background clip, overflow mask) must refresh at an unchanged size.
    if property >= StyleWrite.Property.BORDER { (node.view as? MasonUIView)?.invalidateDrawFlags() }
    return true
  }

  @objc public func applyCss(_ property: Int, _ value: String) -> Bool {
    return applyStyle(UInt8(truncatingIfNeeded: property), value)
  }

  /// Parses `value` in mason-core into `bytes`: this style's buffer or one of its pseudo-class buffers.
  internal func writeStyle(_ bytes: UnsafeMutablePointer<UInt8>, _ length: Int, _ property: UInt8, _ value: String) -> Bool {
    // Only the units a value names need their basis: viewportSize walks the windows.
    let units = CssUnitScan(value)
    let em = units.em ? resolvedFontSize : 0
    let viewport = units.viewport ? NSCMason.viewportSize : .zero
    let current = units.currentColor ? resolvedColor : 0
    return mason_css_apply_style(property, value, em, NSCMason.rootFontSize, Float(viewport.width), Float(viewport.height),
                                 NSCMason.scale, current, bytes, UInt(length))
  }

  /// A `style` attribute's declarations: mason-core writes the ones stored in this style's buffer
  /// and the state is committed here; the rest come back for the caller's setters.
  internal func applyDeclarations(_ block: String) -> [(String, String)] {
    prepareMut()
    let units = CssUnitScan(block)
    let em = units.em ? resolvedFontSize : 0
    let viewport = units.viewport ? NSCMason.viewportSize : .zero
    let current = units.currentColor ? resolvedColor : 0
    let buffer = values
    var halves: [UInt64] = [0, 0]
    let rest = mason_css_apply_declarations(block, em, NSCMason.rootFontSize, Float(viewport.width), Float(viewport.height),
                                            NSCMason.scale, current, buffer.mutableBytes.assumingMemoryBound(to: UInt8.self),
                                            UInt(buffer.length), &halves)
    let state = StateKeys(low: halves[0], high: halves[1])
    if state != .none {
      if state.contains(.borderRadius) { CSSBorderRenderer.syncBorderRadiusFromBuffer(self) }
      if state.contains(.outline) { outlineChanged() }
      let border = MasonStyle.borderStates.union(.borderRadius)
      if (state.low & border.low) != 0 || (state.high & border.high) != 0 {
        mBorderRender.invalidateCache()
        (node.view as? MasonUIView)?.invalidateDrawFlags()
      }
      setOrAppendState(state)
    }
    guard let rest else { return [] }
    defer { mason_util_destroy_string(rest) }
    return String(cString: rest).split(separator: "\u{1E}").compactMap { declaration in
      let parts = declaration.split(separator: "\u{1F}", maxSplits: 1, omittingEmptySubsequences: false)
      return parts.count == 2 ? (String(parts[0]), String(parts[1])) : nil
    }
  }

  private static let borderStates = StateKeys.border.union(.borderStyle).union(.borderColor)
  private static let decorationStates: [StateKeys] = [.decorationLine, .decorationStyle, .decorationColor, .decorationThinkness]

  /// Text style changes reach the text engine directly outside a batch, as the setters do.
  private func decorationChanged(_ state: StateKeys) {
    if inBatch { setOrAppendState(state) } else { notifyTextStyleChanged(state) }
  }

  public var borderRadius: String = "" {
    didSet {
      applyStyle(StyleWrite.Property.BORDER_RADIUS, borderRadius)
    }
  }
  
  public var cornerShape: String {
    get {
      return _cornerShape
    }
    set {
      _cornerShape = newValue
      applyStyle(StyleWrite.Property.CORNER_SHAPE, newValue)
    }
  }
  private var _cornerShape: String = ""

  public var cornerShapeTopLeft: String {
    get {
      return CSSBorderRenderer.exponentToCornerShapeToken(Float(mBorderRender.radius.topLeft.exponent))
    }
    set {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_TOP_LEFT, newValue)
    }
  }

  public var cornerShapeTopRight: String {
    get {
      return CSSBorderRenderer.exponentToCornerShapeToken(Float(mBorderRender.radius.topRight.exponent))
    }
    set {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_TOP_RIGHT, newValue)
    }
  }

  public var cornerShapeBottomRight: String {
    get {
      return CSSBorderRenderer.exponentToCornerShapeToken(Float(mBorderRender.radius.bottomRight.exponent))
    }
    set {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_BOTTOM_RIGHT, newValue)
    }
  }

  public var cornerShapeBottomLeft: String {
    get {
      return CSSBorderRenderer.exponentToCornerShapeToken(Float(mBorderRender.radius.bottomLeft.exponent))
    }
    set {
      applyStyle(StyleWrite.Property.CORNER_SHAPE_BOTTOM_LEFT, newValue)
    }
  }

  public var border: String {
    get {
      return mBorderRender.css
    }
    set {
      if applyStyle(StyleWrite.Property.BORDER, newValue) { mBorderRender.css = newValue }
    }
  }

  public var paddingCss: String {
    get {
      return padding.cssValue
    }
    set {
      applyStyle(StyleWrite.Property.PADDING, newValue)
    }
  }

  public var marginCss: String {
    get {
      return margin.cssValue
    }
    set {
      applyStyle(StyleWrite.Property.MARGIN, newValue)
    }
  }

  public var insetCss: String {
    get {
      return inset.cssValue
    }
    set {
      applyStyle(StyleWrite.Property.INSET, newValue)
    }
  }

  public var borderLeft: String = "" {
    didSet {
      applyStyle(StyleWrite.Property.BORDER_LEFT, borderLeft)
    }
  }

  public var borderTop: String = "" {
    didSet {
      applyStyle(StyleWrite.Property.BORDER_TOP, borderTop)
    }
  }

  public var borderRight: String = "" {
    didSet {
      applyStyle(StyleWrite.Property.BORDER_RIGHT, borderRight)
    }
  }

  public var borderBottom: String = "" {
    didSet {
      applyStyle(StyleWrite.Property.BORDER_BOTTOM, borderBottom)
    }
  }

  internal var mBorderLeft: CSSBorderRenderer.BorderSide {
    return mBorderRender.left
  }
  
  internal var mBorderTop: CSSBorderRenderer.BorderSide {
    return mBorderRender.top
  }
  
  internal var mBorderRight: CSSBorderRenderer.BorderSide {
    return mBorderRender.right
  }
  
  internal var mBorderBottom: CSSBorderRenderer.BorderSide {
    return mBorderRender.bottom
  }
  
  
  public var borderWidth: MasonRect<MasonLengthPercentage> {
    get {
      return MasonRect(mBorderRender.top.width, mBorderRender.right.width, mBorderRender.bottom.width, mBorderRender.left.width)
    }
    set {
      prepareMut()
      setInt8(StyleKeys.BORDER_LEFT_TYPE, newValue.left.type)
      setFloat(StyleKeys.BORDER_LEFT_VALUE, newValue.left.value)
      
      setInt8(StyleKeys.BORDER_RIGHT_TYPE, newValue.right.type)
      setFloat(StyleKeys.BORDER_RIGHT_VALUE, newValue.right.value)
      
      setInt8(StyleKeys.BORDER_TOP_TYPE, newValue.top.type)
      setFloat(StyleKeys.BORDER_TOP_VALUE, newValue.top.value)
      
      setInt8(StyleKeys.BORDER_BOTTOM_TYPE, newValue.bottom.type)
      setFloat(StyleKeys.BORDER_BOTTOM_VALUE, newValue.bottom.value)
      
      setOrAppendState(.border)
    }
  }
  
  public var borderWidthCompat: MasonLengthPercentageRectCompat {
    get {
      guard let borderWidth = borderWidth.compatLength else {
        let compat = MasonLengthPercentageRectCompat(borderWidth)
        borderWidth.compatLength = compat
        return compat
      }
      
      return borderWidth
    }
    
    set {
      borderWidth = newValue.intoMasonRect()
    }
  }
  
  public func setBorderLeftWidth(_ value: Float, _ type: Int) {
    guard let left = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.BORDER_LEFT_TYPE, left.type)
    setFloat(StyleKeys.BORDER_LEFT_VALUE,  left.value)
    
    setOrAppendState(.border)
  }
  
  public func setBorderRightWidth(_ value: Float, _ type: Int) {
    guard let right = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.BORDER_RIGHT_TYPE, right.type)
    setFloat(StyleKeys.BORDER_RIGHT_VALUE, right.value)
    
    setOrAppendState(.border)
  }
  
  public func setBorderTopWidth(_ value: Float, _ type: Int) {
    guard let top = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.BORDER_TOP_TYPE, top.type)
    setFloat(StyleKeys.BORDER_TOP_VALUE, top.value)
    
    setOrAppendState(.border)
  }
  
  public func setBorderBottomWidth(_ value: Float, _ type: Int) {
    guard let bottom = getLengthPercentage(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.BORDER_TOP_TYPE, bottom.type)
    setFloat(StyleKeys.BORDER_TOP_VALUE, bottom.value)
    
    setOrAppendState(.border)
  }
  
  public func setBorderWidth(_ value: Float, _ type: Int) {
    guard let padding = getLengthPercentage(value, type) else {return}
    
    self.padding = MasonRect(padding, padding, padding, padding)
  }
  
  
  public var flexGrow: Float {
    get {
      return getFloat(StyleKeys.FLEX_GROW)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.FLEX_GROW, newValue)
      setOrAppendState(.flexGrow)
    }
  }
  
  public var flexShrink: Float {
    get {
      return getFloat(StyleKeys.FLEX_SHRINK)
    }
    set {
      prepareMut()
      setFloat(StyleKeys.FLEX_SHRINK, newValue)
      setOrAppendState(.flexShrink)
    }
  }
  
  public var flexBasis: MasonDimension {
    get {
      let value = getFloat(StyleKeys.FLEX_BASIS_VALUE)
      return MasonDimension.fromValueType(value, getInt8(StyleKeys.FLEX_BASIS_TYPE)) ?? MasonDimension.Auto
      
    }
    set {
      prepareMut()
      setInt8(StyleKeys.FLEX_BASIS_TYPE, newValue.type)
      setFloat(StyleKeys.FLEX_BASIS_VALUE, newValue.value)
      
      setOrAppendState(.flexBasis)
    }
  }
  
  public func setFlexBasis(_ value: Float,_ type: Int) {
    if let basis = MasonDimension.fromValueType(value, type) {
      flexBasis = basis
    }
  }
  
  public var scrollBarWidth: MasonDimension {
    get {
      return MasonDimension.Points(getFloat(StyleKeys.SCROLLBAR_WIDTH))
    }
    set {
      prepareMut()
      setFloat(StyleKeys.SCROLLBAR_WIDTH, newValue.value)
      setOrAppendState(.scrollbarWidth)
    }
  }
  
  public func setScrollBarWidth(_ value: Float) {
    scrollBarWidth = MasonDimension.Points(value);
  }
  
  public var align: Align {
    get {
      return Align(rawValue: getInt8(StyleKeys.TEXT_ALIGN))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.TEXT_ALIGN, newValue.rawValue)
      setOrAppendState(StateKeys.align)
    }
  }
  
  public var textAlign: TextAlign {
    get {
      return TextAlign(rawValue: getInt8(StyleKeys.TEXT_ALIGN))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.TEXT_ALIGN, newValue.rawValue)
      setUInt8(StyleKeys.TEXT_ALIGN_STATE, StyleState.SET)
      setOrAppendState(StateKeys.textAlign)
    }
  }
  
  public var boxSizing: BoxSizing {
    get {
      return BoxSizing(rawValue: getInt8(StyleKeys.BOX_SIZING))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.BOX_SIZING, newValue.rawValue)
      setOrAppendState(.boxSizing)
    }
  }
  
  
  public var minSize: MasonSize<MasonDimension>{
    get{
      var type = getInt8(StyleKeys.MIN_WIDTH_TYPE)
      
      var value = getFloat(StyleKeys.MIN_WIDTH_VALUE)
      
      let width = MasonDimension.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.MIN_HEIGHT_TYPE)
      value = getFloat(StyleKeys.MIN_HEIGHT_VALUE)
      
      let height = MasonDimension.fromValueType(value, type)!
      
      return MasonSize(width, height)
    }
    set {
      prepareMut()
      setInt8(StyleKeys.MIN_WIDTH_TYPE, newValue.width.type)
      setFloat(StyleKeys.MIN_WIDTH_VALUE, newValue.width.value)
      
      setInt8(StyleKeys.MIN_HEIGHT_TYPE, newValue.height.type)
      setFloat(StyleKeys.MIN_HEIGHT_VALUE, newValue.height.value)
      
      setOrAppendState(.minSize)
    }
  }
  
  
  public var minSizeCompat: MasonDimensionSizeCompat {
    get {
      guard let minSize = minSize.compatDimension else {
        let compat = MasonDimensionSizeCompat(minSize)
        minSize.compatDimension = compat
        return compat
      }
      
      return minSize
    }
    
    set {
      minSize = newValue.intoMasonSize()
    }
  }
  
  public var minWidth: MasonDimension {
    get {
      return minSize.width
    }
    set {
      prepareMut()
      setInt8(StyleKeys.MIN_WIDTH_TYPE, newValue.type)
      setFloat(StyleKeys.MIN_WIDTH_VALUE, newValue.value)
  
      setOrAppendState(StateKeys.minSize)
    }
  }
  
  public var minHeight: MasonDimension {
    get {
      return minSize.height
    }
    set {
      prepareMut()
      setInt8(StyleKeys.MIN_HEIGHT_TYPE, newValue.type)
      setFloat(StyleKeys.MIN_HEIGHT_VALUE, newValue.value)
  
      setOrAppendState(StateKeys.minSize)
    }
  }
  
  
  public func setMinSizeWidth(_ value: Float, _ type: Int) {
    guard let width = getDimension(value, type) else {return}
    
    minSize = MasonSize(width, minSize.height)
  }
  
  public func setMinSizeHeight(_ value: Float, _ type: Int) {
    guard let height = getDimension(value, type) else {return}
    minSize = MasonSize(minSize.width, height)
  }
  
  public func setMinSizeWidthHeight(_ value: Float, _ type: Int) {
    guard let wh = getDimension(value, type) else {return}
    minSize = MasonSize(wh, wh)
  }
  
  public var size: MasonSize<MasonDimension>{
    get{
      
      var type = getInt8(StyleKeys.WIDTH_TYPE)
      
      var value = getFloat(StyleKeys.WIDTH_VALUE)
      
      let width = MasonDimension.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.HEIGHT_TYPE)
      
      value = getFloat(StyleKeys.HEIGHT_VALUE)
      
      let height = MasonDimension.fromValueType(value, type)!
      
      
      return MasonSize(width, height)
    }
    set {
      prepareMut()
      setInt8(StyleKeys.WIDTH_TYPE, newValue.width.type)
      setFloat(StyleKeys.WIDTH_VALUE, newValue.width.value)
      
      setInt8(StyleKeys.HEIGHT_TYPE, newValue.height.type)
      setFloat(StyleKeys.HEIGHT_VALUE, newValue.height.value)
      
      setOrAppendState(StateKeys.size)
    }
  }
  
  public var sizeCompat: MasonDimensionSizeCompat {
    get {
      guard let size = size.compatDimension else {
        let compat = MasonDimensionSizeCompat(size)
        size.compatDimension = compat
        return compat
      }
      
      return size
    }
    
    set {
      size = newValue.intoMasonSize()
    }
  }
  
  public var sizeCompatWidth: MasonDimensionCompat {
    get {
      return MasonDimensionCompat(value: size.width)
    }
    
    set {
      prepareMut()
      setInt8(StyleKeys.WIDTH_TYPE, newValue.dimension.type)
      setFloat(StyleKeys.WIDTH_VALUE, newValue.dimension.value)
      
      setOrAppendState(StateKeys.size)
    }
  }
  
  public var sizeCompatHeight: MasonDimensionCompat {
    get {
      return MasonDimensionCompat(value: size.height)
    }
    
    set {
      prepareMut()
      setInt8(StyleKeys.HEIGHT_TYPE, newValue.dimension.type)
      setFloat(StyleKeys.HEIGHT_VALUE, newValue.dimension.value)
      setOrAppendState(StateKeys.size)
    }
  }
  
  public func setSizeWidth(_ value: Float, _ type: Int) {
    guard let width = getDimension(value, type) else {return}
    prepareMut()
    
    setInt8(StyleKeys.WIDTH_TYPE, width.type)
    setFloat(StyleKeys.WIDTH_VALUE, width.value)
    
    setOrAppendState(StateKeys.size)
  }
  
  public func setSizeHeight(_ value: Float, _ type: Int) {
    guard let height = getDimension(value, type) else {return}
    prepareMut()
    setInt8(StyleKeys.HEIGHT_TYPE, height.type)
    setFloat(StyleKeys.HEIGHT_VALUE, height.value)
    
    setOrAppendState(StateKeys.size)
  }
  
  public func setSizeWidth(_ width: MasonDimension) {
    prepareMut()
    setInt8(StyleKeys.WIDTH_TYPE, width.type)
    setFloat(StyleKeys.WIDTH_VALUE, width.value)
    
    setOrAppendState(StateKeys.size)
  }
  
  
  public func setSizeHeight(_ height: MasonDimension) {
    prepareMut()
    setInt8(StyleKeys.HEIGHT_TYPE, height.type)
    setFloat(StyleKeys.HEIGHT_VALUE, height.value)
    
    setOrAppendState(StateKeys.size)
  }
  
  public func setSizeWidthHeight(_ value: Float, _ type: Int) {
    guard let wh = getDimension(value, type) else {return}
    size = MasonSize(wh, wh)
  }
  
  public func setSizePoints(_ width: Float, _ height: Float) {
    prepareMut()
    setInt8(StyleKeys.WIDTH_TYPE, MasonDimension.Kind.Points.rawValue)
    setFloat(StyleKeys.WIDTH_VALUE, width)
    
    setInt8(StyleKeys.HEIGHT_TYPE, MasonDimension.Kind.Points.rawValue)
    setFloat(StyleKeys.HEIGHT_VALUE, height)
    
    setOrAppendState(StateKeys.size)
  }
  
  
  
  public var width: MasonDimension {
    get {
      let type = getInt8(StyleKeys.WIDTH_TYPE)
      
      let value = getFloat(StyleKeys.WIDTH_VALUE)
      
      return MasonDimension.fromValueType(value, type)!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.WIDTH_TYPE, newValue.type)
      setFloat(StyleKeys.WIDTH_VALUE, newValue.value)
      
      setOrAppendState(StateKeys.size)
    }
  }
  
  
  public var height: MasonDimension {
    get {
      return MasonDimension.fromValueType(getFloat(StyleKeys.HEIGHT_VALUE), getInt8(StyleKeys.HEIGHT_TYPE))!
    }
    set {
      prepareMut()
      setInt8(StyleKeys.HEIGHT_TYPE, newValue.type)
      setFloat(StyleKeys.HEIGHT_VALUE, newValue.value)
      
      setOrAppendState(StateKeys.size)
    }
  }
  
  public var maxWidth: MasonDimension {
    get {
      return maxSize.width
    }
    set {
      prepareMut()
      setInt8(StyleKeys.MAX_WIDTH_TYPE, newValue.type)
      setFloat(StyleKeys.MAX_WIDTH_VALUE, newValue.value)
  
      setOrAppendState(StateKeys.maxSize)
    }
  }
  
  public var maxHeight: MasonDimension {
    get {
      return maxSize.height
    }
    set {
      prepareMut()
      setInt8(StyleKeys.MAX_HEIGHT_TYPE, newValue.type)
      setFloat(StyleKeys.MAX_HEIGHT_VALUE, newValue.value)
  
      setOrAppendState(StateKeys.maxSize)
    }
  }
  
  
  
  public var maxSize: MasonSize<MasonDimension>{
    get{
      var type = getInt8(StyleKeys.MAX_WIDTH_TYPE)
      
      var value = getFloat(StyleKeys.MAX_WIDTH_VALUE)
      
      let width = MasonDimension.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.MAX_HEIGHT_TYPE)
      
      value = getFloat(StyleKeys.MAX_HEIGHT_VALUE)
      
      let height = MasonDimension.fromValueType(value, type)!
      
      return MasonSize(width, height)
    }
    set {
      prepareMut()
      setInt8(StyleKeys.MAX_WIDTH_TYPE, newValue.width.type)
      setFloat(StyleKeys.MAX_WIDTH_VALUE, newValue.width.value)
      
      setInt8(StyleKeys.MAX_HEIGHT_TYPE, newValue.height.type)
      setFloat(StyleKeys.MAX_HEIGHT_VALUE, newValue.height.value)
      
      setOrAppendState(.maxSize)
    }
  }
  
  public var maxSizeCompat: MasonDimensionSizeCompat {
    get {
      guard let maxSize = maxSize.compatDimension else {
        let compat = MasonDimensionSizeCompat(maxSize)
        maxSize.compatDimension = compat
        return compat
      }
      
      return maxSize
    }
    
    set {
      maxSize = newValue.intoMasonSize()
    }
  }
  
  
  public func setMaxSizeWidth(_ value: Float, _ type: Int) {
    guard let width = getDimension(value, type) else {return}
    
    maxSize = MasonSize(width, maxSize.height)
  }
  
  public func setMaxSizeHeight(_ value: Float, _ type: Int) {
    guard let height = getDimension(value, type) else {return}
    maxSize = MasonSize(maxSize.width, height)
  }
  
  
  public func setMaxSizeWidthHeight(_ value: Float, _ type: Int) {
    guard let wh = getDimension(value, type) else {return}
    maxSize = MasonSize(wh, wh)
  }
  
  /// 0 is `normal`, which a subgrid takes from its parent; a gap of zero is stored as -0.
  private func authoredGap(_ value: Float) -> Float {
    return value == 0 ? -0.0 : value
  }
  
  public var gap: MasonSize<MasonLengthPercentage>{
    get{
      var type = getInt8(StyleKeys.GAP_ROW_TYPE)
      var value = getFloat(StyleKeys.GAP_ROW_VALUE)
      
      let width = MasonLengthPercentage.fromValueType(value, type)!
      
      type = getInt8(StyleKeys.GAP_COLUMN_TYPE)
      value = getFloat(StyleKeys.GAP_COLUMN_VALUE)
      
      let height = MasonLengthPercentage.fromValueType(value, type)!
      
      return MasonSize(width, height)
    }
    set {
      prepareMut()
      
      setInt8(StyleKeys.GAP_ROW_TYPE, newValue.width.type)
      
      setFloat(StyleKeys.GAP_ROW_VALUE, authoredGap(newValue.width.value))
      
      setInt8(StyleKeys.GAP_COLUMN_TYPE, newValue.height.type)
      
      setFloat(StyleKeys.GAP_COLUMN_VALUE, authoredGap(newValue.height.value))
      
      setOrAppendState(.gap)
    }
  }
  
  
  public var gapCompat: MasonLengthPercentageSizeCompat {
    get {
      guard let gap = gap.compatLength else {
        let compat = MasonLengthPercentageSizeCompat(gap)
        gap.compatLength = compat
        return compat
      }
      
      return gap
    }
    
    set {
      gap = newValue.intoMasonSize()
    }
  }
  
  public func setGapRow(_ value: Float, _ type: Int) {
    setRowGap(value, type)
  }
  
  public func setGapColumn(_ value: Float, _ type: Int) {
    setColumnGap(value, type)
  }
  
  public func setRowGap(_ value: Float, _ type: Int) {
    guard let width = getLengthPercentage(value, type) else {return}
    
    gap = MasonSize(width, gap.height)
  }
  
  public func setColumnGap(_ value: Float, _ type: Int) {
    guard let height = getLengthPercentage(value, type) else {return}
    gap = MasonSize(gap.width, height)
  }
  
  
  public var aspectRatio: Float?{
    get {
      let value = getFloat(StyleKeys.ASPECT_RATIO)
      if(value.isNaN){
        return nil
      }
      return value
    }
    set {
      prepareMut()
      if let value = newValue {
        if(value.isNaN){
          setFloat(StyleKeys.ASPECT_RATIO, Float.nan)
        }else {
          setFloat(StyleKeys.ASPECT_RATIO, value)
        }
      }else {
        setFloat(StyleKeys.ASPECT_RATIO, Float.nan)
      }
    }
  }
  
  
  private func lazyCache<T>(
    getCache: () -> T?,
    setCache: (T) -> Void,
    fetch: () -> T
  ) -> T {
    if let cached = getCache() {
      return cached
    } else {
      let value = fetch()
      setCache(value)
      return value
    }
  }
  
  
  private var _gridArea: String?
  public var gridArea: String{
    set {
      gridState.gridArea = newValue
      _gridArea = nil
      _gridColumnStart = nil
      _gridColumnEnd = nil
      _gridRowStart = nil
      _gridRowEnd = nil
      isSlowDirty = true
    }
    get {
      lazyCache(getCache: {_gridArea}, setCache: {it in _gridArea = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_area_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
  }
  
  private var _gridTemplateAreas: String?
  public var gridTemplateAreas: String{
    set {
      gridState.gridTemplateAreas = newValue
      _gridTemplateAreas = nil
      isSlowDirty = true
    }
    get {
      lazyCache(getCache: {_gridTemplateAreas}, setCache: {it in _gridTemplateAreas = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_template_areas_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
  }

  /// transform-origin: `.Points` are device px from the box's left/top edge, `.Percent`
  /// a fraction of its size. Unset is the centre.
  public var transformOrigin: (x: MasonLengthPercentage, y: MasonLengthPercentage) {
    get {
      guard hasTransformOrigin else { return (.Percent(0.5), .Percent(0.5)) }
      func side(_ type: Int, _ value: Int) -> MasonLengthPercentage {
        let v = getFloat(value)
        return getUInt8(type) == 1 ? .Percent(v / 100) : .Points(v)
      }
      return (side(StyleKeys.TRANSFORM_ORIGIN_X_TYPE, StyleKeys.TRANSFORM_ORIGIN_X_VALUE),
              side(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, StyleKeys.TRANSFORM_ORIGIN_Y_VALUE))
    }
    set {
      prepareMut()
      func side(_ length: MasonLengthPercentage, _ type: Int, _ value: Int) {
        switch length {
        case .Points(let v): setUInt8(type, 0); setFloat(value, v)
        case .Percent(let v): setUInt8(type, 1); setFloat(value, v * 100)
        case .Zero: setUInt8(type, 0); setFloat(value, 0)
        }
      }
      side(newValue.x, StyleKeys.TRANSFORM_ORIGIN_X_TYPE, StyleKeys.TRANSFORM_ORIGIN_X_VALUE)
      side(newValue.y, StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, StyleKeys.TRANSFORM_ORIGIN_Y_VALUE)
      setFloat(StyleKeys.TRANSFORM_ORIGIN_Z, 0)
      setUInt8(StyleKeys.TRANSFORM_ORIGIN_STATE, StyleState.SET)

      if(inBatch){
        setOrAppendState(StateKeys.transformOrigin)
      }else if transformDependsOnOrigin {
        applyTransformFromBuffer()
      }
    }
  }

  internal var hasTransformOrigin: Bool {
    return getUInt8(StyleKeys.TRANSFORM_ORIGIN_STATE) != 0
  }

  /// Whether a buffer transform pivots on a set transform-origin or holds a percentage, so it
  /// must be reapplied on resize.
  internal var transformDependsOnOrigin: Bool {
    let flags = getUInt8(StyleKeys.TRANSFORM_FLAGS)
    if flags & StyleKeys.TRANSFORM_FLAG_HAS_PERCENT != 0 { return true }
    return hasTransformOrigin && (getUInt8(StyleKeys.TRANSFORM_COUNT) != 0
      || (flags & StyleKeys.TRANSFORM_FLAG_HAS_MATRIX) != 0)
  }

  /// CSS `perspective`, `perspective-origin`, `transform-style` and `backface-visibility`.
  @discardableResult public func setPerspective(_ value: String) -> Bool { applyStyle(StyleWrite.Property.PERSPECTIVE, value) }
  @discardableResult public func setPerspectiveOrigin(_ value: String) -> Bool { applyStyle(StyleWrite.Property.PERSPECTIVE_ORIGIN, value) }
  @discardableResult public func setTransformStyle(_ value: String) -> Bool { applyStyle(StyleWrite.Property.TRANSFORM_STYLE, value) }
  @discardableResult public func setBackfaceVisibility(_ value: String) -> Bool { applyStyle(StyleWrite.Property.BACKFACE_VISIBILITY, value) }

  private var _transformRaw: String?
  public var transform: String {
    set {
      _transformRaw = newValue
      writeTransformToBuffer(newValue)
      applyTransformFromBuffer()
    }
    get {
      return _transformRaw ?? ""
    }
  }
  
  
  private var _gridAutoRows: String?
  public var gridAutoRows: String{
    set {
      gridState.gridAutoRows = newValue
      _gridAutoRows = nil
      isSlowDirty = true
    }
    get {
      lazyCache(getCache: {_gridAutoRows}, setCache: {it in _gridAutoRows = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_auto_rows_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
  }
  
  
  private var _gridAutoColumns: String?
  public var gridAutoColumns: String{
    set {
      gridState.gridAutoColumns = newValue
      _gridAutoColumns = nil
      isSlowDirty = true
    }
    get {
      lazyCache(getCache: {_gridAutoColumns}, setCache: {it in _gridAutoColumns = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_auto_columns_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
  }
  
  public var gridLanesDirection: GridLanesDirection {
    get {
      return GridLanesDirection(rawValue: getInt8(StyleKeys.GRID_LANES_DIRECTION)) ?? .Normal
    }

    set {
      prepareMut()
      setInt8(StyleKeys.GRID_LANES_DIRECTION, newValue.rawValue)
      setOrAppendState(.gridLanesDirection)
    }
  }

  /// CSS fit-tolerance: `normal` (1em), `infinite`, a length or a percentage.
  public var fitTolerance: String {
    get {
      let value = getFloat(StyleKeys.FIT_TOLERANCE_VALUE)
      switch getInt8(StyleKeys.FIT_TOLERANCE_TYPE) {
      case 1: return "\(value / NSCMason.scale)px"
      case 2: return "\(value * 100)%"
      case 3: return "infinite"
      default: return "normal"
      }
    }
    set {
      applyStyle(StyleWrite.Property.FIT_TOLERANCE, newValue)
    }
  }

  public var gridAutoFlow: GridAutoFlow {
    get {
      return GridAutoFlow(rawValue: getInt8(StyleKeys.GRID_AUTO_FLOW))!
    }
    
    set {
      prepareMut()
      setInt8(StyleKeys.GRID_AUTO_FLOW, newValue.rawValue)
      setOrAppendState(.gridAutoFlow)
    }
  }
  
  private var _gridColumn: String?
  public var gridColumn: String {
    get{
      lazyCache(getCache: {_gridColumn}, setCache: {it in _gridColumn = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_column_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridColumn = newValue
      _gridColumn = nil
      isSlowDirty = true
    }
  }
  
  
  private var _gridColumnStart: String?
  public var gridColumnStart: String {
    get{
      lazyCache(getCache: {_gridColumnStart}, setCache: {it in _gridColumnStart = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_column_start_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridColumnStart = newValue
      _gridColumnStart = nil
      isSlowDirty = true
    }
  }
  
  private var _gridColumnEnd: String?
  public var gridColumnEnd: String {
    get{
      lazyCache(getCache: {_gridColumnEnd}, setCache: {it in _gridColumnEnd = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_column_end_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridColumnEnd = newValue
      _gridColumnEnd = nil
      isSlowDirty = true
    }
  }
  
  
  private var _gridRow: String?
  public var gridRow: String {
    get{
      lazyCache(getCache: {_gridRow}, setCache: {it in _gridRow = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_row_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridRow = newValue
      _gridRow = nil
      isSlowDirty = true
    }
  }
  
  
  private var _gridRowStart: String?
  public var gridRowStart: String {
    get{
      lazyCache(getCache: {_gridRowStart}, setCache: {it in _gridRowStart = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_row_start_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridRowStart = newValue
      _gridRowStart = nil
      isSlowDirty = true
    }
  }
  
  private var _gridRowEnd: String?
  public var gridRowEnd: String {
    get{
      lazyCache(getCache: {_gridRowEnd}, setCache: {it in _gridRowEnd = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_row_end_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridRowEnd = newValue
      _gridRowEnd = nil
      isSlowDirty = true
    }
  }
  
  
  private var _gridTemplateRows: String?
  public var gridTemplateRows: String {
    get{
      lazyCache(getCache: {_gridTemplateRows}, setCache: {it in _gridTemplateRows = it}, fetch: {
        NativeHelpers.toSwiftString {
          mason_style_get_grid_template_rows_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridTemplateRows = newValue
      _gridTemplateRows = nil
      isSlowDirty = true
    }
  }
  
  
  
  private var _gridTemplateColumns: String?
  public var gridTemplateColumns: String {
    get{
      lazyCache(getCache: {_gridTemplateColumns}, setCache: {it in _gridTemplateColumns = it}, fetch: {
        return NativeHelpers.toSwiftString {
          mason_style_get_grid_template_columns_css(node.mason.nativePtr, node.nativePtr)
        } ?? ""
      })
    }
    set {
      gridState.gridTemplateColumns = newValue
      _gridTemplateColumns = nil
      isSlowDirty = true
    }
  }
  
  // MARK: - border-image (string-based, parsed natively)
  
  // Parsed and drawn by NineSlice.swift in place of the border; created on first draw.
  internal var mBorderImageStorage: BorderImage?
  /// Set once a pseudo state carries `border-image`; until then draws skip the pseudo lookup.
  internal var hasPseudoBorderImage = false

  @objc public var borderImage: String = "" {
    didSet {
      if borderImage != oldValue { borderImageChanged() }
    }
  }
  
  
  // MARK: - backdrop-filter (string-based, parsed natively)

  // Created on first parse, like mFilter; layoutSubviews checks it on every view.
  private var mBackdropFilterStorage: CSSFilters.CSSFilter?
  var mBackdropFilter: CSSFilters.CSSFilter {
    if let filter = mBackdropFilterStorage { return filter }
    let filter = CSSFilters.CSSFilter()
    mBackdropFilterStorage = filter
    return filter
  }

  @objc public var backdropFilter: String = "" {
    didSet { backdropChanged() }
  }

  internal var hasPseudoBackdrop = false
  private var appliedBackdrop = ("", "")

  @objc public var backdrop: String = "" {
    didSet { if backdrop != oldValue { pseudoBackdropChanged() } }
  }

  internal func pseudoBackdropChanged() {
    if (resolvedBackdropFilterString, resolvedBackdropString) != appliedBackdrop { backdropChanged() }
  }

  private func backdropChanged() {
    let css = resolvedBackdropFilterString
    let system = resolvedBackdropString
    appliedBackdrop = (css, system)
    if css.isEmpty {
      if let current = mBackdropFilterStorage, !current.filters.isEmpty {
        current.reset()
        node.view?.backingLayer.sublayers?.first(where: { $0.name == CSSFilters.backdropLayerName })?.removeFromSuperlayer()
        if let view = node.view { CSSFilters.BackdropPaint.sync(view.backingLayer) }
      }
      return
    }

    mBackdropFilter.parse(css: css, currentColor: UIColor.colorFromARGB(resolvedColor))

    if !mBackdropFilter.filters.isEmpty {
      if let view = node.view {
        // Border-radius clip is independent of `overflow` (like the
        // element's own background) — re-queried each render frame.
        mBackdropFilter.applyAsBackdrop(to: view, system: system, clipPathProvider: { [weak self, weak view] in
          guard let self = self, let view = view, self.mBorderRender.hasRadii() else { return nil }
          return self.mBorderRender.getClipPath(rect: view.bounds, radius: self.mBorderRender.radius)
        })
      }
    }
  }

  /// Keep the backdrop layer sized to the host view: `backdropFilter` is usually set before the
  /// view has a size.
  func updateBackdropFrames(for bounds: CGRect) {
    guard let backdrop = mBackdropFilterStorage, !backdrop.filters.isEmpty, let view = node.view else { return }
    backdrop.keepBackdropBehind()
    if let backdropLayer = view.backingLayer.sublayers?.first(where: { $0.name == CSSFilters.backdropLayerName }) {
      // The box's own paint, moved just above the backdrop, stays where the view's layer paints.
      let host = view.backingLayer
      let paint = CSSFilters.BackdropPaint.layer(of: host)
      if backdropLayer.frame != bounds || (paint.map { $0.frame != host.bounds } ?? false) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        backdropLayer.frame = bounds
        paint?.frame = host.bounds
        CATransaction.commit()
      }
    }
  }
  
  
  // MARK: - mask-* (string-based, parsed natively; see Mask.swift)

  // Created on first use, so an element that never sets a mask pays nothing.
  internal var mMaskStorage: Mask?
  /// Set once a pseudo state carries a mask longhand; until then masks skip the pseudo lookup.
  internal var hasPseudoMask = false
  // Set once any mask property changes; until then there is nothing to sync.
  internal var maskEverSet = false

  // Each holds the CSS string as last set; the `mask` shorthand is split before it gets here.
  @objc public var maskImage: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskSize: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskPosition: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskRepeat: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskOrigin: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskClip: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskMode: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskComposite: String = "" {
    didSet { maskChanged() }
  }

  // MARK: - clip-path / mask-border-* (string-based, composed into the mask; see ClipPath.swift, NineSlice.swift)

  @objc public var clipPath: String = "" {
    didSet { maskChanged() }
  }

  // The `mask-border` and `-webkit-mask-box-image` shorthands are split before they get here.
  @objc public var maskBorderSource: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskBorderSlice: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskBorderWidth: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskBorderOutset: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskBorderRepeat: String = "" {
    didSet { maskChanged() }
  }

  @objc public var maskBorderMode: String = "" {
    didSet { maskChanged() }
  }

  // MARK: - font-feature-settings (string-based)

  @objc public var fontFeatureSettings: String = "normal" {
    didSet {
      hasFontFeatureSettings = true
      notifyTextStyleChanged(StateKeys.fontFamily)
    }
  }
  private var hasFontFeatureSettings = false

  /// font-feature-settings here or inherited.
  internal var resolvedFontFeatureSettings: String {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.fontFeatureSettings {
      return value
    }
    let value = resolvedFontFeatureSettingsUncached
    resolvedMemo.fontFeatureSettings = value
    return value
  }

  private var resolvedFontFeatureSettingsUncached: String {
    hasFontFeatureSettings ? fontFeatureSettings : (parentStyleWithTextValues?.resolvedFontFeatureSettings ?? "normal")
  }
  
  public func updateNativeStyle() {
    if(inBatch || pendingInvalidation.contains(.invalidating) || pendingInvalidation.rawValue == 0){
      return
    }
    
    if (isSlowDirty) {
      if isDirty != 0 || isDirtyHigh != 0 {
        // Bumped before the text notify, so the attributes the text engine
        // rebuilds there match the final version instead of going stale.
        styleVersion &+= 1
      }
      updateTextStyle()
      
      if(isDirty == 0 && isDirtyHigh == 0){
        
        mason_style_update_non_buffer_data(
          node.mason.nativePtr,
          node.nativePtr,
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
          gridState.gridTemplateAreas,
        )
        
        isSlowDirty = false
        pendingInvalidation = pendingInvalidation.union(.invalidating)
        (node.view as? MasonElement)?.requestLayout()
        pendingInvalidation = .none
        return
      }
      
      
      mason_style_set_with_values(
        node.mason.nativePtr,
        node.nativePtr,
        display.rawValue,
        position.rawValue,
        direction.rawValue,
        flexDirection.rawValue,
        flexWrap.rawValue,
        //overflow.rawValue,
        Overflow.RawValue(0),
        alignItems.rawValue,
        alignSelf.rawValue,
        alignContent.rawValue,
        justifyItems.rawValue,
        justifySelf.rawValue,
        justifyContent.rawValue,
        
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
        
        mBorderRender.left.width.type,
        mBorderRender.left.width.value,
        mBorderRender.right.width.type,
        mBorderRender.right.width.value,
        mBorderRender.top.width.type,
        mBorderRender.top.width.value,
        mBorderRender.bottom.width.type,
        mBorderRender.bottom.width.value,
        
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
        
        aspectRatio ?? Float.nan,
        gridState.gridAutoRows,
        gridState.gridAutoColumns,
        gridAutoFlow.rawValue,
        gridState.gridColumn,
        gridState.gridColumnStart,
        gridState.gridColumnEnd,
        
        gridState.gridRow,
        gridState.gridRowStart,
        gridState.gridRowEnd,
        
        gridState.gridTemplateRows,
        gridState.gridTemplateColumns,
        overflowX.rawValue,
        overflowY.rawValue,
        scrollBarWidth.value,
        textAlign.rawValue,
        boxSizing.rawValue,
        gridState.gridArea,
        gridState.gridTemplateAreas,
      )
      
      let element = node.view as? MasonElement
      
      if(isDirty > 0 || isDirtyHigh > 0){
        let state = StateKeys(low: isDirty, high: isDirtyHigh)
        if(state.contains(.zIndex)){
          MasonStacking.zIndexChanged(node)
        }
        if state.contains(.caretColor) {
          notifyTextStyleChanged(.caretColor)
        }
        if state.contains(.objectPosition) {
          (node.view as? Img)?.masonLayer.setNeedsLayout()
        }
        if state.contains(.transformOrigin) && transformDependsOnOrigin {
          applyTransformFromBuffer()
        }
        if state.contains(.space3d) { MasonSpace.changed(node) }
      }
      
      isSlowDirty = false
      isDirty = 0
      isDirtyHigh = 0
      pendingInvalidation = pendingInvalidation.union(.invalidating)
      (node.view as? MasonElement)?.requestLayout()
      pendingInvalidation = .none
      return
    }
    
    if (isDirty != 0 || isDirtyHigh != 0) {
      
      let element = node.view as? MasonElement
      let state = StateKeys(low: isDirty, high: isDirtyHigh)

      // Before the text notify; see the slow path above.
      styleVersion &+= 1
      updateTextStyle()
      
      if state.contains(.zIndex) {
        MasonStacking.zIndexChanged(node)
      }

      // Dispatch caret-color to input views
      if state.contains(.caretColor) {
        notifyTextStyleChanged(.caretColor)
      }

      // Dispatch object-position to image views
      if state.contains(.objectPosition) {
        (node.view as? Img)?.masonLayer.setNeedsLayout()
      }

      if state.contains(.transformOrigin) && transformDependsOnOrigin {
        applyTransformFromBuffer()
      }
      if state.contains(.space3d) { MasonSpace.changed(node) }
      
      isDirty = 0
      isDirtyHigh = 0
      // transform-origin alone moves no box.
      if state == .transformOrigin {
        pendingInvalidation = .none
        return
      }
      pendingInvalidation = pendingInvalidation.union(.invalidating)
      element?.requestLayout()
      pendingInvalidation = .none
    }
    
  }
  
  
  public override var description: String {
    var aspectRatioDesc = "undefined"
    if let aspectRatio = self.aspectRatio {
      aspectRatioDesc = String(describing: aspectRatio)
    }
    
    let overflowDesc = overflowX == overflowY
    ? overflowX.cssValue
    : "\(overflowX.cssValue) \(overflowY.cssValue)"
    
    let parts: [String] = [
      "display: \(display.cssValue)",
      "position: \(position.cssValue)",
      "flexDirection: \(flexDirection.cssValue)",
      "overflow: \(overflowDesc)",
      "flexWrap: \(flexWrap.cssValue)",
      "alignItems: \(alignItems.cssValue)",
      "alignSelf: \(alignSelf.cssValue)",
      "alignContent: \(alignContent.cssValue)",
      "justifyItems: \(justifyItems.cssValue)",
      "justifySelf: \(justifySelf.cssValue)",
      "justifyContent: \(justifyContent.cssValue)",
      "margin: \(margin.cssValue)",
      "padding: \(padding.cssValue)",
      "border: \(border)",
      "gap: \(gap.cssValue)",
      "flexGrow: \(flexGrow)",
      "flexShrink: \(flexShrink)",
      "flexBasis: \(flexBasis.cssValue)",
      "size: \(size.cssValue)",
      "minSize: \(minSize.cssValue)",
      "maxSize: \(maxSize.cssValue)",
      "aspectRatio: \(aspectRatioDesc)",
      "gridAutoRows: \(gridAutoRows)",
      "gridAutoColumns: \(gridAutoColumns)",
      "gridColumn: \(gridColumn)",
      "gridRow: \(gridRow)",
      "gridTemplateRows: \(gridTemplateRows)",
      "gridTemplateColumns: \(gridTemplateColumns)",
      "scrollBarWidth: \(scrollBarWidth)"
    ]
    
    let joined = parts.joined(separator: ",\n  ")
    
    return """
        (MasonStyle) {
          \(joined)
        }
        """
  }
}


// Mark resolved props
extension MasonStyle {
  // Parent's style for inherited text properties. Must NOT gate on
  // isValueInitialized: that flag lags JS style writes by a beat, but the
  // underlying buffer is already correct, so gating on it can find no
  // "initialized" ancestor and silently fall back to unset (0) values.
  private var parentStyleWithTextValues: MasonStyle? {
    return node.parent?.style
  }
  
  private static func resolvedFontCacheKey(family: String, weight: NSCFontWeight, style: NSCFontStyle) -> UInt64 {
    var hasher = Hasher()
    hasher.combine(family)
    hasher.combine(weight)
    hasher.combine(style)
    return UInt64(bitPattern: Int64(hasher.finalize()))
  }
  
  // Loaded faces for the generic families, shared by every text view: loading
  // one resolves the system font and was paid again by each new view. Custom
  // @font-face families can finish loading later, so they are never cached.
  private static let genericFamilies: Set<String> = ["sans-serif", "serif", "monospace", "system", "system-ui", "ui-sans-serif", "ui-serif", "ui-monospace", "-apple-system", "cursive", "fantasy"]
  private static var loadedGenericFaces: [String: NSCFontFace] = [:]

  /// A loaded face for `face`'s family and style when it is a generic family (main thread).
  internal static func loadedGenericFace(like face: NSCFontFace) -> NSCFontFace? {
    let family = face.family.lowercased()
    guard genericFamilies.contains(family) else { return nil }
    let key = "\(family)|\(face.style.type.rawValue)"
    if let cached = loadedGenericFaces[key] { return cached }
    let loaded = NSCFontFace(family: face.family)
    loaded.style = face.style
    loaded.loadSync(nil)
    guard loaded.font != nil else { return nil }
    loadedGenericFaces[key] = loaded
    return loaded
  }

  internal func invalidateResolvedFontCache() {
    _cachedResolvedFont = nil
    _resolvedFontKey = 0
  }
  
  internal var resolvedFontFace: NSCFontFace {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.fontFace {
      return value
    }
    let value = resolvedFontFaceUncached
    resolvedMemo.fontFace = value
    return value
  }

  private var resolvedFontFaceUncached: NSCFontFace {
    let familyState = getUInt8(StyleKeys.FONT_FAMILY_STATE)
    let weightState = getUInt8(StyleKeys.FONT_WEIGHT_STATE)
    let styleState = getUInt8(StyleKeys.FONT_STYLE_STATE)
    
    // If all font properties are inherited, use parent's font face
    if (familyState == StyleState.INHERIT && weightState == StyleState.INHERIT && styleState == StyleState.INHERIT) {
      return parentStyleWithTextValues?.resolvedFontFace ?? font
    }
    
    // If family is inherited but weight/style are set, need to create a new FontFace
    let baseFamily = if (familyState == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedFontFace.family ?? font.family
    } else {
      font.family
    }
    
    let resolvedWeight = if (weightState == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedFontWeight
      ?? NSCFontWeight(rawValue: Int(getInt32(StyleKeys.FONT_WEIGHT)))!
    } else {
      NSCFontWeight(rawValue: Int(getInt32(StyleKeys.FONT_WEIGHT)))!
    }
    
    let resolvedStyle = if (styleState == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedInternalFontStyle ?? internalFontStyle
    } else {
      internalFontStyle
    }
    
    
    // If everything matches current font, return it
    if (font.family == baseFamily && font.weight == resolvedWeight && font.fontDescriptors.style == resolvedStyle) {
      return font
    }
    
    // Check one-slot cache
    let key = MasonStyle.resolvedFontCacheKey(family: baseFamily, weight: resolvedWeight, style: resolvedStyle)
    if let cached = _cachedResolvedFont, _resolvedFontKey == key {
      return cached
    }
    
    // Create a new FontFace with resolved properties and cache it
    let resolvedFont = NSCFontFace(family: baseFamily)
    resolvedFont.weight = resolvedWeight
    resolvedFont.style = resolvedStyle
    _cachedResolvedFont = resolvedFont
    _resolvedFontKey = key
    
    return resolvedFont
  }
  
  // MARK: - Pseudo-aware resolution helpers

  /// Resolve a UInt32 property with pseudo-state overlay.
  /// Returns the base value unless an active pseudo buffer overrides it.
  /// Only reads from pseudo buffers where the property was explicitly marked via `markPseudoSet`.
  internal func resolvePseudoByte(_ valueKey: Int, _ stateKey: Int, _ base: UInt8, _ key: StateKeys) -> UInt8 {
    let mask = node.pseudoMask
    if mask == 0 { return base }
    var result = base
    for state in PSEUDO_CSS_ORDER {
      if (mask & state.rawValue) != 0 {
        if let buf = node.getPseudoBufferRaw(state.rawValue),
           buf.count > stateKey {
          let lowOfs = StyleKeys.PSEUDO_SET_MASK_LOW
          let highOfs = StyleKeys.PSEUDO_SET_MASK_HIGH
          guard buf.count >= highOfs + 8 else { continue }
          let base = buf.baseAddress!
          var setLow: UInt64 = 0
          var setHigh: UInt64 = 0
          memcpy(&setLow, base + lowOfs, 8)
          memcpy(&setHigh, base + highOfs, 8)
          let isSet = (setLow & key.low) != 0 || (setHigh & key.high) != 0
          if isSet {
            result = base.advanced(by: valueKey).pointee
          }
        }
      }
    }
    return result
  }

  internal func resolvePseudoUInt32(_ valueKey: Int, _ stateKey: Int, _ base: UInt32, _ key: StateKeys) -> UInt32 {
    let mask = node.pseudoMask
    if mask == 0 { return base }
    var result = base
    for state in PSEUDO_CSS_ORDER {
      if (mask & state.rawValue) != 0 {
        if let buf = node.getPseudoBufferRaw(state.rawValue),
           buf.count > stateKey {
          // Check if this property was explicitly set in the pseudo buffer
          let lowOfs = StyleKeys.PSEUDO_SET_MASK_LOW
          let highOfs = StyleKeys.PSEUDO_SET_MASK_HIGH
          guard buf.count >= highOfs + 8 else { continue }
          let base = buf.baseAddress!
          var setLow: UInt64 = 0
          var setHigh: UInt64 = 0
          memcpy(&setLow, base + lowOfs, 8)
          memcpy(&setHigh, base + highOfs, 8)
          let isSet = (setLow & key.low) != 0 || (setHigh & key.high) != 0
          if isSet {
            var val: UInt32 = 0
            memcpy(&val, base + valueKey, 4)
            result = val
          }
        }
      }
    }
    return result
  }

  // Resolved properties that handle inheritance
  internal var resolvedColor: UInt32 {
    let state = getUInt8(StyleKeys.FONT_COLOR_STATE)
    let base: UInt32 = if state == StyleState.SET {
      getUInt32(StyleKeys.FONT_COLOR)
    } else if node.isButton {
      node.dimmed(0xFF000000)
    } else if state == StyleState.INHERITED {
      node.dimmed(getUInt32(StyleKeys.FONT_COLOR))
    } else {
      node.dimmed(parentStyleWithTextValues?.resolvedColor ?? getUInt32(StyleKeys.FONT_COLOR))
    }
    return resolvePseudoUInt32(StyleKeys.FONT_COLOR, StyleKeys.FONT_COLOR_STATE, base, .color)
  }

  internal var resolvedFontSize: Float {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.fontSize {
      return value
    }
    let value = resolvedFontSizeUncached
    resolvedMemo.fontSize = value
    return value
  }

  /// The font size text is drawn at: the CSS one times the user's text size.
  internal var textSize: Float { resolvedFontSize * node.resolvedTextScale }

  /// The element's font at the size its text is drawn at.
  internal var textFont: UIFont {
    if font.uiFont == nil { font.loadSync(nil) }
    let size = CGFloat(textSize)
    let face = resolvedFontFace.uiFont ?? font.uiFont ?? UIFont.systemFont(ofSize: CGFloat(Constants.DEFAULT_FONT_SIZE))
    return size > 0 ? face.withSize(size) : face
  }

  private var resolvedFontSizeUncached: Float {
    let state = getUInt8(StyleKeys.FONT_SIZE_STATE)
    let type = getUInt8(StyleKeys.FONT_SIZE_TYPE)
    // PERCENT == 1
    if (type == StyleState.SET) {
      let parentFontSize = {
        if let parent = node.parent, parent.style.isValueInitialized {
          return parent.style.resolvedFontSize
        }else {
          return Constants.DEFAULT_FONT_SIZE
        }
      }()
      
      return resolvePercentageFontSize(parentFontSize)
    }
    
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedFontSize ?? getFloat(StyleKeys.FONT_SIZE)
    } else {
      getFloat(StyleKeys.FONT_SIZE)
    }
  }
  
  internal func resolvePercentageFontSize(_ parentFontSize: Float) -> Float {
    let percent = getFloat(StyleKeys.FONT_SIZE) / 100
    return max(parentFontSize * percent, 0)
  }
  
  internal var resolvedFontWeight: NSCFontWeight {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.fontWeight {
      return value
    }
    let value = resolvedFontWeightUncached
    resolvedMemo.fontWeight = value
    return value
  }

  private var resolvedFontWeightUncached: NSCFontWeight {
    let state = getUInt8(StyleKeys.FONT_WEIGHT_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedFontWeight
      ?? NSCFontWeight(rawValue: Int(getInt32(StyleKeys.FONT_WEIGHT)))!
    } else {
      NSCFontWeight(rawValue: Int(getInt32(StyleKeys.FONT_WEIGHT)))!
    }
  }
  
  internal var resolvedFontStyle: FontStyle{
    let state = getUInt8(StyleKeys.FONT_STYLE_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedFontStyle ?? fontStyle
    } else {
      fontStyle
    }
  }
  
  internal var resolvedInternalFontStyle: NSCFontStyle {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.internalFontStyle {
      return value
    }
    let value = resolvedInternalFontStyleUncached
    resolvedMemo.internalFontStyle = value
    return value
  }

  private var resolvedInternalFontStyleUncached: NSCFontStyle {
    let state = getUInt8(StyleKeys.FONT_STYLE_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedInternalFontStyle ?? internalFontStyle
    } else {
      internalFontStyle
    }
  }
  
  internal var resolvedBackgroundColor: UInt32 {
    // background-color is NOT inherited in CSS - each element has its own.
    // Only return the color if explicitly set on this element.
    let state = getUInt8(StyleKeys.BACKGROUND_COLOR_STATE)
    let base: UInt32 = if (state == StyleState.SET) {
      getUInt32(StyleKeys.BACKGROUND_COLOR)
    } else {
      0 // transparent - do not inherit from parent
    }
    return resolvePseudoUInt32(StyleKeys.BACKGROUND_COLOR, StyleKeys.BACKGROUND_COLOR_STATE, base, .backgroundColor)
  }
  
  internal var resolvedDecorationLine: DecorationLine {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.decorationLine {
      return value
    }
    let value = resolvedDecorationLineUncached
    resolvedMemo.decorationLine = value
    return value
  }

  private var resolvedDecorationLineUncached: DecorationLine {
    let state = getUInt8(StyleKeys.DECORATION_LINE_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedDecorationLine ?? DecorationLine(rawValue:
                                                                            getInt8(StyleKeys.DECORATION_LINE)
      ) ?? .None
    } else {
      DecorationLine(rawValue: getInt8(StyleKeys.DECORATION_LINE)) ?? .None
    }
  }
  
  internal var resolvedDecorationColor: UInt32{
    let state = getUInt8(StyleKeys.DECORATION_COLOR_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedDecorationColor
      ?? getUInt32(StyleKeys.DECORATION_COLOR)
    } else {
      getUInt32(StyleKeys.DECORATION_COLOR)
    }
  }
  
  internal var resolvedDecorationThickness: Float {
    let state = getUInt8(StyleKeys.DECORATION_THICKNESS_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedDecorationThickness
      ?? getFloat(StyleKeys.DECORATION_THICKNESS)
    } else {
      getFloat(StyleKeys.DECORATION_THICKNESS)
    }
  }

  internal var resolvedDecorationStyle: DecorationStyle {
    let state = getUInt8(StyleKeys.DECORATION_STYLE_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedDecorationStyle ?? DecorationStyle(rawValue:
                                                                              getInt8(StyleKeys.DECORATION_STYLE)
      )!
    } else {
      DecorationStyle(rawValue: getInt8(StyleKeys.DECORATION_STYLE))!
    }
  }
  
  internal var resolvedLetterSpacing: Float {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.letterSpacing {
      return value
    }
    let value = resolvedLetterSpacingUncached
    resolvedMemo.letterSpacing = value
    return value
  }

  private var resolvedLetterSpacingUncached: Float {
    let state = getUInt8(StyleKeys.LETTER_SPACING_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedLetterSpacing
      ?? getFloat(StyleKeys.LETTER_SPACING)
    } else {
      getFloat(StyleKeys.LETTER_SPACING)
    }
  }

  internal var resolvedFontVariantNumeric: FontVariantNumeric {
    let state = getUInt8(StyleKeys.FONT_VARIANT_NUMERIC_STATE)
    let base: UInt8 = if state == StyleState.INHERIT {
      parentStyleWithTextValues?.resolvedFontVariantNumeric.rawValue
      ?? getUInt8(StyleKeys.FONT_VARIANT_NUMERIC)
    } else {
      getUInt8(StyleKeys.FONT_VARIANT_NUMERIC)
    }
    let pseudoRaw = resolvePseudoByte(StyleKeys.FONT_VARIANT_NUMERIC, StyleKeys.FONT_VARIANT_NUMERIC_STATE, base, .fontVariantNumeric)
    return FontVariantNumeric(rawValue: pseudoRaw)
  }

  internal var resolvedTextWrap: TextWrap {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textWrap {
      return value
    }
    let value = resolvedTextWrapUncached
    resolvedMemo.textWrap = value
    return value
  }

  private var resolvedTextWrapUncached: TextWrap {
    let state = getUInt8(StyleKeys.TEXT_WRAP_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedTextWrap ?? TextWrap(
        rawValue: getInt8(
          StyleKeys.TEXT_WRAP
        )
      )!
    } else {
      TextWrap(rawValue: getInt8(StyleKeys.TEXT_WRAP))!
    }
  }
  
  internal var resolvedWhiteSpace: WhiteSpace {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.whiteSpace {
      return value
    }
    let value = resolvedWhiteSpaceUncached
    resolvedMemo.whiteSpace = value
    return value
  }

  private var resolvedWhiteSpaceUncached: WhiteSpace {
    let state = getUInt8(StyleKeys.WHITE_SPACE_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedWhiteSpace
      ?? WhiteSpace(rawValue: getInt8(StyleKeys.WHITE_SPACE))!
    } else {
      WhiteSpace(rawValue: getInt8(StyleKeys.WHITE_SPACE))!
    }
  }
  
  internal var resolvedTextTransform: TextTransform {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textTransform {
      return value
    }
    let value = resolvedTextTransformUncached
    resolvedMemo.textTransform = value
    return value
  }

  private var resolvedTextTransformUncached: TextTransform {
    let state = getUInt8(StyleKeys.TEXT_TRANSFORM_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedTextTransform
      ?? TextTransform(rawValue: getInt8(StyleKeys.TEXT_TRANSFORM))!
    } else {
      TextTransform(rawValue: getInt8(StyleKeys.TEXT_TRANSFORM))!
    }
  }
  
  internal var resolvedTextAlign: TextAlign {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textAlign {
      return value
    }
    let value = resolvedTextAlignUncached
    resolvedMemo.textAlign = value
    return value
  }

  private var resolvedTextAlignUncached: TextAlign {
    let state = getUInt8(StyleKeys.TEXT_ALIGN_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedTextAlign ?? TextAlign(
        rawValue: getInt8(
          StyleKeys.TEXT_ALIGN
        )
      )!
    } else {
      TextAlign(rawValue: getInt8(StyleKeys.TEXT_ALIGN))!
    }
  }
  
  internal var resolvedTextJustify: TextJustify {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textJustify {
      return value
    }
    let value = resolvedTextJustifyUncached
    resolvedMemo.textJustify = value
    return value
  }

  private var resolvedTextJustifyUncached: TextJustify {
    if getUInt8(StyleKeys.TEXT_JUSTIFY_STATE) == StyleState.INHERIT, let parent = parentStyleWithTextValues {
      return parent.resolvedTextJustify
    }
    // An unset buffer holds no valid value.
    return TextJustify(rawValue: getInt8(StyleKeys.TEXT_JUSTIFY)) ?? .Auto
  }
  
  internal var resolvedLineHeight: Float {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.lineHeight {
      return value
    }
    let value = resolvedLineHeightUncached
    resolvedMemo.lineHeight = value
    return value
  }

  private var resolvedLineHeightUncached: Float {
    let state = getUInt8(StyleKeys.LINE_HEIGHT_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedLineHeight
      ?? getFloat(StyleKeys.LINE_HEIGHT)
    } else {
      getFloat(StyleKeys.LINE_HEIGHT)
    }
  }
  
  internal var resolvedLineHeightType: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.lineHeightType {
      return value
    }
    let value = resolvedLineHeightTypeUncached
    resolvedMemo.lineHeightType = value
    return value
  }

  private var resolvedLineHeightTypeUncached: UInt8 {
    let state = getUInt8(StyleKeys.LINE_HEIGHT_STATE)
    return if (state == StyleState.INHERIT) {
      parentStyleWithTextValues?.resolvedLineHeightType
      ?? getUInt8(StyleKeys.LINE_HEIGHT_TYPE)
    } else {
      getUInt8(StyleKeys.LINE_HEIGHT_TYPE)
    }
  }
  
  
  // Reset methods
  func resetFontFamilyToInherit() {
    prepareMut()
    setUInt8(StyleKeys.FONT_FAMILY_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.fontFamily)
  }
  
  func resetFontWeightToInherit() {
    prepareMut()
    setUInt8(StyleKeys.FONT_WEIGHT_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.fontWeight)
  }
  
  func resetFontStyleToInherit() {
    prepareMut()
    setUInt8(StyleKeys.FONT_STYLE_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.fontWeight)
  }

  func resetFontVariantNumericToInherit() {
    prepareMut()
    setUInt8(StyleKeys.FONT_VARIANT_NUMERIC_STATE, StyleState.INHERIT)
    notifyTextStyleChanged(StateKeys.fontVariantNumeric)
  }

  internal var resolvedBorderImageString: String {
    for state in PSEUDO_CSS_ORDER.reversed() {
      if node.hasPseudo(state) {
        if let s = node.getPseudoString(state.rawValue, "border-image"), !s.isEmpty {
          return s
        }
      }
    }
    return borderImage
  }

  internal var resolvedBackdropFilterString: String {
    resolvedBackdropValue("backdrop-filter", backdropFilter)
  }

  private var resolvedBackdropString: String {
    resolvedBackdropValue("-mason-backdrop", backdrop)
  }

  private func resolvedBackdropValue(_ name: String, _ base: String) -> String {
    guard hasPseudoBackdrop else { return base }
    for state in PSEUDO_CSS_ORDER.reversed() where node.hasPseudo(state) {
      if let s = node.getPseudoString(state.rawValue, name), !s.isEmpty { return s }
    }
    return base
  }


  internal var resolvedFontFeatureSettingsString: String {
    for state in PSEUDO_CSS_ORDER.reversed() {
      if node.hasPseudo(state) {
        if let s = node.getPseudoString(state.rawValue, "font-feature-settings"), !s.isEmpty {
          return s
        }
      }
    }
    return fontFeatureSettings
  }

  // caret-color inherits, but `auto` (the initial value) inherits as `auto` and means this element's
  // own currentColor - not the color of whichever ancestor the inheritance chain ends at.
  internal var resolvedCaretColor: UInt32 {
    return explicitCaretColor ?? resolvedColor
  }

  // The nearest explicit caret-color, here or inherited. The JS setter stores `auto` as SET with 0.
  private var explicitCaretColor: UInt32? {
    if getUInt8(StyleKeys.CARET_COLOR_STATE) == StyleState.SET {
      let color = getUInt32(Int(StyleKeys.CARET_COLOR))
      return color != 0 ? color : nil
    }
    return parentStyleWithTextValues?.explicitCaretColor
  }

  /// word-spacing here or inherited: device px, a percentage of the space advance, or none.
  internal var resolvedWordSpacingValue: (value: Float, isPercent: Bool)? {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.wordSpacingValue {
      return value
    }
    let value = resolvedWordSpacingValueUncached
    resolvedMemo.wordSpacingValue = value
    return value
  }

  private var resolvedWordSpacingValueUncached: (value: Float, isPercent: Bool)? {
    let state = getUInt8(StyleKeys.WORD_SPACING_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedWordSpacingValue
    }
    if state != StyleState.SET { return nil }
    switch getUInt8(StyleKeys.WORD_SPACING_TYPE) {
    case 0: return (getFloat(StyleKeys.WORD_SPACING), false)
    case 1: return (getFloat(StyleKeys.WORD_SPACING), true)
    default: return nil
    }
  }

  internal var resolvedWordSpacing: Float {
    let state = getUInt8(StyleKeys.WORD_SPACING_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedWordSpacing ?? getFloat(StyleKeys.WORD_SPACING)
    }
    if state == StyleState.SET {
      return getFloat(StyleKeys.WORD_SPACING)
    }
    return 0
  }

  /// The element's direction: its own, else the nearest ancestor's. Inherit when none sets one.
  internal var resolvedDirection: Direction {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.direction {
      return value
    }
    let own = direction
    let value = own == .Inherit ? (parentStyleWithTextValues?.resolvedDirection ?? .Inherit) : own
    resolvedMemo.direction = value
    return value
  }

  internal var isRightToLeft: Bool { resolvedDirection == .RTL }

  internal var writingDirection: NSWritingDirection {
    switch resolvedDirection {
    case .RTL: return .rightToLeft
    case .LTR: return .leftToRight
    default: return .natural
    }
  }

  /// The alignment of a control's text, which has no lines of ours.
  internal var controlTextAlignment: NSTextAlignment {
    switch resolvedTextAlign {
    case .Auto: return resolvedDirection == .Inherit ? .natural : startsAtLeft ? .left : .right
    case .Left: return .left
    case .Right: return .right
    case .Center: return .center
    case .Justify: return .justified
    case .Start: return startsAtLeft ? .left : .right
    case .End: return startsAtLeft ? .right : .left
    }
  }

  /// Whether the box's content starts at its right and scrolls to the left.
  internal var scrollsFromRight: Bool {
    let mode = resolvedWritingMode
    return mode == 0 ? isRightToLeft : mode == 1
  }

  /// Whether text-align's start is the left side; the app's own direction decides when no element sets one.
  internal var startsAtLeft: Bool {
    switch resolvedDirection {
    case .LTR: return true
    case .RTL: return false
    default: return masonLayoutIsLeftToRight()
    }
  }

  internal var resolvedWritingMode: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.writingMode {
      return value
    }
    let value = resolvedWritingModeUncached
    resolvedMemo.writingMode = value
    return value
  }

  private var resolvedWritingModeUncached: UInt8 {
    let state = getUInt8(StyleKeys.WRITING_MODE_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedWritingMode ?? getUInt8(StyleKeys.WRITING_MODE)
    }
    return getUInt8(StyleKeys.WRITING_MODE)
  }

  /// text-orientation: 0 mixed, 1 upright, 2 sideways.
  /// text-spacing-trim: 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto.
  internal var resolvedTextSpacingTrim: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textSpacingTrim {
      return value
    }
    let value = resolvedTextSpacingTrimUncached
    resolvedMemo.textSpacingTrim = value
    return value
  }

  private var resolvedTextSpacingTrimUncached: UInt8 {
    let state = getUInt8(StyleKeys.TEXT_SPACING_TRIM_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedTextSpacingTrim ?? getUInt8(StyleKeys.TEXT_SPACING_TRIM)
    }
    return getUInt8(StyleKeys.TEXT_SPACING_TRIM)
  }

  /// text-combine-upright: 0 none, 1 all, 2-4 digits (that many).
  internal var resolvedTextCombineUpright: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textCombineUpright {
      return value
    }
    let value = resolvedTextCombineUprightUncached
    resolvedMemo.textCombineUpright = value
    return value
  }

  private var resolvedTextCombineUprightUncached: UInt8 {
    let state = getUInt8(StyleKeys.TEXT_COMBINE_UPRIGHT_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedTextCombineUpright ?? getUInt8(StyleKeys.TEXT_COMBINE_UPRIGHT)
    }
    return getUInt8(StyleKeys.TEXT_COMBINE_UPRIGHT)
  }

  internal var resolvedTextOrientation: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textOrientation {
      return value
    }
    let value = resolvedTextOrientationUncached
    resolvedMemo.textOrientation = value
    return value
  }

  private var resolvedTextOrientationUncached: UInt8 {
    let state = getUInt8(StyleKeys.TEXT_ORIENTATION_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedTextOrientation ?? getUInt8(StyleKeys.TEXT_ORIENTATION)
    }
    return getUInt8(StyleKeys.TEXT_ORIENTATION)
  }

  internal var resolvedUnicodeBidi: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.unicodeBidi {
      return value
    }
    let value = resolvedUnicodeBidiUncached
    resolvedMemo.unicodeBidi = value
    return value
  }

  private var resolvedUnicodeBidiUncached: UInt8 {
    let state = getUInt8(StyleKeys.UNICODE_BIDI_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedUnicodeBidi ?? getUInt8(StyleKeys.UNICODE_BIDI)
    }
    return getUInt8(StyleKeys.UNICODE_BIDI)
  }

  internal var resolvedHyphens: UInt8 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.hyphens {
      return value
    }
    let value = resolvedHyphensUncached
    resolvedMemo.hyphens = value
    return value
  }

  private var resolvedHyphensUncached: UInt8 {
    let state = getUInt8(StyleKeys.HYPHENS_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedHyphens ?? getUInt8(StyleKeys.HYPHENS)
    }
    return getUInt8(StyleKeys.HYPHENS)
  }

  /// text-indent here or inherited: device px, or a percentage when `isPercent`.
  internal var resolvedTextIndent: (value: Float, isPercent: Bool) {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.textIndent {
      return value
    }
    let value = resolvedTextIndentUncached
    resolvedMemo.textIndent = value
    return value
  }

  private var resolvedTextIndentUncached: (value: Float, isPercent: Bool) {
    if getUInt8(StyleKeys.TEXT_INDENT_STATE) == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedTextIndent ?? (0, false)
    }
    return (getFloat(StyleKeys.TEXT_INDENT), getUInt8(StyleKeys.TEXT_INDENT_TYPE) == 1)
  }

  /// line-clamp here or inherited: the most lines shown, 0 for none.
  internal var resolvedLineClamp: Int32 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.lineClamp {
      return value
    }
    let value = resolvedLineClampUncached
    resolvedMemo.lineClamp = value
    return value
  }

  private var resolvedLineClampUncached: Int32 {
    if getUInt8(StyleKeys.LINE_CLAMP_STATE) == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedLineClamp ?? 0
    }
    return max(0, getInt32(StyleKeys.LINE_CLAMP))
  }

  internal var resolvedFontStretch: Int32 {
    if resolvedMemo.epoch != MasonStyle.resolveEpoch {
      resolvedMemo = ResolvedMemo(epoch: MasonStyle.resolveEpoch)
    } else if let value = resolvedMemo.fontStretch {
      return value
    }
    let value = resolvedFontStretchUncached
    resolvedMemo.fontStretch = value
    return value
  }

  private var resolvedFontStretchUncached: Int32 {
    let state = getUInt8(StyleKeys.FONT_STRETCH_STATE)
    if state == StyleState.INHERIT {
      return parentStyleWithTextValues?.resolvedFontStretch ?? getInt32(StyleKeys.FONT_STRETCH)
    }
    return getInt32(StyleKeys.FONT_STRETCH)
  }
}

/// Inherited text values a style resolved during one `MasonStyle.resolveEpoch`.
internal struct ResolvedMemo {
  var epoch: UInt64 = 0
  var fontFace: NSCFontFace?
  var fontSize: Float?
  var fontWeight: NSCFontWeight?
  var internalFontStyle: NSCFontStyle?
  var decorationLine: DecorationLine?
  var letterSpacing: Float?
  var textWrap: TextWrap?
  var whiteSpace: WhiteSpace?
  var textTransform: TextTransform?
  var textAlign: TextAlign?
  var textJustify: TextJustify?
  var lineHeight: Float?
  var lineHeightType: UInt8?
  var wordSpacingValue: (value: Float, isPercent: Bool)??
  var writingMode: UInt8?
  var direction: Direction?
  var textSpacingTrim: UInt8?
  var textCombineUpright: UInt8?
  var textOrientation: UInt8?
  var unicodeBidi: UInt8?
  var hyphens: UInt8?
  var textIndent: (value: Float, isPercent: Bool)?
  var lineClamp: Int32?
  var fontStretch: Int32?
  var fontFeatureSettings: String?
}

/// Style slots per arena chunk; matches Rust's `SLOTS_PER_CHUNK`.
internal enum MasonStyleSlots {
  static let perChunk = 64
}

/// A fixed-size NSMutableData over memory Mason owns (a style slot or chunk); it never copies or resizes.
@objc(MasonSlotData)
public final class MasonSlotData: NSMutableData {
  private let ptr: UnsafeMutableRawPointer
  private let size: Int
  /// Keeps the arena that owns the memory alive.
  private let owner: AnyObject?

  internal init(_ ptr: UnsafeMutableRawPointer, _ size: Int, owner: AnyObject?) {
    self.ptr = ptr
    self.size = size
    self.owner = owner
    super.init()
  }

  required init?(coder: NSCoder) {
    fatalError("MasonSlotData can't be decoded")
  }

  public override var length: Int {
    get { size }
    set { precondition(newValue == size, "MasonSlotData is fixed-size") }
  }

  public override var bytes: UnsafeRawPointer { UnsafeRawPointer(ptr) }

  public override var mutableBytes: UnsafeMutableRawPointer { ptr }
}

/// Which length bases a CSS value needs, from one byte scan: Foundation's String search bridges
/// to NSString and costs microseconds per call.
struct CssUnitScan {
  var em = false
  var viewport = false
  var currentColor = false

  init(_ css: String) {
    var previous: UInt8 = 0
    for c in css.utf8 {
      let lower = c | 0x20
      switch (previous, lower) {
      case (UInt8(ascii: "e"), UInt8(ascii: "m")): em = true
      case (UInt8(ascii: "v"), UInt8(ascii: "w")), (UInt8(ascii: "v"), UInt8(ascii: "h")), (UInt8(ascii: "v"), UInt8(ascii: "m")): viewport = true
      case (UInt8(ascii: "c"), UInt8(ascii: "u")): currentColor = true
      default: break
      }
      previous = lower
    }
  }
}
