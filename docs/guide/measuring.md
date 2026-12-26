# Measuring elements

MasonKit elements have the DOM's geometry API. All values are CSS pixels. A read runs a pending layout first, so sizes are correct right after you change a style or add content, once the page is on screen.

```ts
import { getComputedStyle, IntersectionObserver, ResizeObserver } from '@triniwiz/nativescript-masonkit';
```

These aren't global names. A library that expects them on `globalThis` works after you put them there yourself:

```ts
Object.assign(globalThis, { getComputedStyle, IntersectionObserver, ResizeObserver });
```

## Position and size

| Member | Description |
|---|---|
| `getBoundingClientRect()` | A `DOMRect` around the element in its window, with transforms and scrolling applied. The same coordinates as a pointer event's `clientX` and `clientY`. |
| `getClientRects()` | An array with one `DOMRect`, or one for each line of an inline element. Empty while the element isn't shown. |
| `offsetWidth`, `offsetHeight` | The border box before transforms, in whole pixels. |
| `offsetLeft`, `offsetTop` | Distance from the padding edge of `offsetParent`, whatever is scrolled. |
| `offsetParent` | The nearest ancestor with a `position` other than `static` or a `transform`, else the outermost MasonKit element. `null` for that element itself, a `position: fixed` one, and one with `display: none`. |
| `clientLeft`, `clientTop` | The left and top border width. |

`clientWidth`, `scrollWidth` and the other scroll sizes are on [Scrolling](/guide/scrolling#reading-and-setting-the-scroll-position).

```ts
const anchor = button.getBoundingClientRect();
menu.style.left = `${anchor.left}px`;
menu.style.top = `${anchor.bottom + 4}px`;
```

## ResizeObserver

Calls back when an element's size changes, and once when you start observing it. It takes any NativeScript view, not only MasonKit elements.

```ts
const observer = new ResizeObserver((entries) => {
  for (const { target, contentRect } of entries) {
    target.className = contentRect.width < 400 ? 'narrow' : 'wide';
  }
});

observer.observe(card);
// later
observer.disconnect();
```

`observe(target, { box })` takes `content-box` (the default), `border-box` or `device-pixel-content-box`. Callbacks run right after the layout, so a change you make in one shows in the next frame.

## IntersectionObserver

Calls back when an element comes into view or leaves it: lazy loading, infinite lists, playing a video while it is visible.

```ts
const observer = new IntersectionObserver(
  (entries) => {
    if (entries.some((entry) => entry.isIntersecting)) loadMore();
  },
  { root: feed, rootMargin: '0px 0px 200px' },
);

observer.observe(sentinel);
```

| Option | Description |
|---|---|
| `root` | The scroll container to measure against. The page when left out. |
| `rootMargin` | Grows or shrinks the root, written like `margin` in `px` or `%`. |
| `threshold` | One number or an array from `0` to `1`: how much of the element must show. |

It checks after a scroll or a layout of the element or anything around it. Moving an element with a `transform` alone doesn't trigger a check.

## getComputedStyle

Returns the values an element ended up with, as CSS text.

```ts
const style = getComputedStyle(card);
style.paddingLeft; // '16px'
style.getPropertyValue('background-color'); // 'rgb(255, 255, 255)'
```

`width`, `height`, paddings, borders and margins are the sizes that were laid out, and colors read as `rgb()` or `rgba()`. `transform` reads back as you wrote it, not as a matrix.

Pass `'::before'` or `'::after'` as the second argument for the styles of a [generated box](/styling/#generated-content).
