declare namespace NativeScript.Mason {
  enum Display { None = 0, Flex = 1, Grid = 2, Block = 3, Inline = 4, InlineBlock = 5, InlineFlex = 6, InlineGrid = 7 }
  enum Position { Static = 0, Relative = 1, Absolute = 2, Fixed = 3, Sticky = 4 }
  enum Direction { Inherit = 0, Ltr = 1, Rtl = 2 }
  enum FlexDirection { Row = 0, Column = 1, RowReverse = 2, ColumnReverse = 3 }
  enum FlexWrap { NoWrap = 0, Wrap = 1, WrapReverse = 2 }
  enum Overflow { Visible = 0, Hidden = 1, Scroll = 2, Clip = 3, Auto = 4 }
  enum AlignItems { Normal = -1, Start = 0, End = 1, Center = 2, Baseline = 3, Stretch = 4, FlexStart = 5, FlexEnd = 6 }
  enum AlignSelf { Normal = -1, Start = 0, End = 1, Center = 2, Baseline = 3, Stretch = 4, FlexStart = 5, FlexEnd = 6 }
  enum AlignContent { Normal = -1, Start = 0, End = 1, Center = 2, Stretch = 3, SpaceBetween = 4, SpaceAround = 5, SpaceEvenly = 6, FlexStart = 7, FlexEnd = 8 }
  enum JustifyItems { Normal = -1, Start = 0, End = 1, Center = 2, Baseline = 3, Stretch = 4, FlexStart = 5, FlexEnd = 6 }
  enum JustifySelf { Normal = -1, Start = 0, End = 1, Center = 2, Baseline = 3, Stretch = 4, FlexStart = 5, FlexEnd = 6 }
  enum JustifyContent { Normal = -1, Start = 0, End = 1, Center = 2, Stretch = 3, SpaceBetween = 4, SpaceAround = 5, SpaceEvenly = 6, FlexStart = 7, FlexEnd = 8 }
  enum GridAutoFlow { Row = 0, Column = 1, RowDense = 2, ColumnDense = 3 }
  enum BoxSizing { BorderBox = 0, ContentBox = 1 }
  enum TextAlign { Auto = 0, Left = 1, Right = 2, Center = 3, Justify = 4, Start = 5, End = 6 }
  enum DimensionType { Auto = 0, Points = 1, Percent = 2 }
  enum AvailableSpaceType { Definite = 0, MinContent = 1, MaxContent = 2 }
  enum PseudoState {
    Default = 0x00,
    Hover = 0x01,
    Active = 0x02,
    Focus = 0x04,
    FocusWithin = 0x08,
    FocusVisible = 0x10,
    Disabled = 0x40,
    Checked = 0x80,
  }

  // Int64 measure result is surfaced to JS as a number; pack/unpack via MeasureOutput.
  type MeasureFunc = (knownWidth: number, knownHeight: number, availableWidth: number, availableHeight: number) => number;

  class MeasureOutput {
    static Make(width: number, height: number): number;
    static GetWidth(measureOutput: number): number;
    static GetHeight(measureOutput: number): number;
  }

  class Layout {
    readonly X: number;
    readonly Y: number;
    readonly Width: number;
    readonly Height: number;
    readonly BorderTop: number;
    readonly BorderRight: number;
    readonly BorderBottom: number;
    readonly BorderLeft: number;
    readonly MarginTop: number;
    readonly MarginRight: number;
    readonly MarginBottom: number;
    readonly MarginLeft: number;
    readonly PaddingTop: number;
    readonly PaddingRight: number;
    readonly PaddingBottom: number;
    readonly PaddingLeft: number;
    readonly ContentWidth: number;
    readonly ContentHeight: number;
    readonly ScrollbarWidth: number;
    readonly ScrollbarHeight: number;
    readonly Order: number;
    readonly HasChildren: boolean;
    // IVectorView<Layout> — has .Size and .GetAt(i).
    readonly Children: { Size: number; GetAt(index: number): Layout };
  }

