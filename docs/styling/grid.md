# Grid

`display: grid` (or `inline-grid`) makes an element a CSS grid container, laid out by the [Taffy](https://github.com/DioxusLabs/taffy) grid algorithm. For masonry, see [Grid lanes](#grid-lanes).

```html
<div class="gallery">
  <img src="~/images/1.jpg" />
  <img src="~/images/2.jpg" />
  <img src="~/images/3.jpg" />
</div>
```

```css
.gallery {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}
```

## Container properties

| Property | Values |
| --- | --- |
| `grid-template-columns`, `grid-template-rows` | a track list, see below, or [`subgrid`](#subgrid) |
| `grid-template-areas` | quoted rows of area names, or `none` |
| `grid-auto-columns`, `grid-auto-rows` | sizes of implicitly created tracks; a list such as `100px 1fr` repeats |
| `grid-auto-flow` | `row` (default), `column`, `row dense`, `column dense` |
| `gap`, `row-gap`, `column-gap` (also `grid-gap`, `grid-row-gap`, `grid-column-gap`) | `normal`, lengths or percentages |
| `justify-items`, `align-items`, `place-items` | `normal`, `start`, `end`, `flex-start`, `flex-end`, `center`, `baseline`, `stretch` |
| `justify-content`, `align-content`, `place-content` | `normal`, `start`, `end`, `flex-start`, `flex-end`, `center`, `stretch`, `space-between`, `space-around`, `space-evenly` |

The `grid-template` and `grid` shorthands set these too, as in CSS.

## Track lists

A track list is a space-separated list of track sizes. Each size can be:

| Size | Example |
| --- | --- |
| a length | `120px`, `120` (CSS px), `2dppx` |
| a percentage | `25%` |
| a flexible fraction | `1fr`, `2fr` |
| a keyword | `auto`, `min-content`, `max-content` |
| `minmax(min, max)` | `minmax(120px, 1fr)`, `minmax(0, 1fr)` |
| `fit-content(limit)` | `fit-content(240px)` |

`repeat()` takes a count or `auto-fill` / `auto-fit`:

```css
.columns {
  grid-template-columns: 200px repeat(2, 1fr) 80px;
}

/* as many 160px-or-wider columns as fit */
.responsive {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 12px;
}
```

`auto-fill` keeps empty tracks when there are fewer items than columns; `auto-fit` collapses them so the items stretch, as in CSS.

Track sizes take every length unit (`px`, `rem`, `em`, `pt`, `vw`, `vh`, ...), percentages, `fr` and `calc()`/`min()`/`max()`/`clamp()`. Mixing `%` with a length works too, as in `repeat(auto-fit, minmax(min(100%, 300px), 1fr))`.

## Placing items

| Property | Values |
| --- | --- |
| `grid-column-start`, `grid-column-end`, `grid-row-start`, `grid-row-end` | `auto`, a line number (negative counts from the end), `span <n>`, an area name |
| `grid-column`, `grid-row` | `<start> / <end>` |
| `grid-area` | an area name, or `<row-start> / <column-start> / <row-end> / <column-end>` |

```css
.hero {
  grid-column: 1 / -1;      /* full width */
}

.wide {
  grid-column: span 2;
}

.tall {
  grid-row: 2 / span 3;
}
```

## Template areas

Name regions with `grid-template-areas` and place items into them with `grid-area`. Use `.` for an empty cell. Every row must have the same number of cells.

```css
.layout {
  display: grid;
  grid-template-columns: 220px 1fr;
  grid-template-rows: auto 1fr auto;
  grid-template-areas:
    'header header'
    'nav    main'
    'footer footer';
  height: 100%;
}

.layout > header { grid-area: header; }
.layout > nav    { grid-area: nav; }
.layout > main   { grid-area: main; }
.layout > footer { grid-area: footer; }
```

## Named lines

Line names in brackets are accepted in track lists. When you place an item by a name, Mason looks for the line `<name>-start` (for a start edge) or `<name>-end` (for an end edge), which is how area names work. So name lines in `-start` / `-end` pairs and place by the base name:

```css
.page {
  display: grid;
  grid-template-columns: [full-start] 16px [content-start] 1fr [content-end] 16px [full-end];
}

.page > * {
  grid-column: content / content;   /* content-start to content-end */
}

.page > .bleed {
  grid-column: full / full;
}
```

As in CSS, a lone name fills in the missing end, so `grid-column: content` is the same as `content / content` and spans `content-start` to `content-end`. Full line names (`grid-column-start: content-start`) and single named lines (`[sidebar]`) resolve too.

## Subgrid

A grid inside a grid can take the tracks of its parent with `subgrid`, in either axis or in both. Its items then line up with everything else in the parent, and their content takes part in sizing the parent's tracks.

Cards whose titles, bodies and buttons line up across the row:

```css
.cards {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.card {
  display: grid;
  grid-row: span 3;             /* title, body, button */
  grid-template-rows: subgrid;
  gap: 4px;
}
```

A form whose labels share one column:

```css
.form {
  display: grid;
  grid-template-columns: auto 1fr;
  column-gap: 12px;
}

.form .row {
  display: grid;
  grid-column: 1 / -1;
  grid-template-columns: subgrid;
}
```

- A subgrid covers as many tracks as it spans in its parent, and has no tracks of its own in that axis: items that don't fit go in the last one.
- It uses the parent's gap unless it sets its own. `gap: 0` is a gap of its own; `gap: normal`, the default, isn't.
- Its margin, border and padding are kept clear of its items, and the parent's first and last tracks make room for them.
- The parent's line and area names work inside it. It can add names of its own: `subgrid [label] [field]`, also with `repeat(2, [a])` and `repeat(auto-fill, [a])`.
- Without a span in the parent it covers as many tracks as it names.
- `width`, `height` and alignment don't apply to it in a subgridded axis: it always fills its area.

`subgrid` has no effect, and works as `none`, when the parent isn't `display: grid`, and on an element that is positioned out of the flow, is a size container or has another `writing-mode` than its parent. Items of different subgrids in the same row aren't aligned to each other's baselines.

## Auto placement

Items without an explicit position fill the grid in order, row by row, or column by column with `grid-auto-flow: column`. The `dense` variants backfill earlier holes with later, smaller items:

```css
.mosaic {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  grid-auto-rows: 100px;
  grid-auto-flow: row dense;
}
```

`dense` on its own means `row dense`, and the keywords can come in either order (`dense column`).

## Grid lanes

`display: grid-lanes` (or `inline-grid-lanes`) is the CSS Grid Level 3 masonry layout. Items stack into the shortest lane, so cards of different heights pack without gaps:

```css
.wall {
  display: grid-lanes;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
}
```

| Property | Values |
|----------|--------|
| `grid-lanes-direction` | `normal` (default), `row`, `column` |
| `fit-tolerance` | `normal` (default, `1em`), `infinite`, a length or a percentage |

With `normal`, lanes run along whichever axis has a template: column lanes from `grid-template-columns`, or row lanes when only `grid-template-rows` is set. `row` stacks items along the inline axis instead.

`fit-tolerance` decides when lanes count as tied for shortest. Tied lanes go to the first one after the last placed item, which keeps nearly equal lanes in reading order. `infinite` places items strictly in order; `0px` always picks the shortest.

Items can still be placed with `grid-column` (or `grid-row` for row lanes), and `dense` in `grid-auto-flow` backfills earlier space.

## Alignment

Grid items align within their cell with `justify-self` / `align-self` (or `place-self`). The container sets defaults for all items with `justify-items` / `align-items`, and distributes extra space between tracks with `justify-content` / `align-content`.

```css
.grid {
  display: grid;
  grid-template-columns: repeat(3, 100px);
  justify-content: space-between;
  place-items: center;
}
```
