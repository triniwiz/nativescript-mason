# Tables

`<table>` and its parts lay out as in a browser: columns as wide as their content needs, cells that span, headers, captions and shared borders.

```html
<table class="prices">
  <caption>Prices</caption>
  <thead>
    <tr><th>Item</th><th>Price</th></tr>
  </thead>
  <tbody>
    <tr><td>Coffee</td><td class="number">3.50</td></tr>
    <tr><td>Croissant</td><td class="number">2.80</td></tr>
  </tbody>
</table>
```

```css
.prices { width: 100%; border-collapse: collapse; }
.prices th, .prices td { padding: 8px 12px; border-bottom: 1px solid #ddd; }
.prices .number { text-align: right; }
```

A table is for tabular data. For the layout of a page or a card use [grid](/styling/grid) or [flexbox](/styling/flexbox), which are also cheaper: a table reads all of its cells to size its columns. For hundreds of rows or more, a [list](/elements/lists) recycles them.

## Elements

| Tag | `display` | Defaults |
| --- | --- | --- |
| `table` | `table` | `border-spacing: 2px`; cells without a `vertical-align` are centred |
| `caption` | `table-caption` | `text-align: center` |
| `thead`, `tbody`, `tfoot` | `table-header-group`, `table-row-group`, `table-footer-group` | The header comes first and the footer last, wherever they are written |
| `tr` | `table-row` | |
| `td` | `table-cell` | `padding: 1px` |
| `th` | `table-cell` | `padding: 1px`, bold, centred |
| `col`, `colgroup` | `table-column`, `table-column-group` | |

`td` and `th` take `colspan` and `rowspan`, up to 254 each; `rowspan="0"` reaches the end of the row group. `col` and `colgroup` take `span`. In code the attributes are the `colSpan`, `rowSpan` and `span` properties.

Any element can be a part of a table through its `display`, and `inline-table` puts a table in a line of text. Missing parts are filled in, so a cell needs no row around it.

## Properties

| Property | Values | |
| --- | --- | --- |
| `border-spacing` | one or two lengths | Between the cells and around them |
| `border-collapse` | `separate` (default), `collapse` | Whether neighbours share their border; the wider one wins |
| `caption-side` | `top` (default), `bottom` | |
| `table-layout` | `auto` (default), `fixed` | `fixed` sizes the columns from the first row and `<col>`s, without looking at the rest |
| `vertical-align` | `top`, `middle`, `bottom`, `baseline` | On a cell, a row or a row group |

Set the first four on the table itself; they are not inherited from further up. `caption-side` also works on the caption.

`width` on a cell or a `<col>` is the least its column gets, and percentages share out the table's width. A height on a row is a minimum too. A table without a width is as wide as its content needs, up to the space there is.

## Backgrounds

A background on a `<tr>`, `<tbody>` or `<col>` is painted behind its cells and not between them. With `border-collapse: collapse` there is no space between them.

```css
tr.selected { background-color: #e8f0fe; }
```

## Differences from browsers

- `visibility: collapse` on a `<col>`, and the old attributes (`cellpadding`, `cellspacing`, `align`, `valign`, `bgcolor`) are ignored.
- Borders of `<col>`s aren't drawn. In a table with separate borders neither are those of rows and row groups, as in browsers.
- Percentage padding in a cell is 0.
- On iOS a gradient or an image behind a row stops at the row's edge in a cell that spans further.
- Windows needs a rebuilt engine.