  class Style {
    SetWithValues(
      display: number, position: number, direction: number, flexDirection: number,
      flexWrap: number, overflow: number, alignItems: number, alignSelf: number,
      alignContent: number, justifyItems: number, justifySelf: number, justifyContent: number,
      insetLeftType: number, insetLeftValue: number, insetRightType: number, insetRightValue: number,
      insetTopType: number, insetTopValue: number, insetBottomType: number, insetBottomValue: number,
      marginLeftType: number, marginLeftValue: number, marginRightType: number, marginRightValue: number,
      marginTopType: number, marginTopValue: number, marginBottomType: number, marginBottomValue: number,
      paddingLeftType: number, paddingLeftValue: number, paddingRightType: number, paddingRightValue: number,
      paddingTopType: number, paddingTopValue: number, paddingBottomType: number, paddingBottomValue: number,
      borderLeftType: number, borderLeftValue: number, borderRightType: number, borderRightValue: number,
      borderTopType: number, borderTopValue: number, borderBottomType: number, borderBottomValue: number,
      flexGrow: number, flexShrink: number, flexBasisType: number, flexBasisValue: number,
      widthType: number, widthValue: number, heightType: number, heightValue: number,
      minWidthType: number, minWidthValue: number, minHeightType: number, minHeightValue: number,
      maxWidthType: number, maxWidthValue: number, maxHeightType: number, maxHeightValue: number,
      gapRowType: number, gapRowValue: number, gapColumnType: number, gapColumnValue: number,
      aspectRatio: number,
      gridAutoRows: string, gridAutoColumns: string, gridAutoFlow: number,
      gridColumn: string, gridColumnStart: string, gridColumnEnd: string,
      gridRow: string, gridRowStart: string, gridRowEnd: string,
      gridTemplateRows: string, gridTemplateColumns: string,
      overflowX: number, overflowY: number, scrollbarWidth: number, textAlign: number,
      boxSizing: number, gridArea: string, gridTemplateAreas: string): void;

    UpdateGrid(
      gridAutoRows: string, gridAutoColumns: string, gridColumn: string,
      gridColumnStart: string, gridColumnEnd: string, gridRow: string,
      gridRowStart: string, gridRowEnd: string, gridTemplateRows: string,
      gridTemplateColumns: string, gridArea: string, gridTemplateAreas: string): void;

    PrepareForMutation(): void;
    // IVectorView<UInt8>.
    GetStyleBuffer(): { Size: number; GetAt(index: number): number };
    // Live, mutable style buffer (IBuffer -> writable ArrayBuffer). Write StyleKeys offsets, then
    // call the owning element's SyncStyle.
    readonly Values: any;

    readonly GridAreaCss: string;
    readonly GridTemplateAreasCss: string;
    readonly GridAutoRowsCss: string;
    readonly GridAutoColumnsCss: string;
    readonly GridColumnCss: string;
    readonly GridColumnStartCss: string;
    readonly GridColumnEndCss: string;
    readonly GridRowCss: string;
    readonly GridRowStartCss: string;
    readonly GridRowEndCss: string;
    readonly GridTemplateRowsCss: string;
    readonly GridTemplateColumnsCss: string;
  }

  class Node {
    AddChild(child: Node): void;
    Prepend(child: Node): void;
    AddChildAt(child: Node, index: number): void;
    InsertChildBefore(child: Node, reference: Node): void;
    InsertChildAfter(child: Node, reference: Node): void;
    ReplaceChildAt(child: Node, index: number): Node;
    RemoveChild(child: Node): Node;
    RemoveChildAt(index: number): Node;
    RemoveChildren(): void;
    GetChildAt(index: number): Node;
    SetChildren(children: Node[]): void;
    AddChildren(children: Node[]): void;
    PrependChildren(children: Node[]): void;
    IsChildrenSame(children: Node[]): boolean;

    IsDirty(): boolean;
    MarkDirty(): void;
    IsEqual(other: Node): boolean;

    PseudoStates: number;
    HasPseudoState(flag: number): boolean;
    PreparePseudoBuffer(flags: number): any;

    readonly Style: Style;

    SetMeasure(callback: MeasureFunc): void;
    RemoveMeasure(): void;

    Compute(): void;
    ComputeWH(width: number, height: number): void;
    ComputeSize(widthType: AvailableSpaceType, widthValue: number, heightType: AvailableSpaceType, heightValue: number): void;
    ComputeMaxContent(): void;
    ComputeMinContent(): void;

    GetLayout(): Layout;
    ComputeAndLayout(): Layout;
    ComputeWHAndLayout(width: number, height: number): Layout;
    ComputeMaxContentAndLayout(): Layout;
    ComputeMinContentAndLayout(): Layout;

    PrintTree(): void;
    Destroy(): void;
  }

