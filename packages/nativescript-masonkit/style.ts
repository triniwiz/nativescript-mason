import type { ElementDefaults } from './element-defaults';
import { layout as coreLayout } from '@nativescript/core/utils';
import { cssUnits } from './units';
import { displayDensity, masonLayout } from './display-density';
import { isMasonView_, style_ } from './symbols';
import { toCamelCase } from './css-shorthands';
import { pickFontFamily } from './fonts';
import { arrayBufferOf, masonEngine } from './panel-helpers';
import { reportCssDiagnostic } from './diagnostics';
import { resolveCssColors } from './css-colors';
import { evaluateCssMath, evaluateCssMathMixed, hasCssMathFunction, isCssMathFunction, substituteCssMath } from './css-math';
import { encodeWindowsMask, WINDOWS_MASK_PROPERTIES } from './mask';
import { BackgroundProperty } from './background-property';
import { StyleWriteProperty } from './style-write-property';
import { appFolder } from './app-folder';
import { BLEND_MODES } from './blend-mode';
import type { MixBlendMode } from './blend-mode';
import type { DimensionLength, Display, GridAutoFlow, GridLanesDirection, Length, LengthAuto, ListStyleType, SizeLimit, VerticalAlign, View } from '.';
import { Color, CoreTypes, Length as CoreLength, PercentLength as CorePercentLength, Screen, knownFolders } from '@nativescript/core';
import { AlignContent, AlignSelf, AlignItems, JustifyContent, JustifySelf, JustifyItems, Float, Clear } from './utils';

const BACKGROUND_PROPERTIES: Record<string, BackgroundProperty> = {
  background: BackgroundProperty.Shorthand,
  'background-image': BackgroundProperty.Image,
  'background-position': BackgroundProperty.Position,
  'background-position-x': BackgroundProperty.PositionX,
  'background-position-y': BackgroundProperty.PositionY,
  'background-size': BackgroundProperty.Size,
  'background-repeat': BackgroundProperty.Repeat,
  'background-attachment': BackgroundProperty.Attachment,
  'background-origin': BackgroundProperty.Origin,
  'background-clip': BackgroundProperty.Clip,
  'background-blend-mode': BackgroundProperty.BlendMode,
};
const COLOR_SET = 2 ** 32;
const COLOR_CURRENT = 2 ** 33;
let appFolderSent: string | null = null;

/** Windows and Linux resolve `~/` image URLs natively against the app folder. */
function syncAppFolder() {
  const folder = appFolder();
  if (folder !== appFolderSent) {
    NativeScript.Mason.Css.SetAppFolder(folder);
    appFolderSent = folder;
  }
}

// The Windows shell lays out in XAML DIPs, so its style buffer holds DIPs. Core's Windows density
// is 1 until the window has a XamlRoot, so converting stored early styles unscaled and later ones scaled.
const layout: typeof coreLayout = __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? { ...coreLayout, getDisplayDensity: () => 1, toDevicePixels: (value: number) => value, toDeviceIndependentPixels: (value: number) => value } : { ...coreLayout, ...masonLayout };

// A logical margin type: em of the element's own font size, times the device scale (mason-core MARGIN_EM_TYPE).
const MARGIN_EM_TYPE = 3;

enum StyleKeys {
  // <style-keys:offsets> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  STYLE_BUFFER_SIZE = 920,

  CALC_TYPE = 10, // calc() mixing % with a length: VALUE is the percent (a fraction), *_CALC_LENGTH the length
  DISPLAY_MODE_CONTENTS = 4, // display: contents
  TABLE_PART_TABLE = 1,
  TABLE_PART_HEADER_GROUP = 2,
  TABLE_PART_ROW_GROUP = 3,
  TABLE_PART_FOOTER_GROUP = 4,
  TABLE_PART_ROW = 5,
  TABLE_PART_CELL = 6,
  TABLE_PART_CAPTION = 7,
  TABLE_PART_COLUMN = 8,
  TABLE_PART_COLUMN_GROUP = 9,
  TABLE_COLLAPSE = 1, // border-collapse: collapse
  TABLE_CAPTION_BOTTOM = 2, // caption-side: bottom
  TABLE_FIXED = 4, // table-layout: fixed
  TABLE_CELLS_MIDDLE = 8, // cells without a vertical-align are centred, as in an HTML table
  OUTLINE_STYLE_AUTO = 1,
  OUTLINE_STYLE_NONE = 10, // written by the author; 0 is unset and keeps the focus ring
  SCROLL_SNAP_X = 1,
  SCROLL_SNAP_Y = 2,
  SCROLL_SNAP_BOTH = 3,
  SCROLL_SNAP_BLOCK = 4,
  SCROLL_SNAP_INLINE = 5,
  SCROLL_SNAP_MANDATORY = 16,
  STACKING_Z_INDEX = 1, // a z-index other than auto
  STACKING_ISOLATE = 2, // isolation: isolate
  CONTAIN_INLINE_SIZE = 1, // its content doesn't set its width
  CONTAIN_BLOCK_SIZE = 2, // nor its height
  SPACE_PRESERVE = 1, // transform-style: preserve-3d
  SPACE_HIDDEN_BACK = 2, // backface-visibility: hidden
  SPACE_ORIGIN = 4, // perspective-origin is set
  SPACE_TRANSFORMED = 8, // has a transform, set by the platform

  DISPLAY = 0,
  POSITION = 1,
  DIRECTION = 2,
  FLEX_DIRECTION = 3,
  FLEX_WRAP = 4,
  OVERFLOW_X = 5,
  OVERFLOW_Y = 6,

  ALIGN_ITEMS = 7,
  ALIGN_SELF = 8,
  ALIGN_CONTENT = 9,

  JUSTIFY_ITEMS = 10,
  JUSTIFY_SELF = 11,
  JUSTIFY_CONTENT = 12,

  // Each box side group: four types, then four values.
  INSET_LEFT_TYPE = 13,
  INSET_RIGHT_TYPE = 14,
  INSET_TOP_TYPE = 15,
  INSET_BOTTOM_TYPE = 16,
  INSET_LEFT_VALUE = 17, // f32 (17-20)
  INSET_RIGHT_VALUE = 21, // f32 (21-24)
  INSET_TOP_VALUE = 25, // f32 (25-28)
  INSET_BOTTOM_VALUE = 29, // f32 (29-32)

  MARGIN_LEFT_TYPE = 33,
  MARGIN_RIGHT_TYPE = 34,
  MARGIN_TOP_TYPE = 35,
  MARGIN_BOTTOM_TYPE = 36,
  MARGIN_LEFT_VALUE = 37, // f32 (37-40)
  MARGIN_RIGHT_VALUE = 41, // f32 (41-44)
  MARGIN_TOP_VALUE = 45, // f32 (45-48)
  MARGIN_BOTTOM_VALUE = 49, // f32 (49-52)

  PADDING_LEFT_TYPE = 53,
  PADDING_RIGHT_TYPE = 54,
  PADDING_TOP_TYPE = 55,
  PADDING_BOTTOM_TYPE = 56,
  PADDING_LEFT_VALUE = 57, // f32 (57-60)
  PADDING_RIGHT_VALUE = 61, // f32 (61-64)
  PADDING_TOP_VALUE = 65, // f32 (65-68)
  PADDING_BOTTOM_VALUE = 69, // f32 (69-72)

  BORDER_LEFT_TYPE = 73,
  BORDER_RIGHT_TYPE = 74,
  BORDER_TOP_TYPE = 75,
  BORDER_BOTTOM_TYPE = 76,
  BORDER_LEFT_VALUE = 77, // f32 (77-80)
  BORDER_RIGHT_VALUE = 81, // f32 (81-84)
  BORDER_TOP_VALUE = 85, // f32 (85-88)
  BORDER_BOTTOM_VALUE = 89, // f32 (89-92)

  FLEX_GROW = 93, // f32 (93-96)
  FLEX_SHRINK = 97, // f32 (97-100)

  FLEX_BASIS_TYPE = 101,
  FLEX_BASIS_VALUE = 102, // f32 (102-105)

  WIDTH_TYPE = 106,
  HEIGHT_TYPE = 107,
  WIDTH_VALUE = 108, // f32 (108-111)
  HEIGHT_VALUE = 112, // f32 (112-115)

  MIN_WIDTH_TYPE = 116,
  MIN_HEIGHT_TYPE = 117,
  MIN_WIDTH_VALUE = 118, // f32 (118-121)
  MIN_HEIGHT_VALUE = 122, // f32 (122-125)

  MAX_WIDTH_TYPE = 126,
  MAX_HEIGHT_TYPE = 127,
  MAX_WIDTH_VALUE = 128, // f32 (128-131)
  MAX_HEIGHT_VALUE = 132, // f32 (132-135)

  GAP_ROW_TYPE = 136,
  GAP_COLUMN_TYPE = 137,
  GAP_ROW_VALUE = 138, // f32 (138-141)
  GAP_COLUMN_VALUE = 142, // f32 (142-145)

  ASPECT_RATIO = 146, // f32 (146-149)
  GRID_AUTO_FLOW = 150,
  GRID_COLUMN_START_TYPE = 151,
  GRID_COLUMN_END_TYPE = 152,
  GRID_ROW_START_TYPE = 153,
  GRID_ROW_END_TYPE = 154,
  GRID_COLUMN_START_VALUE = 155, // f32 (155-158)
  GRID_COLUMN_END_VALUE = 159, // f32 (159-162)
  GRID_ROW_START_VALUE = 163, // f32 (163-166)
  GRID_ROW_END_VALUE = 167, // f32 (167-170)
  SCROLLBAR_WIDTH = 171, // f32 (171-174)
  ALIGN = 175,
  BOX_SIZING = 176,
  OVERFLOW = 177,
  TABLE_PART = 178, // TABLE_PART_*, with a display of block
  ITEM_IS_REPLACED = 179,
  DISPLAY_MODE = 180,
  FORCE_INLINE = 181,
  MIN_CONTENT_WIDTH = 182, // f32 (182-185)
  MIN_CONTENT_HEIGHT = 186, // f32 (186-189)
  MAX_CONTENT_WIDTH = 190, // f32 (190-193)
  MAX_CONTENT_HEIGHT = 194, // f32 (194-197)

  BORDER_LEFT_STYLE = 198,
  BORDER_RIGHT_STYLE = 199,
  BORDER_TOP_STYLE = 200,
  BORDER_BOTTOM_STYLE = 201,

  BORDER_LEFT_COLOR = 202, // u32 (202-205)
  BORDER_RIGHT_COLOR = 206, // u32 (206-209)
  BORDER_TOP_COLOR = 210, // u32 (210-213)
  BORDER_BOTTOM_COLOR = 214, // u32 (214-217)

  // Elliptical radii: eight types, eight values, then four squircle exponents.
  BORDER_RADIUS_TOP_LEFT_X_TYPE = 218,
  BORDER_RADIUS_TOP_LEFT_Y_TYPE = 219,
  BORDER_RADIUS_TOP_RIGHT_X_TYPE = 220,
  BORDER_RADIUS_TOP_RIGHT_Y_TYPE = 221,
  BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE = 222,
  BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE = 223,
  BORDER_RADIUS_BOTTOM_LEFT_X_TYPE = 224,
  BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE = 225,
  BORDER_RADIUS_TOP_LEFT_X_VALUE = 226, // f32 (226-229)
  BORDER_RADIUS_TOP_LEFT_Y_VALUE = 230, // f32 (230-233)
  BORDER_RADIUS_TOP_RIGHT_X_VALUE = 234, // f32 (234-237)
  BORDER_RADIUS_TOP_RIGHT_Y_VALUE = 238, // f32 (238-241)
  BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE = 242, // f32 (242-245)
  BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE = 246, // f32 (246-249)
  BORDER_RADIUS_BOTTOM_LEFT_X_VALUE = 250, // f32 (250-253)
  BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE = 254, // f32 (254-257)
  BORDER_RADIUS_TOP_LEFT_EXPONENT = 258, // f32 (258-261)
  BORDER_RADIUS_TOP_RIGHT_EXPONENT = 262, // f32 (262-265)
  BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT = 266, // f32 (266-269)
  BORDER_RADIUS_BOTTOM_LEFT_EXPONENT = 270, // f32 (270-273)

  FLOAT = 274,
  CLEAR = 275,
  OBJECT_FIT = 276,

  FONT_METRICS_ASCENT_OFFSET = 277, // f32 (277-280)
  FONT_METRICS_DESCENT_OFFSET = 281, // f32 (281-284)
  FONT_METRICS_X_HEIGHT_OFFSET = 285, // f32 (285-288)
  FONT_METRICS_LEADING_OFFSET = 289, // f32 (289-292)
  FONT_METRICS_CAP_HEIGHT_OFFSET = 293, // f32 (293-296)
  VERTICAL_ALIGN_OFFSET_OFFSET = 297, // f32 (297-300)
  VERTICAL_ALIGN_IS_PERCENT_OFFSET = 301,
  VERTICAL_ALIGN_ENUM_OFFSET = 302,
  VERTICAL_ALIGN_SET = 303, // written by the author
  FIRST_BASELINE_OFFSET = 306, // f32 (306-309)
  Z_INDEX = 310, // i32 (310-313)
  ITEM_IS_LIST = 314,
  ITEM_IS_LIST_ITEM = 315,
  LIST_STYLE_POSITION = 316,
  LIST_STYLE_TYPE = 317,
  LIST_STYLE_POSITION_STATE = 318,
  LIST_STYLE_TYPE_STATE = 319,
  REF_COUNT = 320, // u32 (320-323), copy-on-write share count

  // Inherited text fields. A *_STATE byte is nonzero once the node sets the field.
  FONT_COLOR = 324, // u32 (324-327)
  FONT_COLOR_STATE = 328,
  FONT_SIZE = 329, // f32 (329-332)
  FONT_SIZE_TYPE = 333,
  FONT_SIZE_STATE = 334,
  FONT_WEIGHT = 335, // i32 (335-338)
  FONT_WEIGHT_STATE = 339,
  FONT_STYLE_SLANT = 340, // i32 (340-343)
  FONT_STYLE_TYPE = 344,
  FONT_STYLE_STATE = 345,
  FONT_FAMILY_STATE = 346,
  FONT_RESOLVED_DIRTY = 347,
  BACKGROUND_COLOR = 348, // u32 (348-351)
  BACKGROUND_COLOR_STATE = 352,
  BACKGROUND_COLOR_TYPE = 353,
  DECORATION_LINE = 354,
  DECORATION_LINE_STATE = 355,
  DECORATION_COLOR = 356, // u32 (356-359)
  DECORATION_COLOR_STATE = 360,
  DECORATION_STYLE = 361,
  DECORATION_STYLE_STATE = 362,
  LETTER_SPACING = 363, // f32 (363-366)
  LETTER_SPACING_STATE = 367,
  TEXT_WRAP = 368,
  TEXT_WRAP_STATE = 369,
  WHITE_SPACE = 370,
  WHITE_SPACE_STATE = 371,
  TEXT_TRANSFORM = 372,
  TEXT_TRANSFORM_STATE = 373,
  TEXT_ALIGN = 374,
  TEXT_ALIGN_STATE = 375,
  TEXT_JUSTIFY = 376,
  TEXT_JUSTIFY_STATE = 377,
  TEXT_INDENT = 378, // f32 (378-381)
  TEXT_INDENT_TYPE = 382, // 0 px, 1 %
  TEXT_INDENT_STATE = 383,
  LINE_HEIGHT = 384, // f32 (384-387)
  LINE_HEIGHT_STATE = 388,
  LINE_HEIGHT_TYPE = 389,
  DECORATION_THICKNESS = 390, // f32 (390-393)
  DECORATION_THICKNESS_STATE = 394,
  TEXT_SHADOW_STATE = 395,
  TEXT_OVERFLOW = 396,
  TEXT_OVERFLOW_STATE = 397,

  // Which StateKeys a pseudo-class buffer sets explicitly (same bit layout).
  PSEUDO_SET_MASK_LOW = 398, // i64 (398-405)
  PSEUDO_SET_MASK_HIGH = 406, // i64 (406-413)

  GRID_LANES_DIRECTION = 414, // 0 normal, 1 row, 2 column
  FIT_TOLERANCE_TYPE = 415, // 0 normal (1em), 1 length, 2 percent, 3 infinite
  STACKING = 416, // STACKING_* bits
  CONTAIN = 417, // CONTAIN_* bits
  MIX_BLEND_MODE = 418, // index into the CSS blend mode list
  FONT_VARIANT_NUMERIC = 419, // bitmask
  FONT_VARIANT_NUMERIC_STATE = 420,

  // Up to six inline transform ops, or a full matrix.
  TRANSFORM_COUNT = 422, // number of inline ops (0-6)
  TRANSFORM_FLAGS = 423, // bit 0 HAS_MATRIX, bit 1 IS_3D
  TRANSFORM_OP_0 = 424, // bytes(12) (424-435), type(u8) + pad(3) + a(f32) + b(f32)
  TRANSFORM_OP_1 = 436, // bytes(12) (436-447)
  TRANSFORM_OP_2 = 448, // bytes(12) (448-459)
  TRANSFORM_OP_3 = 460, // bytes(12) (460-471)
  TRANSFORM_OP_4 = 472, // bytes(12) (472-483)
  TRANSFORM_OP_5 = 484, // bytes(12) (484-495)
  TRANSFORM_MATRIX = 496, // bytes(64) (496-559), 16 x f32, 4x4 column-major

  OBJECT_POSITION_X_TYPE = 560, // 0 px, 1 %, 2 keyword
  OBJECT_POSITION_Y_TYPE = 561,
  OBJECT_POSITION_X_VALUE = 562, // f32 (562-565)
  OBJECT_POSITION_Y_VALUE = 566, // f32 (566-569)
  OBJECT_POSITION_STATE = 570,
  WRITING_MODE = 571,
  WRITING_MODE_STATE = 572,
  UNICODE_BIDI = 573,
  UNICODE_BIDI_STATE = 574,
  HYPHENS = 575,
  HYPHENS_STATE = 576,
  CARET_COLOR = 577, // u32 (577-580)
  CARET_COLOR_STATE = 581,
  WORD_SPACING = 582, // f32 (582-585)
  WORD_SPACING_TYPE = 586, // 0 px, 1 %, 2 normal
  WORD_SPACING_STATE = 587,
  FONT_STRETCH = 588, // i32 (588-591), percentage x 100
  FONT_STRETCH_STATE = 592,
  LINE_CLAMP = 593, // i32 (593-596), max lines, 0 none
  LINE_CLAMP_STATE = 597,
  TRANSFORM_ORIGIN_X_TYPE = 598, // 0 px, 1 %
  TRANSFORM_ORIGIN_Y_TYPE = 599,
  TRANSFORM_ORIGIN_X_VALUE = 600, // f32 (600-603)
  TRANSFORM_ORIGIN_Y_VALUE = 604, // f32 (604-607)
  TRANSFORM_ORIGIN_STATE = 608,
  TEXT_ORIENTATION = 609, // 0 mixed, 1 upright, 2 sideways
  TEXT_ORIENTATION_STATE = 610,

  // CSS logical properties, mapped onto physical sides by the box's writing mode and direction.
  // A group's ORDER bytes are its physical slots (top, right, bottom, left; sizes: width, height,
  // min-width, min-height, max-width, max-height) then its logical ones in the order below: 0
  // never written, else the write's LOGICAL_SEQ stamp. A logical value applies to the side it
  // maps to when it was written after that side's physical one. Types are the physical group's.
  LOGICAL_SEQ = 611,
  MARGIN_ORDER = 612, // bytes(8) (612-619)
  MARGIN_BLOCK_START_TYPE = 620,
  MARGIN_INLINE_END_TYPE = 621,
  MARGIN_BLOCK_END_TYPE = 622,
  MARGIN_INLINE_START_TYPE = 623,
  MARGIN_BLOCK_START_VALUE = 624, // f32 (624-627)
  MARGIN_INLINE_END_VALUE = 628, // f32 (628-631)
  MARGIN_BLOCK_END_VALUE = 632, // f32 (632-635)
  MARGIN_INLINE_START_VALUE = 636, // f32 (636-639)
  PADDING_ORDER = 640, // bytes(8) (640-647)
  PADDING_BLOCK_START_TYPE = 648,
  PADDING_INLINE_END_TYPE = 649,
  PADDING_BLOCK_END_TYPE = 650,
  PADDING_INLINE_START_TYPE = 651,
  PADDING_BLOCK_START_VALUE = 652, // f32 (652-655)
  PADDING_INLINE_END_VALUE = 656, // f32 (656-659)
  PADDING_BLOCK_END_VALUE = 660, // f32 (660-663)
  PADDING_INLINE_START_VALUE = 664, // f32 (664-667)
  INSET_ORDER = 668, // bytes(8) (668-675)
  INSET_BLOCK_START_TYPE = 676,
  INSET_INLINE_END_TYPE = 677,
  INSET_BLOCK_END_TYPE = 678,
  INSET_INLINE_START_TYPE = 679,
  INSET_BLOCK_START_VALUE = 680, // f32 (680-683)
  INSET_INLINE_END_VALUE = 684, // f32 (684-687)
  INSET_BLOCK_END_VALUE = 688, // f32 (688-691)
  INSET_INLINE_START_VALUE = 692, // f32 (692-695)
  SIZE_ORDER = 696, // bytes(12) (696-707)
  INLINE_SIZE_TYPE = 708,
  BLOCK_SIZE_TYPE = 709,
  MIN_INLINE_SIZE_TYPE = 710,
  MIN_BLOCK_SIZE_TYPE = 711,
  MAX_INLINE_SIZE_TYPE = 712,
  MAX_BLOCK_SIZE_TYPE = 713,
  INLINE_SIZE_VALUE = 714, // f32 (714-717)
  BLOCK_SIZE_VALUE = 718, // f32 (718-721)
  MIN_INLINE_SIZE_VALUE = 722, // f32 (722-725)
  MIN_BLOCK_SIZE_VALUE = 726, // f32 (726-729)
  MAX_INLINE_SIZE_VALUE = 730, // f32 (730-733)
  MAX_BLOCK_SIZE_VALUE = 734, // f32 (734-737)
  TEXT_COMBINE_UPRIGHT = 738, // 0 none, 1 all, 2-4 digits (that many)
  TEXT_COMBINE_UPRIGHT_STATE = 739,
  TEXT_SPACING_TRIM = 740, // 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto
  TEXT_SPACING_TRIM_STATE = 741,
  VISIBILITY = 742, // 0 visible, 1 hidden, 2 collapse

  // calc() mixing % with a length: the slot's type is CALC_TYPE, its VALUE the percent as a
  // fraction and this the length.
  INSET_LEFT_CALC_LENGTH = 744, // f32 (744-747)
  INSET_RIGHT_CALC_LENGTH = 748, // f32 (748-751)
  INSET_TOP_CALC_LENGTH = 752, // f32 (752-755)
  INSET_BOTTOM_CALC_LENGTH = 756, // f32 (756-759)
  MARGIN_LEFT_CALC_LENGTH = 760, // f32 (760-763)
  MARGIN_RIGHT_CALC_LENGTH = 764, // f32 (764-767)
  MARGIN_TOP_CALC_LENGTH = 768, // f32 (768-771)
  MARGIN_BOTTOM_CALC_LENGTH = 772, // f32 (772-775)
  PADDING_LEFT_CALC_LENGTH = 776, // f32 (776-779)
  PADDING_RIGHT_CALC_LENGTH = 780, // f32 (780-783)
  PADDING_TOP_CALC_LENGTH = 784, // f32 (784-787)
  PADDING_BOTTOM_CALC_LENGTH = 788, // f32 (788-791)
  FLEX_BASIS_CALC_LENGTH = 792, // f32 (792-795)
  WIDTH_CALC_LENGTH = 796, // f32 (796-799)
  HEIGHT_CALC_LENGTH = 800, // f32 (800-803)
  MIN_WIDTH_CALC_LENGTH = 804, // f32 (804-807)
  MIN_HEIGHT_CALC_LENGTH = 808, // f32 (808-811)
  MAX_WIDTH_CALC_LENGTH = 812, // f32 (812-815)
  MAX_HEIGHT_CALC_LENGTH = 816, // f32 (816-819)
  GAP_ROW_CALC_LENGTH = 820, // f32 (820-823)
  GAP_COLUMN_CALC_LENGTH = 824, // f32 (824-827)
  FIT_TOLERANCE_VALUE = 828, // f32 (828-831)
  ORDER = 832, // i32 (832-835)
  OUTLINE_WIDTH = 836, // f32 (836-839)
  OUTLINE_COLOR = 840, // u32 (840-843), the unset color follows the text
  OUTLINE_OFFSET = 844, // f32 (844-847)
  OUTLINE_STYLE = 848, // as BORDER_*_STYLE and OUTLINE_STYLE_*
  SCROLL_SNAP_TYPE = 849, // SCROLL_SNAP_* axis codes, | SCROLL_SNAP_MANDATORY
  SCROLL_SNAP_ALIGN = 850, // block in bits 0-1, inline in 2-3 (0 none, 1 start, 2 center, 3 end), 0x10 scroll-snap-stop: always
  SCROLL_PADDING_PERCENT = 851, // bit per side (top, right, bottom, left): its value is a fraction
  SCROLL_PADDING_TOP = 852, // f32 (852-855)
  SCROLL_PADDING_RIGHT = 856, // f32 (856-859)
  SCROLL_PADDING_BOTTOM = 860, // f32 (860-863)
  SCROLL_PADDING_LEFT = 864, // f32 (864-867)
  SCROLL_MARGIN_TOP = 868, // f32 (868-871)
  SCROLL_MARGIN_RIGHT = 872, // f32 (872-875)
  SCROLL_MARGIN_BOTTOM = 876, // f32 (876-879)
  SCROLL_MARGIN_LEFT = 880, // f32 (880-883)
  TABLE_FLAGS = 884, // TABLE_* bits
  COL_SPAN = 885, // 0 is 1
  ROW_SPAN = 886, // 0 is 1, 255 to the end of the row group
  BORDER_SPACING_X = 887, // f32 (887-890)
  BORDER_SPACING_Y = 891, // f32 (891-894)

  SPACE_3D = 895, // SPACE_* bits
  PERSPECTIVE = 896, // f32 (896-899), 0 none
  PERSPECTIVE_ORIGIN_X_TYPE = 900, // as TRANSFORM_ORIGIN, when SPACE_ORIGIN is set
  PERSPECTIVE_ORIGIN_Y_TYPE = 901,
  PERSPECTIVE_ORIGIN_X_VALUE = 902, // f32 (902-905)
  PERSPECTIVE_ORIGIN_Y_VALUE = 906, // f32 (906-909)
  TRANSFORM_ORIGIN_Z = 910, // f32 (910-913)
  // </style-keys:offsets>
}

export type OverFlow = 'visible' | 'hidden' | 'scroll' | 'clip' | 'auto';

// Windows: the native Style.UpdateGrid takes all grid strings at once. To set one while preserving
// the others, read the current values back from the Grid*Css getters. (Layout grid props like
// grid-auto-flow and gap are buffer-stored and already flow through the live style buffer.)
function windowsSetGrid(nativeView: any, field: string, value: string) {
  const s = nativeView?.Style;
  if (!s) return;
  const g: any = {
    gridAutoRows: s.GridAutoRowsCss,
    gridAutoColumns: s.GridAutoColumnsCss,
    gridColumn: s.GridColumnCss,
    gridColumnStart: s.GridColumnStartCss,
    gridColumnEnd: s.GridColumnEndCss,
    gridRow: s.GridRowCss,
    gridRowStart: s.GridRowStartCss,
    gridRowEnd: s.GridRowEndCss,
    gridTemplateRows: s.GridTemplateRowsCss,
    gridTemplateColumns: s.GridTemplateColumnsCss,
    // Reads back as the four lines and is applied after them, so a read-back would undo the line
    // being set; the FFI skips an empty one.
    gridArea: '',
    gridTemplateAreas: s.GridTemplateAreasCss,
  };
  g[field] = value ?? '';
  // `grid-row`/`grid-column` are shorthands for their `{start,end}` pair; derive
  // start/end from it so all three stay consistent (`span 2` -> start `span 2`,
  // end auto; `1 / 3` -> start `1`, end `3`).
  if (field === 'gridRow' || field === 'gridColumn') {
    const parts = String(value ?? '')
      .split('/')
      .map((p) => p.trim());
    g[field + 'Start'] = parts[0] ?? '';
    g[field + 'End'] = parts.length > 1 ? (parts[1] ?? '') : '';
  }
  s.UpdateGrid(g.gridAutoRows, g.gridAutoColumns, g.gridColumn, g.gridColumnStart, g.gridColumnEnd, g.gridRow, g.gridRowStart, g.gridRowEnd, g.gridTemplateRows, g.gridTemplateColumns, g.gridArea, g.gridTemplateAreas);
  // UpdateGrid doesn't mark the node dirty / invalidate XAML measure on its own;
  // SyncStyle does, so a grid item's placement change re-runs the container layout.
  try {
    (nativeView as NativeScript.Mason.IMasonElement).SyncStyle(-1, -1, -1, -1);
  } catch (_) {}
}

// The buffer holds device pixels; `px` on the way out means a CSS pixel, the
// same as on the way in, so a get/set round-trip is lossless.
function parseDimension(type: number, value: number, view?: DataView, calcKey?: number): DimensionLength {
  switch (type) {
    case StyleKeys.CALC_TYPE:
      return calcCss(value, view, calcKey) as DimensionLength;
    case 0:
      return 'auto';
    case 1:
      return { value: layout.toDeviceIndependentPixels(value), unit: 'px' };
    case 2:
      return { value, unit: '%' };
    case 3:
      return 'min-content';
    case 4:
      return 'max-content';
    case 5:
      return 'fit-content';
    case 6:
      return `fit-content(${layout.toDeviceIndependentPixels(value)}px)`;
    case 7:
      return `fit-content(${value}%)`;
    case 8:
      return 'stretch';
    case 9:
      return 'content';
  }
}

function parseLengthPercentageAuto(type: number, value: number, view?: DataView, calcKey?: number): LengthAuto {
  return parseDimension(type, value, view, calcKey) as LengthAuto;
}

// The CSS text of the expressions mason-core numbered, for reading them back.
const mathTexts = new Map<number, string>();

/** A calc() slot read back as CSS: `calc(50% - 8px)`. */
function calcCss(percent: number, view: DataView | undefined, calcKey: number | undefined): string {
  const length = view && calcKey !== undefined ? layout.toDeviceIndependentPixels(getFloat32(view, calcKey)) : 0;
  if (Number.isNaN(length)) return mathTexts.get(percent) ?? 'auto';
  const round = (n: number) => Math.round(n * 10000) / 10000;
  return `calc(${round(percent * 100)}% ${length < 0 ? '-' : '+'} ${round(Math.abs(length))}px)`;
}

// CSS `px` is a CSS pixel, which is the same size as a dip — so it scales with
// the device, exactly as on the web. This deliberately differs from
// @nativescript/core, where `px` means a literal device pixel; `dppx` is the
// escape hatch for that meaning.
const DEVICE_PIXEL_UNIT = 'dppx';

function isDevicePixelToken(token: string): boolean {
  return token.trim().toLowerCase().endsWith(DEVICE_PIXEL_UNIT);
}

// A declaration that parses to a non-finite number (`1e999px`, `calc(infinity *
// 1px)` after core evaluates it) is not usable; treat it as 0, matching how the
// existing parsers already handle an unparsable value.
function finite(n: number): number {
  if (Number.isFinite(n)) {
    return n;
  }
  reportCssDiagnostic({ kind: 'unparsable-value', name: 'length', value: String(n), detail: 'not a finite number, treated as 0' });
  return 0;
}

const EM_UNIT = /em/i;

// Plain lengths parsed once: px, dip and bare numbers in CSS px (the density can change), % as a 0-1 fraction.
const PLAIN_LENGTH = /^\s*([+-]?(?:\d+\.?\d*|\.\d+))(px|dip|%)?\s*$/i;
type PlainLength = { percent: boolean; value: number };
const plainLengths = new Map<string, PlainLength | null>();

function plainLength(token: string): PlainLength | null {
  let plain = plainLengths.get(token);
  if (plain === undefined) {
    const m = PLAIN_LENGTH.exec(token);
    const n = m ? parseFloat(m[1]) : NaN;
    plain = Number.isFinite(n) ? (m[2] === '%' ? { percent: true, value: n / 100 } : { percent: false, value: n }) : null;
    if (plainLengths.size >= 512) plainLengths.clear();
    plainLengths.set(token, plain);
  }
  return plain;
}

/** 1pt = 1/72in and 1 CSS px = 1/96in, so a point is 96/72 CSS px. */
const PX_PER_PT = 96 / 72;

/** `n<unit>` in CSS px inside a math function, or undefined for an unknown unit. */
function unitToCssPx(n: number, unit: string, emBasis?: number): number | undefined {
  switch (unit) {
    case 'px':
    case 'dip':
      return n;
    case 'dppx':
      return layout.toDeviceIndependentPixels(n);
    case 'rem':
      return n * cssUnits.rootFontSize;
    case 'em':
      return n * (emBasis && emBasis > 0 ? emBasis : cssUnits.rootFontSize);
    case 'pt':
      return n * PX_PER_PT;
    case 'vw':
    case 'dvw':
    case 'svw':
    case 'lvw':
    case 'vh':
    case 'dvh':
    case 'svh':
    case 'lvh':
    case 'vmin':
    case 'dvmin':
    case 'svmin':
    case 'lvmin':
    case 'vmax':
    case 'dvmax':
    case 'svmax':
    case 'lvmax': {
      noteViewportUnit();
      const { viewportWidth: w, viewportHeight: h } = cssUnits;
      if (w <= 0 || h <= 0) {
        reportCssDiagnostic({ kind: 'unsupported-unit', name: 'length', value: `${n}${unit}`, detail: 'viewport size not known yet, resolved to 0' });
        return 0;
      }
      const baseUnit = unit.length > 2 && (unit[0] === 'd' || unit[0] === 's' || unit[0] === 'l') ? unit.slice(1) : unit;
      const basis = baseUnit === 'vw' ? w : baseUnit === 'vh' ? h : baseUnit === 'vmin' ? Math.min(w, h) : Math.max(w, h);
      return (n / 100) * basis;
    }
    default:
      return undefined;
  }
}

/**
 * A math function `font-size`: `em` is parent-relative like `%`, so `calc(1.5em)` is `150%`.
 * Mixed with absolute lengths, `em` and `%` resolve against the root font size instead.
 */
