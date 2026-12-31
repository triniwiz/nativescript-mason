# HarmonyOS

MasonKit supports HarmonyOS and OpenHarmony through the NativeScript HarmonyOS runtime (`@nativescript/harmonyos`). The same TypeScript API, elements and CSS work there; the native side is a Rust library over ArkUI's native nodes and the system's drawing and typography APIs.

::: warning Preview
The platform isn't in a stable NativeScript release yet. To try it, install the dev version of the CLI:

```bash
npm i -g nativescript@dev
```

The app also needs a `@nativescript/core` with HarmonyOS support, which is in [NativeScript/NativeScript#11839](https://github.com/NativeScript/NativeScript/pull/11839), and the `@nativescript/harmonyos` runtime, which isn't on npm yet.
:::

## Setup

Building needs [DevEco Studio](https://developer.huawei.com/consumer/en/deveco-studio/). Add the HarmonyOS platform to your app and install the plugin as usual:

```bash
ns plugin add @triniwiz/nativescript-masonkit
ns run harmonyos
```

The plugin declares `harmonyos: 0.1.0-alpha.0` as its minimum runtime. Apps run on HarmonyOS 5.0.0 (API 12) and later.

The package ships `libmasonkit.so` for arm64 and x86_64 (`platforms/harmonyos/lib/<arch>`) and its C headers in `platforms/harmonyos/include`. The CLI adds the library to the app and runs the metadata generator over the headers, so the library's functions are callable from JavaScript.

Devices only install signed apps: open `platforms/harmonyos` in DevEco Studio once and turn on automatic signing there.

Fonts in your app's `fonts` folder resolve by file name and by family name. Fonts loaded at run time (`@font-face`, `FontFace`) go through `@nativescript/font-manager`, and text is laid out again when a face loads.

## What the library contains

`libmasonkit.so` is built from `crates/mason-linux`, the library of the [Linux](/platforms/linux) platform. On HarmonyOS it runs over `crates/mason-arkui`, which provides the parts of GTK that library uses on ArkUI:

- Every element is an ArkUI custom node that draws its own background, borders, shadows and text. Mason computes the layout and places the nodes.
- Text is laid out by the system's typography engine.
- `<input>`, `<textarea>` and `<select>` hold ArkUI controls. Dates, times and colors open a picker, and a file input opens the system's document picker.
- `<scroll>` is a native ArkUI scroller.

Plain NativeScript views inside a Mason element are measured and laid out through core, at the size and position Mason gives them.

## Differences from the other platforms

- **Native views inside effects.** `filter`, `mask-*` and a `clip-path` that is a polygon or a path aren't applied to form controls and plain NativeScript views inside the element.
- **`backdrop-filter`** with only `blur()` uses the system's blur from API 15, which follows everything behind the element, native views included. It needs corners that are round rather than elliptical, and isn't used inside a `filter` or a mask. In those cases, with other filter functions and on older versions, MasonKit filters the Mason content behind the element itself, from its layout root down. [`-mason-backdrop: system`](/styling/effects#system-blur) uses the system's blur next to other functions too, and ignores them.
- **Text decorations.** `text-decoration-style` applies to underlines; the other lines are drawn solid. Below API 18 a run of text has one decoration line.
- **Justified text.** `text-justify` is ignored.
- **Hyphenation.** `hyphens: auto` breaks at soft hyphens only, as `manual` does.
- **Vertical writing modes.** `text-orientation: upright` keeps CJK upright but turns other scripts sideways, as `mixed` does. `text-combine-upright` and `text-spacing-trim` are ignored.
- **Form controls.** `text-shadow` has no effect in text fields. The picker of a date or time input doesn't enforce `min` and `max`, and `week` is a plain text field. A color input opens MasonKit's own red, green and blue sliders.
- **Tooltips.** `title` isn't shown, but it names the element for screen readers.
- **Screen readers** aren't told a heading's level or whether `<details>` is open.
- **Menus and pickers** have English labels.
- **SVG text** takes its outlines from the app's and the system's font files.
- **Older systems.** Keys of a hardware keyboard reach elements from API 14, and copying selected text needs API 13. Below API 18 a drag in a `<scroll>` inside another one can move both.

See the [support matrix](/platforms/) for features that differ across all platforms.

## Building the library

The prebuilt library ships in the npm package. To rebuild it you need Rust with the `rust-src` component and the OpenHarmony native SDK, which DevEco Studio includes. The script runs on macOS and Linux:

```bash
npm run build:harmonyos     # from packages/nativescript-masonkit
# or
tools/scripts/masonkit-build-harmonyos.sh [--debug]
```

Set `OHOS_SDK_NATIVE` when the SDK isn't DevEco Studio's default one. The script builds `crates/mason-linux` for `aarch64-unknown-linux-ohos` and `x86_64-unknown-linux-ohos` (`ARCHES=arm64` or `ARCHES=x64` builds one) and copies `libmasonkit.so` and the headers into `packages/nativescript-masonkit/platforms/harmonyos`.
