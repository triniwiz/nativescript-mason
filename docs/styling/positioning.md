# Positioning

`position` and the inset properties work as in CSS, including `fixed` and `sticky`.

```css
.badge-host {
  position: relative;
}

.badge {
  position: absolute;
  top: -4px;
  right: -4px;
  min-width: 18px;
  height: 18px;
  border-radius: 9px;
}
```

## `position`

| Value | Behavior |
| --- | --- |
| `static` (default) | In normal flow. Insets are ignored, and the box isn't a containing block for absolute descendants. |
| `relative` | In normal flow, then shifted by its insets without affecting other boxes. A containing block for absolute descendants. |
| `absolute` | Out of flow, placed against its nearest positioned ancestor (any `position` other than `static`), or the Mason root if there is none. |
| `fixed` | Out of flow, placed against the space the Mason root is given, and stays in place when content scrolls. |
| `sticky` | In normal flow until scrolling would move it past its inset, then held at the inset within its parent. A containing block for absolute descendants. |

As on the web, `static` is the default, so an absolutely positioned box looks past its parent for a positioned ancestor. Give the intended container `position: relative`.

## Insets

`top`, `right`, `bottom`, `left` and the `inset` shorthand (one to four values, like `margin`) accept lengths, percentages and `auto`. Percentages resolve against the containing block: `left`/`right` against its width, `top`/`bottom` against its height. The logical forms (`inset-inline`, `inset-block`, `inset-inline-start`, ...) are also accepted and follow the writing mode and direction; see [Logical properties](/styling/box-model#logical-properties).

```css
.overlay {
  position: absolute;
  inset: 0;              /* cover the containing block */
}

.corner {
  position: absolute;
  inset: auto 16px 16px auto;  /* bottom-right */
}
```

With both `left` and `right` (or `top` and `bottom`) set and the size `auto`, an absolute box stretches between them. `margin: auto` on an absolute box with opposing insets centers it, as in CSS:

```css
.dialog {
  position: absolute;
  inset: 0;
  width: 280px;
  height: 160px;
  margin: auto;
}
```

## `fixed`

A fixed box is placed against the space the page gives the Mason root (the outermost Mason element), and is drawn above the rest of the tree. Scrolling any container inside the root, including the root itself, doesn't move it.

```css
.fab {
  position: fixed;
  right: 16px;
  bottom: 24px;
  width: 56px;
  height: 56px;
  border-radius: 28px;
}
```

::: info
The "viewport" for `fixed` is not the device screen. When the root sits inside other NativeScript layouts (below an `ActionBar`, inside a tab), fixed boxes are positioned within the area those leave it. A root shorter than that area doesn't move them, as on the web.
:::

A fixed box stays where it was written in the document: its events bubble to its ancestors there, and a `display: none` ancestor hides it. It isn't clipped or faded by them, and a transformed ancestor doesn't become its containing block.

## `sticky`

A sticky box lays out in normal flow. When its nearest scrolling ancestor scrolls far enough that the box would cross its inset, it's held at that offset, but never beyond the edges of its parent.

```html
<div class="list">
  <section>
    <h3 class="header">A</h3>
    <p>Aaron</p>
    <p>Abigail</p>
  </section>
  <section>
    <h3 class="header">B</h3>
    <p>Bella</p>
  </section>
</div>
```

```css
.list {
  height: 100%;
  overflow-y: auto;
}

.header {
  position: sticky;
  top: 0;
  background-color: white;
}
```

Each header sticks to the top while its section scrolls through, then is pushed away by the next one, because it can't leave its own `<section>`. `top`, `bottom`, `left` and `right` thresholds are all supported, alone or together, and percentages resolve against the scroller. A box is held inside the scroller's padding.

A sticky box with no scrolling ancestor just stays in flow. An ancestor with `overflow: hidden` counts as the scroller, as on the web, so a sticky box inside it doesn't follow a scroller further out.

## Stacking with `z-index`

Boxes paint in the order they are written, with positioned boxes (any `position` other than `static`) above the plain ones around them. `z-index` changes that order: a higher value draws above a lower one, and a negative one goes behind its parent's content.

```css
.menu {
  position: absolute;
  z-index: 10;
}
```

`z-index` takes an integer or `auto`, and applies to positioned boxes and to flex and grid items. On any other box it has no effect, as on the web.

### Stacking contexts

A box with a `z-index` is ordered within the nearest ancestor that is a stacking context, so a dropdown inside a header can cover the content that follows the header:

```html
<div class="header">
  <div class="menu">...</div>
</div>
<div class="content">...</div>
```

These make an element a stacking context, which keeps every `z-index` inside it to itself:

- a `z-index` other than `auto`, where it applies
- `isolation: isolate`, or a `mix-blend-mode` other than `normal`
- `position: fixed` or `sticky`
- an `opacity` below 1, a `transform`, `filter`, `backdrop-filter`, `mask` or `clip-path`
- a `perspective`, or `transform-style: preserve-3d`

The outermost Mason element is one as well. Use `isolation: isolate` on a component whose own layers shouldn't mix with the page's.

An element that clips or scrolls (`overflow` other than `visible`) also keeps the boxes inside it, even where the web would let their order reach further out. Boxes in a line of text stay in that text.

Boxes with the same `z-index` paint in the order they are written, wherever they are in the context.

::: info
Windows orders `z-index` among siblings only for now.
:::