function fontSizeMath(value: string) {
  const parentRelative = evaluateCssMath(value, (n, unit) => (unit === 'em' ? { percent: n * 100 } : unitToCssPx(n, unit)));
  return parentRelative ?? evaluateCssMath(value, (n, unit) => (unit === '%' ? (n / 100) * cssUnits.rootFontSize : unitToCssPx(n, unit)));
}

/** A calc()/min()/max()/clamp() length, with `em` against `emBasis`. */
function evaluateLengthMath(value: string, emBasis?: number) {
  return evaluateCssMath(value, (n, unit) => unitToCssPx(n, unit, emBasis));
}

const NUMBER_AND_UNIT = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)([a-z]*)$/i;

/** The length in a container query in CSS px, or undefined when it isn't one. */
export function resolveContainerLength(value: string, emBasis?: number): number | undefined {
  const math = evaluateLengthMath(value, emBasis);
  if (math) return math.kind === 'length' ? math.px : undefined;
  const [, number, unit] = NUMBER_AND_UNIT.exec(value.trim()) ?? [];
  if (number === undefined) return undefined;
  if (!unit) return Number(number) === 0 ? 0 : undefined;
  return unitToCssPx(Number(number), unit.toLowerCase(), emBasis);
}

export const isVerticalMode = (writingMode: unknown): boolean => typeof writingMode === 'string' && writingMode.startsWith('vertical');

/** `value` with every resolvable math function replaced by its result, for the native parsers. */
export function resolveCssMathIn(value: string, emBasis?: number): string {
  return substituteCssMath(value, (n, unit) => unitToCssPx(n, unit, emBasis));
}

const GRID_RELATIVE_LENGTH = /(^|[\s(,\]])([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)(rem|em|pt|[dsl]?(?:vw|vh|vmin|vmax))(?=$|[\s),[])/gi;

/** A grid track list with relative units and math functions resolved to `px`, which the native parser reads. */
export function resolveGridTrackUnits(value: string, emBasis?: number): string {
  if (!value) {
    return value;
  }
  let out = hasCssMathFunction(value) ? resolveCssMathIn(value, emBasis) : value;
  out = out.replace(GRID_RELATIVE_LENGTH, (_m, lead: string, n: string, unit: string) => `${lead}${finite(unitToCssPx(parseFloat(n), unit.toLowerCase(), emBasis) ?? 0)}px`);
  return out;
}

/** A slot's type and value, and for a calc() type the length that goes in its `*_CALC_LENGTH`. */
type EncodedLength = { type: number; value: number; length?: number };

/**
 * A math function in a `<length-percentage>` as the buffer's type/value pair,
 * or undefined when `t` isn't one or doesn't resolve. With `calcType`, a sum of
 * `%` and a length keeps both, for layout to resolve; a NaN length is a
 * `min()`/`max()` across them, which mason-core stores (see `setCalcLength`).
 */
function mathLengthPercentage(t: string, emBasis: number | undefined, lengthType: number, percentType: number, calcType?: number): EncodedLength | undefined {
  if (!isCssMathFunction(t)) {
    return undefined;
  }
  const math = calcType === undefined ? evaluateLengthMath(t, emBasis) : evaluateCssMathMixed(t, (n, unit) => unitToCssPx(n, unit, emBasis));
  switch (math?.kind) {
    case 'deferred':
      return { type: calcType!, value: 0, length: NaN };
    case 'mixed':
      return { type: calcType!, value: finite(math.percent) / 100, length: layout.toDevicePixels(finite(math.px)) };
    case 'length':
      return { type: lengthType, value: layout.toDevicePixels(finite(math.px)) };
    case 'number':
      return { type: lengthType, value: layout.toDevicePixels(finite(math.value)) };
    case 'percent':
      // percentages are stored as a [0.0, 1.0] fraction, not percentage points
      return { type: percentType, value: finite(math.percent) / 100 };
    default:
      return undefined;
  }
}

/**
 * Resolve a CSS length token to the device pixels the geometry buffers store.
 *
 * `emBasis` is the font size `em` is relative to, in CSS px: the element's own
 * for a length, the parent's for `font-size` itself. It falls back to the root
 * font size when the element has no font size of its own yet.
 *
 * Suffix order matters: `rem` also ends with `em`, and `dppx` with `px`.
 */
function tokenToDevicePx(token: string, raw: number, emBasis?: number): number {
  const plain = plainLength(token);
  if (plain && !plain.percent) return layout.toDevicePixels(plain.value);
  const t = token.trim().toLowerCase();
  if (isCssMathFunction(t)) {
    const math = evaluateLengthMath(t, emBasis);
    if (math?.kind === 'length') return layout.toDevicePixels(finite(math.px));
    // A bare number is a CSS px to Mason, as outside calc().
    if (math?.kind === 'number') return layout.toDevicePixels(finite(math.value));
  }
  const n = finite(raw);

  if (t.endsWith(DEVICE_PIXEL_UNIT)) return n;
  if (t.endsWith('rem')) return layout.toDevicePixels(n * cssUnits.rootFontSize);
  if (t.endsWith('em')) return layout.toDevicePixels(n * (emBasis && emBasis > 0 ? emBasis : cssUnits.rootFontSize));
  if (t.endsWith('pt')) return layout.toDevicePixels(n * PX_PER_PT);
  const vpUnit = /[a-z%]+$/.exec(t)?.[0];
  if (vpUnit && /^[dsl]?(?:vw|vh|vmin|vmax)$/.test(vpUnit)) {
    noteViewportUnit();
    if (cssUnits.viewportWidth <= 0 || cssUnits.viewportHeight <= 0) {
      reportCssDiagnostic({ kind: 'unsupported-unit', name: 'length', value: t, detail: 'viewport size not known yet, resolved to 0' });
      return 0;
    }
    if (vpUnit.endsWith('vmin')) return layout.toDevicePixels((n / 100) * Math.min(cssUnits.viewportWidth, cssUnits.viewportHeight));
    if (vpUnit.endsWith('vmax')) return layout.toDevicePixels((n / 100) * Math.max(cssUnits.viewportWidth, cssUnits.viewportHeight));
    if (vpUnit.endsWith('vw')) return layout.toDevicePixels((n / 100) * cssUnits.viewportWidth);
    return layout.toDevicePixels((n / 100) * cssUnits.viewportHeight);
  }

  // A function value Mason can't evaluate (var(), or math mixing % with a length where only a length fits)
  // collapses to 0.
  const fn = /^([a-z-]+)\(/.exec(t);
  if (fn) {
    const detail = isCssMathFunction(t) ? `${fn[1]}() mixes % with a length, or doesn't parse, so it can't be evaluated before layout` : `${fn[1]}() is not evaluated here; it resolves only in a stylesheet, where core expands it first`;
    reportCssDiagnostic({ kind: 'not-implemented', name: 'length', value: t, detail });
    return 0;
  }

  // A trailing alphabetic run that isn't a unit we know is a silent
  // mis-resolution waiting to happen — `1ch` would quietly become 1 CSS px.
  const unit = /[a-z%]+$/.exec(t)?.[0];
  if (unit && unit !== 'px' && unit !== 'dip') {
    reportCssDiagnostic({ kind: 'unsupported-unit', name: 'length', value: t, detail: `unknown unit "${unit}", treated as CSS px` });
  }

  // px, dip and a bare number are all CSS pixels.
  return layout.toDevicePixels(n);
}

/**
 * Parse the `aspect-ratio` value into the single float the buffer holds.
 *
 * CSS allows `<number>`, a `<ratio>` (`2 / 3`), `auto`, and `auto` alongside a
 * ratio. The buffer is one f32 and NaN means "no ratio", so every shape has
 * to land here first — a raw `'2 / 3'` handed straight to `setFloat32` would
 * coerce to NaN.
 */
export function parseAspectRatio(value: unknown): number {
  if (typeof value === 'number') {
    return Number.isFinite(value) && value > 0 ? value : Number.NaN;
  }
  if (typeof value !== 'string') {
    return Number.NaN;
  }
  // `auto` may accompany a ratio (`auto 2 / 3`); mason keeps the ratio, which is
  // what `auto` falls back to for any element without an intrinsic one.
  const t = value
    .trim()
    .toLowerCase()
    .replace(/\bauto\b/g, ' ')
    .trim();
  if (t === '') {
    return Number.NaN;
  }
  const slash = t.indexOf('/');
  if (slash === -1) {
    const n = Number(t);
    if (!Number.isFinite(n) || n <= 0) {
      reportCssDiagnostic({ kind: 'unparsable-value', name: 'aspect-ratio', value, detail: 'expected a positive <number>, a <ratio> like "2 / 3", or auto' });
      return Number.NaN;
    }
    return n;
  }
  const width = Number(t.slice(0, slash).trim());
  const height = Number(t.slice(slash + 1).trim());
  if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
    reportCssDiagnostic({ kind: 'unparsable-value', name: 'aspect-ratio', value, detail: 'both sides of a <ratio> must be positive numbers' });
    return Number.NaN;
  }
  return width / height;
}

/**
 * Resolve a CSS length to the CSS pixels (== dips) core's `Length` speaks.
 *
 * core's own CSS properties (`width`/`height`/`min-*`/`max-*`) parse a
 * stylesheet declaration with `PercentLength.parse` — a bare `parseFloat` —
 * so `100vh` arrives as the number 100 and `px` as a device pixel rather
 * than Mason's CSS pixel. Returns `undefined` for anything that isn't a
 * plain length (`auto`, a percentage, a keyword, `calc()`), leaving those to
 * their existing paths.
 */
export function cssLengthToDip(value: unknown, emBasis?: number): number | undefined {
  if (typeof value !== 'string') {
    return undefined;
  }
  const plain = plainLength(value);
  if (plain) {
    return plain.percent ? undefined : plain.value;
  }
  const t = value.trim().toLowerCase();
  if (t === '' || t === 'auto' || t.endsWith('%')) {
    return undefined;
  }
  if (isCssMathFunction(t)) {
    const math = evaluateLengthMath(t, emBasis);
    if (math?.kind === 'length') return math.px;
    if (math?.kind === 'number') return math.value;
    // A percentage, or % mixed with a length, keeps its own path.
    return undefined;
  }
  // Sizing keywords and function values have their own handling.
  if (!/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?[a-z]*$/.test(t)) {
    return undefined;
  }
  const n = parseFloat(t);
  if (!Number.isFinite(n)) {
    return undefined;
  }
  return layout.toDeviceIndependentPixels(tokenToDevicePx(t, n, emBasis));
}

const SIZING_KEYWORD = /^(min-content|max-content|fit-content|stretch|content|fit-content\(.+\))$/;

export function isSizingKeyword(value: unknown): value is string {
  return typeof value === 'string' && SIZING_KEYWORD.test(value.trim());
}

/** A `calc()`, `min()`, `max()` or `clamp()` that only layout can resolve, as it has a percentage. */
export function isPercentMath(value: unknown): value is string {
  if (typeof value !== 'string' || !value.includes('%') || !isCssMathFunction(value.trim())) return false;
  const math = evaluateCssMathMixed(value.trim(), (n, unit) => unitToCssPx(n, unit));
  return math?.kind === 'percent' || math?.kind === 'mixed' || math?.kind === 'deferred';
}

/** The keyword or math function carried as the unit of a core length object, if any. */
function carriedSizeOf(value: { unit?: unknown }): string | undefined {
  return isSizingKeyword(value?.unit) || isPercentMath(value?.unit) ? (value.unit as string) : undefined;
}

// `calc` lets a calc() mixing % with a length through (type 10), for the slots that store one.
function dimensionFromString(value: string, emBasis?: number, calc = false): EncodedLength {
  const plain = plainLength(value);
  if (plain) {
    return plain.percent ? { type: 2, value: plain.value } : { type: 1, value: layout.toDevicePixels(plain.value) };
  }
  const t = value.trim();
  if (t === '' || t === 'auto') {
    return { type: 0, value: 0 };
  }
  switch (t) {
    case 'min-content':
      return { type: 3, value: 0 };
    case 'max-content':
      return { type: 4, value: 0 };
    case 'fit-content':
      return { type: 5, value: 0 };
    case 'stretch':
      return { type: 8, value: 0 };
    case 'content':
      return { type: 9, value: 0 };
  }
  const math = mathLengthPercentage(t, emBasis, 1, 2, calc ? StyleKeys.CALC_TYPE : undefined);
  if (math) {
    return math;
  }
  if (t.startsWith('fit-content(') && t.endsWith(')')) {
    const limit = t.slice('fit-content('.length, -1).trim();
    if (limit.endsWith('%')) {
      // taffy percentages are a [0.0, 1.0] fraction, not [0.0, 100.0]
      return { type: 7, value: finite(parseFloat(limit) || 0) / 100 };
    }
    const n = parseFloat(limit) || 0;
    return { type: 6, value: tokenToDevicePx(limit, n, emBasis) };
  }
  if (t.endsWith('%')) {
    // percentages are stored as a [0.0, 1.0] fraction, not percentage points
    return { type: 2, value: finite(parseFloat(t) || 0) / 100 };
  }
  const n = parseFloat(t) || 0;
  return { type: 1, value: tokenToDevicePx(t, n, emBasis) };
}

// Shared parser for LengthPercentageAuto props (min/max width/height, margin, inset)
function lengthPercentageAutoFromString(value: string, emBasis?: number, calc = false): EncodedLength {
  const plain = plainLength(value);
  if (plain) {
    return plain.percent ? { type: 2, value: plain.value } : { type: 1, value: layout.toDevicePixels(plain.value) };
  }
  const t = value.trim();
  if (t === '' || t === 'auto') {
    return { type: 0, value: 0 };
  }
  const math = mathLengthPercentage(t, emBasis, 1, 2, calc ? StyleKeys.CALC_TYPE : undefined);
  if (math) {
    return math;
  }
  if (t.endsWith('%')) {
    return { type: 2, value: finite(parseFloat(t) || 0) / 100 };
  }
  const n = parseFloat(t) || 0;
  return { type: 1, value: tokenToDevicePx(t, n, emBasis) };
}

// Same as lengthPercentageAutoFromString but for padding (no "auto", type 0/1 swapped)
function lengthPercentageFromString(value: string, emBasis?: number, calc = false): EncodedLength {
  const plain = plainLength(value);
  if (plain) {
    return plain.percent ? { type: 1, value: plain.value } : { type: 0, value: layout.toDevicePixels(plain.value) };
  }
  const t = value.trim();
  const math = mathLengthPercentage(t, emBasis, 0, 1, calc ? StyleKeys.CALC_TYPE : undefined);
  if (math) {
    return math;
  }
  if (t.endsWith('%')) {
    return { type: 1, value: finite(parseFloat(t) || 0) / 100 };
  }
  const n = parseFloat(t) || 0;
  return { type: 0, value: tokenToDevicePx(t, n, emBasis) };
}

function parseLengthPercentage(type: number, value: number, view?: DataView, calcKey?: number): Length {
  switch (type) {
    case StyleKeys.CALC_TYPE:
      return calcCss(value, view, calcKey) as Length;
    case 0:
      return { value: layout.toDeviceIndependentPixels(value), unit: 'px' };
    case 1:
      return { value, unit: '%' };
  }
}

const enum DisplayMode {
  None = 0,
  Inline = 1,
  Box = 2,
}

// The 128-bit dirty mask as four signed 32-bit words, low to high (the
// syncStyleParts argument order). Plain numbers: BigInt ops allocate.
class StateKeys {
  private constructor(
    public readonly w0: number,
    public readonly w1: number,
    public readonly w2: number,
    public readonly w3: number,
  ) {}

  private static flag(n: number): StateKeys {
    const bit = (1 << (n & 31)) | 0;
    switch (n >> 5) {
      case 0:
        return new StateKeys(bit, 0, 0, 0);
      case 1:
        return new StateKeys(0, bit, 0, 0);
      case 2:
        return new StateKeys(0, 0, bit, 0);
      default:
        return new StateKeys(0, 0, 0, bit);
    }
  }

  static readonly NONE = new StateKeys(0, 0, 0, 0);
  // <style-keys:state> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  static readonly DISPLAY = StateKeys.flag(0);
  static readonly POSITION = StateKeys.flag(1);
  static readonly DIRECTION = StateKeys.flag(2);
  static readonly FLEX_DIRECTION = StateKeys.flag(3);
  static readonly FLEX_WRAP = StateKeys.flag(4);
  static readonly OVERFLOW_X = StateKeys.flag(5);
  static readonly OVERFLOW_Y = StateKeys.flag(6);
  static readonly ALIGN_ITEMS = StateKeys.flag(7);
  static readonly ALIGN_SELF = StateKeys.flag(8);
  static readonly ALIGN_CONTENT = StateKeys.flag(9);
  static readonly JUSTIFY_ITEMS = StateKeys.flag(10);
  static readonly JUSTIFY_SELF = StateKeys.flag(11);
  static readonly JUSTIFY_CONTENT = StateKeys.flag(12);
  static readonly INSET = StateKeys.flag(13);
  static readonly MARGIN = StateKeys.flag(14);
  static readonly PADDING = StateKeys.flag(15);
  static readonly BORDER = StateKeys.flag(16);
  static readonly FLEX_GROW = StateKeys.flag(17);
  static readonly FLEX_SHRINK = StateKeys.flag(18);
  static readonly FLEX_BASIS = StateKeys.flag(19);
  static readonly SIZE = StateKeys.flag(20);
  static readonly MIN_SIZE = StateKeys.flag(21);
  static readonly MAX_SIZE = StateKeys.flag(22);
  static readonly GAP = StateKeys.flag(23);
  static readonly ASPECT_RATIO = StateKeys.flag(24);
  static readonly GRID_AUTO_FLOW = StateKeys.flag(25);
  static readonly GRID_COLUMN = StateKeys.flag(26);
  static readonly GRID_ROW = StateKeys.flag(27);
  static readonly SCROLLBAR_WIDTH = StateKeys.flag(28);
  static readonly ALIGN = StateKeys.flag(29);
  static readonly BOX_SIZING = StateKeys.flag(30);
  static readonly OVERFLOW = StateKeys.flag(31);
  static readonly TABLE_PART = StateKeys.flag(32);
  static readonly ITEM_IS_REPLACED = StateKeys.flag(33);
  static readonly DISPLAY_MODE = StateKeys.flag(34);
  static readonly FORCE_INLINE = StateKeys.flag(35);
  static readonly MIN_CONTENT_WIDTH = StateKeys.flag(36);
  static readonly MIN_CONTENT_HEIGHT = StateKeys.flag(37);
  static readonly MAX_CONTENT_WIDTH = StateKeys.flag(38);
  static readonly MAX_CONTENT_HEIGHT = StateKeys.flag(39);
  static readonly BORDER_STYLE = StateKeys.flag(40);
  static readonly BORDER_RADIUS = StateKeys.flag(41);
  static readonly BORDER_COLOR = StateKeys.flag(42);
  static readonly FLOAT = StateKeys.flag(43);
  static readonly CLEAR = StateKeys.flag(44);
  static readonly OBJECT_FIT = StateKeys.flag(45);
  static readonly Z_INDEX = StateKeys.flag(46);
  static readonly LIST_STYLE_POSITION = StateKeys.flag(47);
  static readonly LIST_STYLE_TYPE = StateKeys.flag(48);
  static readonly INVALIDATE_TEXT = StateKeys.flag(49); // Kotlin's INVALIDATE_TEXT is every bit
  static readonly FONT_COLOR = StateKeys.flag(50);
  static readonly DECORATION_LINE = StateKeys.flag(51);
  static readonly DECORATION_COLOR = StateKeys.flag(52);
  static readonly TEXT_ALIGN = StateKeys.flag(53);
  static readonly TEXT_JUSTIFY = StateKeys.flag(54);
  static readonly BACKGROUND_COLOR = StateKeys.flag(55);
  static readonly FONT_SIZE = StateKeys.flag(56);
  static readonly TEXT_TRANSFORM = StateKeys.flag(57);
  static readonly FONT_STYLE = StateKeys.flag(58);
  static readonly FONT_STYLE_SLANT = StateKeys.flag(59);
  static readonly TEXT_WRAP = StateKeys.flag(60);
  static readonly TEXT_OVERFLOW = StateKeys.flag(61);
  static readonly DECORATION_STYLE = StateKeys.flag(62);
  static readonly WHITE_SPACE = StateKeys.flag(63);
  static readonly FONT_WEIGHT = StateKeys.flag(64);
  static readonly LINE_HEIGHT = StateKeys.flag(65);
  static readonly VERTICAL_ALIGN = StateKeys.flag(66);
  static readonly DECORATION_THICKNESS = StateKeys.flag(67);
  static readonly TEXT_SHADOWS = StateKeys.flag(68);
  static readonly FONT_FAMILY = StateKeys.flag(69);
  static readonly LETTER_SPACING = StateKeys.flag(70);
  static readonly FONT_VARIANT_NUMERIC = StateKeys.flag(71);
  static readonly OBJECT_POSITION = StateKeys.flag(72);
  static readonly WRITING_MODE = StateKeys.flag(73);
  static readonly UNICODE_BIDI = StateKeys.flag(74);
  static readonly HYPHENS = StateKeys.flag(75);
  static readonly CARET_COLOR = StateKeys.flag(76);
  static readonly WORD_SPACING = StateKeys.flag(77);
  static readonly FONT_STRETCH = StateKeys.flag(78);
  static readonly TEXT_INDENT = StateKeys.flag(79);
  static readonly LINE_CLAMP = StateKeys.flag(80);
  static readonly TRANSFORM_ORIGIN = StateKeys.flag(81);
  static readonly TEXT_ORIENTATION = StateKeys.flag(82);
  static readonly TEXT_COMBINE_UPRIGHT = StateKeys.flag(83);
  static readonly TEXT_SPACING_TRIM = StateKeys.flag(84);
  static readonly VISIBILITY = StateKeys.flag(85);
  static readonly GRID_LANES_DIRECTION = StateKeys.flag(86);
  static readonly FIT_TOLERANCE = StateKeys.flag(87);
  static readonly ORDER = StateKeys.flag(88);
  static readonly OUTLINE = StateKeys.flag(89);
  static readonly SCROLL_SNAP = StateKeys.flag(90);
  static readonly SPACE_3D = StateKeys.flag(91);
  // </style-keys:state>

  static readonly DISPLAY_AND_MODE = StateKeys.DISPLAY.or(StateKeys.DISPLAY_MODE);

  /** The mask as one unsigned 128-bit value (tests and diagnostics). */
  get bits(): bigint {
    return wordsToBigInt(this.w0, this.w1, this.w2, this.w3);
  }

  or(other: StateKeys): StateKeys {
    return new StateKeys(this.w0 | other.w0, this.w1 | other.w1, this.w2 | other.w2, this.w3 | other.w3);
  }

  and(other: StateKeys): StateKeys {
    return new StateKeys(this.w0 & other.w0, this.w1 & other.w1, this.w2 & other.w2, this.w3 & other.w3);
  }

  hasFlag(flag: StateKeys): boolean {
    return (this.w0 & flag.w0) !== 0 || (this.w1 & flag.w1) !== 0 || (this.w2 & flag.w2) !== 0 || (this.w3 & flag.w3) !== 0;
  }
}

function wordsToBigInt(w0: number, w1: number, w2: number, w3: number): bigint {
  return BigInt(w0 >>> 0) | (BigInt(w1 >>> 0) << 32n) | (BigInt(w2 >>> 0) << 64n) | (BigInt(w3 >>> 0) << 96n);
}

const getInt8 = (view: DataView, offset: number) => {
  return view.getInt8(offset);
};

const setInt8 = (view: DataView, offset: number, value: number) => {
  view.setInt8(offset, value);
};

const getUint8 = (view: DataView, offset: number) => {
  return view.getUint8(offset);
};

const setUint8 = (view: DataView, offset: number, value: number) => {
  view.setUint8(offset, value);
};

const getInt16 = (view: DataView, offset: number) => {
  return view.getInt16(offset, true);
};

const setInt16 = (view: DataView, offset: number, value: number) => {
  view.setInt16(offset, value, true);
};

const getUint32 = (view: DataView, offset: number) => {
  return view.getUint32(offset, true);
};

const setUint32 = (view: DataView, offset: number, value: number) => {
  view.setUint32(offset, value, true);
};

const getInt32 = (view: DataView, offset: number) => {
  return view.getInt32(offset, true);
};

const setInt32 = (view: DataView, offset: number, value: number) => {
  view.setInt32(offset, value, true);
};

const getFloat32 = (view: DataView, offset: number) => {
  return view.getFloat32(offset, true);
};

const setFloat32 = (view: DataView, offset: number, value: number) => {
  view.setFloat32(offset, value, true);
};

// Core's Windows currentApp() is the package folder; the app's files are in its app\ folder.
export function windowsAppFile(url: string): string {
  if (!url.startsWith('~/')) return url;
  if (__LINUX__ || __HARMONYOS__) return appFolder() + '/' + url.slice(2);
  return appFolder() + '\\' + url.slice(2).replace(/\//g, '\\');
}

// Split a `margin`/`padding`/`inset` shorthand into its four sides in CSS order.
// The raw token strings are handed to the longhand setters rather than parsed
// here, so there stays exactly one place that knows how to read a length.
/** `value` split at white space outside parentheses, so `calc(50% - 8px)` stays one part. */
function splitTopLevel(value: string): string[] {
  if (!value.includes('(')) return value.trim().split(/\s+/).filter(Boolean);
  const parts: string[] = [];
  let depth = 0;
  let start = -1;
  for (let i = 0; i <= value.length; i++) {
    const ch = value[i];
    if (ch === undefined || (depth === 0 && /\s/.test(ch))) {
      if (start !== -1) parts.push(value.slice(start, i));
      start = -1;
      continue;
    }
    if (start === -1) start = i;
    if (ch === '(') depth++;
    else if (ch === ')' && depth > 0) depth--;
  }
  return parts;
}

function expandSidesShorthand(value: string): [string, string, string, string] | null {
  const parts = splitTopLevel(value);
  if (parts.length < 2) return null;
  switch (parts.length) {
    case 2:
      return [parts[0], parts[1], parts[0], parts[1]];
    case 3:
      return [parts[0], parts[1], parts[2], parts[1]];
    default:
      return [parts[0], parts[1], parts[2], parts[3]];
  }
}

/** One border-radius corner in the buffer's encoding: type 0 = device px, 1 = percent as a 0-1 fraction. */
export type RadiusToken = { type: 0 | 1; value: number };

/** Set in an ApplyStyle property code for a plain (non-Mason) view's leaf style. */
const STYLE_WRITE_FOREIGN = 0x100;

/** Shorthands mason-core parses straight into the style buffer on Windows and Linux. */
const STYLE_WRITES: Record<string, StyleWriteProperty> = {
  padding: StyleWriteProperty.Padding,
  margin: StyleWriteProperty.Margin,
  inset: StyleWriteProperty.Inset,
  border: StyleWriteProperty.Border,
  'border-left': StyleWriteProperty.BorderLeft,
  'border-right': StyleWriteProperty.BorderRight,
  'border-top': StyleWriteProperty.BorderTop,
  'border-bottom': StyleWriteProperty.BorderBottom,
  'border-radius': StyleWriteProperty.BorderRadius,
  'corner-shape': StyleWriteProperty.CornerShape,
  'corner-shape-top-left': StyleWriteProperty.CornerShapeTopLeft,
  'corner-shape-top-right': StyleWriteProperty.CornerShapeTopRight,
  'corner-shape-bottom-right': StyleWriteProperty.CornerShapeBottomRight,
  'corner-shape-bottom-left': StyleWriteProperty.CornerShapeBottomLeft,
  'text-decoration': StyleWriteProperty.TextDecoration,
  'text-decoration-line': StyleWriteProperty.TextDecorationLine,
  'text-decoration-style': StyleWriteProperty.TextDecorationStyle,
  'text-decoration-color': StyleWriteProperty.TextDecorationColor,
  'text-decoration-thickness': StyleWriteProperty.TextDecorationThickness,
  'border-color': StyleWriteProperty.BorderColor,
  'border-style': StyleWriteProperty.BorderStyle,
  'border-width': StyleWriteProperty.BorderWidth,
  'transform-origin': StyleWriteProperty.TransformOrigin,
  'object-position': StyleWriteProperty.ObjectPosition,
  'text-indent': StyleWriteProperty.TextIndent,
  'word-spacing': StyleWriteProperty.WordSpacing,
  'font-stretch': StyleWriteProperty.FontStretch,
  'font-variant-numeric': StyleWriteProperty.FontVariantNumeric,
  'fit-tolerance': StyleWriteProperty.FitTolerance,
  outline: StyleWriteProperty.Outline,
  'outline-width': StyleWriteProperty.OutlineWidth,
  'outline-style': StyleWriteProperty.OutlineStyle,
  'outline-color': StyleWriteProperty.OutlineColor,
  'outline-offset': StyleWriteProperty.OutlineOffset,
  'scroll-snap-type': StyleWriteProperty.ScrollSnapType,
  'scroll-snap-align': StyleWriteProperty.ScrollSnapAlign,
  'scroll-snap-stop': StyleWriteProperty.ScrollSnapStop,
  'scroll-padding': StyleWriteProperty.ScrollPadding,
  'scroll-padding-top': StyleWriteProperty.ScrollPaddingTop,
  'scroll-padding-right': StyleWriteProperty.ScrollPaddingRight,
  'scroll-padding-bottom': StyleWriteProperty.ScrollPaddingBottom,
  'scroll-padding-left': StyleWriteProperty.ScrollPaddingLeft,
  'scroll-margin': StyleWriteProperty.ScrollMargin,
  'scroll-margin-top': StyleWriteProperty.ScrollMarginTop,
  'scroll-margin-right': StyleWriteProperty.ScrollMarginRight,
  'scroll-margin-bottom': StyleWriteProperty.ScrollMarginBottom,
  'scroll-margin-left': StyleWriteProperty.ScrollMarginLeft,
  'border-collapse': StyleWriteProperty.BorderCollapse,
  'border-spacing': StyleWriteProperty.BorderSpacing,
  'caption-side': StyleWriteProperty.CaptionSide,
  'table-layout': StyleWriteProperty.TableLayout,
  perspective: StyleWriteProperty.Perspective,
  'perspective-origin': StyleWriteProperty.PerspectiveOrigin,
  'transform-style': StyleWriteProperty.TransformStyle,
  'backface-visibility': StyleWriteProperty.BackfaceVisibility,
};

const MATH_VALUE_KEYS: Partial<Record<StyleWriteProperty, StyleKeys>> = {
  [StyleWriteProperty.Width]: StyleKeys.WIDTH_VALUE,
  [StyleWriteProperty.Height]: StyleKeys.HEIGHT_VALUE,
  [StyleWriteProperty.MinWidth]: StyleKeys.MIN_WIDTH_VALUE,
  [StyleWriteProperty.MinHeight]: StyleKeys.MIN_HEIGHT_VALUE,
  [StyleWriteProperty.MaxWidth]: StyleKeys.MAX_WIDTH_VALUE,
  [StyleWriteProperty.MaxHeight]: StyleKeys.MAX_HEIGHT_VALUE,
  [StyleWriteProperty.Top]: StyleKeys.INSET_TOP_VALUE,
  [StyleWriteProperty.Right]: StyleKeys.INSET_RIGHT_VALUE,
  [StyleWriteProperty.Bottom]: StyleKeys.INSET_BOTTOM_VALUE,
  [StyleWriteProperty.Left]: StyleKeys.INSET_LEFT_VALUE,
  [StyleWriteProperty.MarginTop]: StyleKeys.MARGIN_TOP_VALUE,
  [StyleWriteProperty.MarginRight]: StyleKeys.MARGIN_RIGHT_VALUE,
  [StyleWriteProperty.MarginBottom]: StyleKeys.MARGIN_BOTTOM_VALUE,
  [StyleWriteProperty.MarginLeft]: StyleKeys.MARGIN_LEFT_VALUE,
  [StyleWriteProperty.PaddingTop]: StyleKeys.PADDING_TOP_VALUE,
  [StyleWriteProperty.PaddingRight]: StyleKeys.PADDING_RIGHT_VALUE,
  [StyleWriteProperty.PaddingBottom]: StyleKeys.PADDING_BOTTOM_VALUE,
  [StyleWriteProperty.PaddingLeft]: StyleKeys.PADDING_LEFT_VALUE,
  [StyleWriteProperty.RowGap]: StyleKeys.GAP_ROW_VALUE,
  [StyleWriteProperty.ColumnGap]: StyleKeys.GAP_COLUMN_VALUE,
  [StyleWriteProperty.FlexBasis]: StyleKeys.FLEX_BASIS_VALUE,
};

const STYLE_WRITE_STATES: Partial<Record<StyleWriteProperty, StateKeys>> = {
  [StyleWriteProperty.TransformOrigin]: StateKeys.TRANSFORM_ORIGIN,
  [StyleWriteProperty.ObjectPosition]: StateKeys.OBJECT_POSITION,
  [StyleWriteProperty.TextIndent]: StateKeys.TEXT_INDENT,
  [StyleWriteProperty.WordSpacing]: StateKeys.WORD_SPACING,
  [StyleWriteProperty.FontStretch]: StateKeys.FONT_STRETCH,
  [StyleWriteProperty.FontVariantNumeric]: StateKeys.FONT_VARIANT_NUMERIC,
  [StyleWriteProperty.FitTolerance]: StateKeys.FIT_TOLERANCE,
  [StyleWriteProperty.Width]: StateKeys.SIZE,
  [StyleWriteProperty.Height]: StateKeys.SIZE,
  [StyleWriteProperty.MinWidth]: StateKeys.MIN_SIZE,
  [StyleWriteProperty.MinHeight]: StateKeys.MIN_SIZE,
  [StyleWriteProperty.MaxWidth]: StateKeys.MAX_SIZE,
  [StyleWriteProperty.MaxHeight]: StateKeys.MAX_SIZE,
  [StyleWriteProperty.Top]: StateKeys.INSET,
  [StyleWriteProperty.Right]: StateKeys.INSET,
  [StyleWriteProperty.Bottom]: StateKeys.INSET,
  [StyleWriteProperty.Left]: StateKeys.INSET,
  [StyleWriteProperty.MarginTop]: StateKeys.MARGIN,
  [StyleWriteProperty.MarginRight]: StateKeys.MARGIN,
  [StyleWriteProperty.MarginBottom]: StateKeys.MARGIN,
  [StyleWriteProperty.MarginLeft]: StateKeys.MARGIN,
  [StyleWriteProperty.PaddingTop]: StateKeys.PADDING,
  [StyleWriteProperty.PaddingRight]: StateKeys.PADDING,
  [StyleWriteProperty.PaddingBottom]: StateKeys.PADDING,
  [StyleWriteProperty.PaddingLeft]: StateKeys.PADDING,
  [StyleWriteProperty.RowGap]: StateKeys.GAP,
  [StyleWriteProperty.ColumnGap]: StateKeys.GAP,
  [StyleWriteProperty.FlexBasis]: StateKeys.FLEX_BASIS,
  [StyleWriteProperty.Outline]: StateKeys.OUTLINE,
  [StyleWriteProperty.OutlineWidth]: StateKeys.OUTLINE,
  [StyleWriteProperty.OutlineStyle]: StateKeys.OUTLINE,
  [StyleWriteProperty.OutlineColor]: StateKeys.OUTLINE,
  [StyleWriteProperty.OutlineOffset]: StateKeys.OUTLINE,
  [StyleWriteProperty.ScrollSnapType]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollSnapAlign]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollSnapStop]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollPadding]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollPaddingTop]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollPaddingRight]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollPaddingBottom]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollPaddingLeft]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollMargin]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollMarginTop]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollMarginRight]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollMarginBottom]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.ScrollMarginLeft]: StateKeys.SCROLL_SNAP,
  [StyleWriteProperty.BorderCollapse]: StateKeys.TABLE_PART,
  [StyleWriteProperty.BorderSpacing]: StateKeys.TABLE_PART,
  [StyleWriteProperty.CaptionSide]: StateKeys.TABLE_PART,
  [StyleWriteProperty.TableLayout]: StateKeys.TABLE_PART,
  [StyleWriteProperty.Perspective]: StateKeys.SPACE_3D,
  [StyleWriteProperty.PerspectiveOrigin]: StateKeys.SPACE_3D,
  [StyleWriteProperty.TransformStyle]: StateKeys.SPACE_3D,
  [StyleWriteProperty.BackfaceVisibility]: StateKeys.SPACE_3D,
};

