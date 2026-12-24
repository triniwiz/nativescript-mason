# Container queries

`@container` styles an element by the size of an ancestor instead of the size of the screen. A card can then lay itself out for the column it is in.

```css
.column {
  container-type: inline-size;
}

.card {
  display: flex;
  flex-direction: column;
}

@container (width >= 400px) {
  .card {
    flex-direction: row;
  }
}
```

The rules apply again whenever the container's size changes: a rotation, a split view, a resized window or a sibling that grew.

## Containers

| Property | Values | |
| --- | --- | --- |
| `container-type` | `normal` (default), `inline-size`, `size` | What can be asked: nothing, the width, or both sides |
| `container-name` | `none`, one or more names | Lets a rule pick a container |
| `container` | `name / type` | Both at once |

A rule asks the nearest ancestor that has the name it gives, if any, and a type that covers what it asks for. An element is never its own container.

```css
.sidebar { container: sidebar / inline-size; }

@container sidebar (width < 240px) {
  .label { display: none; }
}
```

A container's size can't depend on what is in it, or its rules could change the size they were chosen by. So as on the web, `inline-size` sizes the element as if it were empty where its content would set its width, and `size` does the same for the height. A block still fills its parent. A flex item needs `flex: 1` or a width, and an element with `container-type: size` needs a height.

Containers are Mason elements. The rules can style anything inside, plain NativeScript views included.

## Conditions

- `width`, `height`, `inline-size`, `block-size`, `aspect-ratio` and `orientation`, measured on the content box
- ranges: `(width > 400px)`, `(400px <= width < 800px)`
- prefixes: `(min-width: 400px)`, `(max-aspect-ratio: 16 / 9)`
- `and`, `or`, `not` and parentheses

Lengths take the usual [units](/styling/units) and `calc()`. `style()` and `scroll-state()` conditions never match. `@container` nests in `@media`, in itself and in a style rule.

## Units

`cqw` and `cqh` are 1% of the container's width and height, `cqi` and `cqb` of its inline and block size, and `cqmin` and `cqmax` of the smaller and larger of those. Without a container they are of the viewport.

```css
.title { font-size: clamp(16px, 6cqi, 32px); }
```

They work in stylesheets, not in inline styles or values set from code.

## Setup

Core's CSS parsers don't know `@container`. MasonKit rewrites it before they run: in its webpack hook for `.css` and `.scss` files, component styles included, and at run time for `Application.addCss` and a page's `css`. An Angular component's inline `styles: [...]` go through neither, so use `styleUrls` there.