  class Mason {
    constructor();
    static Instance(): Mason;
    Clear(): void;
    SetDeviceScale(scale: number): void;
    Preflight: boolean;
    CreateNode(anonymous: boolean): Node;
    CreateTextNode(anonymous: boolean): Node;
    CreateImageNode(): Node;
    CreateButtonNode(): Node;
    CreateLineBreakNode(): Node;
    CreateListItemNode(): Node;
    PrintTree(node: Node): void;
    // The element's own (unshared) style buffer.
    StyleValues(element: IMasonElement): any;
    // A core (non-Mason) child's leaf style buffer, and its commit.
    ForeignStyleValues(element: any): any;
    SyncForeignStyle(element: any, d0: number, d1: number, d2: number, d3: number): void;
    ReparentChild(parent: any, child: any, index: number): void;
    RemoveChild(parent: any, child: any): void;
    /** Inserts a TextNode or element at `index` among an element's children (-1 appends); inline ones share a Text. */
    InsertContent(parent: any, item: any, index: number): void;
    RemoveContent(parent: any, item: any): void;
    ClearContent(parent: any): void;
    FlushContent(): void;
    SetContentFont(element: any, families: string): void;
    // Percentage size (0-1, NaN clears) of a core (non-Mason) child.
    SetPercentWidth(element: any, fraction: number): void;
    SetPercentHeight(element: any, fraction: number): void;
    // Events Mason dispatches (click), bubbling through the element tree; returns a listener id.
    AddEventListener(element: any, type: string, listener: any): number;
    ElementFromPoint(element: any, x: number, y: number): any;
    RemoveEventListener(element: any, type: string, id: number): void;
    // CSS pointer-events: 0 auto, 1 none (the element itself takes no input, its children still can).
    SetPointerEvents(element: any, value: number): void;
    // INT32_MIN for an element without a tabindex.
    SetTabIndex(element: any, value: number): void;
    // `disabled` on a control: it takes no focus, keys or clicks.
    SetDisabled(element: any, disabled: boolean): void;
    // `role` or an `aria-*` attribute; an empty value clears it.
    SetAria(element: any, name: string, value: string): void;
    // CSS `cursor`; empty for an element that takes its parent's.
    SetCursor(element: any, name: string): void;
    // The tooltip; empty for none.
    RequestViewport(element: any): void;
    SetListPosition(element: any, position: number, count: number): void;
    SetTitle(element: any, text: string): void;
    Focus(element: any): boolean;
    Blur(element: any): void;
    IsFocusVisible(element: any): boolean;
    SetFocusRing(element: any, on: boolean): void;
    SetPointerCapture(element: any, pointerId: number): boolean;
    ReleasePointerCapture(element: any, pointerId: number): void;
    HasPointerCapture(element: any, pointerId: number): boolean;
    // Scroll offsets and sizes in DIPs; NaN keeps an axis in ScrollTo.
    ScrollLeft(element: any): number;
    ClientRects(element: any): string;
    SetUserSelect(element: any, value: number): void;
    SelectionText(): string;
    SelectionRects(): string;
    Select(element: any): void;
    OffsetBox(element: any, ancestor: any): string;
    ScrollTop(element: any): number;
    ScrollWidth(element: any): number;
    ScrollHeight(element: any): number;
    ClientWidth(element: any): number;
    ClientHeight(element: any): number;
    ScrollTo(element: any, left: number, top: number, smooth: boolean): void;
    // By an amount; NaN keeps an axis.
    ScrollRelative(element: any, left: number, top: number, smooth: boolean): void;
    // block/inlineMode: 0 start, 1 center, 2 end, 3 nearest.
    ScrollIntoView(element: any, block: number, inlineMode: number, smooth: boolean): void;
    HostRoot(element: any): any;
    ReleaseRoot(element: any): void;
  }

  // Implemented by every Mason element (View + the leaf controls). A parent View pulls any child's
  // Node into the layout tree through this.
  interface IMasonElement {
    readonly Node: Node;
    readonly Style: Style;
    SyncStyle(d0: number, d1: number, d2: number, d3: number): void;
  }

  // Rasterized visual result (Image + size + overhang) returned by Css.CreateShadow/CreateBorder.
  class CssImageResult {
    readonly Image: any;
    readonly Width: number;
    readonly Height: number;
    readonly Overhang: number;
  }