/** Corners in CSS shorthand order. */
const RADIUS_KEYS = [
  ['tl', { xType: StyleKeys.BORDER_RADIUS_TOP_LEFT_X_TYPE, yType: StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_TYPE, xValue: StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE, yValue: StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_VALUE }],
  ['tr', { xType: StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_TYPE, yType: StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_TYPE, xValue: StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_VALUE, yValue: StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_VALUE }],
  ['br', { xType: StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE, yType: StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE, xValue: StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE, yValue: StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE }],
  ['bl', { xType: StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_X_TYPE, yType: StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE, xValue: StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_X_VALUE, yValue: StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE }],
] as const;

const FAST_RADIUS_TOKEN = /^(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)(px|dip|dppx|%)?$/;

const radiusTokens = new Map<string, RadiusToken[] | null>();
let radiusTokensScale = NaN;

/** Parsed tokens of one radius text, shared between every element that uses it: callers only read them. */
function fastRadiusTokens(part: string, scale: number): RadiusToken[] | null {
  if (scale !== radiusTokensScale || radiusTokens.size >= 512) {
    radiusTokens.clear();
    radiusTokensScale = scale;
  }
  let tokens = radiusTokens.get(part);
  if (tokens === undefined) {
    tokens = parseRadiusTokens(part, scale);
    radiusTokens.set(part, tokens);
  }
  return tokens;
}

function parseRadiusTokens(part: string, scale: number): RadiusToken[] | null {
  const out: RadiusToken[] = [];
  for (const token of part.split(/\s+/)) {
    if (!token) continue;
    const m = FAST_RADIUS_TOKEN.exec(token);
    if (!m) return null;
    const raw = parseFloat(m[1]);
    const num = Math.min(9999, Math.max(-9999, raw));
    if (m[2] === '%') out.push({ type: 1, value: raw / 100 });
    else if (m[2] === 'dppx') out.push({ type: 0, value: num });
    else out.push({ type: 0, value: num * scale });
  }
  return out;
}

function radiusCorners<T>(t: T[]): T[] | null {
  switch (t.length) {
    case 1:
      return [t[0], t[0], t[0], t[0]];
    case 2:
      return [t[0], t[1], t[0], t[1]];
    case 3:
      return [t[0], t[1], t[2], t[1]];
    case 4:
      return t;
    default:
      return null;
  }
}

let deviceScaleCache = 0;
function deviceScale(): number {
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) return 1;
  if (__ANDROID__) return displayDensity();
  return deviceScaleCache || (deviceScaleCache = Screen.mainScreen.scale);
}

// Split on top-level whitespace, keeping parenthesised groups (e.g. `rgba(0,0,0,.5)`) intact.
function splitTopLevelSpaces(value: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let cur = '';
  for (let i = 0; i < value.length; i++) {
    const ch = value[i];
    if (ch === '(') depth++;
    else if (ch === ')') depth = Math.max(0, depth - 1);
    if (depth === 0 && /\s/.test(ch)) {
      if (cur.length) {
        out.push(cur);
        cur = '';
      }
    } else {
      cur += ch;
    }
  }
  if (cur.length) out.push(cur);
  return out;
}

function argbToCss(argb: number): string {
  const a = (argb >>> 24) & 0xff;
  const rgb = `${(argb >>> 16) & 0xff}, ${(argb >>> 8) & 0xff}, ${argb & 0xff}`;
  return a === 255 ? `rgb(${rgb})` : `rgba(${rgb}, ${(a / 255).toFixed(2)})`;
}

/** `currentcolor`, the decoration color's unset value (Constants.UNSET_COLOR on Android). */
export const DECORATION_COLOR_UNSET = 0xdeadbeef;

const DECORATION_LINE_BITS: Record<string, number> = { underline: 1, overline: 2, 'line-through': 4 };
const DECORATION_STYLES = ['solid', 'double', 'dotted', 'dashed', 'wavy'];

export function textDecorationLineToCss(mask: number): string {
  if (mask === 8) return 'spelling-error';
  if (mask === 16) return 'grammar-error';
  const names = Object.keys(DECORATION_LINE_BITS).filter((name) => (mask & DECORATION_LINE_BITS[name]) !== 0);
  return names.length ? names.join(' ') : 'none';
}

export function textDecorationStyleToCss(value: number): string {
  return DECORATION_STYLES[value] ?? 'solid';
}

// Parse a 1-4 token `border-color` shorthand into per-side argb (CSS order top/right/bottom/left).
function parseSidesColorShorthand(value: string): { t: number | null; r: number | null; b: number | null; l: number | null } {
  const cols = splitTopLevelSpaces(String(value ?? '').trim()).map((t) => normalizeColorValue(t));
  switch (cols.length) {
    case 0:
      return { t: null, r: null, b: null, l: null };
    case 1:
      return { t: cols[0], r: cols[0], b: cols[0], l: cols[0] };
    case 2:
      return { t: cols[0], r: cols[1], b: cols[0], l: cols[1] };
    case 3:
      return { t: cols[0], r: cols[1], b: cols[2], l: cols[1] };
    default:
      return { t: cols[0], r: cols[1], b: cols[2], l: cols[3] };
  }
}

// CSS logical properties (see StyleKeys.LOGICAL_SEQ): each group's write stamps, logical slots
// and the encoding its values use. Size slots: inline, block, min-inline, min-block,
// max-inline, max-block.
type LogicalKind = 'auto' | 'length' | 'dimension';
interface LogicalGroup {
  order: number;
  half: number;
  types: number;
  values: number;
  kind: (slot: number) => LogicalKind;
  state: (slot: number) => StateKeys;
}
const LOGICAL_GROUPS: Record<'margin' | 'padding' | 'inset' | 'size', LogicalGroup> = {
  margin: { order: StyleKeys.MARGIN_ORDER, half: 4, types: StyleKeys.MARGIN_BLOCK_START_TYPE, values: StyleKeys.MARGIN_BLOCK_START_VALUE, kind: () => 'auto', state: () => StateKeys.MARGIN },
  padding: { order: StyleKeys.PADDING_ORDER, half: 4, types: StyleKeys.PADDING_BLOCK_START_TYPE, values: StyleKeys.PADDING_BLOCK_START_VALUE, kind: () => 'length', state: () => StateKeys.PADDING },
  inset: { order: StyleKeys.INSET_ORDER, half: 4, types: StyleKeys.INSET_BLOCK_START_TYPE, values: StyleKeys.INSET_BLOCK_START_VALUE, kind: () => 'auto', state: () => StateKeys.INSET },
  size: {
    order: StyleKeys.SIZE_ORDER,
    half: 6,
    types: StyleKeys.INLINE_SIZE_TYPE,
    values: StyleKeys.INLINE_SIZE_VALUE,
    kind: () => 'dimension',
    state: (slot) => (slot < 2 ? StateKeys.SIZE : slot < 4 ? StateKeys.MIN_SIZE : StateKeys.MAX_SIZE),
  },
};
export type LogicalGroupName = keyof typeof LOGICAL_GROUPS;
const LOGICAL_STAMPS: ReadonlyArray<[order: number, length: number]> = [
  [StyleKeys.MARGIN_ORDER, 8],
  [StyleKeys.PADDING_ORDER, 8],
  [StyleKeys.INSET_ORDER, 8],
  [StyleKeys.SIZE_ORDER, 12],
];
const stampUsed = new Uint8Array(256);
const stampRank = new Uint8Array(256);

/** A length in the buffer's encoding for `kind` (auto: margins, insets, min/max; length: padding; dimension: sizes). */
function logicalTypeValue(value: unknown, kind: LogicalKind, emBasis: number | undefined): { type: number; value: number } | undefined {
  switch (typeof value) {
    case 'string':
      return kind === 'length' ? lengthPercentageFromString(value, emBasis) : kind === 'dimension' ? dimensionFromString(value, emBasis) : lengthPercentageAutoFromString(value, emBasis);
    case 'number':
      return { type: kind === 'length' ? 0 : 1, value: layout.toDevicePixels(value) };
    case 'object': {
      const length = value as { unit?: string; value: number } | null;
      if (!length) return undefined;
      switch (length.unit) {
        case 'dip':
        case 'px':
          return { type: kind === 'length' ? 0 : 1, value: layout.toDevicePixels(length.value) };
        case '%':
          return { type: kind === 'length' ? 1 : 2, value: length.value };
      }
      const keyword = kind === 'dimension' ? carriedSizeOf(length) : undefined;
      return keyword ? dimensionFromString(keyword) : undefined;
    }
  }
  return undefined;
}

// text-spacing-trim keywords, in their buffer order.
const TEXT_SPACING_TRIM_VALUES = ['normal', 'space-all', 'space-first', 'trim-start', 'trim-both', 'trim-all', 'auto'];
// By their code in the style buffer.
const LIST_STYLE_TYPES: ReadonlyArray<ListStyleType> = ['none', 'custom', 'disc', 'circle', 'square', 'decimal', 'decimal-leading-zero', 'lower-alpha', 'upper-alpha', 'lower-roman', 'upper-roman', 'lower-greek'];
const LIST_STYLE_ALIASES: Partial<Record<ListStyleType, ListStyleType>> = { 'lower-latin': 'lower-alpha', 'upper-latin': 'upper-alpha' };
const VISIBILITY_VALUES = ['visible', 'hidden', 'collapse'] as const;

const i8Buffer = new Int8Array(4);

const f32Buffer = new Uint8Array(Float32Array.BYTES_PER_ELEMENT * 4);
const f32View = new Float32Array(f32Buffer.buffer);

const i32Buffer = new Uint8Array(Int32Array.BYTES_PER_ELEMENT * 4);
const i32View = new Int32Array(i32Buffer.buffer);

const colorArgbs = new Map<string, number | null>();

function normalizeColorValue(value: number | string | { argb?: number }): number | null {
  switch (typeof value) {
    case 'number':
      return value;
    case 'string': {
      let argb = colorArgbs.get(value);
      if (argb === undefined) {
        try {
          argb = new Color(value).argb;
        } catch (_) {
          argb = null;
        }
        if (colorArgbs.size >= 512) colorArgbs.clear();
        colorArgbs.set(value, argb);
      }
      return argb;
    }
    case 'object':
      if (value instanceof Color) {
        return value.argb;
      }
      if (value && typeof value.argb === 'number') {
        return value.argb;
      }
      return null;
    default:
      return null;
  }
}

const BORDER_STYLE_VALUES = ['none', 'hidden', 'dotted', 'dashed', 'solid', 'double', 'groove', 'ridge', 'inset', 'outset'] as const;

function borderStyleToEnum(value: string): number {
  const idx = BORDER_STYLE_VALUES.indexOf(value as any);
  return idx === -1 ? -1 : idx;
}

function borderStyleFromEnum(value: number): string {
  return BORDER_STYLE_VALUES[value] ?? 'none';
}

const FONT_STRETCH_KEYWORDS: Record<string, number> = {
  'ultra-condensed': 5000,
  'extra-condensed': 6250,
  condensed: 7500,
  'semi-condensed': 8750,
  normal: 10000,
  'semi-expanded': 11250,
  expanded: 12500,
  'extra-expanded': 15000,
  'ultra-expanded': 20000,
};

// built once instead of scanning FONT_STRETCH_KEYWORDS on every getter read
const FONT_STRETCH_REVERSE = new Map<number, string>(Object.entries(FONT_STRETCH_KEYWORDS).map(([kw, val]) => [val, kw]));

function fontStretchFromValue(v: number): string {
  const kw = FONT_STRETCH_REVERSE.get(v);
  if (kw !== undefined) return kw;
  return `${v / 100}%`;
}

const pendingSyncs: Style[] = [];
let syncsQueued = false;
let contentQueued = false;

/** Syncs every style changed this turn now, ahead of its queued microtask. */
export function flushStyleSyncs() {
  syncsQueued = false;
  // A sync can dirty another style, which then queues a flush of its own.
  const styles = pendingSyncs.splice(0);
  let failure: unknown;
  for (const style of styles) {
    try {
      style._flushScheduledSync();
    } catch (e) {
      failure ??= e;
    }
  }
  // Windows and Linux regroup inline children by the styles just synced.
  if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && (contentQueued || styles.length)) {
    contentQueued = false;
    masonEngine().FlushContent();
  }
  if (failure !== undefined) throw failure;
}

/** Applies this turn's child changes natively once its styles are synced. */
export function queueContentFlush() {
  contentQueued = true;
  if (!syncsQueued) {
    syncsQueued = true;
    queueMicrotask(flushStyleSyncs);
  }
}

function queueStyleSync(style: Style) {
  pendingSyncs.push(style);
  if (!syncsQueued) {
    syncsQueued = true;
    queueMicrotask(flushStyleSyncs);
  }
}

let nodeHelperShared: org.nativescript.mason.masonkit.NodeHelper | undefined;
export function nodeHelper(): org.nativescript.mason.masonkit.NodeHelper {
  return (nodeHelperShared ??= org.nativescript.mason.masonkit.NodeHelper.getShared());
}

function androidWritableStyleBuffer(nativeView: any): java.nio.ByteBuffer {
  if (typeof nativeView?.getWritableStyleBuffer === 'function') {
    return nativeView.getWritableStyleBuffer();
  }
  let style = (nativeView as org.nativescript.mason.masonkit.Element)?.getStyle?.();
  if (!style) {
    // if a non mason view is passed
    style = org.nativescript.mason.masonkit.Mason.getShared().styleForViewOrNode(nativeView);
  }
  return typeof style.getWritableValue === 'function' ? style.getWritableValue() : style.getValues();
}

let appleWritableStyleValues: boolean | undefined;
// Newer frameworks return the node's own (copied-on-write) buffer in one call.
function appleHasWritableStyleValues(nativeView: any): boolean {
  if (appleWritableStyleValues === undefined && nativeView) {
    appleWritableStyleValues = typeof nativeView.mason_writableStyleValues === 'function';
  }
  return !!appleWritableStyleValues;
}

/** Style slots per arena chunk; matches Rust's SLOTS_PER_CHUNK. */
const STYLE_SLOTS_PER_CHUNK = 64;
/** ArrayBuffers over the arena chunks, fetched once each; a style's DataView covers its own slot. */
const styleChunks: ArrayBuffer[] = [];
let styleSlots: boolean | undefined;
let androidMason: any;

/** The view's own style slot index (taking one if it shares a default), or -1. */
function styleSlot(nativeView: any): number {
  if (__ANDROID__) {
    if (styleSlots === undefined) {
      androidMason = org.nativescript.mason.masonkit.Mason.getShared();
      styleSlots = typeof androidMason.prepareStyleSlot === 'function';
    }
    return styleSlots && nativeView instanceof android.view.View ? androidMason.prepareStyleSlot(nativeView) : -1;
  }
  if (styleSlots === undefined && nativeView) {
    styleSlots = typeof nativeView.mason_prepareStyleSlot === 'function';
  }
  return styleSlots ? nativeView.mason_prepareStyleSlot() : -1;
}

/** The ArrayBuffer over arena chunk `chunk`, or undefined past the last chunk. */
function styleChunk(chunk: number): ArrayBuffer | undefined {
  let buffer = styleChunks[chunk];
  if (buffer === undefined) {
    if (__ANDROID__) {
      const data = androidMason.styleChunk(chunk);
      if (!data) return undefined;
      buffer = (<any>ArrayBuffer).from(data);
    } else {
      const data = (NSCMason.shared as any).styleChunk(chunk);
      if (!data) return undefined;
      buffer = interop.bufferFromData(data);
    }
    styleChunks[chunk] = buffer;
  }
  return buffer;
}

function windowsStyleValues(nativeView: any, foreign: boolean) {
  if (foreign && nativeView) return masonEngine().ForeignStyleValues(nativeView);
  if (nativeView?.Node) return masonEngine().StyleValues(nativeView);
  return NativeScript.Mason.Mason.Instance().CreateNode(false).Style.Values;
}

function bytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

/** A reset (core sends undefined for an unset property) or `initial`/`unset` becomes the CSS initial value. */
function cssInitialIfReset(value: string, initial: string): string {
  const v = value.trim().toLowerCase();
  return v === '' || v === 'initial' || v === 'unset' ? initial : value;
}

