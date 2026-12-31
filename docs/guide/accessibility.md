# Accessibility

Screen readers get their picture of the app from the elements you use, as in a browser. Prefer the element that already means what you want: a `<button>` over a clickable `<div>`, an `<h2>` over large text.

## What elements say by themselves

| Element | Read as |
| --- | --- |
| `<button>`, `<summary>` | A button; a summary also says whether its details are open, except on HarmonyOS |
| `<a href>` | A link |
| `<h1>` to `<h6>` | A heading; plain text on HarmonyOS |
| `<ul>`, `<ol>`, `<li>` | A list and its items, on Windows, Linux and HarmonyOS |
| `<input>`, `<textarea>` | The matching control |
| `<img alt>` | An image named by its `alt`. An empty `alt` marks it as decoration, which is skipped |
| `<nav>`, `<main>`, `<aside>`, `<header>`, `<footer>` | Landmarks, on Windows and Linux |

A button, link, heading, tab and similar are named by their text.

## Roles and ARIA attributes

Every element takes `role` and `aria-*`. Both spellings work, the attribute and the DOM property:

```html
<div role="tab" aria-selected="true">All</div>
```

```ts
tab.role = 'tab';
tab.ariaSelected = 'true';
```

A role changes what an element is announced as, not what it does. A `<div role="button">` still needs `tabindex="0"` and its own key handling, see [Keyboard and focus](/guide/events#keyboard-and-focus).

Setting an attribute to `null` removes it. On Windows, Linux and HarmonyOS, [`innerHTML`](/guide/inner-html) reads `role`, `aria-*` and `alt` as well.

### On Windows and Linux

Attributes go to the system's accessibility API (UI Automation or AT-SPI):

- Naming: `aria-label`, `aria-description` (or [`title`](/guide/events#tooltips)), `aria-roledescription`, `aria-keyshortcuts`
- State: `aria-checked`, `aria-pressed`, `aria-selected`, `aria-expanded`, `aria-disabled`, `aria-hidden`, `aria-invalid`, `aria-required`
- Values: `aria-valuenow`, `aria-valuemin`, `aria-valuemax`, `aria-valuetext`
- Structure: `aria-level`, `aria-posinset`, `aria-setsize`, `aria-orientation`, `aria-modal`

On Linux, screen readers aren't told a heading's level, and a slider's value is part of its description.

### On HarmonyOS

`role` and these attributes go to ArkUI: `aria-label`, `aria-description` (or `title`), `aria-checked`, `aria-pressed`, `aria-selected`, `aria-disabled`, `aria-hidden` and the `aria-value*` attributes. Changes in an `aria-live` region are read out.

### On iOS and Android

They set NativeScript's own accessibility properties, so only what those can express carries over:

| Attribute | NativeScript property |
| --- | --- |
| `role` | `accessibilityRole`, and `accessible` for a role that is a control, image or heading |
| `aria-label` | `accessibilityLabel` |
| `aria-description`, else `title` | `accessibilityHint` |
| `aria-checked`, `aria-selected`, `aria-pressed`, `aria-disabled` | `accessibilityState` |
| `aria-valuetext`, `aria-valuenow` | `accessibilityValue` |
| `aria-live` | `accessibilityLiveRegion`, on Android |
| `aria-hidden` | `accessibilityHidden` |

## Text size

On Android, text follows the text size the user picked in the system settings. On iOS, turn it on with NativeScript's own CSS properties, which are inherited:

```css
.page {
  ios-a11y-adjusts-font-size: true;
  ios-a11y-max-font-scale: 2;
}
```

`ios-a11y-min-font-scale` sets a lower limit. Only the text is scaled, along with list markers and a unitless `line-height`. Lengths, including those in `em` and `rem`, keep their size, so give boxes that hold text room to grow. `font-size` in code reads as you set it.

## Announcing changes

On Windows, Linux and HarmonyOS, a change to the text inside a live region is read out without moving focus:

```html
<p role="status">{message}</p>
```

`role="status"` and `aria-live="polite"` wait for the reader to finish. `role="alert"` and `aria-live="assertive"` interrupt it. A region's first content is only read out for an alert.

## Not supported

Attributes that point at another element by id: `aria-labelledby`, `aria-describedby`, `aria-controls`, `aria-owns` and `aria-activedescendant`.
