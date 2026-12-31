# Effects and transforms

Filters, masks, clipping, transforms and image fitting on MasonKit elements. Support differs more between platforms here than anywhere else in MasonKit, so each section ends with its platform notes.

## opacity and visibility

`opacity` (0 to 1) and `visibility` (`visible`, `hidden`) work as on any NativeScript view.

```css
.disabled { opacity: 0.5; }
```

MasonKit's layout does not read `visibility`, so a hidden element keeps its space. To remove an element from layout, use `display: none`.

## transform

```css
.badge { transform: translate(8px, -8px) rotate(12deg); }
.zoom:active { transform: scale(0.96); }
```

The function list is applied left to right, as in CSS. Lengths are CSS px; angles take `deg` or `rad`.

All the transform functions work: `translate`, `scale`, `rotate`, `skew` and `matrix` with their one-axis forms, and the 3D ones, `translate3d`, `translateZ`, `scale3d`, `scaleZ`, `rotateX`, `rotateY`, `rotateZ`, `rotate3d`, `matrix3d` and `perspective`.

Percentages in `translate()` are of the element's own border box, as in CSS, so `translate(-50%, -50%)` centers a box on its anchor point.

A transform is visual only: it does not change layout, so neighbours stay where they were. An element with a transform is the containing block of the `position: absolute` elements in it, as is one with a `perspective` or with `transform-style: preserve-3d`.

### transform-origin

```css
.needle { transform-origin: bottom center; transform: rotate(45deg); }
.corner { transform-origin: 0 0; }
```

Takes one or two keywords (`left`, `center`, `right`, `top`, `bottom`, in either order), lengths or percentages, then an optional length towards the viewer. The default is `50% 50% 0`.

On Windows a length origin is converted using the element's size when the transform is applied, and is not recomputed when the element later resizes.

### 3D

`perspective` gives an element's children depth: one turned away from the viewer gets smaller towards its far side. `transform-style: preserve-3d` puts the children in the element's own 3D space, so they turn with it, and the nearest is drawn on top.

```css
.scene { perspective: 600px; }

.card {
  position: relative;
  width: 200px;
  height: 120px;
  transform-style: preserve-3d;
  transition: transform 400ms;
}

.card.turned { transform: rotateY(180deg); }

.face { position: absolute; inset: 0; backface-visibility: hidden; }
.back { transform: rotateY(180deg); }
```

```html
<div class="scene">
  <div class="card">
    <div class="face">Front</div>
    <div class="face back">Back</div>
  </div>
</div>
```

| Property | Values |
| --- | --- |
| `perspective` | `none`, or how far the viewer is from the screen, as a length |
| `perspective-origin` | Where the viewer looks from: keywords, lengths or percentages. `50% 50%` by default |
| `transform-style` | `flat`, `preserve-3d` |
| `backface-visibility` | `visible`, `hidden`: whether an element shows when its back faces the viewer |

- `perspective` applies to the children, `perspective()` in a `transform` to the element itself.
- An element that clips or scrolls, or has a `mix-blend-mode`, draws its children flat even with `preserve-3d`.
- Touches, clicks, `elementFromPoint()` and `getBoundingClientRect()` go by what is on screen.
- Elements in one 3D space are drawn whole, from the farthest to the nearest. Two that cross each other don't cut through one another.
- A child of a `preserve-3d` element is drawn over that element's own background, even when it is behind it.
- On Linux, GTK's software renderer draws no perspective: an element keeps its place, size and tilt there, but its sides stay parallel. A text field in perspective takes clicks slightly off there.

## filter

```css
.thumb { filter: grayscale(1); }
.thumb:active { filter: none; }
.glow { filter: drop-shadow(0 4px 8px rgba(0, 0, 0, 0.4)) brightness(1.1); }
```

Functions: `blur()`, `brightness()`, `contrast()`, `drop-shadow()`, `grayscale()`, `hue-rotate()`, `invert()`, `opacity()`, `saturate()`, `sepia()`. Amounts take numbers or percentages, and several functions chain in order. `url()` references to SVG filters are not supported.

`filter` applies to the element and everything inside it. On iOS and Android a box shadow, and content that sticks out of the element, stay unfiltered.