/** Relative color syntax, which mason-core does not read yet. */
const RELATIVE_COLOR = /\(\s*from\s/i;

/**
 * One CSS colour (`oklch(60% 0.2 240)`, `color-mix(...)`, `rgb(0 0 0 / 15%)`)
 * as `rgba(...)`, or null. Core's `Color` resolves `color-mix()` through
 * @csstools' parser; any other function is handed over as an identity mix.
 */
export function cssColorToRgba(color: string): string | null {
  let color_: Color;
  try {
    color_ = new Color(/^color-mix\(/i.test(color) ? color : `color-mix(in srgb, ${color} 100%, transparent)`);
  } catch {
    return null;
  }
  if (color_.argb === -1) {
    return null;
  }
  return `rgba(${color_.r}, ${color_.g}, ${color_.b}, ${+(color_.a / 255).toFixed(4)})`;
}

// Style writes that resolved a viewport unit, kept so a viewport change can write them again, as
// a browser re-resolves vw/vh when the window resizes. Each setter is wrapped once below.
const viewportWrites = new WeakMap<object, Map<string, unknown>>();
const viewportStyles = new Set<WeakRef<object>>();
const writeTargets: object[] = [];
const writeNames: string[] = [];
const writeValues: unknown[] = [];
let writeDepth = 0;
const VIEWPORT_UNIT_TEXT = /\d[dsl]?(?:vw|vh|vmin|vmax)\b/i;

/** Marks a style write in progress, so a viewport unit it resolves is remembered against `target[name] = value`. */
export function beginStyleWrite(target: object, name: string, value: unknown): void {
  if (viewportStyles.size !== 0) viewportWrites.get(target)?.delete(name);
  writeTargets[writeDepth] = target;
  writeNames[writeDepth] = name;
  writeValues[writeDepth] = value;
  writeDepth++;
  // Android and iOS parse some CSS text natively, so the text itself marks a viewport unit.
  if (typeof value === 'string' && (value.indexOf('v') !== -1 || value.indexOf('V') !== -1) && VIEWPORT_UNIT_TEXT.test(value)) noteViewportUnit();
}

export function endStyleWrite(): void {
  writeDepth--;
  writeTargets[writeDepth] = writeValues[writeDepth] = undefined as never;
}

function noteViewportUnit() {
  if (!writeDepth) return;
  const target = writeTargets[writeDepth - 1];
  let writes = viewportWrites.get(target);
  if (!writes) {
    writes = new Map();
    viewportWrites.set(target, writes);
    viewportStyles.add(new WeakRef(target));
  }
  writes.set(writeNames[writeDepth - 1], writeValues[writeDepth - 1]);
}

/** Writes every style property that used vw/vh/vmin/vmax again, against the current viewport. */
export function refreshViewportUnits(): void {
  for (const ref of viewportStyles) {
    const style = ref.deref() as Record<string, unknown> | undefined;
    const writes = style && viewportWrites.get(style);
    if (!style || !writes || !writes.size) {
      viewportStyles.delete(ref);
      // A later viewport write makes a new map, which tracks the style again.
      if (style) viewportWrites.delete(style);
      continue;
    }
    const keys = Array.from(writes.keys());
    for (let i = 0; i < keys.length; i++) style[keys[i]] = writes.get(keys[i]);
  }
}

// Inherited text properties a stylesheet can drop back to inheriting: their *_STATE byte.
const INHERITED_TEXT_STATE = {
  writingMode: [StyleKeys.WRITING_MODE_STATE, StateKeys.WRITING_MODE],
  textOrientation: [StyleKeys.TEXT_ORIENTATION_STATE, StateKeys.TEXT_ORIENTATION],
  textCombineUpright: [StyleKeys.TEXT_COMBINE_UPRIGHT_STATE, StateKeys.TEXT_COMBINE_UPRIGHT],
  textSpacingTrim: [StyleKeys.TEXT_SPACING_TRIM_STATE, StateKeys.TEXT_SPACING_TRIM],
  hyphens: [StyleKeys.HYPHENS_STATE, StateKeys.HYPHENS],
  whiteSpace: [StyleKeys.WHITE_SPACE_STATE, StateKeys.WHITE_SPACE],
  wordSpacing: [StyleKeys.WORD_SPACING_STATE, StateKeys.WORD_SPACING],
  fontStretch: [StyleKeys.FONT_STRETCH_STATE, StateKeys.FONT_STRETCH],
} as const;

export type InheritedTextProperty = keyof typeof INHERITED_TEXT_STATE;

/** Each `display`'s DISPLAY, DISPLAY_MODE and TABLE_PART. */
const DISPLAYS: Record<Display, readonly [display: number, mode: number, part: number]> = {
  none: [0, 0, 0],
  flex: [1, 0, 0],
  grid: [2, 0, 0],
  block: [3, 0, 0],
  inline: [1, 1, 0],
  'inline-block': [3, 2, 0],
  'inline-flex': [1, 2, 0],
  'inline-grid': [2, 2, 0],
  'grid-lanes': [8, 0, 0],
  'inline-grid-lanes': [8, 2, 0],
  contents: [3, StyleKeys.DISPLAY_MODE_CONTENTS, 0],
  table: [3, 0, StyleKeys.TABLE_PART_TABLE],
  'inline-table': [3, 2, StyleKeys.TABLE_PART_TABLE],
  'table-header-group': [3, 0, StyleKeys.TABLE_PART_HEADER_GROUP],
  'table-row-group': [3, 0, StyleKeys.TABLE_PART_ROW_GROUP],
  'table-footer-group': [3, 0, StyleKeys.TABLE_PART_FOOTER_GROUP],
  'table-row': [3, 0, StyleKeys.TABLE_PART_ROW],
  'table-cell': [3, 0, StyleKeys.TABLE_PART_CELL],
  'table-caption': [3, 0, StyleKeys.TABLE_PART_CAPTION],
  'table-column': [3, 0, StyleKeys.TABLE_PART_COLUMN],
  'table-column-group': [3, 0, StyleKeys.TABLE_PART_COLUMN_GROUP],
};

const VERTICAL_ALIGNS = ['baseline', 'top', 'text-top', 'middle', 'bottom', 'text-bottom', 'sub', 'super'];

type DefaultSlot = readonly [state: StateKeys, ...ranges: ReadonlyArray<readonly [offset: number, length: number]>];
const SIDE_TYPES = ['Left', 'Right', 'Top', 'Bottom'];
const SIDE_ORDER = ['Top', 'Right', 'Bottom', 'Left'];
const LOGICAL_NAMES = ['BlockStart', 'InlineEnd', 'BlockEnd', 'InlineStart'];
const SIZE_NAMES = ['width', 'height', 'minWidth', 'minHeight', 'maxWidth', 'maxHeight'];
const LOGICAL_SIZE_NAMES = ['inlineSize', 'blockSize', 'minInlineSize', 'minBlockSize', 'maxInlineSize', 'maxBlockSize'];

// Where each property lives in the style buffer, to copy an element's default back.
const DEFAULT_SLOTS: Record<string, DefaultSlot> = {
  borderSpacing: [StateKeys.TABLE_PART, [StyleKeys.BORDER_SPACING_X, 8]],
  display: [StateKeys.DISPLAY.or(StateKeys.DISPLAY_MODE), [StyleKeys.DISPLAY, 1], [StyleKeys.DISPLAY_MODE, 2], [StyleKeys.TABLE_PART, 1]],
  position: [StateKeys.POSITION, [StyleKeys.POSITION, 1]],
  flexDirection: [StateKeys.FLEX_DIRECTION, [StyleKeys.FLEX_DIRECTION, 1]],
  flexWrap: [StateKeys.FLEX_WRAP, [StyleKeys.FLEX_WRAP, 1]],
  overflowX: [StateKeys.OVERFLOW_X, [StyleKeys.OVERFLOW_X, 1]],
  overflowY: [StateKeys.OVERFLOW_Y, [StyleKeys.OVERFLOW_Y, 1]],
  alignItems: [StateKeys.ALIGN_ITEMS, [StyleKeys.ALIGN_ITEMS, 1]],
  alignSelf: [StateKeys.ALIGN_SELF, [StyleKeys.ALIGN_SELF, 1]],
  alignContent: [StateKeys.ALIGN_CONTENT, [StyleKeys.ALIGN_CONTENT, 1]],
  justifyItems: [StateKeys.JUSTIFY_ITEMS, [StyleKeys.JUSTIFY_ITEMS, 1]],
  justifySelf: [StateKeys.JUSTIFY_SELF, [StyleKeys.JUSTIFY_SELF, 1]],
  justifyContent: [StateKeys.JUSTIFY_CONTENT, [StyleKeys.JUSTIFY_CONTENT, 1]],
  flexGrow: [StateKeys.FLEX_GROW, [StyleKeys.FLEX_GROW, 4]],
  flexShrink: [StateKeys.FLEX_SHRINK, [StyleKeys.FLEX_SHRINK, 4]],
  flexBasis: [StateKeys.FLEX_BASIS, [StyleKeys.FLEX_BASIS_TYPE, 1], [StyleKeys.FLEX_BASIS_VALUE, 4], [StyleKeys.FLEX_BASIS_CALC_LENGTH, 4]],
  rowGap: [StateKeys.GAP, [StyleKeys.GAP_ROW_TYPE, 1], [StyleKeys.GAP_ROW_VALUE, 4], [StyleKeys.GAP_ROW_CALC_LENGTH, 4]],
  columnGap: [StateKeys.GAP, [StyleKeys.GAP_COLUMN_TYPE, 1], [StyleKeys.GAP_COLUMN_VALUE, 4], [StyleKeys.GAP_COLUMN_CALC_LENGTH, 4]],
  aspectRatio: [StateKeys.ASPECT_RATIO, [StyleKeys.ASPECT_RATIO, 4]],
  boxSizing: [StateKeys.BOX_SIZING, [StyleKeys.BOX_SIZING, 1]],
  float: [StateKeys.FLOAT, [StyleKeys.FLOAT, 1]],
  clear: [StateKeys.CLEAR, [StyleKeys.CLEAR, 1]],
  objectFit: [StateKeys.OBJECT_FIT, [StyleKeys.OBJECT_FIT, 1]],
  verticalAlignment: [StateKeys.VERTICAL_ALIGN, [StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET, 4], [StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, 1], [StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET, 4]],
  listStylePosition: [StateKeys.LIST_STYLE_POSITION, [StyleKeys.LIST_STYLE_POSITION, 1], [StyleKeys.LIST_STYLE_POSITION_STATE, 1]],
  listStyleType: [StateKeys.LIST_STYLE_TYPE, [StyleKeys.LIST_STYLE_TYPE, 1], [StyleKeys.LIST_STYLE_TYPE_STATE, 1]],
  backgroundColor: [StateKeys.BACKGROUND_COLOR, [StyleKeys.BACKGROUND_COLOR, 4], [StyleKeys.BACKGROUND_COLOR_STATE, 1], [StyleKeys.BACKGROUND_COLOR_TYPE, 1]],
  visibility: [StateKeys.VISIBILITY, [StyleKeys.VISIBILITY, 1]],
  color: [StateKeys.FONT_COLOR, [StyleKeys.FONT_COLOR, 4], [StyleKeys.FONT_COLOR_STATE, 1]],
  fontSize: [StateKeys.FONT_SIZE, [StyleKeys.FONT_SIZE, 4], [StyleKeys.FONT_SIZE_TYPE, 1], [StyleKeys.FONT_SIZE_STATE, 1]],
  fontWeight: [StateKeys.FONT_WEIGHT, [StyleKeys.FONT_WEIGHT, 4], [StyleKeys.FONT_WEIGHT_STATE, 1]],
  fontStyle: [StateKeys.FONT_STYLE.or(StateKeys.FONT_STYLE_SLANT), [StyleKeys.FONT_STYLE_SLANT, 4], [StyleKeys.FONT_STYLE_TYPE, 1], [StyleKeys.FONT_STYLE_STATE, 1]],
  fontFamily: [StateKeys.FONT_FAMILY, [StyleKeys.FONT_FAMILY_STATE, 1]],
  fontStretch: [StateKeys.FONT_STRETCH, [StyleKeys.FONT_STRETCH, 4], [StyleKeys.FONT_STRETCH_STATE, 1]],
  fontVariantNumeric: [StateKeys.FONT_VARIANT_NUMERIC, [StyleKeys.FONT_VARIANT_NUMERIC, 1], [StyleKeys.FONT_VARIANT_NUMERIC_STATE, 1]],
  textAlignment: [StateKeys.TEXT_ALIGN, [StyleKeys.TEXT_ALIGN, 1], [StyleKeys.TEXT_ALIGN_STATE, 1]],
  textJustify: [StateKeys.TEXT_JUSTIFY, [StyleKeys.TEXT_JUSTIFY, 1], [StyleKeys.TEXT_JUSTIFY_STATE, 1]],
  textIndent: [StateKeys.TEXT_INDENT, [StyleKeys.TEXT_INDENT, 4], [StyleKeys.TEXT_INDENT_TYPE, 1], [StyleKeys.TEXT_INDENT_STATE, 1]],
  textTransform: [StateKeys.TEXT_TRANSFORM, [StyleKeys.TEXT_TRANSFORM, 1], [StyleKeys.TEXT_TRANSFORM_STATE, 1]],
  textWrap: [StateKeys.TEXT_WRAP, [StyleKeys.TEXT_WRAP, 1], [StyleKeys.TEXT_WRAP_STATE, 1]],
  textOverflow: [StateKeys.TEXT_OVERFLOW, [StyleKeys.TEXT_OVERFLOW, 1], [StyleKeys.TEXT_OVERFLOW_STATE, 1]],
  whiteSpace: [StateKeys.WHITE_SPACE, [StyleKeys.WHITE_SPACE, 1], [StyleKeys.WHITE_SPACE_STATE, 1]],
  lineHeight: [StateKeys.LINE_HEIGHT, [StyleKeys.LINE_HEIGHT, 4], [StyleKeys.LINE_HEIGHT_STATE, 1], [StyleKeys.LINE_HEIGHT_TYPE, 1]],
  letterSpacing: [StateKeys.LETTER_SPACING, [StyleKeys.LETTER_SPACING, 4], [StyleKeys.LETTER_SPACING_STATE, 1]],
  wordSpacing: [StateKeys.WORD_SPACING, [StyleKeys.WORD_SPACING, 4], [StyleKeys.WORD_SPACING_TYPE, 1], [StyleKeys.WORD_SPACING_STATE, 1]],
  lineClamp: [StateKeys.LINE_CLAMP, [StyleKeys.LINE_CLAMP, 4], [StyleKeys.LINE_CLAMP_STATE, 1]],
  hyphens: [StateKeys.HYPHENS, [StyleKeys.HYPHENS, 1], [StyleKeys.HYPHENS_STATE, 1]],
  direction: [StateKeys.DIRECTION, [StyleKeys.DIRECTION, 1]],
  writingMode: [StateKeys.WRITING_MODE, [StyleKeys.WRITING_MODE, 1], [StyleKeys.WRITING_MODE_STATE, 1]],
  textOrientation: [StateKeys.TEXT_ORIENTATION, [StyleKeys.TEXT_ORIENTATION, 1], [StyleKeys.TEXT_ORIENTATION_STATE, 1]],
  textDecoration: [StateKeys.DECORATION_LINE.or(StateKeys.DECORATION_COLOR).or(StateKeys.DECORATION_STYLE).or(StateKeys.DECORATION_THICKNESS), [StyleKeys.DECORATION_LINE, 1], [StyleKeys.DECORATION_LINE_STATE, 1], [StyleKeys.DECORATION_COLOR, 4], [StyleKeys.DECORATION_COLOR_STATE, 1], [StyleKeys.DECORATION_STYLE, 1], [StyleKeys.DECORATION_STYLE_STATE, 1], [StyleKeys.DECORATION_THICKNESS, 4], [StyleKeys.DECORATION_THICKNESS_STATE, 1]],
};

DEFAULT_SLOTS.verticalAlign = DEFAULT_SLOTS.verticalAlignment;
SIDE_TYPES.forEach((side, i) => {
  const order = SIDE_ORDER.indexOf(side);
  DEFAULT_SLOTS[`margin${side}`] = [StateKeys.MARGIN, [StyleKeys.MARGIN_LEFT_TYPE + i, 1], [StyleKeys.MARGIN_LEFT_VALUE + i * 4, 4], [StyleKeys.MARGIN_LEFT_CALC_LENGTH + i * 4, 4], [StyleKeys.MARGIN_ORDER + order, 1]];
  DEFAULT_SLOTS[`padding${side}`] = [StateKeys.PADDING, [StyleKeys.PADDING_LEFT_TYPE + i, 1], [StyleKeys.PADDING_LEFT_VALUE + i * 4, 4], [StyleKeys.PADDING_LEFT_CALC_LENGTH + i * 4, 4], [StyleKeys.PADDING_ORDER + order, 1]];
  DEFAULT_SLOTS[side.toLowerCase()] = [StateKeys.INSET, [StyleKeys.INSET_LEFT_TYPE + i, 1], [StyleKeys.INSET_LEFT_VALUE + i * 4, 4], [StyleKeys.INSET_LEFT_CALC_LENGTH + i * 4, 4], [StyleKeys.INSET_ORDER + order, 1]];
  DEFAULT_SLOTS[`border${side}Width`] = [StateKeys.BORDER, [StyleKeys.BORDER_LEFT_TYPE + i, 1], [StyleKeys.BORDER_LEFT_VALUE + i * 4, 4]];
  DEFAULT_SLOTS[`border${side}Style`] = [StateKeys.BORDER_STYLE, [StyleKeys.BORDER_LEFT_STYLE + i, 1]];
  DEFAULT_SLOTS[`border${side}Color`] = [StateKeys.BORDER_COLOR, [StyleKeys.BORDER_LEFT_COLOR + i * 4, 4]];
});
DEFAULT_SLOTS.cornerShape = [StateKeys.BORDER_RADIUS, [StyleKeys.BORDER_RADIUS_TOP_LEFT_EXPONENT, 16]];
['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'].forEach((corner, i) => {
  DEFAULT_SLOTS[`cornerShape${corner}`] = [StateKeys.BORDER_RADIUS, [StyleKeys.BORDER_RADIUS_TOP_LEFT_EXPONENT + i * 4, 4]];
  DEFAULT_SLOTS[`border${corner}Radius`] = [StateKeys.BORDER_RADIUS, [StyleKeys.BORDER_RADIUS_TOP_LEFT_X_TYPE + i * 2, 2], [StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE + i * 8, 8]];
});
LOGICAL_NAMES.forEach((side, i) => {
  DEFAULT_SLOTS[`margin${side}`] = [StateKeys.MARGIN, [StyleKeys.MARGIN_BLOCK_START_TYPE + i, 1], [StyleKeys.MARGIN_BLOCK_START_VALUE + i * 4, 4], [StyleKeys.MARGIN_ORDER + 4 + i, 1]];
  DEFAULT_SLOTS[`padding${side}`] = [StateKeys.PADDING, [StyleKeys.PADDING_BLOCK_START_TYPE + i, 1], [StyleKeys.PADDING_BLOCK_START_VALUE + i * 4, 4], [StyleKeys.PADDING_ORDER + 4 + i, 1]];
  DEFAULT_SLOTS[`inset${side}`] = [StateKeys.INSET, [StyleKeys.INSET_BLOCK_START_TYPE + i, 1], [StyleKeys.INSET_BLOCK_START_VALUE + i * 4, 4], [StyleKeys.INSET_ORDER + 4 + i, 1]];
});
[StateKeys.SIZE, StateKeys.MIN_SIZE, StateKeys.MAX_SIZE].forEach((state, group) => {
  const types = [StyleKeys.WIDTH_TYPE, StyleKeys.MIN_WIDTH_TYPE, StyleKeys.MAX_WIDTH_TYPE][group];
  const values = [StyleKeys.WIDTH_VALUE, StyleKeys.MIN_WIDTH_VALUE, StyleKeys.MAX_WIDTH_VALUE][group];
  for (let axis = 0; axis < 2; axis++) {
    const i = group * 2 + axis;
    DEFAULT_SLOTS[SIZE_NAMES[i]] = [state, [types + axis, 1], [values + axis * 4, 4], [StyleKeys.WIDTH_CALC_LENGTH + i * 4, 4], [StyleKeys.SIZE_ORDER + i, 1]];
    DEFAULT_SLOTS[LOGICAL_SIZE_NAMES[i]] = [state, [StyleKeys.INLINE_SIZE_TYPE + i, 1], [StyleKeys.INLINE_SIZE_VALUE + i * 4, 4], [StyleKeys.SIZE_ORDER + 6 + i, 1]];
  }
});

/** Whether `Style.restoreDefault` can put `name` back. */
export function hasStyleDefault(name: string): boolean {
  return name in DEFAULT_SLOTS;
}

export class Style {
  private view_: View;
  // Fetched on first use; see loadBuffer.
  private _sv: DataView | undefined;
  private _i8: Int8Array | undefined;
  private _u8: Uint8Array | undefined;
  private _bufferRequested = false;
  // Dirty mask words (StateKeys layout); `_hasDirty` false means clean.
  private _d0 = 0;
  private _d1 = 0;
  private _d2 = 0;
  private _d3 = 0;
  private _hasDirty = false;
  private inBatch = false;
  private _syncScheduled = false;
  // Buffer bytes before this turn's first write. Frameworks often undo and
  // redo the same values (NativeScript-Vue re-applies every inline style key
  // each render); if the bytes end up unchanged the native sync is skipped.
  // `false` means a write happened without a snapshot, so always sync.
  private _turnSnapshot: Uint8Array | false | undefined = undefined;
  private _synced = false;
  private nativeView: any;
  private nativeNode: any;
  private _pseudo: number;
  // The last border-radius CSS; null when corners were written as numbers (built on read).
  private _borderRadiusCss: string | null | undefined;
  private _appleStyle: MasonStyle | undefined;

  static fromView(view: View, nativeView): Style {
    const ret = new Style();
    ret.view_ = view;
    ret.nativeView = nativeView;
    return ret;
  }

  private get style_view(): DataView {
    if (!this._bufferRequested) this.loadBuffer();
    return this._sv;
  }

  private set style_view(value: DataView) {
    this._bufferRequested = true;
    this._sv = value;
  }

  private get i8View(): Int8Array {
    if (!this._bufferRequested) this.loadBuffer();
    if (this._i8 === undefined && this._sv) this._i8 = new Int8Array(this._sv.buffer, this._sv.byteOffset, this._sv.byteLength);
    return this._i8;
  }

  private set i8View(value: Int8Array) {
    this._i8 = value;
  }

  private get u8View(): Uint8Array {
    if (!this._bufferRequested) this.loadBuffer();
    if (this._u8 === undefined && this._sv) this._u8 = new Uint8Array(this._sv.buffer, this._sv.byteOffset, this._sv.byteLength);
    return this._u8;
  }

  private set u8View(value: Uint8Array) {
    this._u8 = value;
  }

  /** The native MasonStyle, fetched once (each `nativeView.style` read is a bridge call). */
  private get appleStyle(): MasonStyle {
    if (this._appleStyle === undefined) {
      this._appleStyle = ((this.nativeView as MasonElementObjc)?.style ?? NSCMason.shared.styleForViewOrNode(this.nativeView)) as never;
    }
    return this._appleStyle;
  }

  // The byte views are rarely read, so they are made on demand.
  private setBuffer(buffer: ArrayBuffer, offset?: number, length?: number) {
    this._bufferRequested = true;
    this._sv = new DataView(buffer, offset, length);
    this._i8 = undefined;
    this._u8 = undefined;
  }

  // A new node shares the arena's default buffer. Every style here gets written
  // (core reads defaults right before its setters), so the first access takes
  // the node's own copy: one native fetch instead of a shared read plus a copy.
  private loadBuffer() {
    this._bufferRequested = true;
    if (__ANDROID__ || __APPLE__) {
      const slot = styleSlot(this.nativeView);
      const chunk = slot >= 0 ? styleChunk((slot / STYLE_SLOTS_PER_CHUNK) | 0) : undefined;
      if (chunk) {
        this.setBuffer(chunk, (slot % STYLE_SLOTS_PER_CHUNK) * StyleKeys.STYLE_BUFFER_SIZE, StyleKeys.STYLE_BUFFER_SIZE);
        return;
      }
    }
    if (__ANDROID__) {
      this.setBuffer((<any>ArrayBuffer).from(androidWritableStyleBuffer(this.nativeView)));
    } else if (__APPLE__) {
      const nativeView = this.nativeView;
      let data: NSMutableData | null = null;
      if (appleHasWritableStyleValues(nativeView)) {
        data = nativeView.mason_writableStyleValues();
      }
      if (!data) {
        const style = this.appleStyle;
        style.prepareMut();
        data = style.values;
      }
      this.setBuffer(interop.bufferFromData(data));
    } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      // Live IBuffer over the engine's arena style memory; the @nativescript/windows runtime
      // projects it as a writable ArrayBuffer, so the same StyleKeys-offset writes used on
      // iOS/Android land straight in the node's style.
      //@ts-ignore
      this.setBuffer(arrayBufferOf(windowsStyleValues(this.nativeView, !!this.view_ && !this.view_[isMasonView_])));
    }
  }

  /** The dirty mask as one value, `-1n` when clean (tests and diagnostics). */
  private get isDirty(): bigint {
    return this._hasDirty ? wordsToBigInt(this._d0, this._d1, this._d2, this._d3) : -1n;
  }
  static fromPseudo(pseudo: string, view: View, nativeView) {
    var mask = -1;
    switch (pseudo) {
      case 'normal':
        return Style.fromView(view, nativeView);
      case 'hover':
        mask = 1;
        break;
      case 'focus':
        mask = 4;
        break;
      case 'focus-within':
        mask = 8;
        break;
      case 'focus-visible':
        mask = 16;
        break;
      case 'highlighted':
      case 'pressed':
      case 'active':
        mask = 2;
        break;
      case 'disabled':
        mask = 64;
        break;
      default:
        break;
    }
    if (mask === -1) {
      return null;
    }
    const ret = new Style();
    ret._pseudo = mask;
    ret.view_ = view;

    if (__ANDROID__) {
      let node = (nativeView as org.nativescript.mason.masonkit.Element)?.getNode?.();
      if (!node) {
        // if a non mason view is passed
        node = org.nativescript.mason.masonkit.Mason.getShared().nodeForView(nativeView);
      }

      ret.nativeNode = node;
      const pseudoBuffer = node.preparePseudoBuffer(mask);

      const buffer = (<any>ArrayBuffer).from(pseudoBuffer);
      ret.style_view = new DataView(buffer);
      ret.i8View = new Int8Array(buffer);
      ret.u8View = new Uint8Array(buffer);
      ret.clearPseudoSetMask();
    } else if (__APPLE__) {
      let node: MasonNode = nativeView?.node as never;
      if (!node) {
        node = NSCMason.shared.nodeForView(nativeView, false) as never;
      }

      ret.nativeNode = node;

      //@ts-ignore
      const pseudoBuffer = node.preparePseudoBuffer(mask);

      const buffer = interop.bufferFromData(pseudoBuffer);
      ret.style_view = new DataView(buffer);
      ret.i8View = new Int8Array(buffer);
      ret.u8View = new Uint8Array(buffer);
      ret.clearPseudoSetMask();
    }

    return ret;
  }

  private clearPseudoSetMask() {
    const LOW_OFFSET = StyleKeys.PSEUDO_SET_MASK_LOW;
    const HIGH_OFFSET = StyleKeys.PSEUDO_SET_MASK_HIGH;

    if (this.style_view.byteLength < HIGH_OFFSET + 8) {
      return;
    }

    this.style_view.setBigUint64(LOW_OFFSET, 0n, true);
    this.style_view.setBigUint64(HIGH_OFFSET, 0n, true);
  }

  markPseudoSet(key: StateKeys) {
    const LOW_OFFSET = StyleKeys.PSEUDO_SET_MASK_LOW;
    const HIGH_OFFSET = StyleKeys.PSEUDO_SET_MASK_HIGH;

    if (this.style_view.byteLength < HIGH_OFFSET + 8) return;

    const v = this.style_view;
    setInt32(v, LOW_OFFSET, getInt32(v, LOW_OFFSET) | key.w0);
    setInt32(v, LOW_OFFSET + 4, getInt32(v, LOW_OFFSET + 4) | key.w1);
    setInt32(v, HIGH_OFFSET, getInt32(v, HIGH_OFFSET) | key.w2);
    setInt32(v, HIGH_OFFSET + 4, getInt32(v, HIGH_OFFSET + 4) | key.w3);
  }

  private commitState(value: StateKeys) {
    if (this._pseudo) {
      this.markPseudoSet(value);
    } else {
      this.setOrAppendState(value);
    }
  }

  // Every string-valued property goes through here on its way to mason-core, which reads every
  // color syntax except relative colors (`oklch(from ...)`) and evaluates no calc().
  private coerceCssStringValue(value: any): string {
    if (typeof value === 'string') {
      const resolved = hasCssMathFunction(value) ? resolveCssMathIn(value, this.emBasisFor(value)) : value;
      return RELATIVE_COLOR.test(resolved) ? resolveCssColors(resolved, cssColorToRgba) : resolved;
    }
    if (value == null) {
      return '';
    }
    return String(value);
  }

  /** Windows and Linux: mason-core parses a box shorthand straight into the style buffer. */
  private applyWindowsStyle(name: string, property: StyleWriteProperty, css: string) {
    if (!this.nativeView) return;
    // mason-core reads every CSS color but no calc(); currentColor is read natively.
    const value = css.indexOf('(') !== -1 && hasCssMathFunction(css) ? resolveCssMathIn(css, this.emBasisFor(css)) : css;
    this.prepareMut();
    const code = !!this.view_ && !this.view_[isMasonView_] ? property | STYLE_WRITE_FOREIGN : property;
    if (!NativeScript.Mason.Css.ApplyStyle(this.nativeView, code, value, this.emBasisFor(value) ?? 0, cssUnits.rootFontSize)) return;
    switch (property) {
      case StyleWriteProperty.Padding:
      case StyleWriteProperty.Margin:
      case StyleWriteProperty.Inset:
        this.stampPhysical(name as LogicalGroupName, 0b1111);
        this.commitState(property === StyleWriteProperty.Padding ? StateKeys.PADDING : property === StyleWriteProperty.Margin ? StateKeys.MARGIN : StateKeys.INSET);
        break;
      case StyleWriteProperty.Border:
      case StyleWriteProperty.BorderLeft:
      case StyleWriteProperty.BorderRight:
      case StyleWriteProperty.BorderTop:
      case StyleWriteProperty.BorderBottom:
        this.commitState(StateKeys.BORDER);
        this.commitState(StateKeys.BORDER_STYLE);
        this.commitState(StateKeys.BORDER_COLOR);
        break;
      case StyleWriteProperty.BorderColor:
        this.commitState(StateKeys.BORDER_COLOR);
        break;
      case StyleWriteProperty.BorderStyle:
        this.commitState(StateKeys.BORDER_STYLE);
        break;
      case StyleWriteProperty.BorderWidth:
        this.commitState(StateKeys.BORDER);
        break;
      case StyleWriteProperty.TextDecoration:
        this.commitState(StateKeys.DECORATION_LINE);
        this.commitState(StateKeys.DECORATION_STYLE);
        this.commitState(StateKeys.DECORATION_COLOR);
        this.commitState(StateKeys.DECORATION_THICKNESS);
        break;
      case StyleWriteProperty.TextDecorationLine:
        this.commitState(StateKeys.DECORATION_LINE);
        break;
      case StyleWriteProperty.TextDecorationStyle:
        this.commitState(StateKeys.DECORATION_STYLE);
        break;
      case StyleWriteProperty.TextDecorationColor:
        this.commitState(StateKeys.DECORATION_COLOR);
        break;
      case StyleWriteProperty.TextDecorationThickness:
        this.commitState(StateKeys.DECORATION_THICKNESS);
        break;
      case StyleWriteProperty.TransformOrigin:
        this.commitState(StateKeys.TRANSFORM_ORIGIN);
        // Windows and Linux apply the origin with the transform; it isn't read from the buffer.
        (this.view as any)?._applyWindowsTransform?.();
        break;
      case StyleWriteProperty.ObjectPosition:
      case StyleWriteProperty.TextIndent:
      case StyleWriteProperty.WordSpacing:
      case StyleWriteProperty.FontStretch:
      case StyleWriteProperty.FontVariantNumeric:
      case StyleWriteProperty.FitTolerance:
        this.commitState(STYLE_WRITE_STATES[property]);
        break;
      default:
        this.commitState(STYLE_WRITE_STATES[property] ?? StateKeys.BORDER_RADIUS);
    }
  }

  /**
   * An inline style attribute on Windows and Linux: mason-core writes every declaration the style
   * buffer holds. Returns the others as [name, value] pairs, or null when nothing was applied.
   */
  applyInlineDeclarations(block: string): [string, string][] | null {
    if (!this.nativeView || this._pseudo) return null;
    this.prepareMut();
    const out: string = NativeScript.Mason.Css.ApplyDeclarations(this.nativeView, block, this.emBasisFor(block) ?? 0, cssUnits.rootFontSize);
    const at = out.indexOf('\u001d');
    if (at < 0) return null;
    const words = out.slice(0, at).split(',');
    const state = { w0: Number(words[0]) | 0, w1: Number(words[1]) | 0, w2: Number(words[2]) | 0, w3: Number(words[3]) | 0 };
    if (state.w0 | state.w1 | state.w2 | state.w3) this.setOrAppendState(state as unknown as StateKeys);
    const rest = out.slice(at + 1);
    return rest
      ? rest.split('\u001e').map((declaration) => {
          const split = declaration.indexOf('\u001f');
          return [declaration.slice(0, split), declaration.slice(split + 1)] as [string, string];
        })
      : [];
  }

  /** The length of a calc() slot whose type and percentage were just written. */
  private setCalcLength(key: StyleKeys, length: number, property: StyleWriteProperty, css: string) {
    if (!Number.isNaN(length)) {
      setFloat32(this.style_view, key, length);
      return;
    }
    setFloat32(this.style_view, key, 0);
    this.applyStyleWrite('', property, css);
    if (Number.isNaN(getFloat32(this.style_view, key))) {
      mathTexts.set(getFloat32(this.style_view, MATH_VALUE_KEYS[property]!), css);
    }
  }

  /** A value mason-core parses into the style buffer on every platform, including pseudo-class buffers. */
  private applyStyleWrite(name: string, property: StyleWriteProperty, value: string | number) {
    const css = typeof value === 'number' ? `${value}px` : this.coerceCssStringValue(value);
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      this.applyWindowsStyle(name, property, css);
      return;
    }
    if (!this.nativeView) return;
    if (this._pseudo) {
      if (this.nativeNode.applyPseudoStyle(this._pseudo, property, css)) this.markPseudoSet(STYLE_WRITE_STATES[property]);
    } else if (__ANDROID__) {
      nodeHelper().applyStyle(this.nativeView, property, css);
    } else if (__APPLE__) {
      this.appleStyle.applyCss(property, css);
    }
  }

  private setPseudoCssStringValue(name: string, value: string, applyAndroid: () => void, applyApple: () => void) {
    if (!this.nativeView) {
      return;
    }

    if (__ANDROID__) {
      if (this._pseudo) {
        this.nativeNode.setPseudoString(this._pseudo, name, value);
      } else {
        applyAndroid();
      }
    }

    if (__APPLE__) {
      if (this._pseudo) {
        (this.nativeNode as MasonNode).setPseudoString(this._pseudo, name, value);
      } else {
        applyApple();
      }
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      // Android and iOS parse these natively; Windows parses them here into the style buffer.
      if (!this._pseudo) this._windowsCss.set(name, value);
      this.applyWindowsCssString(name, value);
    }
  }

  private _windowsCss = new Map<string, string>();

  private _windowsMaskSpec = '';
  private _windowsMaskOverrides?: Map<string, string>;

  // The mask longhands arrive one setter at a time (a shorthand sets eight, a keyframe two), so
  // they're sent to Css.SetMask together once the current task is done.
  private scheduleWindowsMask(name: string, value: string) {
    const pending = this._windowsMaskOverrides !== undefined;
    (this._windowsMaskOverrides ??= new Map()).set(name, value);
    if (pending) return;
    Promise.resolve().then(() => {
      const overrides = this._windowsMaskOverrides;
      this._windowsMaskOverrides = undefined;
      const view = this.nativeView;
      if (!view) return;
      // A pseudo-class state's values aren't in _windowsCss; they win over it while applied.
      const css = new Map(this._windowsCss);
      for (const [key, v] of overrides ?? []) css.set(key, v);
      const spec = encodeWindowsMask(css);
      if (spec === this._windowsMaskSpec) return;
      this._windowsMaskSpec = spec;
      syncAppFolder();
      NativeScript.Mason.Css.SetMask(view, spec);
    });
  }

  private applyWindowsCssString(name: string, value: string) {
    if (WINDOWS_MASK_PROPERTIES.has(name)) {
      this.scheduleWindowsMask(name, typeof value === 'string' ? value : String(value ?? ''));
      return;
    }
    if (name === 'border-image') {
      const view: any = this.nativeView;
      if (!view) return;
      syncAppFolder();
      NativeScript.Mason.Css.SetBorderImage(view, typeof value === 'string' ? value.trim() : '');
      return;
    }
    const property = BACKGROUND_PROPERTIES[name];
    if (property !== undefined) {
      syncAppFolder();
      const result = NativeScript.Mason.Css.SetBackground(this.nativeView, property, typeof value === 'string' ? value : String(value ?? ''));
      if (result >= COLOR_CURRENT) this.backgroundColor = (this.color as unknown as number) >>> 0;
      else if (result >= COLOR_SET) this.backgroundColor = (result - COLOR_SET) >>> 0;
      return;
    }
    if (name === 'filter' || name === 'backdrop-filter') {
      const view: any = this.nativeView;
      if (!view) return;
      const css = typeof value === 'string' ? value.trim() : '';
      const current = (this.color as unknown as number) >>> 0 || 0xff000000;
      const em = this.emBasis();
      if (name === 'filter') NativeScript.Mason.Css.SetFilter(view, css, current, em, cssUnits.rootFontSize);
      else NativeScript.Mason.Css.SetBackdropFilter(view, css, current, em, cssUnits.rootFontSize);
      return;
    }

    if (name === 'font-feature-settings') {
      const view: any = this.nativeView;
      if (view && typeof view.SetFontFeatureSettings === 'function') view.SetFontFeatureSettings(typeof value === 'string' ? value : '');
      return;
    }

    if (name === 'text-shadow') {
      const view: any = this.nativeView;
      if (view && typeof view.SetTextShadow === 'function') {
        const current = (this.color as unknown as number) >>> 0 || 0xff000000;
        view.SetTextShadow(typeof value === 'string' ? value.trim() : '', current, this.emBasis(), cssUnits.rootFontSize);
      }
      return;
    }

    const box = STYLE_WRITES[name];
    if (box !== undefined) {
      this.applyWindowsStyle(name, box, typeof value === 'string' ? value : '');
      return;
    }

    if (!this.style_view) {
      return;
    }
  }

  // Write one side's border width/style/color into the style buffer; null components are skipped.
  private writeBorderSide(side: 'left' | 'right' | 'top' | 'bottom', width: number | null, style: number | null, color: number | null) {
    if (!this.style_view) return;
    const W = side === 'left' ? StyleKeys.BORDER_LEFT_VALUE : side === 'right' ? StyleKeys.BORDER_RIGHT_VALUE : side === 'top' ? StyleKeys.BORDER_TOP_VALUE : StyleKeys.BORDER_BOTTOM_VALUE;
    const T = side === 'left' ? StyleKeys.BORDER_LEFT_TYPE : side === 'right' ? StyleKeys.BORDER_RIGHT_TYPE : side === 'top' ? StyleKeys.BORDER_TOP_TYPE : StyleKeys.BORDER_BOTTOM_TYPE;
    const S = side === 'left' ? StyleKeys.BORDER_LEFT_STYLE : side === 'right' ? StyleKeys.BORDER_RIGHT_STYLE : side === 'top' ? StyleKeys.BORDER_TOP_STYLE : StyleKeys.BORDER_BOTTOM_STYLE;
    const C = side === 'left' ? StyleKeys.BORDER_LEFT_COLOR : side === 'right' ? StyleKeys.BORDER_RIGHT_COLOR : side === 'top' ? StyleKeys.BORDER_TOP_COLOR : StyleKeys.BORDER_BOTTOM_COLOR;
    this.prepareMut();
    if (width != null) {
      setInt8(this.style_view, T, 0);
      setFloat32(this.style_view, W, width);
    }
    if (style != null) setInt8(this.style_view, S, style);
    if (color != null) setUint32(this.style_view, C, color >>> 0);
  }

  setBorderColor(value: string) {
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      this.applyWindowsStyle('border-color', StyleWriteProperty.BorderColor, String(value ?? ''));
      return;
    }
    // Android and iOS write the buffer from JS here, which skips a bridge call.
    if (!(__ANDROID__ || __APPLE__) || !this.style_view) return;
    const c = parseSidesColorShorthand(String(value ?? ''));
    this.writeBorderSide('top', null, null, c.t);
    this.writeBorderSide('right', null, null, c.r);
    this.writeBorderSide('bottom', null, null, c.b);
    this.writeBorderSide('left', null, null, c.l);
    this.commitState(StateKeys.BORDER_COLOR);
  }

  setBorderSideColor(side: 'top' | 'right' | 'bottom' | 'left', value: number | string | { argb?: number }) {
    if (!this.style_view) return;
    const color = normalizeColorValue(value);
    if (color == null) return;
    this.writeBorderSide(side, null, null, color);
    this.commitState(StateKeys.BORDER_COLOR);
  }

  // Per-side colors by name, as pseudo-class styles and the border shorthands assign them.
  private borderSideColor(key: StyleKeys): string {
    return new Color(getUint32(this.style_view, key)).hex;
  }

  get borderTopColor(): string {
    return this.borderSideColor(StyleKeys.BORDER_TOP_COLOR);
  }

  set borderTopColor(value: number | string | { argb?: number }) {
    this.setBorderSideColor('top', value);
  }

  get borderRightColor(): string {
    return this.borderSideColor(StyleKeys.BORDER_RIGHT_COLOR);
  }

  set borderRightColor(value: number | string | { argb?: number }) {
    this.setBorderSideColor('right', value);
  }

  get borderBottomColor(): string {
    return this.borderSideColor(StyleKeys.BORDER_BOTTOM_COLOR);
  }

  set borderBottomColor(value: number | string | { argb?: number }) {
    this.setBorderSideColor('bottom', value);
  }

  get borderLeftColor(): string {
    return this.borderSideColor(StyleKeys.BORDER_LEFT_COLOR);
  }

  set borderLeftColor(value: number | string | { argb?: number }) {
    this.setBorderSideColor('left', value);
  }

  resetState() {
    this._hasDirty = false;
    this._d0 = this._d1 = this._d2 = this._d3 = 0;
  }

  private syncStyle() {
    this._synced = true;
    const snapshot = this._turnSnapshot;
    this._turnSnapshot = undefined;
    if (snapshot && this._hasDirty && bytesEqual(snapshot, this.u8View)) {
      this.resetState();
      return;
    }
    this._sendSync();
    this.resetState();
  }

  private _sendSync() {
    if (__ANDROID__) {
      //@ts-ignore
      const view = this.view?.android ?? (this.view._view as never as org.nativescript.mason.masonkit.Element);
      if (this.view[isMasonView_]) {
        // @ts-ignore - syncStyleParts typings regenerate from the AAR separately.
        view.syncStyleParts(this._d0, this._d1, this._d2, this._d3);
      } else {
        org.nativescript.mason.masonkit.Mason.getShared().syncStyleParts(view, this._d0, this._d1, this._d2, this._d3);
      }
    } else if (__APPLE__) {
      //@ts-ignore
      const view = this.view?.ios ?? (this.view._view as never as MasonText);
      // @ts-ignore
      view.mason_syncStyleParts(this._d0, this._d1, this._d2, this._d3);
    } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      const all = !this._hasDirty;
      const d0 = all ? -1 : this._d0;
      const d1 = all ? -1 : this._d1;
      const d2 = all ? -1 : this._d2;
      const d3 = all ? -1 : this._d3;
      if (!this.view[isMasonView_]) {
        masonEngine().SyncForeignStyle(this.nativeView, d0, d1, d2, d3);
        return;
      }
      // @ts-ignore
      const view = (this.view as any)?.windows ?? this.view._view;
      (view as NativeScript.Mason.IMasonElement).SyncStyle(d0, d1, d2, d3);
    }
  }

  private setOrAppendState(value: StateKeys) {
    if (this._turnSnapshot === undefined) {
      this._turnSnapshot = false;
    }
    this._d0 |= value.w0;
    this._d1 |= value.w1;
    this._d2 |= value.w2;
    this._d3 |= value.w3;
    this._hasDirty = true;
    if (!this.inBatch) {
      // Coalesce rapid-fire property changes (e.g. CSS batch apply) into a
      // single syncStyle() call on the next microtask. This avoids N
      // separate JNI/FFI round-trips when N properties change in the same
      // JS turn; every style changed in the turn shares that one microtask.
      if (!this._syncScheduled) {
        this._syncScheduled = true;
        queueStyleSync(this);
      }
    }
  }

  _flushScheduledSync() {
    this._syncScheduled = false;
    if (this._hasDirty) {
      this.syncStyle();
    }
  }

  batch(fn: (style: Style) => void) {
    this.inBatch = true;
    fn(this);
    this.inBatch = false;
    this.syncStyle();
  }

  get view(): View {
    return this.view_;
  }

  /**
   * The font size `em` resolves against, in CSS px: the element's computed one,
   * with a percentage of the parent's, or the inherited one when unset.
   */
  emBasis(): number {
    if (!this.style_view || getInt8(this.style_view, StyleKeys.FONT_SIZE_STATE) !== 1) {
      return this.parentEmBasis();
    }
    const own = getFloat32(this.style_view, StyleKeys.FONT_SIZE);
    if (own <= 0) {
      return this.parentEmBasis();
    }
    // `0.75em` is stored as 75 (%), not 75px.
    return getInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE) === 1 ? (own / 100) * this.parentEmBasis() : own;
  }

  emBasisFor(value: unknown): number | undefined {
    return typeof value === 'string' && (value.indexOf('m') !== -1 || value.indexOf('M') !== -1) && EM_UNIT.test(value) ? this.emBasis() : undefined;
  }

  /** The nearest existing Mason ancestor style's font size (its own for a pseudo-class style). */
  private parentEmBasis(): number {
    const view = this.view_ as unknown as { parent?: unknown } | undefined;
    let ancestor = (this._pseudo ? view : view?.parent) as { parent?: unknown; [style_]?: Style } | undefined;
    for (let depth = 0; ancestor && depth < 256; depth++) {
      const style = ancestor[style_];
      if (style instanceof Style && style !== this) {
        return style.emBasis();
      }
      ancestor = ancestor.parent as typeof ancestor;
    }
    return cssUnits.rootFontSize;
  }

  private prepareMut() {
    if (this._pseudo) {
      return;
    }
    if (!this._bufferRequested) {
      this.loadBuffer();
    }
    if (this._turnSnapshot === undefined && !this._hasDirty && this._sv) {
      this._turnSnapshot = this._synced ? this.u8View.slice() : false;
    }
    if (getUint32(this._sv, StyleKeys.REF_COUNT) !== 1) {
      // Still shared (a native without the writable fetch): take a copy.
      this.loadBuffer();
    }
  }

  get boxSizing(): 'border-box' | 'content-box' {
    switch (getUint8(this.style_view, StyleKeys.BOX_SIZING)) {
      case 0:
        return 'border-box';
      case 1:
        return 'content-box';
    }
  }

  set boxSizing(value: 'border-box' | 'content-box') {
    let boxSizing = -1;
    switch (value) {
      case 'border-box':
        boxSizing = 0;
        break;
      case 'content-box':
        boxSizing = 1;
        break;
    }

    if (boxSizing !== -1) {
      this.prepareMut();
      setUint8(this.style_view, StyleKeys.BOX_SIZING, boxSizing);
      this.commitState(StateKeys.BOX_SIZING);
    }
  }

  get direction(): 'inherit' | 'ltr' | 'rtl' {
    switch (getUint8(this.style_view, StyleKeys.DIRECTION)) {
      case 1:
        return 'ltr';
      case 2:
        return 'rtl';
      default:
        return 'inherit';
    }
  }

  set direction(value: 'inherit' | 'ltr' | 'rtl') {
    const direction = value === 'ltr' ? 1 : value === 'rtl' ? 2 : 0;
    if (getUint8(this.style_view, StyleKeys.DIRECTION) === direction) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.DIRECTION, direction);
    this.commitState(StateKeys.DIRECTION);
  }

  get listStyleType(): ListStyleType {
    return LIST_STYLE_TYPES[getUint8(this.style_view, StyleKeys.LIST_STYLE_TYPE)] ?? 'none';
  }

  // Draw-time only (`View.kt`/`MasonUIView.swift`'s `drawListItemMarkers`),
  // not wired into Taffy layout.
  set listStyleType(value: ListStyleType) {
    const mapped = LIST_STYLE_TYPES.indexOf(LIST_STYLE_ALIASES[value] ?? value);
    if (mapped < 0) {
      return;
    }
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.LIST_STYLE_TYPE, mapped);
    setInt8(this.style_view, StyleKeys.LIST_STYLE_TYPE_STATE, 1);
    this.commitState(StateKeys.LIST_STYLE_TYPE);
  }

  get listStylePosition(): 'outside' | 'inside' {
    return getUint8(this.style_view, StyleKeys.LIST_STYLE_POSITION) === 1 ? 'inside' : 'outside';
  }

  set listStylePosition(value: 'outside' | 'inside') {
    if (value !== 'outside' && value !== 'inside') {
      return;
    }
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.LIST_STYLE_POSITION, value === 'inside' ? 1 : 0);
    setInt8(this.style_view, StyleKeys.LIST_STYLE_POSITION_STATE, 1);
    this.commitState(StateKeys.LIST_STYLE_POSITION);
  }

  get fontSize() {
    if (!this.style_view) {
      // BLACK ?
      return 16;
    }

    const type = getUint8(this.style_view, StyleKeys.FONT_SIZE_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.FONT_SIZE);
    if (type === 1) {
      // Stored as the percentage itself (`1.5em` is 150).
      return `${value}%` as never;
    }

    return value;
  }

  set fontSize(value: string | number | { value: number; unit: 'dip' | 'px' | '%' }) {
    if (!this.style_view) {
      return;
    }

    switch (typeof value) {
      case 'string': {
        // FONT_SIZE is stored in dip (the natives apply the density themselves),
        // so a CSS px value goes in as-is; `dppx` is the one spelling that has to
        // be converted back out of device pixels.
        //
        // On font-size, `em` is relative to the *parent's* font size — which is
        // exactly what the buffer's percent type already means, so `1.5em`
        // becomes `150%` and inheritance resolves it natively. `rem` is absolute
        // against the root font size.
        const plain = plainLength(value);
        if (plain) {
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.FONT_SIZE, plain.percent ? plain.value * 100 : plain.value);
          setInt8(this.style_view, StyleKeys.FONT_SIZE_STATE, 1);
          setInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE, plain.percent ? 1 : 0);
          this.commitState(StateKeys.FONT_SIZE);
          break;
        }
        const t = value.trim().toLowerCase();
        const n = finite(parseFloat(t) || 0);
        this.prepareMut();

        let resolved = n;
        let isPercent = false;
        const math = isCssMathFunction(t) ? fontSizeMath(t) : undefined;
        if (math) {
          isPercent = math.kind === 'percent';
          resolved = finite(math.kind === 'length' ? math.px : math.kind === 'percent' ? math.percent : math.value);
        } else if (t.endsWith('%')) {
          isPercent = true;
        } else if (t.endsWith('rem')) {
          resolved = n * cssUnits.rootFontSize;
        } else if (t.endsWith('em')) {
          resolved = n * 100;
          isPercent = true;
        } else if (t.endsWith('pt')) {
          resolved = n * PX_PER_PT;
        } else if (isDevicePixelToken(t)) {
          resolved = layout.toDeviceIndependentPixels(n);
        }

        setFloat32(this.style_view, StyleKeys.FONT_SIZE, resolved);
        setInt8(this.style_view, StyleKeys.FONT_SIZE_STATE, 1);
        setInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE, isPercent ? 1 : 0);
        this.commitState(StateKeys.FONT_SIZE);
        break;
      }
      case 'number':
        this.prepareMut();
        setFloat32(this.style_view, StyleKeys.FONT_SIZE, value);
        setInt8(this.style_view, StyleKeys.FONT_SIZE_STATE, 1);
        setInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE, 0);
        this.commitState(StateKeys.FONT_SIZE);
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setFloat32(this.style_view, StyleKeys.FONT_SIZE, finite(value.value));
            setInt8(this.style_view, StyleKeys.FONT_SIZE_STATE, 1);
            setInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE, 0);
            this.commitState(StateKeys.FONT_SIZE);
            break;
          case 'px':
            this.prepareMut();
            setFloat32(this.style_view, StyleKeys.FONT_SIZE, finite(value.value));
            setInt8(this.style_view, StyleKeys.FONT_SIZE_STATE, 1);
            setInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE, 0);
            this.commitState(StateKeys.FONT_SIZE);
            break;
          case '%':
            this.prepareMut();
            setFloat32(this.style_view, StyleKeys.FONT_SIZE, value.value * 100);
            setInt8(this.style_view, StyleKeys.FONT_SIZE_STATE, 1);
            setInt8(this.style_view, StyleKeys.FONT_SIZE_TYPE, 1);
            this.commitState(StateKeys.FONT_SIZE);
            break;
        }
        break;
    }
  }

  get fontStyle() {
    if (!this.style_view) {
      // normal ?
      return 'normal';
    }
    switch (getInt8(this.style_view, StyleKeys.FONT_STYLE_TYPE)) {
      case 0:
        return 'normal';
      case 1:
        return 'italic';
      case 2:
        return 'oblique';
      default:
        return 'normal';
    }
  }

  set fontStyle(value: 'normal' | 'italic' | 'oblique' | `oblique ${number}deg`) {
    if (!this.style_view) {
      return;
    }
    let style = -1;

    switch (value) {
      case 'normal':
        style = 0;
        break;
      case 'italic':
        style = 1;
        break;
      case 'oblique':
        style = 2;
        break;
    }
    if (style !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.FONT_STYLE_TYPE, style);
      setInt8(this.style_view, StyleKeys.FONT_STYLE_STATE, 1);
      this.commitState(StateKeys.FONT_STYLE);
    }
  }

  get fontWeight() {
    if (!this.style_view) {
      // BLACK ?
      return 400;
    }

    return getInt32(this.style_view, StyleKeys.FONT_WEIGHT);
  }

  set fontWeight(value: '100' | '200' | '300' | 'normal' | '400' | '500' | '600' | 'bold' | '700' | '800' | '900' | 'bolder' | 'lighter' | number) {
    if (!this.style_view) {
      return;
    }
    let weight = -1;
    switch (value) {
      case '100':
      case 'lighter':
        weight = 100;
        break;
      case '200':
        weight = 200;
        break;
      case '300':
        weight = 300;
        break;
      case 'normal':
      case '400':
        weight = 400;
        break;
      case '500':
        weight = 500;
        break;
      case '600':
        weight = 600;
        break;
      case '700':
      case 'bold':
      case 'bolder':
        weight = 700;
        break;
      case '800':
        weight = 800;
        break;
      case '900':
        weight = 900;
        break;
      default:
        if (typeof value === 'number' && value >= 100 && value <= 1000) {
          weight = value;
        }
        break;
    }
    if (weight !== -1) {
      this.prepareMut();
      setInt32(this.style_view, StyleKeys.FONT_WEIGHT, weight);
      setInt8(this.style_view, StyleKeys.FONT_WEIGHT_STATE, 1);
      this.commitState(StateKeys.FONT_WEIGHT);
    }
  }

  get color() {
    if (!this.style_view) {
      // BLACK ?
      return 0;
    }

    return getUint32(this.style_view, StyleKeys.FONT_COLOR);
  }

  set color(value: number | string | { argb?: number }) {
    if (!this.style_view) {
      return;
    }
    const normalized = normalizeColorValue(value);
    if (normalized == null) {
      // A reset (a rule that stops matching, leaving :active) unsets the color, which then inherits again.
      if (getInt8(this.style_view, StyleKeys.FONT_COLOR_STATE)) {
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.FONT_COLOR_STATE, 0);
        this.commitState(StateKeys.FONT_COLOR);
      }
      return;
    }
    this.prepareMut();
    setUint32(this.style_view, StyleKeys.FONT_COLOR, normalized);
    setInt8(this.style_view, StyleKeys.FONT_COLOR_STATE, 1);

    this.commitState(StateKeys.FONT_COLOR);
  }

  /** The color a form control's surroundings pass down; not one its own CSS set. */
  inheritColor(value: unknown) {
    this.color = value as never;
    if (this.style_view && getInt8(this.style_view, StyleKeys.FONT_COLOR_STATE)) setInt8(this.style_view, StyleKeys.FONT_COLOR_STATE, 2);
  }

  set 'background-color'(value: number | string | { argb?: number }) {
    this.backgroundColor = value;
  }

  get 'background-color'() {
    return this.backgroundColor;
  }

  get backgroundColor() {
    if (!this.style_view) {
      // BLACK ?
      return 0;
    }
    return getUint32(this.style_view, StyleKeys.BACKGROUND_COLOR);
  }

  set backgroundColor(value: number | string | { argb?: number }) {
    if (!this.style_view) {
      return;
    }
    const normalized = normalizeColorValue(value);
    if (normalized == null) {
      // A reset unsets it: transparent, as background-color doesn't inherit.
      if (getInt8(this.style_view, StyleKeys.BACKGROUND_COLOR_STATE)) {
        this.prepareMut();
        setUint32(this.style_view, StyleKeys.BACKGROUND_COLOR, 0);
        setInt8(this.style_view, StyleKeys.BACKGROUND_COLOR_STATE, 0);
        setInt8(this.style_view, StyleKeys.BACKGROUND_COLOR_TYPE, 0);
        this.commitState(StateKeys.BACKGROUND_COLOR);
      }
      return;
    }
    this.prepareMut();
    setUint32(this.style_view, StyleKeys.BACKGROUND_COLOR, normalized);
    setInt8(this.style_view, StyleKeys.BACKGROUND_COLOR_STATE, 1);
    setInt8(this.style_view, StyleKeys.BACKGROUND_COLOR_TYPE, 0);
    this.commitState(StateKeys.BACKGROUND_COLOR);
  }

  get textWrap() {
    if (!this.style_view) {
      // BLACK ?
      return 0;
    }
    return getUint8(this.style_view, StyleKeys.TEXT_WRAP);
  }

  set textWrap(value: number | 'nowrap' | 'wrap' | 'balance' | 'pretty' | 'stable') {
    if (!this.style_view) {
      return;
    }

    let wrap = -1;

    switch (value) {
      case 'nowrap':
        wrap = 1;
        break;
      case 'wrap':
      case 'pretty':
      case 'stable':
        wrap = 0;
        break;
      case 'balance':
        wrap = 2;
        break;
    }

    if (typeof value === 'number' && value >= 0 && value < 3) {
      wrap = value;
    }

    if (wrap !== -1) {
      this.prepareMut();
      setUint8(this.style_view, StyleKeys.TEXT_WRAP, wrap);
      setInt8(this.style_view, StyleKeys.TEXT_WRAP_STATE, 1);
      this.commitState(StateKeys.TEXT_WRAP);
    }
  }

  get styleView(): DataView {
    return this.style_view;
  }

  get display(): Display {
    const mode = getInt8(this.style_view, StyleKeys.DISPLAY_MODE);
    if (mode === DisplayMode.Inline) return 'inline';
    if (mode === StyleKeys.DISPLAY_MODE_CONTENTS) return 'contents';
    const part = getUint8(this.style_view, StyleKeys.TABLE_PART);
    const display = getInt8(this.style_view, StyleKeys.DISPLAY);
    for (const name in DISPLAYS) {
      const codes = DISPLAYS[name as Display];
      if (codes[0] === display && codes[1] === mode && codes[2] === part) return name as Display;
    }
    return 'none';
  }

  set display(value: Display) {
    if (!Object.prototype.hasOwnProperty.call(DISPLAYS, value)) return;
    const [display, mode, part] = DISPLAYS[value];
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.DISPLAY, display);
    setInt8(this.style_view, StyleKeys.DISPLAY_MODE, mode);
    setUint8(this.style_view, StyleKeys.TABLE_PART, part);
    this.commitState(StateKeys.DISPLAY_AND_MODE);
  }

  /** The columns and rows a table cell takes; no rows at all is every one left in its group. */
  setCellSpan(columns: number, rows: number) {
    const [cols, down] = [Math.min(columns, 254), rows ? Math.min(rows, 254) : 255];
    if (getUint8(this.style_view, StyleKeys.COL_SPAN) === cols && getUint8(this.style_view, StyleKeys.ROW_SPAN) === down) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.COL_SPAN, cols);
    setUint8(this.style_view, StyleKeys.ROW_SPAN, down);
    this.commitState(StateKeys.TABLE_PART);
  }

  /** Centres the cells without a `vertical-align` of their own, as an HTML table does. */
  centerCells() {
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.TABLE_FLAGS, getUint8(this.style_view, StyleKeys.TABLE_FLAGS) | StyleKeys.TABLE_CELLS_MIDDLE);
    this.commitState(StateKeys.TABLE_PART);
  }

  get position() {
    switch (getInt8(this.style_view, StyleKeys.POSITION)) {
      case 0:
        return 'static';
      case 1:
        return 'relative';
      case 2:
        return 'absolute';
      case 3:
        return 'fixed';
      case 4:
        return 'sticky';
    }
  }

  set position(value: 'static' | 'relative' | 'absolute' | 'fixed' | 'sticky') {
    let position = -1;
    switch (value) {
      case 'static':
        position = 0;
        break;
      case 'relative':
        position = 1;
        break;
      case 'absolute':
        position = 2;
        break;
      case 'fixed':
        position = 3;
        break;
      case 'sticky':
        position = 4;
        break;
    }
    if (position != -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.POSITION, position);
      this.commitState(StateKeys.POSITION);
    }
  }

  get flexDirection() {
    switch (getInt8(this.style_view, StyleKeys.FLEX_DIRECTION)) {
      case 0:
        return 'row';
      case 1:
        return 'column';
      case 2:
        return 'row-reverse';
      case 3:
        return 'column-reverse';
    }
  }

  set flexDirection(value: 'column' | 'row' | 'column-reverse' | 'row-reverse') {
    let flex = -1;
    switch (value) {
      case 'row':
        flex = 0;
        break;
      case 'column':
        flex = 1;
        break;
      case 'row-reverse':
        flex = 2;
        break;
      case 'column-reverse':
        flex = 3;
        break;
    }
    if (flex != -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.FLEX_DIRECTION, flex);
      this.commitState(StateKeys.FLEX_DIRECTION);
    }
  }

  get flexWrap() {
    switch (getInt8(this.style_view, StyleKeys.FLEX_WRAP)) {
      case 0:
        return 'nowrap';
      case 1:
        return 'wrap';
      case 2:
        return 'wrap-reverse';
      case 3:
        return 'balance';
      case 4:
        return 'balance-reverse';
    }
  }

  set flexWrap(value: 'nowrap' | 'no-wrap' | 'wrap' | 'wrap-reverse' | 'balance' | 'balance-reverse') {
    let wrap = -1;
    switch (value) {
      case 'nowrap':
      case 'no-wrap':
        wrap = 0;
        break;
      case 'wrap':
        wrap = 1;
        break;
      case 'wrap-reverse':
        wrap = 2;
        break;
      case 'balance':
        wrap = 3;
        break;
      case 'balance-reverse':
        wrap = 4;
        break;
    }
    if (wrap != -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.FLEX_WRAP, wrap);
      this.commitState(StateKeys.FLEX_WRAP);
    }
  }
  // get flex(): string | 'auto' | 'none' | number | 'initial' {
  //     return this.style[StyleKeys.FLEX];
  // }
  // get flexFlow(): string

  private setSizeLimit(value: SizeLimit, typeKey: number, valueKey: number, calcKey: number, property: StyleWriteProperty, stamp: number, state: StateKeys) {
    const text = typeof value === 'string' ? value : typeof value === 'object' && value ? carriedSizeOf(value) : undefined;
    const limit = text === undefined ? logicalTypeValue(value, 'dimension', undefined) : dimensionFromString(text === 'none' ? 'auto' : text, this.emBasisFor(text), true);
    if (!limit) return;
    this.prepareMut();
    setInt8(this.style_view, typeKey, limit.type);
    setFloat32(this.style_view, valueKey, limit.value);
    const length = (limit as EncodedLength).length;
    if (length !== undefined) this.setCalcLength(calcKey, length, property, text);
    this.stampPhysical('size', stamp);
    this.commitState(state);
  }

  get minWidth() {
    const type = getInt8(this.style_view, StyleKeys.MIN_WIDTH_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MIN_WIDTH_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.MIN_WIDTH_CALC_LENGTH) as SizeLimit;
  }
  set minWidth(value: SizeLimit) {
    this.setSizeLimit(value, StyleKeys.MIN_WIDTH_TYPE, StyleKeys.MIN_WIDTH_VALUE, StyleKeys.MIN_WIDTH_CALC_LENGTH, StyleWriteProperty.MinWidth, 0b100, StateKeys.MIN_SIZE);
  }

  get minHeight() {
    const type = getInt8(this.style_view, StyleKeys.MIN_HEIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MIN_HEIGHT_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.MIN_HEIGHT_CALC_LENGTH) as SizeLimit;
  }

  set minHeight(value: SizeLimit) {
    this.setSizeLimit(value, StyleKeys.MIN_HEIGHT_TYPE, StyleKeys.MIN_HEIGHT_VALUE, StyleKeys.MIN_HEIGHT_CALC_LENGTH, StyleWriteProperty.MinHeight, 0b1000, StateKeys.MIN_SIZE);
  }

  get width() {
    const type = getInt8(this.style_view, StyleKeys.WIDTH_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.WIDTH_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.WIDTH_CALC_LENGTH);
  }
  set width(value: DimensionLength) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = dimensionFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.WIDTH_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.WIDTH_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.WIDTH_CALC_LENGTH, dim.length, StyleWriteProperty.Width, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.WIDTH_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.WIDTH_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.WIDTH_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.WIDTH_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.WIDTH_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.WIDTH_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.WIDTH_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.WIDTH_VALUE, value.value);
            break;
          default: {
            // Routed through core (see carriedLength in properties.ts).
            const text = carriedSizeOf(value);
            if (!text) {
              return;
            }
            this.prepareMut();
            const dim = dimensionFromString(text, this.emBasisFor(text), true);
            setInt8(this.style_view, StyleKeys.WIDTH_TYPE, dim.type);
            setFloat32(this.style_view, StyleKeys.WIDTH_VALUE, dim.value);
            if (dim.length !== undefined) this.setCalcLength(StyleKeys.WIDTH_CALC_LENGTH, dim.length, StyleWriteProperty.Width, text);
            break;
          }
        }
        break;
      default:
        return;
    }
    this.stampPhysical('size', 0b1);
    this.commitState(StateKeys.SIZE);
  }

  get height() {
    const type = getInt8(this.style_view, StyleKeys.HEIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.HEIGHT_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.HEIGHT_CALC_LENGTH);
  }
  set height(value: DimensionLength) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = dimensionFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.HEIGHT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.HEIGHT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.HEIGHT_CALC_LENGTH, dim.length, StyleWriteProperty.Height, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.HEIGHT_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.HEIGHT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.HEIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.HEIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.HEIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.HEIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.HEIGHT_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.HEIGHT_VALUE, value.value);
            break;
          default: {
            // Routed through core (see carriedLength in properties.ts).
            const text = carriedSizeOf(value);
            if (!text) {
              return;
            }
            this.prepareMut();
            const dim = dimensionFromString(text, this.emBasisFor(text), true);
            setInt8(this.style_view, StyleKeys.HEIGHT_TYPE, dim.type);
            setFloat32(this.style_view, StyleKeys.HEIGHT_VALUE, dim.value);
            if (dim.length !== undefined) this.setCalcLength(StyleKeys.HEIGHT_CALC_LENGTH, dim.length, StyleWriteProperty.Height, text);
            break;
          }
        }
        break;
      default:
        return;
    }
    this.stampPhysical('size', 0b10);
    this.commitState(StateKeys.SIZE);
  }

  get maxWidth() {
    const type = getInt8(this.style_view, StyleKeys.MAX_WIDTH_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MAX_WIDTH_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.MAX_WIDTH_CALC_LENGTH) as SizeLimit;
  }
  set maxWidth(value: SizeLimit) {
    this.setSizeLimit(value, StyleKeys.MAX_WIDTH_TYPE, StyleKeys.MAX_WIDTH_VALUE, StyleKeys.MAX_WIDTH_CALC_LENGTH, StyleWriteProperty.MaxWidth, 0b10000, StateKeys.MAX_SIZE);
  }

  get maxHeight() {
    const type = getInt8(this.style_view, StyleKeys.MAX_HEIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MAX_HEIGHT_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.MAX_HEIGHT_CALC_LENGTH) as SizeLimit;
  }
  set maxHeight(value: SizeLimit) {
    this.setSizeLimit(value, StyleKeys.MAX_HEIGHT_TYPE, StyleKeys.MAX_HEIGHT_VALUE, StyleKeys.MAX_HEIGHT_CALC_LENGTH, StyleWriteProperty.MaxHeight, 0b100000, StateKeys.MAX_SIZE);
  }

  get borderLeftWidth(): Length {
    const type = getInt8(this.style_view, StyleKeys.BORDER_LEFT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.BORDER_LEFT_VALUE);
    return parseLengthPercentage(type, value);
  }

  set borderLeftWidth(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value));
        setInt8(this.style_view, StyleKeys.BORDER_LEFT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.BORDER_LEFT_VALUE, dim.value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.BORDER_LEFT_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.BORDER_LEFT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_LEFT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_LEFT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_LEFT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.BORDER_LEFT_VALUE, value.value);
            break;
        }
        break;
    }
    this.commitState(StateKeys.BORDER);
  }

  get borderRightWidth(): Length {
    const type = getInt8(this.style_view, StyleKeys.BORDER_RIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.BORDER_RIGHT_VALUE);
    return parseLengthPercentage(type, value);
  }

  set borderRightWidth(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value));
        setInt8(this.style_view, StyleKeys.BORDER_RIGHT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.BORDER_RIGHT_VALUE, dim.value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.BORDER_RIGHT_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.BORDER_RIGHT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_RIGHT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_RIGHT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_RIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.BORDER_RIGHT_VALUE, value.value);
            break;
        }
        break;
    }
    this.commitState(StateKeys.BORDER);
  }

  get borderTopWidth(): Length {
    const type = getInt8(this.style_view, StyleKeys.BORDER_TOP_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.BORDER_TOP_VALUE);
    return parseLengthPercentage(type, value);
  }

  set borderTopWidth(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value));
        setInt8(this.style_view, StyleKeys.BORDER_TOP_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.BORDER_TOP_VALUE, dim.value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.BORDER_TOP_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.BORDER_TOP_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_TOP_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_TOP_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_TOP_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.BORDER_TOP_VALUE, value.value);
            break;
        }
        break;
    }
    this.commitState(StateKeys.BORDER);
  }

  get borderBottomWidth(): Length {
    const type = getInt8(this.style_view, StyleKeys.BORDER_BOTTOM_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.BORDER_BOTTOM_VALUE);
    return parseLengthPercentage(type, value);
  }

  set borderBottomWidth(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value));
        setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.BORDER_BOTTOM_VALUE, dim.value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.BORDER_BOTTOM_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.BORDER_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.BORDER_BOTTOM_VALUE, value.value);
            break;
        }
        break;
    }
    this.commitState(StateKeys.BORDER);
  }

  set inset(value: LengthAuto) {
    if (typeof value === 'string') {
      const sides = expandSidesShorthand(value);
      if (sides) {
        const wasInBatch = this.inBatch;
        this.inBatch = true;
        this.top = sides[0] as never;
        this.right = sides[1] as never;
        this.bottom = sides[2] as never;
        this.left = sides[3] as never;
        this.inBatch = wasInBatch;
        this.stampPhysical('inset', 0b1111);
        this.commitState(StateKeys.INSET);
        return;
      }
    }

    var type;
    var insetValue;
    let calcLength: number | undefined;

    switch (typeof value) {
      case 'string': {
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        type = dim.type;
        insetValue = dim.value;
        calcLength = dim.length;
        break;
      }
      case 'number':
        type = 1;
        insetValue = layout.toDevicePixels(value);
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            type = 1;
            insetValue = layout.toDevicePixels(value.value);
            break;
          case 'px':
            type = 1;
            insetValue = layout.toDevicePixels(value.value);
            break;
          case '%':
            type = 2;
            insetValue = value.value;
            break;
        }
        break;
    }

    if (type !== undefined && insetValue !== undefined) {
      this.prepareMut();
      i8Buffer.fill(type);

      this.u8View.set(i8Buffer, StyleKeys.INSET_LEFT_TYPE);

      f32View.fill(insetValue);

      this.u8View.set(f32Buffer, StyleKeys.INSET_LEFT_VALUE);

      if (calcLength !== undefined) {
        f32View.fill(calcLength);
        this.u8View.set(f32Buffer, StyleKeys.INSET_LEFT_CALC_LENGTH);
      }

      this.stampPhysical('inset', 0b1111);

      this.commitState(StateKeys.INSET);
    }
  }

  get left(): LengthAuto {
    const type = getInt8(this.style_view, StyleKeys.INSET_LEFT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.INSET_LEFT_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.INSET_LEFT_CALC_LENGTH);
  }

  set left(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.INSET_LEFT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.INSET_LEFT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.INSET_LEFT_CALC_LENGTH, dim.length, StyleWriteProperty.Left, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.INSET_LEFT_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.INSET_LEFT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_LEFT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_LEFT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_LEFT_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.INSET_LEFT_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('inset', 0b1000);
    this.commitState(StateKeys.INSET);
  }

  get right(): LengthAuto {
    const type = getInt8(this.style_view, StyleKeys.INSET_RIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.INSET_RIGHT_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.INSET_RIGHT_CALC_LENGTH);
  }

  set right(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.INSET_RIGHT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.INSET_RIGHT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.INSET_RIGHT_CALC_LENGTH, dim.length, StyleWriteProperty.Right, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.INSET_RIGHT_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.INSET_RIGHT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_RIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_RIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_RIGHT_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.INSET_RIGHT_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('inset', 0b10);
    this.commitState(StateKeys.INSET);
  }

  get top(): LengthAuto {
    const type = getInt8(this.style_view, StyleKeys.INSET_TOP_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.INSET_TOP_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.INSET_TOP_CALC_LENGTH);
  }

  set top(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.INSET_TOP_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.INSET_TOP_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.INSET_TOP_CALC_LENGTH, dim.length, StyleWriteProperty.Top, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.INSET_TOP_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.INSET_TOP_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_TOP_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_TOP_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_TOP_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.INSET_TOP_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('inset', 0b1);
    this.commitState(StateKeys.INSET);
  }

  get bottom(): LengthAuto {
    const type = getInt8(this.style_view, StyleKeys.INSET_BOTTOM_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.INSET_BOTTOM_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.INSET_BOTTOM_CALC_LENGTH);
  }

  set bottom(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.INSET_BOTTOM_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.INSET_BOTTOM_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.INSET_BOTTOM_CALC_LENGTH, dim.length, StyleWriteProperty.Bottom, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.INSET_BOTTOM_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.INSET_BOTTOM_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_BOTTOM_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_BOTTOM_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.INSET_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.INSET_BOTTOM_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.INSET_BOTTOM_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('inset', 0b100);
    this.commitState(StateKeys.INSET);
  }

  set margin(value: LengthAuto) {
    if (typeof value === 'string') {
      const sides = expandSidesShorthand(value);
      if (sides) {
        const wasInBatch = this.inBatch;
        this.inBatch = true;
        this.marginTop = sides[0] as never;
        this.marginRight = sides[1] as never;
        this.marginBottom = sides[2] as never;
        this.marginLeft = sides[3] as never;
        this.inBatch = wasInBatch;
        this.stampPhysical('margin', 0b1111);
        this.commitState(StateKeys.MARGIN);
        return;
      }
    }

    var type;
    var marginValue;
    let calcLength: number | undefined;

    switch (typeof value) {
      case 'string': {
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        type = dim.type;
        marginValue = dim.value;
        calcLength = dim.length;
        break;
      }
      case 'number':
        type = 1;
        marginValue = layout.toDevicePixels(value);
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            type = 1;
            marginValue = layout.toDevicePixels(value.value);
            break;
          case 'px':
            type = 1;
            marginValue = layout.toDevicePixels(value.value);
            break;
          case '%':
            type = 2;
            marginValue = value.value;
            break;
        }
        break;
    }

    if (type !== undefined && marginValue !== undefined) {
      this.prepareMut();
      i8Buffer.fill(type);

      this.u8View.set(i8Buffer, StyleKeys.MARGIN_LEFT_TYPE);

      f32View.fill(marginValue);

      this.u8View.set(f32Buffer, StyleKeys.MARGIN_LEFT_VALUE);

      if (calcLength !== undefined) {
        f32View.fill(calcLength);
        this.u8View.set(f32Buffer, StyleKeys.MARGIN_LEFT_CALC_LENGTH);
      }

      this.stampPhysical('margin', 0b1111);

      this.commitState(StateKeys.MARGIN);
    }
  }

  get marginLeft() {
    const type = getInt8(this.style_view, StyleKeys.MARGIN_LEFT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MARGIN_LEFT_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.MARGIN_LEFT_CALC_LENGTH);
  }

  set marginLeft(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.MARGIN_LEFT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.MARGIN_LEFT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.MARGIN_LEFT_CALC_LENGTH, dim.length, StyleWriteProperty.MarginLeft, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.MARGIN_LEFT_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.MARGIN_LEFT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_LEFT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_LEFT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_LEFT_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.MARGIN_LEFT_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('margin', 0b1000);
    this.commitState(StateKeys.MARGIN);
  }

  get marginRight() {
    const type = getInt8(this.style_view, StyleKeys.MARGIN_RIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MARGIN_RIGHT_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.MARGIN_RIGHT_CALC_LENGTH);
  }

  set marginRight(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.MARGIN_RIGHT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.MARGIN_RIGHT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.MARGIN_RIGHT_CALC_LENGTH, dim.length, StyleWriteProperty.MarginRight, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.MARGIN_RIGHT_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.MARGIN_RIGHT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_RIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_RIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_RIGHT_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.MARGIN_RIGHT_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('margin', 0b10);
    this.commitState(StateKeys.MARGIN);
  }

  get marginTop() {
    const type = getInt8(this.style_view, StyleKeys.MARGIN_TOP_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MARGIN_TOP_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.MARGIN_TOP_CALC_LENGTH);
  }

  set marginTop(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.MARGIN_TOP_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.MARGIN_TOP_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.MARGIN_TOP_CALC_LENGTH, dim.length, StyleWriteProperty.MarginTop, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.MARGIN_TOP_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.MARGIN_TOP_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_TOP_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_TOP_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_TOP_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.MARGIN_TOP_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('margin', 0b1);
    this.commitState(StateKeys.MARGIN);
  }

  get marginBottom() {
    const type = getInt8(this.style_view, StyleKeys.MARGIN_BOTTOM_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.MARGIN_BOTTOM_VALUE);
    return parseLengthPercentageAuto(type, value, this.style_view, StyleKeys.MARGIN_BOTTOM_CALC_LENGTH);
  }
  set marginBottom(value: LengthAuto) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageAutoFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.MARGIN_BOTTOM_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.MARGIN_BOTTOM_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.MARGIN_BOTTOM_CALC_LENGTH, dim.length, StyleWriteProperty.MarginBottom, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.MARGIN_BOTTOM_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.MARGIN_BOTTOM_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_BOTTOM_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_BOTTOM_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.MARGIN_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.MARGIN_BOTTOM_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.MARGIN_BOTTOM_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('margin', 0b100);
    this.commitState(StateKeys.MARGIN);
  }

  set padding(value: Length) {
    if (typeof value === 'string') {
      const sides = expandSidesShorthand(value);
      if (sides) {
        const wasInBatch = this.inBatch;
        this.inBatch = true;
        this.paddingTop = sides[0] as never;
        this.paddingRight = sides[1] as never;
        this.paddingBottom = sides[2] as never;
        this.paddingLeft = sides[3] as never;
        this.inBatch = wasInBatch;
        this.stampPhysical('padding', 0b1111);
        this.commitState(StateKeys.PADDING);
        return;
      }
    }

    const wasInBatch = this.inBatch;
    this.inBatch = true;
    this.paddingBottom = this.paddingLeft = this.paddingRight = this.paddingTop = value;
    this.inBatch = wasInBatch;
    this.stampPhysical('padding', 0b1111);
    this.commitState(StateKeys.PADDING);
  }

  get paddingLeft() {
    const type = getInt8(this.style_view, StyleKeys.PADDING_LEFT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.PADDING_LEFT_VALUE);
    return parseLengthPercentage(type, value, this.style_view, StyleKeys.PADDING_LEFT_CALC_LENGTH);
  }

  set paddingLeft(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.PADDING_LEFT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.PADDING_LEFT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.PADDING_LEFT_CALC_LENGTH, dim.length, StyleWriteProperty.PaddingLeft, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.PADDING_LEFT_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.PADDING_LEFT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_LEFT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_LEFT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_LEFT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_LEFT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.PADDING_LEFT_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('padding', 0b1000);
    this.commitState(StateKeys.PADDING);
  }

  get paddingRight() {
    const type = getInt8(this.style_view, StyleKeys.PADDING_RIGHT_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.PADDING_RIGHT_VALUE);
    return parseLengthPercentage(type, value, this.style_view, StyleKeys.PADDING_RIGHT_CALC_LENGTH);
  }
  set paddingRight(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.PADDING_RIGHT_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.PADDING_RIGHT_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.PADDING_RIGHT_CALC_LENGTH, dim.length, StyleWriteProperty.PaddingRight, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.PADDING_RIGHT_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.PADDING_RIGHT_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_RIGHT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_RIGHT_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_RIGHT_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_RIGHT_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.PADDING_RIGHT_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('padding', 0b10);
    this.commitState(StateKeys.PADDING);
  }

  get paddingTop() {
    const type = getInt8(this.style_view, StyleKeys.PADDING_TOP_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.PADDING_TOP_VALUE);
    return parseLengthPercentage(type, value, this.style_view, StyleKeys.PADDING_TOP_CALC_LENGTH);
  }

  set paddingTop(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.PADDING_TOP_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.PADDING_TOP_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.PADDING_TOP_CALC_LENGTH, dim.length, StyleWriteProperty.PaddingTop, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.PADDING_TOP_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.PADDING_TOP_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_TOP_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_TOP_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_TOP_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_TOP_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.PADDING_TOP_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('padding', 0b1);
    this.commitState(StateKeys.PADDING);
  }

  get paddingBottom() {
    const type = getInt8(this.style_view, StyleKeys.PADDING_BOTTOM_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.PADDING_BOTTOM_VALUE);
    return parseLengthPercentage(type, value, this.style_view, StyleKeys.PADDING_BOTTOM_CALC_LENGTH);
  }
  set paddingBottom(value: Length) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = lengthPercentageFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.PADDING_BOTTOM_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.PADDING_BOTTOM_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.PADDING_BOTTOM_CALC_LENGTH, dim.length, StyleWriteProperty.PaddingBottom, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.PADDING_BOTTOM_TYPE, 0);
        setFloat32(this.style_view, StyleKeys.PADDING_BOTTOM_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_BOTTOM_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_BOTTOM_TYPE, 0);
            setFloat32(this.style_view, StyleKeys.PADDING_BOTTOM_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.PADDING_BOTTOM_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.PADDING_BOTTOM_VALUE, value.value);
            break;
        }
        break;
    }
    this.stampPhysical('padding', 0b100);
    this.commitState(StateKeys.PADDING);
  }

  // CSS logical properties: see StyleKeys.LOGICAL_SEQ.

  /** The next write stamp; at the counter's end every stamp is renumbered by rank, keeping their order. */
  private nextLogicalStamp(): number {
    const view = this.style_view;
    let seq = getUint8(view, StyleKeys.LOGICAL_SEQ);
    if (seq === 255) {
      stampUsed.fill(0);
      for (const [order, length] of LOGICAL_STAMPS) {
        for (let i = 0; i < length; i++) stampUsed[getUint8(view, order + i)] = 1;
      }
      let next = 0;
      for (let stamp = 1; stamp < 256; stamp++) stampRank[stamp] = stampUsed[stamp] ? ++next : 0;
      for (const [order, length] of LOGICAL_STAMPS) {
        for (let i = 0; i < length; i++) setUint8(view, order + i, stampRank[getUint8(view, order + i)]);
      }
      seq = next;
    }
    setUint8(view, StyleKeys.LOGICAL_SEQ, seq + 1);
    return seq + 1;
  }

  /** Stamps the physical slots in `mask` as written now, so they win over older logical values. Free while the group has none. */
  private stampPhysical(group: LogicalGroupName, mask: number) {
    const { order, half } = LOGICAL_GROUPS[group];
    const view = this.style_view;
    // No logical side set: all of the group's stamp bytes are 0.
    const at = order + half;
    if (view.getUint32(at, true) === 0 && (half === 4 || view.getUint16(at + 4, true) === 0)) return;
    const stamp = this.nextLogicalStamp();
    for (let i = 0; i < half; i++) {
      if (mask & (1 << i)) setUint8(view, order + i, stamp);
    }
  }

  /**
   * Sets a logical side (margin, padding, inset: 0 block-start, 1 inline-end, 2 block-end,
   * 3 inline-start; size: see LOGICAL_GROUPS). null or undefined removes it, so the physical
   * value applies again.
   */
  setLogical(group: LogicalGroupName, slot: number, value: unknown) {
    const entry = LOGICAL_GROUPS[group];
    const parsed = value == null || value === '' ? undefined : logicalTypeValue(value, entry.kind(slot), this.emBasisFor(value));
    if (value != null && value !== '' && !parsed) return;
    this.prepareMut();
    const view = this.style_view;
    if (parsed) {
      setUint8(view, entry.order + entry.half + slot, this.nextLogicalStamp());
      setInt8(view, entry.types + slot, parsed.type);
      setFloat32(view, entry.values + slot * 4, parsed.value);
    } else {
      setUint8(view, entry.order + entry.half + slot, 0);
    }
    this.commitState(entry.state(slot));
  }

  /** A logical margin side in `em` of the element's own font size, resolved at layout: the UA margins of block text. */
  setLogicalMarginEm(slot: number, em: number) {
    const entry = LOGICAL_GROUPS.margin;
    this.prepareMut();
    const view = this.style_view;
    setUint8(view, entry.order + entry.half + slot, this.nextLogicalStamp());
    setInt8(view, entry.types + slot, MARGIN_EM_TYPE);
    setFloat32(view, entry.values + slot * 4, layout.toDevicePixels(em));
    this.commitState(entry.state(slot));
  }

  get gridGap() {
    return this.gap;
  }

  set gridGap(value: string) {
    this.gap = value;
  }

  get gap() {
    if (CoreLength.equals(this.rowGap as never, this.columnGap as never)) {
      return `${CoreLength.convertToString(this.rowGap as never)}`;
    }
    return `${CoreLength.convertToString(this.rowGap as never)} ${CoreLength.convertToString(this.columnGap as never)}`;
  }

  set gap(value: string) {
    if (typeof value === 'string') {
      const [row, column = row] = value.split(/\s+/).filter((item) => item.length !== 0);
      if (row === undefined) {
        return;
      }
      const parse = (text: string) => (text === 'normal' ? text : CoreLength.parse(text)) as Length;
      this.rowGap = parse(row);
      this.columnGap = parse(column);
    }
  }

  get rowGap(): Length {
    const type = getInt8(this.style_view, StyleKeys.GAP_ROW_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.GAP_ROW_VALUE) + 0;
    return parseLengthPercentage(type, value, this.style_view, StyleKeys.GAP_ROW_CALC_LENGTH);
  }

  set rowGap(value: Length | 'normal') {
    this.setGap(StyleKeys.GAP_ROW_TYPE, StyleKeys.GAP_ROW_VALUE, StyleKeys.GAP_ROW_CALC_LENGTH, StyleWriteProperty.RowGap, value);
  }

  get columnGap(): Length {
    const type = getInt8(this.style_view, StyleKeys.GAP_COLUMN_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.GAP_COLUMN_VALUE) + 0;
    return parseLengthPercentage(type, value, this.style_view, StyleKeys.GAP_COLUMN_CALC_LENGTH);
  }

  set columnGap(value: Length | 'normal') {
    this.setGap(StyleKeys.GAP_COLUMN_TYPE, StyleKeys.GAP_COLUMN_VALUE, StyleKeys.GAP_COLUMN_CALC_LENGTH, StyleWriteProperty.ColumnGap, value);
  }

  private setGap(typeKey: StyleKeys, valueKey: StyleKeys, calcKey: StyleKeys, property: StyleWriteProperty, value: Length | 'normal') {
    // 0 is `normal`, which a subgrid takes from its parent; a gap of zero is stored as -0.
    const write = (type: number, amount: number) => {
      this.prepareMut();
      setInt8(this.style_view, typeKey, type);
      setFloat32(this.style_view, valueKey, amount === 0 ? -0 : amount);
    };
    switch (typeof value) {
      case 'string': {
        if (value.trim() === 'normal') {
          this.prepareMut();
          setInt8(this.style_view, typeKey, 0);
          setFloat32(this.style_view, valueKey, 0);
          break;
        }
        const dim = lengthPercentageFromString(value, this.emBasisFor(value), true);
        write(dim.type, dim.value);
        if (dim.length !== undefined) this.setCalcLength(calcKey, dim.length, property, value);
        break;
      }
      case 'number':
        write(0, layout.toDevicePixels(value));
        break;
      case 'object':
        if (value.unit === '%') {
          write(1, value.value);
        } else if (value.unit === 'dip' || value.unit === 'px') {
          write(0, layout.toDevicePixels(value.value));
        }
        break;
    }
    this.commitState(StateKeys.GAP);
  }

  get aspectRatio(): number {
    return getFloat32(this.style_view, StyleKeys.ASPECT_RATIO);
  }

  set aspectRatio(value: number | string) {
    // A string arrives from a stylesheet, an inline style or a JSX prop; all
    // three go through the same parser so `2 / 3` means what it does on the web.
    const ratio = typeof value === 'number' ? value : parseAspectRatio(value);
    const current = getFloat32(this.style_view, StyleKeys.ASPECT_RATIO);
    // NaN is "no ratio" and never equals itself, so compare that case by hand
    // or every re-assignment would rewrite the buffer and re-dirty the node.
    if (current === ratio || (Number.isNaN(current) && Number.isNaN(ratio))) return;
    this.prepareMut();
    setFloat32(this.style_view, StyleKeys.ASPECT_RATIO, ratio);
    this.commitState(StateKeys.ASPECT_RATIO);
  }

  get flexBasis(): DimensionLength {
    const type = getInt8(this.style_view, StyleKeys.FLEX_BASIS_TYPE);
    const value = getFloat32(this.style_view, StyleKeys.FLEX_BASIS_VALUE);
    return parseDimension(type, value, this.style_view, StyleKeys.FLEX_BASIS_CALC_LENGTH);
  }

  set flexBasis(value: DimensionLength) {
    switch (typeof value) {
      case 'string': {
        this.prepareMut();
        const dim = dimensionFromString(value, this.emBasisFor(value), true);
        setInt8(this.style_view, StyleKeys.FLEX_BASIS_TYPE, dim.type);
        setFloat32(this.style_view, StyleKeys.FLEX_BASIS_VALUE, dim.value);
        if (dim.length !== undefined) this.setCalcLength(StyleKeys.FLEX_BASIS_CALC_LENGTH, dim.length, StyleWriteProperty.FlexBasis, value);
        break;
      }
      case 'number':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.FLEX_BASIS_TYPE, 1);
        setFloat32(this.style_view, StyleKeys.FLEX_BASIS_VALUE, layout.toDevicePixels(value));
        break;
      case 'object':
        switch (value.unit) {
          case 'dip':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.FLEX_BASIS_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.FLEX_BASIS_VALUE, layout.toDevicePixels(value.value));
            break;
          case 'px':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.FLEX_BASIS_TYPE, 1);
            setFloat32(this.style_view, StyleKeys.FLEX_BASIS_VALUE, layout.toDevicePixels(value.value));
            break;
          case '%':
            this.prepareMut();
            setInt8(this.style_view, StyleKeys.FLEX_BASIS_TYPE, 2);
            setFloat32(this.style_view, StyleKeys.FLEX_BASIS_VALUE, value.value);
            break;
        }
        break;
    }
    this.commitState(StateKeys.FLEX_BASIS);
  }
  get alignItems() {
    switch (getInt8(this.style_view, StyleKeys.ALIGN_ITEMS)) {
      case AlignItems.Normal:
        return 'normal';
      case AlignItems.Start:
        return 'start';
      case AlignItems.End:
        return 'end';
      case AlignItems.FlexStart:
        return 'flex-start';
      case AlignItems.FlexEnd:
        return 'flex-end';
      case AlignItems.Center:
        return 'center';
      case AlignItems.Baseline:
        return 'baseline';
      case AlignItems.Stretch:
        return 'stretch';
    }
  }

  set alignItems(value: 'normal' | 'start' | 'end' | 'flex-start' | 'flex-end' | 'center' | 'baseline' | 'stretch') {
    let align = -1;
    switch (value) {
      case 'normal':
        align = AlignItems.Normal;
        break;
      case 'start':
        align = AlignItems.Start;
        break;
      case 'end':
        align = AlignItems.End;
        break;
      case 'flex-start':
        align = AlignItems.FlexStart;
        break;
      case 'flex-end':
        align = AlignItems.FlexEnd;
        break;
      case 'center':
        align = AlignItems.Center;
        break;
      case 'baseline':
        align = AlignItems.Baseline;
        break;
      case 'stretch':
        align = AlignItems.Stretch;
        break;
    }
    if (align !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.ALIGN_ITEMS, align);
      this.commitState(StateKeys.ALIGN_ITEMS);
    }
  }

  get alignSelf() {
    switch (getInt8(this.style_view, StyleKeys.ALIGN_SELF)) {
      case AlignSelf.Normal:
        return 'normal';
      case AlignSelf.Start:
        return 'start';
      case AlignSelf.End:
        return 'end';
      case AlignSelf.Center:
        return 'center';
      case AlignSelf.Baseline:
        return 'baseline';
      case AlignSelf.Stretch:
        return 'stretch';
      case AlignSelf.FlexStart:
        return 'flex-start';
      case AlignSelf.FlexEnd:
        return 'flex-end';
    }
  }

  set alignSelf(value: 'normal' | 'start' | 'end' | 'center' | 'baseline' | 'stretch' | 'flex-start' | 'flex-end') {
    let align = -2;
    switch (value) {
      case 'normal':
        align = AlignSelf.Normal;
        break;
      case 'start':
        align = AlignSelf.Start;
        break;
      case 'end':
        align = AlignSelf.End;
        break;
      case 'center':
        align = AlignSelf.Center;
        break;
      case 'baseline':
        align = AlignSelf.Baseline;
        break;
      case 'stretch':
        align = AlignSelf.Stretch;
        break;
      case 'flex-start':
        align = AlignSelf.FlexStart;
        break;
      case 'flex-end':
        align = AlignSelf.FlexEnd;
        break;
    }
    if (align !== -2) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.ALIGN_SELF, align);
      this.commitState(StateKeys.ALIGN_SELF);
    }
  }

  get alignContent() {
    switch (getInt8(this.style_view, StyleKeys.ALIGN_CONTENT)) {
      case AlignContent.Normal:
        return 'normal';
      case AlignContent.SpaceAround:
        return 'space-around';
      case AlignContent.SpaceBetween:
        return 'space-between';
      case AlignContent.SpaceEvenly:
        return 'space-evenly';
      case AlignContent.Center:
        return 'center';
      case AlignContent.End:
        return 'end';
      case AlignContent.Start:
        return 'start';
      case AlignContent.Stretch:
        return 'stretch';
      case AlignContent.FlexStart:
        return 'flex-start';
      case AlignContent.FlexEnd:
        return 'flex-end';
    }
  }

  // 'flex-start'/'flex-end' were missing from this switch entirely
  set alignContent(value: 'normal' | 'space-around' | 'space-between' | 'space-evenly' | 'center' | 'end' | 'start' | 'stretch' | 'flex-start' | 'flex-end') {
    let align = -1;
    switch (value) {
      case 'normal':
        align = AlignContent.Normal;
        break;
      case 'space-around':
        align = AlignContent.SpaceAround;
        break;
      case 'space-between':
        align = AlignContent.SpaceBetween;
        break;
      case 'space-evenly':
        align = AlignContent.SpaceEvenly;
        break;
      case 'center':
        align = AlignContent.Center;
        break;
      case 'end':
        align = AlignContent.End;
        break;
      case 'start':
        align = AlignContent.Start;
        break;
      case 'stretch':
        align = AlignContent.Stretch;
        break;
      case 'flex-start':
        align = AlignContent.FlexStart;
        break;
      case 'flex-end':
        align = AlignContent.FlexEnd;
        break;
    }
    if (align !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.ALIGN_CONTENT, align);
      this.commitState(StateKeys.ALIGN_CONTENT);
    }
  }

  get justifyItems() {
    switch (getInt8(this.style_view, StyleKeys.JUSTIFY_ITEMS)) {
      case JustifyItems.Normal:
        return 'normal';
      case JustifyItems.Start:
        return 'start';
      case JustifyItems.End:
        return 'end';
      case JustifyItems.Center:
        return 'center';
      case JustifyItems.Baseline:
        return 'baseline';
      case JustifyItems.Stretch:
        return 'stretch';
      case JustifyItems.FlexStart:
        return 'flex-start';
      case JustifyItems.FlexEnd:
        return 'flex-end';
    }
  }
  set justifyItems(value: 'normal' | 'start' | 'end' | 'center' | 'baseline' | 'stretch' | 'flex-start' | 'flex-end') {
    let v = -1;
    switch (value) {
      case 'normal':
        v = JustifyItems.Normal;
        break;
      case 'start':
        v = JustifyItems.Start;
        break;
      case 'end':
        v = JustifyItems.End;
        break;
      case 'center':
        v = JustifyItems.Center;
        break;
      case 'baseline':
        v = JustifyItems.Baseline;
        break;
      case 'stretch':
        v = JustifyItems.Stretch;
        break;
      case 'flex-start':
        v = JustifyItems.FlexStart;
        break;
      case 'flex-end':
        v = JustifyItems.FlexEnd;
        break;
    }
    if (v !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.JUSTIFY_ITEMS, v);
      this.commitState(StateKeys.JUSTIFY_ITEMS);
    }
  }

  get justifySelf() {
    switch (getInt8(this.style_view, StyleKeys.JUSTIFY_SELF)) {
      case JustifySelf.Normal:
        return 'normal';
      case JustifySelf.Start:
        return 'start';
      case JustifySelf.End:
        return 'end';
      case JustifySelf.Center:
        return 'center';
      case JustifySelf.Baseline:
        return 'baseline';
      case JustifySelf.Stretch:
        return 'stretch';
      case JustifySelf.FlexStart:
        return 'flex-start';
      case JustifySelf.FlexEnd:
        return 'flex-end';
    }
  }

  set justifySelf(value: 'normal' | 'start' | 'end' | 'center' | 'baseline' | 'stretch' | 'flex-start' | 'flex-end') {
    let v = -1;
    switch (value) {
      case 'normal':
        v = JustifySelf.Normal;
        break;
      case 'start':
        v = JustifySelf.Start;
        break;
      case 'end':
        v = JustifySelf.End;
        break;
      case 'center':
        v = JustifySelf.Center;
        break;
      case 'baseline':
        v = JustifySelf.Baseline;
        break;
      case 'stretch':
        v = JustifySelf.Stretch;
        break;
      case 'flex-start':
        v = JustifySelf.FlexStart;
        break;
      case 'flex-end':
        v = JustifySelf.FlexEnd;
        break;
    }
    if (v !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.JUSTIFY_SELF, v);
      this.commitState(StateKeys.JUSTIFY_SELF);
    }
  }

  get justifyContent() {
    switch (getInt8(this.style_view, StyleKeys.JUSTIFY_CONTENT)) {
      case JustifyContent.Normal:
        return 'normal';
      case JustifyContent.Start:
        return 'start';
      case JustifyContent.End:
        return 'end';
      case JustifyContent.Center:
        return 'center';
      case JustifyContent.Stretch:
        return 'stretch';
      case JustifyContent.SpaceBetween:
        return 'space-between';
      case JustifyContent.SpaceAround:
        return 'space-around';
      case JustifyContent.SpaceEvenly:
        return 'space-evenly';
      case JustifyContent.FlexStart:
        return 'flex-start';
      case JustifyContent.FlexEnd:
        return 'flex-end';
    }
  }

  set justifyContent(value: 'normal' | 'start' | 'end' | 'center' | 'stretch' | 'space-between' | 'space-around' | 'space-evenly' | 'flex-start' | 'flex-end') {
    let v = -1;
    switch (value) {
      case 'normal':
        v = JustifyContent.Normal;
        break;
      case 'space-around':
        v = JustifyContent.SpaceAround;
        break;
      case 'space-between':
        v = JustifyContent.SpaceBetween;
        break;
      case 'space-evenly':
        v = JustifyContent.SpaceEvenly;
        break;
      case 'center':
        v = JustifyContent.Center;
        break;
      case 'end':
        v = JustifyContent.End;
        break;
      case 'start':
        v = JustifyContent.Start;
        break;
      case 'stretch':
        v = JustifyContent.Stretch;
        break;
      case 'flex-start':
        v = JustifyContent.FlexStart;
        break;
      case 'flex-end':
        v = JustifyContent.FlexEnd;
        break;
    }
    if (v !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.JUSTIFY_CONTENT, v);
      this.commitState(StateKeys.JUSTIFY_CONTENT);
    }
  }
  get gridAutoRows() {
    if (!this.nativeView) {
      return '';
    }

    if (__ANDROID__) {
      return nodeHelper().getGridAutoRows(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridAutoRows;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridAutoRowsCss ?? '') : '';
  }

  set gridAutoRows(value: string) {
    if (!this.nativeView) {
      return;
    }
    // A bare number can't marshal over JNI into the native String setter.
    value = value == null ? '' : String(value);
    value = resolveGridTrackUnits(value, this.emBasisFor(value));
    if (__ANDROID__) {
      nodeHelper().setGridAutoRows(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridAutoRows = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridAutoRows', value);
    }
  }

  get gridAutoColumns() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridAutoColumns(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridAutoColumns;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridAutoColumnsCss ?? '') : '';
  }

  set gridAutoColumns(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    value = resolveGridTrackUnits(value, this.emBasisFor(value));
    if (__ANDROID__) {
      nodeHelper().setGridAutoColumns(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridAutoColumns = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridAutoColumns', value);
    }
  }

  get gridAutoFlow(): GridAutoFlow {
    switch (getInt8(this.style_view, StyleKeys.GRID_AUTO_FLOW)) {
      case 0:
        return 'row';
      case 1:
        return 'column';
      case 2:
        return 'row dense';
      case 3:
        return 'column dense';
    }
  }

  set gridAutoFlow(value: GridAutoFlow) {
    const v = gridAutoFlowFromString(value);
    if (v !== undefined) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.GRID_AUTO_FLOW, v);
      this.commitState(StateKeys.GRID_AUTO_FLOW);
    }
  }

  get gridLanesDirection(): GridLanesDirection {
    switch (getInt8(this.style_view, StyleKeys.GRID_LANES_DIRECTION)) {
      case 1:
        return 'row';
      case 2:
        return 'column';
      default:
        return 'normal';
    }
  }

  set gridLanesDirection(value: GridLanesDirection) {
    const v = value === 'normal' ? 0 : value === 'row' ? 1 : value === 'column' ? 2 : -1;
    if (v === -1) return;
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.GRID_LANES_DIRECTION, v);
    this.commitState(StateKeys.GRID_LANES_DIRECTION);
  }

  set 'grid-lanes-direction'(value: GridLanesDirection) {
    this.gridLanesDirection = value;
  }

  get 'grid-lanes-direction'() {
    return this.gridLanesDirection;
  }

  /** `normal` (1em), `infinite`, a length or a percentage. */
  get fitTolerance(): string {
    if (!this.style_view) return 'normal';
    const value = getFloat32(this.style_view, StyleKeys.FIT_TOLERANCE_VALUE);
    switch (getInt8(this.style_view, StyleKeys.FIT_TOLERANCE_TYPE)) {
      case 1:
        return `${layout.toDeviceIndependentPixels(value)}px`;
      case 2:
        return `${value * 100}%`;
      case 3:
        return 'infinite';
      default:
        return 'normal';
    }
  }

  set fitTolerance(value: string | number) {
    this.applyStyleWrite('fit-tolerance', StyleWriteProperty.FitTolerance, value);
  }

  set 'fit-tolerance'(value: string | number) {
    this.fitTolerance = value;
  }

  get 'fit-tolerance'() {
    return this.fitTolerance;
  }

  get gridRowGap() {
    return this.rowGap;
  }

  set gridRowGap(value: Length) {
    this.rowGap = value;
  }

  get gridColumnGap() {
    return this.columnGap;
  }

  set gridColumnGap(value: Length) {
    this.columnGap = value;
  }

  set gridColumn(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridColumn(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridColumn = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridColumn', value);
    }
  }

  get gridColumn() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridColumn(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridColumn;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridColumnCss ?? '') : '';
  }

  get gridColumnStart(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridColumnStart(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridColumnStart;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridColumnStartCss ?? '') : '';
  }

  set gridColumnStart(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridColumnStart(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridColumnStart = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridColumnStart', value);
    }
  }

  get gridColumnEnd(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridColumnEnd(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridColumnEnd;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridColumnEndCss ?? '') : '';
  }

  set gridColumnEnd(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridColumnEnd(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridColumnEnd = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridColumnEnd', value);
    }
  }

  set gridRow(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridRow(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridRow = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridRow', value);
    }
  }

  get gridRow(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridRow(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridRow;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridRowCss ?? '') : '';
  }

  get gridRowStart(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridRowStart(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridRowStart;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridRowStartCss ?? '') : '';
  }

  set gridRowStart(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridRowStart(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridRowStart = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridRowStart', value);
    }
  }

  get gridRowEnd(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridRowEnd(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridRowEnd;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridRowEndCss ?? '') : '';
  }

  set gridRowEnd(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridRowEnd(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridRowEnd = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridRowEnd', value);
    }
  }

  set gridArea(value: string) {
    if (!this.nativeView) {
      return;
    }
    // See gridAutoRows above.
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridArea(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridArea = value;
    }

    if ((__ANDROID__ || __APPLE__) && !this.view[isMasonView_]) {
      // A foreign leaf needs the native sync to flush and invalidate layout.
      // The grid string lives outside the buffer, so byte equality cannot skip it.
      this._turnSnapshot = false;
      this.setOrAppendState(StateKeys.NONE);
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridArea', value);
    }
  }

  get gridArea() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridArea(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridArea;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridAreaCss ?? '') : '';
  }

  set gridTemplateRows(value: string) {
    if (!this.nativeView) {
      return;
    }
    // null clears the template; also guards against a bare number (see gridAutoRows above).
    value = value == null ? '' : String(value);
    value = resolveGridTrackUnits(value, this.emBasisFor(value));
    if (__ANDROID__) {
      nodeHelper().setGridTemplateRows(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridTemplateRows = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridTemplateRows', value);
    }
  }

  get gridTemplateRows() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridTemplateRows(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridTemplateRows;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridTemplateRowsCss ?? '') : '';
  }

  get gridTemplateColumns() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridTemplateColumns(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridTemplateColumns;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridTemplateColumnsCss ?? '') : '';
  }

  set gridTemplateColumns(value: string) {
    if (!this.nativeView) {
      return;
    }
    // null clears the template; also guards against a bare number (see gridAutoRows above).
    value = value == null ? '' : String(value);
    value = resolveGridTrackUnits(value, this.emBasisFor(value));
    if (__ANDROID__) {
      nodeHelper().setGridTemplateColumns(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridTemplateColumns = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridTemplateColumns', value);
    }
  }

  get gridTemplateAreas() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getGridTemplateAreas(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.gridTemplateAreas;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? ((this.nativeView as any)?.Style?.GridTemplateAreasCss ?? '') : '';
  }

  set gridTemplateAreas(value: string) {
    if (!this.nativeView) {
      return;
    }
    // null clears it; also guards against a bare number (see gridAutoRows above).
    value = value == null ? '' : String(value);
    if (__ANDROID__) {
      nodeHelper().setGridTemplateAreas(this.nativeView, value);
    }

    if (__APPLE__) {
      this.appleStyle.gridTemplateAreas = value;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      windowsSetGrid(this.nativeView, 'gridTemplateAreas', value);
    }
  }

  get overflow() {
    const x = this.overflowX;
    const y = this.overflowY;
    if (x === y) {
      return x;
    }
    return `${x} ${y}`;
  }

  set overflow(value: OverFlow | `${OverFlow} ${OverFlow}`) {
    const overflowMap: Record<string, number> = { visible: 0, hidden: 1, scroll: 2, clip: 3, auto: 4 };
    this.prepareMut();
    switch (value) {
      case 'visible':
      case 'hidden':
      case 'scroll':
      case 'clip':
      case 'auto': {
        const v = overflowMap[value];
        setInt8(this.style_view, StyleKeys.OVERFLOW_X, v);
        setInt8(this.style_view, StyleKeys.OVERFLOW_Y, v);
        break;
      }
      default: {
        const values = value.split(' ');
        const x = overflowMap[values[0]];
        const y = overflowMap[values[1]];
        if (x !== undefined) setInt8(this.style_view, StyleKeys.OVERFLOW_X, x);
        if (y !== undefined) setInt8(this.style_view, StyleKeys.OVERFLOW_Y, y);
        break;
      }
    }
    this.commitState(StateKeys.OVERFLOW);
  }
  get overflowX() {
    switch (getInt8(this.style_view, StyleKeys.OVERFLOW_X)) {
      case 0:
        return 'visible';
      case 1:
        return 'hidden';
      case 2:
        return 'scroll';
    }
  }

  set overflowX(value: OverFlow) {
    const v = ({ visible: 0, hidden: 1, scroll: 2, clip: 3, auto: 4 } as Record<string, number>)[value];
    if (v !== undefined) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.OVERFLOW_X, v);
      this.commitState(StateKeys.OVERFLOW_X);
    }
  }

  get overflowY() {
    switch (getInt8(this.style_view, StyleKeys.OVERFLOW_Y)) {
      case 0:
        return 'visible';
      case 1:
        return 'hidden';
      case 2:
        return 'scroll';
      case 3:
        return 'clip';
      case 4:
        return 'auto';
    }
  }

  set overflowY(value: OverFlow) {
    const v = ({ visible: 0, hidden: 1, scroll: 2, clip: 3, auto: 4 } as Record<string, number>)[value];
    if (v !== undefined) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.OVERFLOW_Y, v);
      this.commitState(StateKeys.OVERFLOW_Y);
    }
  }

  get order(): number {
    return getInt32(this.style_view, StyleKeys.ORDER);
  }

  set order(value: number) {
    if (getInt32(this.style_view, StyleKeys.ORDER) === value) return;
    this.prepareMut();
    setInt32(this.style_view, StyleKeys.ORDER, value);
    this.commitState(StateKeys.ORDER);
  }

  get flexGrow(): number {
    return getFloat32(this.style_view, StyleKeys.FLEX_GROW);
  }

  set flexGrow(value: number) {
    // skip invalidation on a no-op re-apply of the same value
    if (getFloat32(this.style_view, StyleKeys.FLEX_GROW) === value) return;
    this.prepareMut();
    setFloat32(this.style_view, StyleKeys.FLEX_GROW, value);
    this.commitState(StateKeys.FLEX_GROW);
  }

  get flexShrink(): number {
    return getFloat32(this.style_view, StyleKeys.FLEX_SHRINK);
  }

  set flexShrink(value: number) {
    if (getFloat32(this.style_view, StyleKeys.FLEX_SHRINK) === value) return;
    this.prepareMut();
    setFloat32(this.style_view, StyleKeys.FLEX_SHRINK, value);
    this.commitState(StateKeys.FLEX_SHRINK);
  }

  get scrollBarWidth(): number | CoreTypes.LengthType {
    return getFloat32(this.style_view, StyleKeys.SCROLLBAR_WIDTH);
  }

  set scrollBarWidth(value: number | CoreTypes.LengthType) {
    if (typeof value === 'number') {
      this.prepareMut();
      setFloat32(this.style_view, StyleKeys.SCROLLBAR_WIDTH, value);
      this.commitState(StateKeys.SCROLLBAR_WIDTH);
    } else if (typeof value === 'object') {
      switch (value.unit) {
        case 'dip':
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.SCROLLBAR_WIDTH, layout.toDevicePixels(value.value));
          this.commitState(StateKeys.SCROLLBAR_WIDTH);
          break;
        case 'px':
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.SCROLLBAR_WIDTH, layout.toDevicePixels(value.value));
          this.commitState(StateKeys.SCROLLBAR_WIDTH);
          break;
      }
    }
  }

  get letterSpacing(): number | CoreTypes.LengthType {
    return getFloat32(this.style_view, StyleKeys.LETTER_SPACING);
  }

  set letterSpacing(value: string | number | CoreTypes.LengthType) {
    if (typeof value === 'string') {
      const t = value.trim();
      this.prepareMut();
      setFloat32(this.style_view, StyleKeys.LETTER_SPACING, t === 'normal' ? 0 : finite(tokenToDevicePx(t, parseFloat(t) || 0, this.emBasisFor(t))));
      setUint8(this.style_view, StyleKeys.LETTER_SPACING_STATE, 1);
      this.commitState(StateKeys.LETTER_SPACING);
    } else if (typeof value === 'number') {
      this.prepareMut();
      setFloat32(this.style_view, StyleKeys.LETTER_SPACING, value);
      setUint8(this.style_view, StyleKeys.LETTER_SPACING_STATE, 1);
      this.commitState(StateKeys.LETTER_SPACING);
    } else if (typeof value === 'object') {
      switch (value.unit) {
        case 'dip':
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.LETTER_SPACING, layout.toDevicePixels(value.value));
          setUint8(this.style_view, StyleKeys.LETTER_SPACING_STATE, 1);
          this.commitState(StateKeys.LETTER_SPACING);
          break;
        case 'px':
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.LETTER_SPACING, layout.toDevicePixels(value.value));
          setUint8(this.style_view, StyleKeys.LETTER_SPACING_STATE, 1);
          this.commitState(StateKeys.LETTER_SPACING);
          break;
      }
    }
  }

  get lineHeight(): number | CoreTypes.LengthType {
    return getFloat32(this.style_view, StyleKeys.LINE_HEIGHT);
  }

  set lineHeight(value: string | number | CoreTypes.LengthType) {
    if (typeof value === 'string') {
      const t = value.trim();
      if (t === 'normal') {
        this.prepareMut();
        setUint8(this.style_view, StyleKeys.LINE_HEIGHT_STATE, 0);
        this.commitState(StateKeys.LINE_HEIGHT);
        return;
      }
      const percent = plainLength(t);
      if (percent?.percent) {
        // Of the font size, so a multiplier: the font size may still change.
        this.prepareMut();
        setFloat32(this.style_view, StyleKeys.LINE_HEIGHT, Math.max(percent.value, 0));
        setUint8(this.style_view, StyleKeys.LINE_HEIGHT_STATE, 1);
        setUint8(this.style_view, StyleKeys.LINE_HEIGHT_TYPE, 0);
        this.commitState(StateKeys.LINE_HEIGHT);
        return;
      }
      // A unitless line-height is a multiplier (TYPE 0), but from 4 up it is px as on the number path:
      // Tailwind's `calc(var(--spacing) * 5)` reaches here as "20".
      const unitless = /^-?[\d.]+$/.test(t) && parseFloat(t) < 4;
      this.prepareMut();
      // An absolute line-height is stored in CSS px (iOS points, Android dip), as the number path.
      setFloat32(this.style_view, StyleKeys.LINE_HEIGHT, unitless ? finite(parseFloat(t) || 0) : finite(layout.toDeviceIndependentPixels(tokenToDevicePx(t, parseFloat(t) || 0, this.emBasisFor(t)))));
      setUint8(this.style_view, StyleKeys.LINE_HEIGHT_STATE, 1);
      setUint8(this.style_view, StyleKeys.LINE_HEIGHT_TYPE, unitless ? 0 : 1);
      this.commitState(StateKeys.LINE_HEIGHT);
    } else if (typeof value === 'number') {
      this.prepareMut();
      setFloat32(this.style_view, StyleKeys.LINE_HEIGHT, value);
      setUint8(this.style_view, StyleKeys.LINE_HEIGHT_STATE, 1);
      // Values ≥ 4 are rem-derived px values (smallest Tailwind rem = leading-3: 0.75rem→12).
      // Values < 4 are genuine CSS unitless multipliers (leading-loose=2, leading-normal=1.5).
      setUint8(this.style_view, StyleKeys.LINE_HEIGHT_TYPE, value >= 4 ? 1 : 0);
      this.commitState(StateKeys.LINE_HEIGHT);
    } else if (typeof value === 'object') {
      switch (value.unit) {
        case 'dip':
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.LINE_HEIGHT, value.value);
          setUint8(this.style_view, StyleKeys.LINE_HEIGHT_STATE, 1);
          setUint8(this.style_view, StyleKeys.LINE_HEIGHT_TYPE, 1);
          this.commitState(StateKeys.LINE_HEIGHT);
          break;
        case 'px':
          this.prepareMut();
          setFloat32(this.style_view, StyleKeys.LINE_HEIGHT, layout.toDeviceIndependentPixels(value.value));
          setUint8(this.style_view, StyleKeys.LINE_HEIGHT_STATE, 1);
          setUint8(this.style_view, StyleKeys.LINE_HEIGHT_TYPE, 1);
          this.commitState(StateKeys.LINE_HEIGHT);
          break;
      }
    }
  }

  get textOverflow() {
    if (!this.style_view) {
      // clip ?
      return 'clip';
    }
    const type = getUint8(this.style_view, StyleKeys.TEXT_OVERFLOW);
    switch (type) {
      case 0:
        return 'clip';
      case 1:
        return 'ellipsis';
      default:
    }

    return 'clip';
  }

  set textOverflow(value: 'clip' | 'ellipsis' | `${string}`) {
    if (!this.style_view) {
      return;
    }

    let flow = -1;

    switch (value) {
      case 'clip':
        flow = 0;
        break;
      case 'ellipsis':
        flow = 1;
        break;
      default:
        // noop
        break;
    }

    if (flow !== -1) {
      this.prepareMut();
      setUint8(this.style_view, StyleKeys.TEXT_OVERFLOW, flow);
      setInt8(this.style_view, StyleKeys.TEXT_OVERFLOW_STATE, 1);
      this.commitState(StateKeys.TEXT_OVERFLOW);
    }
  }

  get textAlignment() {
    if (!this.style_view) {
      // clip ?
      return 'start';
    }
    const type = getInt8(this.style_view, StyleKeys.TEXT_ALIGN);
    switch (type) {
      case 0:
        // auto
        return 'start';
      case 1:
        return 'left';
      case 2:
        return 'right';
      case 3:
        return 'center';
      case 4:
        return 'justify';
      case 5:
        return 'start';
      case 6:
        return 'end';
      default:
        return 'start';
    }
  }

  set textAlignment(value: 'left' | 'right' | 'center' | 'justify' | 'start' | 'end') {
    if (!this.style_view) {
      return;
    }

    let align = -1;

    switch (value) {
      case 'left':
        align = 1;
        break;
      case 'right':
        align = 2;
        break;
      case 'center':
        align = 3;
        break;
      case 'justify':
        align = 4;
        break;
      case 'start':
        align = 5;
        break;
      case 'end':
        align = 6;
        break;
      default:
        break;
    }

    if (align !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.TEXT_ALIGN, align);
      setInt8(this.style_view, StyleKeys.TEXT_ALIGN_STATE, 1);
      this.commitState(StateKeys.TEXT_ALIGN);
    }
  }

  get textTransform() {
    if (!this.style_view) {
      return 'none';
    }
    const type = getInt8(this.style_view, StyleKeys.TEXT_TRANSFORM);
    switch (type) {
      case 1:
        return 'capitalize';
      case 2:
        return 'uppercase';
      case 3:
        return 'lowercase';
      default:
        return 'none';
    }
  }

  set textTransform(value: 'none' | 'capitalize' | 'uppercase' | 'lowercase') {
    if (!this.style_view) {
      return;
    }

    let transform = -1;

    switch (value) {
      case 'none':
        transform = 0;
        break;
      case 'capitalize':
        transform = 1;
        break;
      case 'uppercase':
        transform = 2;
        break;
      case 'lowercase':
        transform = 3;
        break;
      default:
        break;
    }

    if (transform !== -1) {
      this.prepareMut();
      setInt8(this.style_view, StyleKeys.TEXT_TRANSFORM, transform);
      setInt8(this.style_view, StyleKeys.TEXT_TRANSFORM_STATE, 1);
      this.commitState(StateKeys.TEXT_TRANSFORM);
    }
  }

  get background() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackground(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.background;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background') ?? '') : '';
  }

  set background(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'background',
      value,
      () => nodeHelper().setBackground(this.nativeView, value),
      () => (this.appleStyle.background = value),
    );
  }

  get backgroundImage() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundImage(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.backgroundImage;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-image') ?? '') : '';
  }

  set backgroundImage(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'background-image',
      value,
      () => nodeHelper().setBackgroundImage(this.nativeView, value),
      () => (this.appleStyle.backgroundImage = value),
    );
  }

  get backgroundRepeat() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundRepeat(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.backgroundRepeat;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-repeat') ?? '') : '';
  }

  set backgroundRepeat(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'background-repeat',
      value,
      () => nodeHelper().setBackgroundRepeat(this.nativeView, value),
      () => (this.appleStyle.backgroundRepeat = value),
    );
  }

  get backgroundPosition() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundPosition(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.backgroundPosition;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-position') ?? '') : '';
  }

  set backgroundPosition(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'background-position',
      value,
      () => nodeHelper().setBackgroundPosition(this.nativeView, value),
      () => (this.appleStyle.backgroundPosition = value),
    );
  }

  get backgroundSize() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundSize(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.backgroundSize;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-size') ?? '') : '';
  }

  set backgroundSize(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'background-size',
      value,
      () => nodeHelper().setBackgroundSize(this.nativeView, value),
      () => (this.appleStyle.backgroundSize = value),
    );
  }

  get backgroundClip() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundClip(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.backgroundClip;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-clip') ?? '') : '';
  }

  set backgroundClip(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'background-clip',
      value,
      () => nodeHelper().setBackgroundClip(this.nativeView, value),
      () => (this.appleStyle.backgroundClip = value),
    );
  }

  get backgroundPositionX(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundPositionX(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.backgroundPositionX;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-position-x') ?? '') : '';
  }

  set backgroundPositionX(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), '0%');
    this.setPseudoCssStringValue(
      'background-position-x',
      value,
      () => nodeHelper().setBackgroundPositionX(this.nativeView, value),
      () => (this.appleStyle.backgroundPositionX = value),
    );
  }

  get backgroundPositionY(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundPositionY(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.backgroundPositionY;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-position-y') ?? '') : '';
  }

  set backgroundPositionY(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), '0%');
    this.setPseudoCssStringValue(
      'background-position-y',
      value,
      () => nodeHelper().setBackgroundPositionY(this.nativeView, value),
      () => (this.appleStyle.backgroundPositionY = value),
    );
  }

  get backgroundOrigin(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundOrigin(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.backgroundOrigin;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-origin') ?? '') : '';
  }

  set backgroundOrigin(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), 'padding-box');
    this.setPseudoCssStringValue(
      'background-origin',
      value,
      () => nodeHelper().setBackgroundOrigin(this.nativeView, value),
      () => (this.appleStyle.backgroundOrigin = value),
    );
  }

  get backgroundAttachment(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundAttachment(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.backgroundAttachment;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-attachment') ?? '') : '';
  }

  set backgroundAttachment(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), 'scroll');
    this.setPseudoCssStringValue(
      'background-attachment',
      value,
      () => nodeHelper().setBackgroundAttachment(this.nativeView, value),
      () => (this.appleStyle.backgroundAttachment = value),
    );
  }

  get backgroundBlendMode(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBackgroundBlendMode(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.backgroundBlendMode;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('background-blend-mode') ?? '') : '';
  }

  set backgroundBlendMode(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), 'normal');
    this.setPseudoCssStringValue(
      'background-blend-mode',
      value,
      () => nodeHelper().setBackgroundBlendMode(this.nativeView, value),
      () => (this.appleStyle.backgroundBlendMode = value),
    );
  }

  hasBorderRadius(): boolean {
    const view = this.style_view;
    if (!view) return true;
    for (const [, keys] of RADIUS_KEYS) {
      if (getFloat32(view, keys.xValue) !== 0 || getFloat32(view, keys.yValue) !== 0) return true;
    }
    return false;
  }

  get borderRadius() {
    if (!this.nativeView) {
      return '';
    }
    if (this._borderRadiusCss === null) this._borderRadiusCss = this._radiusCssFromBuffer();
    if (__ANDROID__) {
      return this._borderRadiusCss ?? nodeHelper().getBorderRadius(this.nativeView);
    }

    if (__APPLE__) {
      return this._borderRadiusCss ?? this.appleStyle.borderRadius;
    }

    if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && this.style_view) return this._radiusCssFromBuffer();

    return '';
  }

  set borderRadius(value: string) {
    value = this.coerceCssStringValue(value);
    if (this.nativeView && !this._pseudo && this._writeBorderRadius(value, deviceScale())) {
      return;
    }
    if (!this._pseudo) this._borderRadiusCss = undefined;
    this.setPseudoCssStringValue(
      'border-radius',
      value,
      () => nodeHelper().setBorderRadius(this.nativeView, value),
      () => (this.appleStyle.borderRadius = value),
    );
  }

  /** One corner from a core length (dip number or `{ value, unit }`) without the string round trip; false when it needs one. */
  _writeCornerLength(corner: number, value: unknown, scale = deviceScale()): boolean {
    let type = 0;
    let amount: number;
    if (typeof value === 'number') {
      amount = Math.min(9999, Math.max(-9999, value)) * scale;
    } else if (value && typeof value === 'object' && typeof (value as { value?: unknown }).value === 'number') {
      const { unit, value: v } = value as { unit?: string; value: number };
      if (unit === '%') {
        type = 1;
        amount = v;
      } else if (unit === 'px' || unit === 'dip') {
        amount = Math.min(9999, Math.max(-9999, v)) * scale;
      } else {
        return false;
      }
    } else {
      return false;
    }
    if (!Number.isFinite(amount) || !this.nativeView || this._pseudo || !this.style_view) return false;
    this._borderRadiusCss = null;
    this.prepareMut();
    const keys = RADIUS_KEYS[corner][1];
    setUint8(this.style_view, keys.xType, type);
    setFloat32(this.style_view, keys.xValue, amount);
    setUint8(this.style_view, keys.yType, type);
    setFloat32(this.style_view, keys.yValue, amount);
    this.commitState(StateKeys.BORDER_RADIUS);
    return true;
  }

  /** Writes one corner from plain CSS (`8px`, `50%`, `8px 4px`); false when the value needs the full parser. */
  _writeCornerCss(corner: number, css: string, scale = deviceScale()): boolean {
    if (!this.nativeView || this._pseudo || !this.style_view) return false;
    const t = fastRadiusTokens(css, scale);
    if (!t || t.length < 1 || t.length > 2) return false;
    this._borderRadiusCss = null;
    this.prepareMut();
    const keys = RADIUS_KEYS[corner][1];
    const v = t[t.length - 1];
    setUint8(this.style_view, keys.xType, t[0].type);
    setFloat32(this.style_view, keys.xValue, t[0].value);
    setUint8(this.style_view, keys.yType, v.type);
    setFloat32(this.style_view, keys.yValue, v.value);
    this.commitState(StateKeys.BORDER_RADIUS);
    return true;
  }

  // The four corners as border-radius CSS, from the buffer.
  private _radiusCssFromBuffer(scale = deviceScale()): string {
    const view = this.style_view;
    const token = (type: number, v: number) => (type === 1 ? `${Math.round(v * 1e5) / 1e3}%` : `${Math.round((v / scale) * 1e3) / 1e3}px`);
    const h: string[] = [];
    const v: string[] = [];
    for (const [, keys] of RADIUS_KEYS) {
      h.push(token(getUint8(view, keys.xType), getFloat32(view, keys.xValue)));
      v.push(token(getUint8(view, keys.yType), getFloat32(view, keys.yValue)));
    }
    const hs = h.every((t) => t === h[0]) ? h[0] : h.join(' ');
    const vs = v.every((t) => t === v[0]) ? v[0] : v.join(' ');
    return hs === vs ? hs : `${hs} / ${vs}`;
  }

  /** Whether one corner has no radius, read straight from the buffer. */
  _cornerRadiusIsZero(corner: number): boolean {
    const view = this.style_view;
    if (!view) return false;
    const keys = RADIUS_KEYS[corner][1];
    return getFloat32(view, keys.xValue) === 0 && getFloat32(view, keys.yValue) === 0;
  }

  _writeCornerRadius(corner: number, radius: readonly [string, string], shorthand: string, scale = deviceScale()): boolean {
    if (!this.nativeView || this._pseudo || !this.style_view) return false;
    const h = fastRadiusTokens(radius[0], scale);
    const v = radius[1] === radius[0] ? h : fastRadiusTokens(radius[1], scale);
    if (!h || h.length !== 1 || !v || v.length !== 1) return false;
    this._borderRadiusCss = shorthand;
    this.prepareMut();
    const keys = RADIUS_KEYS[corner][1];
    setUint8(this.style_view, keys.xType, h[0].type);
    setFloat32(this.style_view, keys.xValue, h[0].value);
    setUint8(this.style_view, keys.yType, v[0].type);
    setFloat32(this.style_view, keys.yValue, v[0].value);
    this.commitState(StateKeys.BORDER_RADIUS);
    return true;
  }

  _writeBorderRadius(value: string, scale: number): boolean {
    let cleaned = value.trim();
    if (cleaned.endsWith(';')) cleaned = cleaned.slice(0, -1);
    const slash = cleaned.indexOf('/');
    const h = fastRadiusTokens(slash < 0 ? cleaned : cleaned.slice(0, slash).trim(), scale);
    if (!h) return false;
    const vPart = slash < 0 ? '' : cleaned.slice(slash + 1).trim();
    const v = vPart ? fastRadiusTokens(vPart, scale) : h;
    if (!v) return false;
    this._borderRadiusCss = value;
    const hm = radiusCorners(h);
    const vm = v.length ? radiusCorners(v) : hm;
    if (!hm || !vm) return true;
    this.prepareMut();
    for (let i = 0; i < 4; i++) {
      const keys = RADIUS_KEYS[i][1];
      setUint8(this.style_view, keys.xType, hm[i].type);
      setFloat32(this.style_view, keys.xValue, hm[i].value);
      setUint8(this.style_view, keys.yType, vm[i].type);
      setFloat32(this.style_view, keys.yValue, vm[i].value);
    }
    this.commitState(StateKeys.BORDER_RADIUS);
    return true;
  }

  get whiteSpace(): string {
    const map = ['normal', 'pre', 'pre-wrap', 'pre-line', 'nowrap', 'break-spaces'] as const;
    return map[getUint8(this.style_view, StyleKeys.WHITE_SPACE)] ?? 'normal';
  }

  set whiteSpace(value: 'normal' | 'pre' | 'pre-wrap' | 'pre-line' | 'nowrap' | 'break-spaces') {
    const map = { normal: 0, pre: 1, 'pre-wrap': 2, 'pre-line': 3, nowrap: 4, 'break-spaces': 5 } as const;
    const mapped = map[value];
    if (mapped === undefined) {
      return;
    }
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.WHITE_SPACE, mapped);
    setInt8(this.style_view, StyleKeys.WHITE_SPACE_STATE, 1);
    this.commitState(StateKeys.WHITE_SPACE);
  }

  get objectFit(): string {
    const map = ['contain', 'cover', 'fill', 'none', 'scale-down'] as const;
    return map[getUint8(this.style_view, StyleKeys.OBJECT_FIT)] ?? 'fill';
  }

  /** Read by `Img`; previously reachable only through the native HTML parser. */
  set objectFit(value: 'contain' | 'cover' | 'fill' | 'none' | 'scale-down') {
    const map = { contain: 0, cover: 1, fill: 2, none: 3, 'scale-down': 4 } as const;
    const mapped = map[value];
    if (mapped === undefined) {
      return;
    }
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.OBJECT_FIT, mapped);
    this.commitState(StateKeys.OBJECT_FIT);
  }

  get textJustify(): string {
    const value = getInt8(this.style_view, StyleKeys.TEXT_JUSTIFY);
    const map: Record<number, string> = { [-1]: 'none', 0: 'auto', 1: 'inter-word', 2: 'inter-character', 3: 'distribute' };
    return map[value] ?? 'auto';
  }

  set textJustify(value: 'none' | 'auto' | 'inter-word' | 'inter-character' | 'distribute') {
    const map = { none: -1, auto: 0, 'inter-word': 1, 'inter-character': 2, distribute: 3 } as const;
    const mapped = map[value];
    if (mapped === undefined) {
      return;
    }
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.TEXT_JUSTIFY, mapped);
    setInt8(this.style_view, StyleKeys.TEXT_JUSTIFY_STATE, 1);
    this.commitState(StateKeys.TEXT_JUSTIFY);
  }

  get textDecorationThickness(): number {
    return layout.toDeviceIndependentPixels(getFloat32(this.style_view, StyleKeys.DECORATION_THICKNESS));
  }

  /** Read by TextNode when stroking the decoration line. */
  set textDecorationThickness(value: string | number) {
    this.prepareMut();
    const devicePx = typeof value === 'number' ? layout.toDevicePixels(finite(value)) : tokenToDevicePx(value, parseFloat(value) || 0, this.emBasisFor(value));
    setFloat32(this.style_view, StyleKeys.DECORATION_THICKNESS, devicePx);
    setInt8(this.style_view, StyleKeys.DECORATION_THICKNESS_STATE, 1);
    this.commitState(StateKeys.DECORATION_THICKNESS);
  }

  get fontFamily(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getFontFamily(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.fontFamily;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('font-family') ?? '') : '';
  }

  // `font-family` is a native Style property (builds a FontFace), not a
  // style-buffer field, so it can't be written through the shared buffer.
  set fontFamily(value: string) {
    // A CSS list, possibly quoted (`'Roboto Mono', Courier, monospace`); the natives take one name.
    value = pickFontFamily(this.coerceCssStringValue(value));
    this.setPseudoCssStringValue(
      'font-family',
      value,
      () => nodeHelper().setFontFamily(this.nativeView, value),
      () => (this.appleStyle.fontFamily = value),
    );
  }

  set textDecoration(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'text-decoration',
      value,
      () => nodeHelper().setTextDecoration(this.nativeView, value),
      () => this.appleStyle.setTextDecoration(value),
    );
  }

  get textDecorationLine(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getTextDecorationLine(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.textDecorationLine;
    }
    if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && this.style_view) {
      return textDecorationLineToCss(getUint8(this.style_view, StyleKeys.DECORATION_LINE));
    }
    return '';
  }

  set textDecorationLine(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), 'none');
    this.setPseudoCssStringValue(
      'text-decoration-line',
      value,
      () => nodeHelper().setTextDecorationLine(this.nativeView, value),
      () => (this.appleStyle.textDecorationLine = value),
    );
  }

  get textDecorationStyle(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getTextDecorationStyle(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.textDecorationStyle;
    }
    if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && this.style_view) {
      return textDecorationStyleToCss(getUint8(this.style_view, StyleKeys.DECORATION_STYLE));
    }
    return '';
  }

  set textDecorationStyle(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), 'solid');
    this.setPseudoCssStringValue(
      'text-decoration-style',
      value,
      () => nodeHelper().setTextDecorationStyle(this.nativeView, value),
      () => (this.appleStyle.textDecorationStyle = value),
    );
  }

  get textDecorationColor(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getTextDecorationColor(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.textDecorationColor;
    }
    if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && this.style_view) {
      const argb = getUint32(this.style_view, StyleKeys.DECORATION_COLOR);
      return !getUint8(this.style_view, StyleKeys.DECORATION_COLOR_STATE) || argb === DECORATION_COLOR_UNSET ? 'currentcolor' : new Color(argb).hex;
    }
    return '';
  }

  set textDecorationColor(value: string) {
    value = cssInitialIfReset(this.coerceCssStringValue(value), 'currentcolor');
    this.setPseudoCssStringValue(
      'text-decoration-color',
      value,
      () => nodeHelper().setTextDecorationColor(this.nativeView, value),
      () => (this.appleStyle.textDecorationColor = value),
    );
  }

  get border() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBorder(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.border;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('border') ?? '') : '';
  }

  set border(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'border',
      value,
      () => nodeHelper().setBorder(this.nativeView, value),
      () => (this.appleStyle.border = value),
    );
  }

  get paddingCss() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getPaddingCssValue(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.paddingCss;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('padding') ?? '') : '';
  }

  set paddingCss(value: string | number) {
    // a bare number is dip, matching other numeric setters; Android's
    // native parser treats "px" as unscaled device pixels, "dip" as scaled
    const strValue = typeof value === 'number' ? `${value}dip` : value;
    this.setPseudoCssStringValue(
      'padding',
      strValue,
      () => nodeHelper().setPaddingCss(this.nativeView, strValue),
      () => (this.appleStyle.paddingCss = strValue),
    );
  }

  get marginCss() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMarginCssValue(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.marginCss;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('margin') ?? '') : '';
  }

  set marginCss(value: string | number) {
    // See the comment on `paddingCss` above — same dip-vs-px mislabeling fix.
    const strValue = typeof value === 'number' ? `${value}dip` : value;
    this.setPseudoCssStringValue(
      'margin',
      strValue,
      () => nodeHelper().setMarginCss(this.nativeView, strValue),
      () => (this.appleStyle.marginCss = strValue),
    );
  }

  get insetCss() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getInsetCssValue(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.insetCss;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('inset') ?? '') : '';
  }

  set insetCss(value: string | number) {
    // See the comment on `paddingCss` above — same dip-vs-px mislabeling fix.
    const strValue = typeof value === 'number' ? `${value}dip` : value;
    this.setPseudoCssStringValue(
      'inset',
      strValue,
      () => nodeHelper().setInsetCss(this.nativeView, strValue),
      () => (this.appleStyle.insetCss = strValue),
    );
  }

  get borderLeft() {
    return '';
  }

  set borderLeft(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'border-left',
      value,
      () => nodeHelper().setBorderLeft(this.nativeView, value),
      () => (this.appleStyle.borderLeft = value),
    );
  }

  get borderTop() {
    return '';
  }

  set borderTop(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'border-top',
      value,
      () => nodeHelper().setBorderTop(this.nativeView, value),
      () => (this.appleStyle.borderTop = value),
    );
  }

  get borderRight() {
    return '';
  }

  set borderRight(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'border-right',
      value,
      () => nodeHelper().setBorderRight(this.nativeView, value),
      () => (this.appleStyle.borderRight = value),
    );
  }

  get borderBottom() {
    return '';
  }

  set borderBottom(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'border-bottom',
      value,
      () => nodeHelper().setBorderBottom(this.nativeView, value),
      () => (this.appleStyle.borderBottom = value),
    );
  }

  get filter() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getFilter(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.filter;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('filter') ?? '') : '';
  }

  set filter(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'filter',
      value,
      () => nodeHelper().setFilter(this.nativeView, value),
      () => (this.appleStyle.filter = value),
    );
  }

  get boxShadow() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getBoxShadow(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.boxShadow;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('box-shadow') ?? '') : '';
  }

  set 'box-shadow'(value: string) {
    this.boxShadow = value;
  }

  get 'box-shadow'() {
    return this.boxShadow;
  }

  set boxShadow(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'box-shadow',
      value,
      () => nodeHelper().setBoxShadow(this.nativeView, value),
      () => (this.appleStyle.boxShadow = value),
    );
  }

  get transform() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getTransform(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.transform;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('transform') ?? '') : '';
  }

  set transform(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'transform',
      value,
      () => nodeHelper().setTransform(this.nativeView, value),
      () => (this.appleStyle.transform = value),
    );
  }

  get verticalAlign() {
    const isPercent = getUint8(this.style_view, StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET) == 1;
    const value = getFloat32(this.style_view, StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET);
    if (isPercent) {
      return `${value * 100}%`;
    }
    if (value > 0) {
      return `${value}px`;
    }
    return (VERTICAL_ALIGNS[getUint8(this.style_view, StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET)] ?? 'baseline') as VerticalAlign;
  }

  set verticalAlign(value: VerticalAlign) {
    let align = VERTICAL_ALIGNS.indexOf(value as string);
    let offset = 0;
    let percent = false;
    if (align < 0) {
      align = 0;
      let length: any = typeof value === 'number' ? { value, unit: 'dip' } : value;
      if (typeof value === 'string') {
        try {
          length = CorePercentLength.parse(value);
        } catch (_) {}
      }
      if (typeof length === 'number') length = { value: length, unit: 'dip' };
      percent = length?.unit === '%';
      if (percent) offset = length.value;
      else if (length?.unit === 'px') offset = layout.toDevicePixels(length.value);
      else if (length?.unit === 'dip') offset = length.value * layout.getDisplayDensity();
      else return;
    }
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.VERTICAL_ALIGN_IS_PERCENT_OFFSET, percent ? 1 : 0);
    setFloat32(this.style_view, StyleKeys.VERTICAL_ALIGN_OFFSET_OFFSET, offset);
    setUint8(this.style_view, StyleKeys.VERTICAL_ALIGN_ENUM_OFFSET, align);
    setUint8(this.style_view, StyleKeys.VERTICAL_ALIGN_SET, 1);
    this.commitState(StateKeys.VERTICAL_ALIGN);
  }

  get textShadow() {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getTextShadow(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.textShadow;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('text-shadow') ?? '') : '';
  }

  set textShadow(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'text-shadow',
      value,
      () => nodeHelper().setTextShadow(this.nativeView, value),
      () => (this.appleStyle.textShadow = value),
    );
  }

  get zIndex(): number {
    return getInt32(this.style_view, StyleKeys.Z_INDEX);
  }

  set zIndex(value: number | undefined) {
    const auto = value === undefined || Number.isNaN(value);
    const z = auto ? 0 : value;
    if (!this.setStacking(StyleKeys.STACKING_Z_INDEX, !auto) && getInt32(this.style_view, StyleKeys.Z_INDEX) === z) return;
    this.prepareMut();
    setInt32(this.style_view, StyleKeys.Z_INDEX, z);
    this.commitState(StateKeys.Z_INDEX);
  }

  get hasZIndex(): boolean {
    return (getUint8(this.style_view, StyleKeys.STACKING) & StyleKeys.STACKING_Z_INDEX) !== 0;
  }

  get isolation(): 'auto' | 'isolate' {
    return getUint8(this.style_view, StyleKeys.STACKING) & StyleKeys.STACKING_ISOLATE ? 'isolate' : 'auto';
  }

  set isolation(value: 'auto' | 'isolate') {
    if (this.setStacking(StyleKeys.STACKING_ISOLATE, value === 'isolate')) this.commitState(StateKeys.Z_INDEX);
  }

  get mixBlendMode(): MixBlendMode {
    return BLEND_MODES[getUint8(this.style_view, StyleKeys.MIX_BLEND_MODE)] ?? 'normal';
  }

  set mixBlendMode(value: MixBlendMode) {
    const mode = Math.max(0, BLEND_MODES.indexOf(value));
    if (getUint8(this.style_view, StyleKeys.MIX_BLEND_MODE) === mode) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.MIX_BLEND_MODE, mode);
    this.commitState(StateKeys.Z_INDEX);
  }

  /** The axes its content has no say in, for `container-type`. */
  set sizeContainment(axes: 'none' | 'inline' | 'both') {
    const bits = axes === 'both' ? StyleKeys.CONTAIN_INLINE_SIZE | StyleKeys.CONTAIN_BLOCK_SIZE : axes === 'inline' ? StyleKeys.CONTAIN_INLINE_SIZE : 0;
    if (getUint8(this.style_view, StyleKeys.CONTAIN) === bits) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.CONTAIN, bits);
    this.commitState(StateKeys.SIZE);
  }

  private setStacking(bit: number, on: boolean): boolean {
    const bits = getUint8(this.style_view, StyleKeys.STACKING);
    const next = on ? bits | bit : bits & ~bit;
    if (next === bits) return false;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.STACKING, next);
    return true;
  }

  get float() {
    switch (getInt8(this.style_view, StyleKeys.FLOAT)) {
      case Float.None:
        return 'none';
      case Float.Left:
        return 'left';
      case Float.Right:
        return 'right';
    }
    return 'none';
  }

  set float(value: 'none' | 'left' | 'right') {
    const current = getInt8(this.style_view, StyleKeys.FLOAT);
    let enumVal: number;
    switch (value) {
      case 'none':
        enumVal = Float.None;
        break;
      case 'left':
        enumVal = Float.Left;
        break;
      case 'right':
        enumVal = Float.Right;
        break;
      default:
        enumVal = Float.None;
    }

    if (current === enumVal) {
      return;
    }

    this.prepareMut();
    setInt8(this.style_view, StyleKeys.FLOAT, enumVal);
    this.commitState(StateKeys.FLOAT);
  }

  get clear() {
    switch (getInt8(this.style_view, StyleKeys.CLEAR)) {
      case Clear.None:
        return 'none';
      case Clear.Left:
        return 'left';
      case Clear.Right:
        return 'right';
      case Clear.Both:
        return 'both';
    }
    return 'none';
  }

  set clear(value: 'none' | 'left' | 'right' | 'both') {
    switch (value) {
      case 'none':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.CLEAR, Clear.None);
        break;
      case 'left':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.CLEAR, Clear.Left);
        break;
      case 'right':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.CLEAR, Clear.Right);
        break;
      case 'both':
        this.prepareMut();
        setInt8(this.style_view, StyleKeys.CLEAR, Clear.Both);
        break;
    }
    this.commitState(StateKeys.CLEAR);
  }

  set cornerShape(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'corner-shape',
      value,
      () => nodeHelper().setCornerShape(this.nativeView, value),
      () => (this.appleStyle.cornerShape = value),
    );
  }

  get cornerShape(): string {
    if (!this.nativeView) {
      return '';
    }
    if (__ANDROID__) {
      return nodeHelper().getCornerShape(this.nativeView);
    }

    if (__APPLE__) {
      return this.appleStyle.cornerShape;
    }

    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('corner-shape') ?? '') : '';
  }

  get cornerShapeTopLeft() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getCornerShapeTopLeft(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.cornerShapeTopLeft;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('corner-shape-top-left') ?? '') : '';
  }

  set cornerShapeTopLeft(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'corner-shape-top-left',
      value,
      () => nodeHelper().setCornerShapeTopLeft(this.nativeView, value),
      () => (this.appleStyle.cornerShapeTopLeft = value),
    );
  }

  get cornerShapeTopRight() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getCornerShapeTopRight(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.cornerShapeTopRight;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('corner-shape-top-right') ?? '') : '';
  }

  set cornerShapeTopRight(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'corner-shape-top-right',
      value,
      () => nodeHelper().setCornerShapeTopRight(this.nativeView, value),
      () => (this.appleStyle.cornerShapeTopRight = value),
    );
  }

  get cornerShapeBottomRight() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getCornerShapeBottomRight(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.cornerShapeBottomRight;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('corner-shape-bottom-right') ?? '') : '';
  }

  set cornerShapeBottomRight(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'corner-shape-bottom-right',
      value,
      () => nodeHelper().setCornerShapeBottomRight(this.nativeView, value),
      () => (this.appleStyle.cornerShapeBottomRight = value),
    );
  }

  get cornerShapeBottomLeft() {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getCornerShapeBottomLeft(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.cornerShapeBottomLeft;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('corner-shape-bottom-left') ?? '') : '';
  }

  set cornerShapeBottomLeft(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'corner-shape-bottom-left',
      value,
      () => nodeHelper().setCornerShapeBottomLeft(this.nativeView, value),
      () => (this.appleStyle.cornerShapeBottomLeft = value),
    );
  }

  get objectPosition(): string {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.OBJECT_POSITION_STATE)) return '50% 50%';
    return `${this.positionSide(StyleKeys.OBJECT_POSITION_X_TYPE, StyleKeys.OBJECT_POSITION_X_VALUE)} ${this.positionSide(StyleKeys.OBJECT_POSITION_Y_TYPE, StyleKeys.OBJECT_POSITION_Y_VALUE)}`;
  }

  set objectPosition(value: string) {
    this.applyStyleWrite('object-position', StyleWriteProperty.ObjectPosition, value);
  }

  // A stored position axis: type 1 is a percentage, 0 device px.
  private positionSide(typeKey: StyleKeys, valueKey: StyleKeys): string {
    const value = getFloat32(this.style_view, valueKey);
    return getUint8(this.style_view, typeKey) === 1 ? `${value}%` : `${layout.toDeviceIndependentPixels(value)}px`;
  }

  set 'object-position'(value: string) {
    this.objectPosition = value;
  }

  get 'object-position'() {
    return this.objectPosition;
  }

  get borderLeftStyle(): string {
    return borderStyleFromEnum(getInt8(this.style_view, StyleKeys.BORDER_LEFT_STYLE));
  }

  set borderLeftStyle(value: string) {
    const v = borderStyleToEnum(value);
    if (v === -1) return;
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.BORDER_LEFT_STYLE, v);
    this.commitState(StateKeys.BORDER_STYLE);
  }

  get borderRightStyle(): string {
    return borderStyleFromEnum(getInt8(this.style_view, StyleKeys.BORDER_RIGHT_STYLE));
  }

  set borderRightStyle(value: string) {
    const v = borderStyleToEnum(value);
    if (v === -1) return;
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.BORDER_RIGHT_STYLE, v);
    this.commitState(StateKeys.BORDER_STYLE);
  }

  get borderTopStyle(): string {
    return borderStyleFromEnum(getInt8(this.style_view, StyleKeys.BORDER_TOP_STYLE));
  }

  set borderTopStyle(value: string) {
    const v = borderStyleToEnum(value);
    if (v === -1) return;
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.BORDER_TOP_STYLE, v);
    this.commitState(StateKeys.BORDER_STYLE);
  }

  get borderBottomStyle(): string {
    return borderStyleFromEnum(getInt8(this.style_view, StyleKeys.BORDER_BOTTOM_STYLE));
  }

  set borderBottomStyle(value: string) {
    const v = borderStyleToEnum(value);
    if (v === -1) return;
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_STYLE, v);
    this.commitState(StateKeys.BORDER_STYLE);
  }

  get borderStyle(): string {
    const l = this.borderLeftStyle;
    const r = this.borderRightStyle;
    const t = this.borderTopStyle;
    const b = this.borderBottomStyle;
    if (l === r && r === t && t === b) return l;
    if (t === b && l === r) return `${t} ${l}`;
    return `${t} ${r} ${b} ${l}`;
  }

  set borderStyle(value: string) {
    const parts = value.trim().split(/\s+/);
    let t: string, r: string, b: string, l: string;
    switch (parts.length) {
      case 1:
        t = r = b = l = parts[0];
        break;
      case 2:
        t = b = parts[0];
        r = l = parts[1];
        break;
      case 3:
        t = parts[0];
        r = l = parts[1];
        b = parts[2];
        break;
      case 4:
        t = parts[0];
        r = parts[1];
        b = parts[2];
        l = parts[3];
        break;
      default:
        return;
    }
    const te = borderStyleToEnum(t);
    const re = borderStyleToEnum(r);
    const be = borderStyleToEnum(b);
    const le = borderStyleToEnum(l);
    if (te === -1 || re === -1 || be === -1 || le === -1) return;
    this.prepareMut();
    setInt8(this.style_view, StyleKeys.BORDER_TOP_STYLE, te);
    setInt8(this.style_view, StyleKeys.BORDER_RIGHT_STYLE, re);
    setInt8(this.style_view, StyleKeys.BORDER_BOTTOM_STYLE, be);
    setInt8(this.style_view, StyleKeys.BORDER_LEFT_STYLE, le);
    this.commitState(StateKeys.BORDER_STYLE);
  }

  set 'border-style'(value: string) {
    this.borderStyle = value;
  }

  get 'border-style'() {
    return this.borderStyle;
  }

  get borderImage(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getBorderImage(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.borderImage;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('border-image') ?? '') : '';
  }

  set borderImage(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'border-image',
      value,
      () => nodeHelper().setBorderImage(this.nativeView, value),
      () => (this.appleStyle.borderImage = value),
    );
  }

  set 'border-image'(value: string) {
    this.borderImage = value;
  }

  get 'border-image'() {
    return this.borderImage;
  }

  get fontStretch(): string {
    if (!this.style_view) return 'normal';
    const state = getUint8(this.style_view, StyleKeys.FONT_STRETCH_STATE);
    if (!state) return 'normal';
    const pct = getInt32(this.style_view, StyleKeys.FONT_STRETCH);
    return fontStretchFromValue(pct);
  }

  set fontStretch(value: string) {
    this.applyStyleWrite('font-stretch', StyleWriteProperty.FontStretch, value);
  }

  set 'font-stretch'(value: string) {
    this.fontStretch = value;
  }

  get 'font-stretch'() {
    return this.fontStretch;
  }

  get fontFeatureSettings(): string {
    if (!this.nativeView) return 'normal';
    if (__ANDROID__) {
      return nodeHelper().getFontFeatureSettings(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.fontFeatureSettings;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? this._windowsCss.get('font-feature-settings') || 'normal' : 'normal';
  }

  set fontFeatureSettings(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'font-feature-settings',
      value,
      () => nodeHelper().setFontFeatureSettings(this.nativeView, value),
      () => (this.appleStyle.fontFeatureSettings = value),
    );
  }

  set 'font-feature-settings'(value: string) {
    this.fontFeatureSettings = value;
  }

  get 'font-feature-settings'() {
    return this.fontFeatureSettings;
  }

  get wordSpacing(): string {
    if (!this.style_view) return 'normal';
    const state = getUint8(this.style_view, StyleKeys.WORD_SPACING_STATE);
    if (!state) return 'normal';
    const type = getUint8(this.style_view, StyleKeys.WORD_SPACING_TYPE);
    if (type === 2) return 'normal';
    const value = getFloat32(this.style_view, StyleKeys.WORD_SPACING);
    return type === 1 ? `${value}%` : `${layout.toDeviceIndependentPixels(value)}px`;
  }

  set wordSpacing(value: string | number) {
    this.applyStyleWrite('word-spacing', StyleWriteProperty.WordSpacing, value);
  }

  set 'word-spacing'(value: string | number) {
    this.wordSpacing = value;
  }

  get 'word-spacing'() {
    return this.wordSpacing;
  }

  get hyphens(): 'none' | 'manual' | 'auto' {
    if (!this.style_view) return 'manual';
    const state = getUint8(this.style_view, StyleKeys.HYPHENS_STATE);
    if (!state) return 'manual';
    switch (getUint8(this.style_view, StyleKeys.HYPHENS)) {
      case 0:
        return 'manual';
      case 1:
        return 'none';
      case 2:
        return 'auto';
      default:
        return 'manual';
    }
  }

  set hyphens(value: 'none' | 'manual' | 'auto') {
    let v = -1;
    switch (value) {
      case 'manual':
        v = 0;
        break;
      case 'none':
        v = 1;
        break;
      case 'auto':
        v = 2;
        break;
    }
    if (v === -1) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.HYPHENS, v);
    setUint8(this.style_view, StyleKeys.HYPHENS_STATE, 1);
    this.commitState(StateKeys.HYPHENS);
  }

  get textIndent(): string {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.TEXT_INDENT_STATE)) return '0px';
    const value = getFloat32(this.style_view, StyleKeys.TEXT_INDENT);
    return getUint8(this.style_view, StyleKeys.TEXT_INDENT_TYPE) === 1 ? `${value}%` : `${layout.toDeviceIndependentPixels(value)}px`;
  }

  set textIndent(value: string | number) {
    this.applyStyleWrite('text-indent', StyleWriteProperty.TextIndent, value);
  }

  set 'text-indent'(value: string | number) {
    this.textIndent = value;
  }

  get 'text-indent'() {
    return this.textIndent;
  }

  get lineClamp(): number | 'none' {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.LINE_CLAMP_STATE)) return 'none';
    const lines = getInt32(this.style_view, StyleKeys.LINE_CLAMP);
    return lines > 0 ? lines : 'none';
  }

  set lineClamp(value: number | string) {
    if (!this.style_view) return;
    const lines = value === 'none' ? 0 : Math.trunc(Number(value));
    if (!Number.isFinite(lines) || lines < 0) return;
    this.prepareMut();
    setInt32(this.style_view, StyleKeys.LINE_CLAMP, lines);
    setUint8(this.style_view, StyleKeys.LINE_CLAMP_STATE, 1);
    this.commitState(StateKeys.LINE_CLAMP);
  }

  set 'line-clamp'(value: number | string) {
    this.lineClamp = value;
  }

  get 'line-clamp'() {
    return this.lineClamp;
  }

  set '-webkit-line-clamp'(value: number | string) {
    this.lineClamp = value;
  }

  get '-webkit-line-clamp'() {
    return this.lineClamp;
  }

  get transformOrigin(): string {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.TRANSFORM_ORIGIN_STATE)) return '50% 50%';
    const z = getFloat32(this.style_view, StyleKeys.TRANSFORM_ORIGIN_Z);
    return `${this.positionSide(StyleKeys.TRANSFORM_ORIGIN_X_TYPE, StyleKeys.TRANSFORM_ORIGIN_X_VALUE)} ${this.positionSide(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, StyleKeys.TRANSFORM_ORIGIN_Y_VALUE)}${z ? ` ${cssLengthAt(this.style_view, StyleKeys.TRANSFORM_ORIGIN_Z)}` : ''}`;
  }

  set transformOrigin(value: string) {
    this.applyStyleWrite('transform-origin', StyleWriteProperty.TransformOrigin, value);
  }

  /** transform-origin as fractions of a `width` x `height` box, or null when it isn't set. */
  transformOriginFraction(width: number, height: number): { x: number; y: number } | null {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.TRANSFORM_ORIGIN_STATE)) return null;
    const side = (typeKey: StyleKeys, valueKey: StyleKeys, size: number) => {
      const value = getFloat32(this.style_view, valueKey);
      if (getUint8(this.style_view, typeKey) === 1) return value / 100;
      return size > 0 ? layout.toDeviceIndependentPixels(value) / size : 0;
    };
    return { x: side(StyleKeys.TRANSFORM_ORIGIN_X_TYPE, StyleKeys.TRANSFORM_ORIGIN_X_VALUE, width), y: side(StyleKeys.TRANSFORM_ORIGIN_Y_TYPE, StyleKeys.TRANSFORM_ORIGIN_Y_VALUE, height) };
  }

  set 'transform-origin'(value: string) {
    this.transformOrigin = value;
  }

  get 'transform-origin'() {
    return this.transformOrigin;
  }

  get backdropFilter(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getBackdropFilter(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.backdropFilter;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('backdrop-filter') ?? '') : '';
  }

  set backdropFilter(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'backdrop-filter',
      value,
      () => nodeHelper().setBackdropFilter(this.nativeView, value),
      () => (this.appleStyle.backdropFilter = value),
    );
  }

  set 'backdrop-filter'(value: string) {
    this.backdropFilter = value;
  }

  get 'backdrop-filter'() {
    return this.backdropFilter;
  }

  get masonBackdrop(): string {
    if (!this.nativeView) return '';
    if (__APPLE__) return this.appleStyle.backdrop ?? '';
    return __HARMONYOS__ ? (this._windowsCss.get('-mason-backdrop') ?? '') : '';
  }

  set masonBackdrop(value: string) {
    if (!(__APPLE__ || __HARMONYOS__) || !this.nativeView) return;
    value = this.coerceCssStringValue(value);
    if (__HARMONYOS__) {
      if (!this._pseudo) this._windowsCss.set('-mason-backdrop', value);
      mason_ohos_set_system_backdrop(this.nativeView, value.trim().startsWith('system'));
      return;
    }
    if (this._pseudo) (this.nativeNode as MasonNode).setPseudoString(this._pseudo, '-mason-backdrop', value);
    else this.appleStyle.backdrop = value;
  }

  set '-mason-backdrop'(value: string) {
    this.masonBackdrop = value;
  }

  get '-mason-backdrop'() {
    return this.masonBackdrop;
  }

  get maskImage(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskImage(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskImage;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-image') ?? '') : '';
  }

  set maskImage(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-image',
      value,
      () => nodeHelper().setMaskImage(this.nativeView, value),
      () => (this.appleStyle.maskImage = value),
    );
  }

  set 'mask-image'(value: string) {
    this.maskImage = value;
  }

  get 'mask-image'() {
    return this.maskImage;
  }

  get maskSize(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskSize(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskSize;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-size') ?? '') : '';
  }

  set maskSize(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-size',
      value,
      () => nodeHelper().setMaskSize(this.nativeView, value),
      () => (this.appleStyle.maskSize = value),
    );
  }

  set 'mask-size'(value: string) {
    this.maskSize = value;
  }

  get 'mask-size'() {
    return this.maskSize;
  }

  get maskPosition(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskPosition(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskPosition;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-position') ?? '') : '';
  }

  set maskPosition(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-position',
      value,
      () => nodeHelper().setMaskPosition(this.nativeView, value),
      () => (this.appleStyle.maskPosition = value),
    );
  }

  set 'mask-position'(value: string) {
    this.maskPosition = value;
  }

  get 'mask-position'() {
    return this.maskPosition;
  }

  get maskRepeat(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskRepeat(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskRepeat;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-repeat') ?? '') : '';
  }

  set maskRepeat(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-repeat',
      value,
      () => nodeHelper().setMaskRepeat(this.nativeView, value),
      () => (this.appleStyle.maskRepeat = value),
    );
  }

  set 'mask-repeat'(value: string) {
    this.maskRepeat = value;
  }

  get 'mask-repeat'() {
    return this.maskRepeat;
  }

  get maskOrigin(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskOrigin(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskOrigin;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-origin') ?? '') : '';
  }

  set maskOrigin(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-origin',
      value,
      () => nodeHelper().setMaskOrigin(this.nativeView, value),
      () => (this.appleStyle.maskOrigin = value),
    );
  }

  set 'mask-origin'(value: string) {
    this.maskOrigin = value;
  }

  get 'mask-origin'() {
    return this.maskOrigin;
  }

  get maskClip(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskClip(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskClip;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-clip') ?? '') : '';
  }

  set maskClip(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-clip',
      value,
      () => nodeHelper().setMaskClip(this.nativeView, value),
      () => (this.appleStyle.maskClip = value),
    );
  }

  set 'mask-clip'(value: string) {
    this.maskClip = value;
  }

  get 'mask-clip'() {
    return this.maskClip;
  }

  get maskMode(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskMode(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskMode;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-mode') ?? '') : '';
  }

  set maskMode(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-mode',
      value,
      () => nodeHelper().setMaskMode(this.nativeView, value),
      () => (this.appleStyle.maskMode = value),
    );
  }

  set 'mask-mode'(value: string) {
    this.maskMode = value;
  }

  get 'mask-mode'() {
    return this.maskMode;
  }

  get maskComposite(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskComposite(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskComposite;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-composite') ?? '') : '';
  }

  set maskComposite(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-composite',
      value,
      () => nodeHelper().setMaskComposite(this.nativeView, value),
      () => (this.appleStyle.maskComposite = value),
    );
  }

  set 'mask-composite'(value: string) {
    this.maskComposite = value;
  }

  get 'mask-composite'() {
    return this.maskComposite;
  }

  get clipPath(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getClipPath(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.clipPath;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('clip-path') ?? '') : '';
  }

  set clipPath(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'clip-path',
      value,
      () => nodeHelper().setClipPath(this.nativeView, value),
      () => (this.appleStyle.clipPath = value),
    );
  }

  set 'clip-path'(value: string) {
    this.clipPath = value;
  }

  get 'clip-path'() {
    return this.clipPath;
  }

  get maskBorderSource(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskBorderSource(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskBorderSource;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-border-source') ?? '') : '';
  }

  set maskBorderSource(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-border-source',
      value,
      () => nodeHelper().setMaskBorderSource(this.nativeView, value),
      () => (this.appleStyle.maskBorderSource = value),
    );
  }

  set 'mask-border-source'(value: string) {
    this.maskBorderSource = value;
  }

  get 'mask-border-source'() {
    return this.maskBorderSource;
  }

  get maskBorderSlice(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskBorderSlice(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskBorderSlice;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-border-slice') ?? '') : '';
  }

  set maskBorderSlice(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-border-slice',
      value,
      () => nodeHelper().setMaskBorderSlice(this.nativeView, value),
      () => (this.appleStyle.maskBorderSlice = value),
    );
  }

  set 'mask-border-slice'(value: string) {
    this.maskBorderSlice = value;
  }

  get 'mask-border-slice'() {
    return this.maskBorderSlice;
  }

  get maskBorderWidth(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskBorderWidth(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskBorderWidth;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-border-width') ?? '') : '';
  }

  set maskBorderWidth(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-border-width',
      value,
      () => nodeHelper().setMaskBorderWidth(this.nativeView, value),
      () => (this.appleStyle.maskBorderWidth = value),
    );
  }

  set 'mask-border-width'(value: string) {
    this.maskBorderWidth = value;
  }

  get 'mask-border-width'() {
    return this.maskBorderWidth;
  }

  get maskBorderOutset(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskBorderOutset(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskBorderOutset;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-border-outset') ?? '') : '';
  }

  set maskBorderOutset(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-border-outset',
      value,
      () => nodeHelper().setMaskBorderOutset(this.nativeView, value),
      () => (this.appleStyle.maskBorderOutset = value),
    );
  }

  set 'mask-border-outset'(value: string) {
    this.maskBorderOutset = value;
  }

  get 'mask-border-outset'() {
    return this.maskBorderOutset;
  }

  get maskBorderRepeat(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskBorderRepeat(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskBorderRepeat;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-border-repeat') ?? '') : '';
  }

  set maskBorderRepeat(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-border-repeat',
      value,
      () => nodeHelper().setMaskBorderRepeat(this.nativeView, value),
      () => (this.appleStyle.maskBorderRepeat = value),
    );
  }

  set 'mask-border-repeat'(value: string) {
    this.maskBorderRepeat = value;
  }

  get 'mask-border-repeat'() {
    return this.maskBorderRepeat;
  }

  get maskBorderMode(): string {
    if (!this.nativeView) return '';
    if (__ANDROID__) {
      return nodeHelper().getMaskBorderMode(this.nativeView);
    }
    if (__APPLE__) {
      return this.appleStyle.maskBorderMode;
    }
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? (this._windowsCss.get('mask-border-mode') ?? '') : '';
  }

  set maskBorderMode(value: string) {
    value = this.coerceCssStringValue(value);
    this.setPseudoCssStringValue(
      'mask-border-mode',
      value,
      () => nodeHelper().setMaskBorderMode(this.nativeView, value),
      () => (this.appleStyle.maskBorderMode = value),
    );
  }

  set 'mask-border-mode'(value: string) {
    this.maskBorderMode = value;
  }

  get 'mask-border-mode'() {
    return this.maskBorderMode;
  }

  /** This box's own writing-mode (0 horizontal-tb, 1 vertical-rl, 2 vertical-lr), or -1 when it inherits. */
  get ownWritingMode(): number {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.WRITING_MODE_STATE)) return -1;
    return getUint8(this.style_view, StyleKeys.WRITING_MODE);
  }

  get writingMode(): 'horizontal-tb' | 'vertical-rl' | 'vertical-lr' {
    if (!this.style_view) return 'horizontal-tb';
    const state = getUint8(this.style_view, StyleKeys.WRITING_MODE_STATE);
    if (!state) return 'horizontal-tb';
    switch (getUint8(this.style_view, StyleKeys.WRITING_MODE)) {
      case 0:
        return 'horizontal-tb';
      case 1:
        return 'vertical-rl';
      case 2:
        return 'vertical-lr';
      default:
        return 'horizontal-tb';
    }
  }

  set writingMode(value: 'horizontal-tb' | 'vertical-rl' | 'vertical-lr') {
    let v = -1;
    switch (value) {
      case 'horizontal-tb':
        v = 0;
        break;
      case 'vertical-rl':
        v = 1;
        break;
      case 'vertical-lr':
        v = 2;
        break;
    }
    if (v === -1) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.WRITING_MODE, v);
    setUint8(this.style_view, StyleKeys.WRITING_MODE_STATE, 1);
    this.commitState(StateKeys.WRITING_MODE);
  }

  set 'writing-mode'(value: 'horizontal-tb' | 'vertical-rl' | 'vertical-lr') {
    this.writingMode = value;
  }

  get 'writing-mode'() {
    return this.writingMode;
  }

  get textOrientation(): 'mixed' | 'upright' | 'sideways' {
    if (!this.style_view) return 'mixed';
    const state = getUint8(this.style_view, StyleKeys.TEXT_ORIENTATION_STATE);
    if (!state) return 'mixed';
    switch (getUint8(this.style_view, StyleKeys.TEXT_ORIENTATION)) {
      case 1:
        return 'upright';
      case 2:
        return 'sideways';
      default:
        return 'mixed';
    }
  }

  set textOrientation(value: 'mixed' | 'upright' | 'sideways' | 'sideways-right') {
    let v = -1;
    switch (value) {
      case 'mixed':
        v = 0;
        break;
      case 'upright':
        v = 1;
        break;
      case 'sideways':
      case 'sideways-right':
        v = 2;
        break;
    }
    if (v === -1) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.TEXT_ORIENTATION, v);
    setUint8(this.style_view, StyleKeys.TEXT_ORIENTATION_STATE, 1);
    this.commitState(StateKeys.TEXT_ORIENTATION);
  }

  set 'text-orientation'(value: 'mixed' | 'upright' | 'sideways') {
    this.textOrientation = value;
  }

  get 'text-orientation'() {
    return this.textOrientation;
  }

  /** text-combine-upright: `none`, `all`, or `digits` with an optional count of 2 to 4 (2 when omitted). */
  get textCombineUpright(): string {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.TEXT_COMBINE_UPRIGHT_STATE)) return 'none';
    const value = getUint8(this.style_view, StyleKeys.TEXT_COMBINE_UPRIGHT);
    return value === 0 ? 'none' : value === 1 ? 'all' : `digits ${value}`;
  }

  set textCombineUpright(value: string) {
    const parts = String(value).trim().toLowerCase().split(/\s+/);
    let v = -1;
    if (parts.length === 1 && parts[0] === 'none') v = 0;
    else if (parts.length === 1 && parts[0] === 'all') v = 1;
    else if (parts[0] === 'digits' && parts.length <= 2) {
      const count = parts.length === 2 ? Number(parts[1]) : 2;
      if (Number.isInteger(count) && count >= 2 && count <= 4) v = count;
    }
    if (v === -1) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.TEXT_COMBINE_UPRIGHT, v);
    setUint8(this.style_view, StyleKeys.TEXT_COMBINE_UPRIGHT_STATE, 1);
    this.commitState(StateKeys.TEXT_COMBINE_UPRIGHT);
  }

  set 'text-combine-upright'(value: string) {
    this.textCombineUpright = value;
  }

  get 'text-combine-upright'() {
    return this.textCombineUpright;
  }

  /** text-spacing-trim: `normal`, `space-all`, `space-first`, `trim-start`, `trim-both`, `trim-all` or `auto`. */
  get textSpacingTrim(): string {
    if (!this.style_view || !getUint8(this.style_view, StyleKeys.TEXT_SPACING_TRIM_STATE)) return 'normal';
    return TEXT_SPACING_TRIM_VALUES[getUint8(this.style_view, StyleKeys.TEXT_SPACING_TRIM)] ?? 'normal';
  }

  set textSpacingTrim(value: string) {
    const v = TEXT_SPACING_TRIM_VALUES.indexOf(String(value).trim().toLowerCase());
    if (v === -1) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.TEXT_SPACING_TRIM, v);
    setUint8(this.style_view, StyleKeys.TEXT_SPACING_TRIM_STATE, 1);
    this.commitState(StateKeys.TEXT_SPACING_TRIM);
  }

  set 'text-spacing-trim'(value: string) {
    this.textSpacingTrim = value;
  }

  get visibility(): (typeof VISIBILITY_VALUES)[number] {
    return (this.style_view && VISIBILITY_VALUES[getUint8(this.style_view, StyleKeys.VISIBILITY)]) || 'visible';
  }

  set visibility(value: (typeof VISIBILITY_VALUES)[number]) {
    const v = VISIBILITY_VALUES.indexOf(value);
    if (v === -1 || getUint8(this.style_view, StyleKeys.VISIBILITY) === v) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.VISIBILITY, v);
    this.commitState(StateKeys.VISIBILITY);
  }

  get 'text-spacing-trim'() {
    return this.textSpacingTrim;
  }

  /** This style's values, for elements of the same type to go back to. */
  elementDefaults(): ElementDefaults {
    const bytes = Uint8Array.from(this.u8View);
    return { bytes, fontFamily: bytes[StyleKeys.FONT_FAMILY_STATE] ? this.fontFamily : undefined };
  }

  /** Copies `name` from `defaults`; over an inherited value, only one the element's defaults set. */
  restoreDefault(name: string, defaults: ElementDefaults, inherited: boolean) {
    const [state, ...ranges] = DEFAULT_SLOTS[name];
    const own = this.u8View;
    const { bytes } = defaults;
    if (inherited && !bytes[ranges[ranges.length - 1][0]]) return;
    let changed = false;
    for (const [offset, length] of ranges) {
      for (let i = offset; i < offset + length; i++) {
        if (own[i] === bytes[i]) continue;
        if (!changed) this.prepareMut();
        changed = true;
        this.u8View[i] = bytes[i];
      }
    }
    if (name === 'fontFamily' && defaults.fontFamily) this.fontFamily = defaults.fontFamily;
    if (changed) this.commitState(state);
  }

  /** Lets an inherited text property inherit again, as when its declaration is removed. */
  unsetInheritedText(name: InheritedTextProperty) {
    const [state, key] = INHERITED_TEXT_STATE[name];
    if (!this.style_view || !getUint8(this.style_view, state)) return;
    this.prepareMut();
    setUint8(this.style_view, state, 0);
    this.commitState(key);
  }

  get unicodeBidi(): string {
    if (!this.style_view) return 'normal';
    const state = getUint8(this.style_view, StyleKeys.UNICODE_BIDI_STATE);
    if (!state) return 'normal';
    switch (getUint8(this.style_view, StyleKeys.UNICODE_BIDI)) {
      case 0:
        return 'normal';
      case 1:
        return 'embed';
      case 2:
        return 'bidi-override';
      case 3:
        return 'isolate';
      case 4:
        return 'isolate-override';
      case 5:
        return 'plaintext';
      default:
        return 'normal';
    }
  }

  set unicodeBidi(value: string) {
    let v = -1;
    switch (value) {
      case 'normal':
        v = 0;
        break;
      case 'embed':
        v = 1;
        break;
      case 'bidi-override':
        v = 2;
        break;
      case 'isolate':
        v = 3;
        break;
      case 'isolate-override':
        v = 4;
        break;
      case 'plaintext':
        v = 5;
        break;
    }
    if (v === -1) return;
    this.prepareMut();
    setUint8(this.style_view, StyleKeys.UNICODE_BIDI, v);
    setUint8(this.style_view, StyleKeys.UNICODE_BIDI_STATE, 1);
    this.commitState(StateKeys.UNICODE_BIDI);
  }

  set 'unicode-bidi'(value: string) {
    this.unicodeBidi = value;
  }

  get 'unicode-bidi'() {
    return this.unicodeBidi;
  }

  get outline(): string {
    return `${this.outlineWidth} ${this.outlineStyle} ${this.outlineColor}`;
  }

  set outline(value: string) {
    this.applyStyleWrite('outline', StyleWriteProperty.Outline, value);
  }

  get outlineWidth(): string {
    const width = this.style_view ? getFloat32(this.style_view, StyleKeys.OUTLINE_WIDTH) : -1;
    return width < 0 ? 'medium' : `${layout.toDeviceIndependentPixels(width)}px`;
  }

  set outlineWidth(value: string | number) {
    this.applyStyleWrite('outline-width', StyleWriteProperty.OutlineWidth, value);
  }

  get outlineStyle(): string {
    const code = this.style_view ? getUint8(this.style_view, StyleKeys.OUTLINE_STYLE) : 0;
    return code === 1 ? 'auto' : (BORDER_STYLE_VALUES[code] ?? 'none');
  }

  set outlineStyle(value: string) {
    this.applyStyleWrite('outline-style', StyleWriteProperty.OutlineStyle, value);
  }

  get outlineColor(): string {
    const argb = this.style_view ? getUint32(this.style_view, StyleKeys.OUTLINE_COLOR) : DECORATION_COLOR_UNSET;
    return argb === DECORATION_COLOR_UNSET ? 'currentcolor' : argbToCss(argb);
  }

  set outlineColor(value: string | Color) {
    this.applyStyleWrite('outline-color', StyleWriteProperty.OutlineColor, value instanceof Color ? value.hex : value);
  }

  get outlineOffset(): string {
    return `${this.style_view ? layout.toDeviceIndependentPixels(getFloat32(this.style_view, StyleKeys.OUTLINE_OFFSET)) : 0}px`;
  }

  set outlineOffset(value: string | number) {
    this.applyStyleWrite('outline-offset', StyleWriteProperty.OutlineOffset, value);
  }

  get caretColor(): string {
    if (!this.style_view) return 'auto';
    const state = getUint8(this.style_view, StyleKeys.CARET_COLOR_STATE);
    if (!state) return 'auto';
    const argb = getUint32(this.style_view, StyleKeys.CARET_COLOR);
    if (argb === 0) return 'auto';
    return argbToCss(argb);
  }

  set caretColor(value: string | number) {
    if (!this.style_view) return;
    this.prepareMut();
    if (value === 'auto') {
      setUint32(this.style_view, StyleKeys.CARET_COLOR, 0);
      setUint8(this.style_view, StyleKeys.CARET_COLOR_STATE, 1);
    } else {
      const normalized = normalizeColorValue(value);
      if (normalized == null) return;
      // 0 is `auto`, so a fully transparent caret is stored as transparent white: as invisible, but distinct.
      setUint32(this.style_view, StyleKeys.CARET_COLOR, normalized === 0 ? 0x00ffffff : normalized);
      setUint8(this.style_view, StyleKeys.CARET_COLOR_STATE, 1);
    }
    this.commitState(StateKeys.CARET_COLOR);
  }

  set 'caret-color'(value: string | number) {
    this.caretColor = value;
  }

  get 'caret-color'() {
    return this.caretColor;
  }

  toJSON() {
    return {
      display: this.display,
      position: this.position,
      flexDirection: this.flexDirection,
      flexWrap: this.flexWrap,
      justifyContent: this.justifyContent,
      alignItems: this.alignItems,
      alignContent: this.alignContent,
      alignSelf: this.alignSelf,
      flexGrow: this.flexGrow,
      minWidth: this.minWidth,
      minHeight: this.minHeight,
      maxWidth: this.maxWidth,
      maxHeight: this.maxHeight,
      width: this.width,
      height: this.height,
      inset: {
        left: this.left,
        right: this.right,
        top: this.top,
        bottom: this.bottom,
      },
      margin: {
        left: this.marginLeft,
        right: this.marginRight,
        top: this.marginTop,
        bottom: this.marginBottom,
      },
      padding: {
        left: this.paddingLeft,
        right: this.paddingRight,
        top: this.paddingTop,
        bottom: this.paddingBottom,
      },
      aspectRatio: this.aspectRatio,
      flexBasis: this.flexBasis,
      overflow: this.overflow,
      flexShrink: this.flexShrink,
      scrollBarWidth: this.scrollBarWidth,
      gap: this.gap,
      gridArea: this.gridArea,
      gridAutoFlow: this.gridAutoFlow,
      gridLanesDirection: this.gridLanesDirection,
      fitTolerance: this.fitTolerance,
      gridAutoColumns: this.gridAutoColumns,
      gridAutoRows: this.gridAutoRows,
      gridColumn: this.gridColumn,
      gridRow: this.gridRow,
      gridTemplateRows: this.gridTemplateRows,
      gridTemplateColumns: this.gridTemplateColumns,
      filter: this.filter,
      zIndex: this.zIndex,
      isolation: this.isolation,
      mixBlendMode: this.mixBlendMode,
      backgroundColor: this.backgroundColor,
      objectPosition: this.objectPosition,
      borderStyle: this.borderStyle,
      writingMode: this.writingMode,
      textOrientation: this.textOrientation,
      textCombineUpright: this.textCombineUpright,
      textSpacingTrim: this.textSpacingTrim,
      unicodeBidi: this.unicodeBidi,
      hyphens: this.hyphens,
      caretColor: this.caretColor,
      outline: this.outline,
      outlineOffset: this.outlineOffset,
      wordSpacing: this.wordSpacing,
      fontStretch: this.fontStretch,
      textIndent: this.textIndent,
      lineClamp: this.lineClamp,
      transformOrigin: this.transformOrigin,
    };
  }
}