  // Visual CSS helpers driven by the .windows.ts layer. Colors are 0xAARRGGBB.
  class Css {
    static ApplyBackground(element: any, argb: number): void;
    static ClearBackground(element: any): void;
    static ApplyRadialGradientAt(element: any, centerX: number, centerY: number, radiusX: number, radiusY: number, stops: string, interpolation: string): void;
    static ApplyOpacity(element: any, opacity: number): void;
    static ApplyTransform(element: any, m11: number, m12: number, m21: number, m22: number, offsetX: number, offsetY: number): void;
    static ClearTransform(element: any): void;
    /** A CSS transform as written, for a width x height box; lengths resolve against `em` and `rem` (DIPs). */
    static SetTransform(element: any, value: string, width: number, height: number, em: number, rem: number): void;
    static ApplyCornerRadius(element: any, offsetX: number, offsetY: number, width: number, height: number, radiusX: number, radiusY: number): void;
    static ClearClip(element: any): void;
    static CreateShadow(width: number, height: number, blurRadius: number, spread: number, cornerRadius: number, offsetX: number, offsetY: number, argb: number): CssImageResult;
    static CreateBorder(width: number, height: number, topWidth: number, rightWidth: number, bottomWidth: number, leftWidth: number, topArgb: number, rightArgb: number, bottomArgb: number, leftArgb: number, cornerRadius: number): CssImageResult;
    static ApplyLinearGradient(element: any, angleDegrees: number, cornerX: number, cornerY: number, stops: string, interpolation: string): void;
    static ApplyRadialGradient(element: any, stops: string, interpolation: string): void;
    static ReparentChild(parent: any, child: any, index: number): void;
    static RemoveChild(parent: any, child: any): void;
    static ApplyShadow(element: any, offsetX: number, offsetY: number, blurRadius: number, argb: number, cornerRadius: number): void;
    /** box-shadow as written; lengths resolve against `em` and `rem` (DIPs), colours default to `currentColor`. */
    static SetBoxShadow(element: any, shadows: string, currentColor: number, em: number, rem: number): void;
    /** The filter as written; lengths resolve against `em` and `rem` (DIPs), drop-shadows default to `currentColor`. */
    static SetFilter(element: any, filter: string, currentColor: number, em: number, rem: number): void;
    static SetBackdropFilter(element: any, filter: string, currentColor: number, em: number, rem: number): void;
    static SetMask(element: any, spec: string): void;
    static SetBorderImage(element: any, spec: string): void;
    /** -1 when invalid, else the shorthand colour: 2^32 + argb, 2^33 for currentColor, 0 for none. */
    static SetBackground(element: any, property: number, value: string): number;
    static ApplyStyle(element: any, property: number, value: string, em: number, rem: number): boolean;
    static ApplyDeclarations(element: any, block: string, em: number, rem: number): string;
    static SetAppFolder(path: string): void;
    static SetTransformOrigin(element: any, x: number, y: number): void;
    static SetTransforms(element: any, scaleX: number, scaleY: number, angle: number, translateX: number, translateY: number, originX: number, originY: number): void;
    static ClearShadow(element: any): void;
  }

  // A Mason-laid-out WinUI panel (a Microsoft.UI.Xaml.Controls.Panel) — the Windows analogue of the
  // iOS MasonUIView / Android View. Owns a Node and runs Mason layout in its Measure/Arrange
  // overrides. NodeKind: 0 generic/flex, 1 text, 2 image, 3 button, 4 list-item.
  class View /* extends Microsoft.UI.Xaml.Controls.Panel, implements IMasonElement */ {
    constructor();
    constructor(nodeKind: number);
    readonly Node: Node;
    readonly Style: Style;
    readonly NodeKind: number;
    Invalidate(): void;
    /** <details>/<summary>: 0 none, 1 details, 2 summary. */
    Role: number;
    Open: boolean;
    readonly Details: View | null;
  }