| Platform | Notes |
| --- | --- |
| iOS | All functions. |
| Android | All functions. Fastest on Android 12 (API 31) and later, which use `RenderEffect`; earlier versions take a slower offscreen path. |
| Windows, Linux | All functions. |
| HarmonyOS | All functions. Form controls and plain NativeScript views inside the element stay unfiltered. |

## mix-blend-mode

`mix-blend-mode` mixes an element, with everything inside it, with what is painted behind it:

```css
.photo { position: relative; }
.photo .tint { position: absolute; inset: 0; background-color: #e11d48; mix-blend-mode: multiply; }
.hero h1 { color: white; mix-blend-mode: difference; }
```

It takes `normal`, `multiply`, `screen`, `overlay`, `darken`, `lighten`, `color-dodge`, `color-burn`, `hard-light`, `soft-light`, `difference`, `exclusion`, `hue`, `saturation`, `color` and `luminosity`.

An element mixes with its [stacking context](/styling/positioning#stacking-contexts) only, so `isolation: isolate` on a parent keeps the page behind that parent out of it. An ancestor that clips or scrolls does the same.

| Platform | Notes |
| --- | --- |
| iOS | An element in a line of text mixes with that text only. |
| Android | Needs Android 10 (API 29); older versions have `screen`, `overlay`, `darken` and `lighten`. |
| Linux | An element in a line of text mixes with that text only. GTK darkens a translucent element in `hue`, `saturation`, `color` and `luminosity`. |
| HarmonyOS | An element in a line of text mixes with that text only. |
| Windows | Not supported yet. |

To mix the background layers of one element with each other, use [`background-blend-mode`](/styling/backgrounds-borders#background-shorthand-and-layers).

## backdrop-filter

`backdrop-filter` filters what is behind the element, leaving the element's own content sharp. It is how frosted glass panels are made:

```css
.glass {
  background-color: rgba(255, 255, 255, 0.15);
  backdrop-filter: blur(20px) saturate(1.4);
  border-radius: 16px;
}
```

It takes the same functions as `filter`, except that `drop-shadow()` has no effect. The filtered backdrop is clipped to the element's `border-radius`.

| Platform | Notes |
| --- | --- |
| iOS | Draws a snapshot of the content behind the element through Core Image, again each time that content changes. A blur of more than 5px is drawn from a smaller snapshot. The snapshot also picks up content painted above the element and misses Metal-backed layers, such as video. `-mason-backdrop` can leave the blur to the system instead. |
| Android | From Android 12 (API 31), filters what is painted behind the element live, on the GPU, including video in a `TextureView`. `SurfaceView` content is not included. Older versions filter a small software snapshot, taken again each time the screen changes, which misses `TextureView` content too. |
| Windows | Supported. |
| Linux | Filters the Mason content behind the element, from its layout root down. |
| HarmonyOS | `blur()` on its own is drawn by the system from API 15 and covers everything behind the element. With other functions, and on older versions, only Mason content is filtered. |

### System blur

A large blur over content that keeps changing, or over a video, is better drawn by the system. `-mason-backdrop` chooses who draws it:

```css
.glass {
  backdrop-filter: blur(20px);
  -mason-backdrop: system;
}
```

| Value | Blur |
| --- | --- |
| `css` (default) | The filter functions as written. |
| `system` | The system's blur, light or dark with the app. |
| `system-light`, `system-dark` | The same, always light or always dark. |

On iOS and macOS the system's blur costs little and blurs video and other Metal-backed layers too. It has no radius: on iOS `blur()` picks one of its four thicknesses, each with its own tint, and macOS has a single one. The other filter functions are ignored. Without a `blur()` the value has no effect.

On HarmonyOS, from API 15, it blurs native views behind the element too, keeps the radius of `blur()` and ignores the other functions. It has no tint, so the three `system` values are the same. Other platforms ignore the property.

::: tip
Give the element a translucent `background-color`, as above. Without one, a light blur can be hard to see.
:::

## Masks

CSS masks hide parts of an element, including its background, border, content and children, based on an image's alpha (or luminance).

```css
.fade-bottom {
  mask-image: linear-gradient(to bottom, black 70%, transparent);
}

.icon {
  background-color: currentColor;
  mask: url("data:image/svg+xml,...") center / contain no-repeat;
}
```

| Property | Values |
| --- | --- |
| `mask-image` | `none`, `url()` (including SVG data URLs), any gradient, or a comma separated list |
| `mask-mode` | `alpha`, `luminance`, `match-source` |
| `mask-position`, `mask-size`, `mask-repeat` | as for backgrounds |
| `mask-origin` | `border-box`, `padding-box`, `content-box`, and the SVG boxes `fill-box`, `stroke-box`, `view-box` |
| `mask-clip` | as `mask-origin`, plus `no-clip` |
| `mask-composite` | `add`, `subtract`, `intersect`, `exclude` |
| `mask` | shorthand for all of the above |

The `-webkit-` prefixed forms (`-webkit-mask`, `-webkit-mask-image`, `-webkit-mask-size`, `-webkit-mask-position`, `-webkit-mask-repeat`, `-webkit-mask-origin`, `-webkit-mask-clip`, `-webkit-mask-composite`) are accepted too, so CSS copied from the web works unchanged.

All mask gradients work on every platform, including `conic-gradient()` and the `repeating-*` forms.

`mask-position` and `mask-size` can be animated with CSS `@keyframes` (see [Animations](#animations)).

### mask-border

`mask-border` uses a 9-slice image as the mask edge, the way `border-image` draws a border. Longhands: `mask-border-source`, `mask-border-slice`, `mask-border-width`, `mask-border-outset`, `mask-border-repeat`, `mask-border-mode`. The prefixed `-webkit-mask-box-image` is accepted too.

### Platform notes

- **Hit testing:** as in browsers, a mask does not change where the element can be tapped; `clip-path` does.
- **`url(#id)`:** there is no in-document SVG to reference, so a `url(#id)` mask paints nothing on every platform.
- **Android:** while a `mask-border` image is loading the element is fully masked.
- **Windows:** masks are drawn with Direct2D.
- **HarmonyOS:** form controls and plain NativeScript views inside the element aren't masked.

## clip-path

`clip-path` clips the element to a shape. Unlike a mask, a tap outside the shape goes to whatever is underneath.

```css
.avatar { clip-path: circle(50%); }
.ribbon { clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 80%, 0 100%); }
.card { clip-path: inset(0 round 16px); }
```

Supported shapes: `inset()`, `rect()`, `xywh()` (all with an optional `round` radius), `circle()` and `ellipse()` (with `closest-side`, `farthest-side`, `closest-corner` or `farthest-corner` radii and `at <position>`), `polygon()` and `path()` (with an optional fill rule). A reference box (`border-box`, `padding-box`, `content-box`, ...) can follow the shape, or be used alone to clip to that box with its border radii. `url()` and invalid values behave as `none`.

Supported on iOS, Android, Windows, Linux and HarmonyOS, including hit testing against the shape.

## object-fit and object-position

For `<img>` and the `Img` widget:

```css
.cover {
  width: 100%;
  aspect-ratio: 16 / 9;
  object-fit: cover;
  object-position: top;
}
```

- `object-fit`: `fill` (default), `contain`, `cover`, `none`, `scale-down`.
- `object-position`: keywords (`left`, `center`, `right`, `top`, `bottom`), lengths or percentages.

## Animations

CSS `@keyframes` animations run through NativeScript's animation system, so the properties it animates natively work on MasonKit elements: `opacity`, `background-color`, the transform properties (`scale`, `translate`, `rotate`), `width` and `height`.

On top of those, MasonKit interpolates `mask-position` and `mask-size` itself on the same timeline, honouring delay, duration, iteration count, each interval's timing function and `animation-fill-mode`.

```css
@keyframes shimmer {
  from { mask-position: -100% 0; }
  to { mask-position: 200% 0; }
}

.skeleton {
  mask-image: linear-gradient(90deg, transparent, black, transparent);
  mask-size: 50% 100%;
  mask-repeat: no-repeat;
  animation: shimmer 1.2s linear infinite;
}
```

On Windows, keyframed `rotate`, `scale` and `translate`, and `view.animate()` with them, are also played frame by frame by MasonKit.