const SNAP_AXES = ['none', 'x', 'y', 'both', 'block', 'inline'];
const SNAP_ALIGNS = ['none', 'start', 'center', 'end'];

const cssLengthAt = (view: DataView, key: number) => `${+layout.toDeviceIndependentPixels(getFloat32(view, key)).toFixed(3)}px`;
const tableFlag = (view: DataView, flag: number) => (getUint8(view, StyleKeys.TABLE_FLAGS) & flag) !== 0;

const spaceFlag = (view: DataView, flag: number) => (getUint8(view, StyleKeys.SPACE_3D) & flag) !== 0;

const WRITTEN_TEXT: Record<string, (view: DataView) => string> = {
  'scroll-snap-type': (view) => {
    const code = getUint8(view, StyleKeys.SCROLL_SNAP_TYPE);
    return SNAP_AXES[code & 7] + (code & StyleKeys.SCROLL_SNAP_MANDATORY ? ' mandatory' : '');
  },
  'scroll-snap-align': (view) => {
    const code = getUint8(view, StyleKeys.SCROLL_SNAP_ALIGN);
    const [block, inline] = [SNAP_ALIGNS[code & 3], SNAP_ALIGNS[(code >> 2) & 3]];
    return block === inline ? block : `${block} ${inline}`;
  },
  'scroll-snap-stop': (view) => (getUint8(view, StyleKeys.SCROLL_SNAP_ALIGN) & 0x10 ? 'always' : 'normal'),
  'border-collapse': (view) => (tableFlag(view, StyleKeys.TABLE_COLLAPSE) ? 'collapse' : 'separate'),
  'caption-side': (view) => (tableFlag(view, StyleKeys.TABLE_CAPTION_BOTTOM) ? 'bottom' : 'top'),
  'table-layout': (view) => (tableFlag(view, StyleKeys.TABLE_FIXED) ? 'fixed' : 'auto'),
  'border-spacing': (view) => {
    const [x, y] = [cssLengthAt(view, StyleKeys.BORDER_SPACING_X), cssLengthAt(view, StyleKeys.BORDER_SPACING_Y)];
    return x === y ? x : `${x} ${y}`;
  },
  perspective: (view) => (getFloat32(view, StyleKeys.PERSPECTIVE) > 0 ? cssLengthAt(view, StyleKeys.PERSPECTIVE) : 'none'),
  'perspective-origin': (view) => {
    if (!spaceFlag(view, StyleKeys.SPACE_ORIGIN)) return '50% 50%';
    const side = (type: number, value: number) => (getUint8(view, type) === 1 ? `${+getFloat32(view, value).toFixed(3)}%` : cssLengthAt(view, value));
    return `${side(StyleKeys.PERSPECTIVE_ORIGIN_X_TYPE, StyleKeys.PERSPECTIVE_ORIGIN_X_VALUE)} ${side(StyleKeys.PERSPECTIVE_ORIGIN_Y_TYPE, StyleKeys.PERSPECTIVE_ORIGIN_Y_VALUE)}`;
  },
  'transform-style': (view) => (spaceFlag(view, StyleKeys.SPACE_PRESERVE) ? 'preserve-3d' : 'flat'),
  'backface-visibility': (view) => (spaceFlag(view, StyleKeys.SPACE_HIDDEN_BACK) ? 'hidden' : 'visible'),
};
(['top', 'right', 'bottom', 'left'] as const).forEach((side, i) => {
  WRITTEN_TEXT[`scroll-padding-${side}`] = (view) => (getUint8(view, StyleKeys.SCROLL_PADDING_PERCENT) & (1 << i) ? `${+(getFloat32(view, StyleKeys.SCROLL_PADDING_TOP + i * 4) * 100).toFixed(3)}%` : cssLengthAt(view, StyleKeys.SCROLL_PADDING_TOP + i * 4));
  WRITTEN_TEXT[`scroll-margin-${side}`] = (view) => cssLengthAt(view, StyleKeys.SCROLL_MARGIN_TOP + i * 4);
});