  // Text leaf — hosts a TextBlock; Mason text node sized from the text's natural size.
  class Text /* Panel, IMasonElement */ {
    constructor();
    // A button: laid out as a button node, focusable, and exposed with the button role.
    static CreateButton(): Text;
    readonly IsButton: boolean;
    // Dims a held button; off when it styles :active itself.
    DimsWhenPressed: boolean;
    // A button activated by Enter, Space or UI Automation's Invoke (a RoutedEventHandler).
    Invoked: any;
    static DirectWrite: boolean;
    // Scale text with the Windows "Text size" setting as XAML text does (on by default).
    static IsTextScaleFactorEnabled: boolean;
    readonly Node: Node;
    readonly Style: Style;
    Content: string;
    FontSize: number;
    // CSS font-family list.
    SetFontFamily(families: string): void;
    // Inline-run management: runs are TextNode descriptors composed into the TextBlock's Inlines.
    // All text styling is read from the live style buffer on SyncStyle (no per-property setters).
    SetRun(run: TextNode, index: number): void;
    RemoveRun(run: TextNode): void;
    ClearRuns(): void;
    // A nested text element rendered inside this one's runs; the index counts runs and nested elements.
    SetInlineText(child: Text, index: number): void;
    RemoveInlineText(child: Text): void;
    // An inline-level element placed in the text and arranged where the text puts it.
    SetInlineBox(child: any, index: number): void;
    RemoveInlineBox(child: any): void;
    // Holds a block's inline content, so it is never an event target.
    IsAnonymous: boolean;
    // An <a>, exposed to UI Automation as a hyperlink.
    IsLink: boolean;
    IsListItem: boolean;
    SetFontFeatureSettings(value: string): void;
    SetTextShadow(shadows: string, currentColor: number, em: number, rem: number): void;
  }

  // Frame and layout-pass counters for benchmarks; JS-assigned EventHandler<Object> handlers never fire.
  class Diagnostics {
    static readonly FrameCount: number;
    static WatchLayout(element: any): void;
    static readonly LayoutPassCount: number;
  }

  // Image leaf — hosts an Image; Source is a uri/path.
  class Image /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
    Source: string;
  }

  // Button leaf — hosts a Button; Content is the label.
  class Button /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
    Content: string;
  }

  // Line break — zero-size leaf backed by a line-break node (inline flow).
  class Br /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
  }

  // List item — a container backed by a list-item node.
  class Li /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
    Invalidate(): void;
  }

  // <ul>/<ol> container.
  class List /* Panel, IMasonElement */ {
    constructor();
    constructor(ordered: boolean);
    readonly Node: Node;
    readonly Style: Style;
    readonly Ordered: boolean;
    Invalidate(): void;
  }

  // Inline text node (DOM text node).
  class TextNode /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
    Data: string;
    SetColor(argb: number): void;
    SetFontSize(px: number): void;
    SetFontWeight(weight: number): void;
    SetLineHeight(multiplier: number): void;
    SetLetterSpacing(px: number): void;
    SetBreak(isBreak: boolean): void;
  }

  // <textarea> — native multiline TextBox.
  class TextArea /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
    Value: string;
    Placeholder: string;
    Rows: number;
    Cols: number;
    MaxLength: number;
    ReadOnly: boolean;
    readonly SelectionStart: number;
    readonly SelectionEnd: number;
    Select(start: number, end: number): void;
    SetFontFamily(families: string): void;
    SetPlaceholderColor(argb: number): void;
    ClearPlaceholderColor(): void;
    AddEventListener(type: string, listener: any): number;
    RemoveEventListener(type: string, id: number): boolean;
  }

  // <input> — hosts a stock control chosen by Type (MasonInputType raw value).
  class Input /* Panel, IMasonElement */ {
    constructor();
    readonly Node: Node;
    readonly Style: Style;
    Type: number;
    Value: string;
    Checked: boolean;
    AppearanceNone: boolean;
    Placeholder: string;
    Multiple: boolean;
    Accept: string;
    MaxLength: number;
    ReadOnly: boolean;
    readonly SelectionStart: number;
    readonly SelectionEnd: number;
    Select(start: number, end: number): void;
    Options: string;
    SelectedIndex: number;
    SetBounds(min: string, max: string, step: string): void;
    ActivateControl(): void;
    SetFontFamily(families: string): void;
    SetPlaceholderColor(argb: number): void;
    ClearPlaceholderColor(): void;
    AddEventListener(type: string, listener: any): number;
    RemoveEventListener(type: string, id: number): boolean;
  }
}

// Platform build-time flag (defined by the @nativescript/windows webpack config, like __APPLE__).
declare const __WINDOWS__: boolean;
declare const __XBOX__: boolean;

// @nativescript/windows runtime WinRT interop helpers (present when running on Windows).
declare const NSWinRT: {
  toPromise<T = any>(op: any): Promise<T>;
  asDelegate(typeName: string, fn: (...args: any[]) => any): any;
  asDelegate(fn: (...args: any[]) => any): any;
};