for (const cssName of Object.keys(WRITTEN_TEXT)) {
  Object.defineProperty(Style.prototype, toCamelCase(cssName), {
    configurable: true,
    get(this: Style) {
      const view = this['style_view'];
      return view ? WRITTEN_TEXT[cssName](view) : '';
    },
    set(this: Style, value: string | number) {
      this['applyStyleWrite'](cssName, STYLE_WRITES[cssName], value);
    },
  });
}

{
  const proto = Style.prototype as unknown as Record<string, unknown>;
  const names = Object.getOwnPropertyNames(proto);
  for (let i = 0; i < names.length; i++) {
    const name = names[i];
    const descriptor = Object.getOwnPropertyDescriptor(proto, name);
    const set = descriptor?.set;
    if (!set) continue;
    Object.defineProperty(proto, name, {
      ...descriptor,
      set(this: object, value: unknown) {
        if (typeof value === 'number') {
          if (viewportStyles.size !== 0) viewportWrites.get(this)?.delete(name);
          set.call(this, value);
          return;
        }
        beginStyleWrite(this, name, value);
        try {
          set.call(this, value);
        } finally {
          endStyleWrite();
        }
      },
    });
  }
}

/** `grid-auto-flow` as its buffer value: `row`/`column` and `dense`, in either order. */
export function gridAutoFlowFromString(value: unknown): number | undefined {
  if (typeof value !== 'string') {
    return undefined;
  }
  const tokens = value.trim().toLowerCase().split(/\s+/);
  if (tokens.length === 0 || tokens.length > 2 || new Set(tokens).size !== tokens.length) {
    return undefined;
  }
  let column = false;
  let dense = false;
  for (const token of tokens) {
    if (token === 'dense') {
      dense = true;
    } else if (token === 'column') {
      column = true;
    } else if (token !== 'row') {
      return undefined;
    }
  }
  if (tokens.length === 2 && !dense) {
    return undefined;
  }
  return (column ? 1 : 0) + (dense ? 2 : 0);
}
