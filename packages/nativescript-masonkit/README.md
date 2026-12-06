# @triniwiz/nativescript-masonkit

[![npm](https://img.shields.io/npm/v/@triniwiz/nativescript-masonkit/beta?label=npm)](https://www.npmjs.com/package/@triniwiz/nativescript-masonkit)
[![docs](https://img.shields.io/badge/docs-github%20pages-3d5afe)](https://triniwiz.github.io/nativescript-mason/)
[![license](https://img.shields.io/badge/license-Apache--2.0-blue)](https://github.com/triniwiz/nativescript-mason/blob/main/LICENSE)

Web layout for NativeScript. MasonKit brings flexbox, grid, block and inline flow, positioning and HTML-shaped elements (`div`, `p`, `span`, `h1`, `ul`, `img`, `input`, ...) to iOS, Android, Windows and Linux. Every element is a real native view; layout runs in a Rust core built on [taffy](https://github.com/DioxusLabs/taffy).

**Documentation: https://triniwiz.github.io/nativescript-mason/**

## Install

```bash
ns plugin add @triniwiz/nativescript-masonkit
```

## Usage

Register the elements once in your app entry, then write markup and CSS the way you would for the web.

| Flavour | Setup |
| --- | --- |
| Plain NativeScript (XML / TS) | [XML namespaces or imports](https://triniwiz.github.io/nativescript-mason/frameworks/core) |
| Angular | `installMasonKit()` from `@triniwiz/nativescript-masonkit/angular` ([guide](https://triniwiz.github.io/nativescript-mason/frameworks/angular)) |
| Vue 3 | `installMasonKit()` from `@triniwiz/nativescript-masonkit/vue` ([guide](https://triniwiz.github.io/nativescript-mason/frameworks/vue)) |
| Svelte Native | `installMasonKit()` from `@triniwiz/nativescript-masonkit/svelte` ([guide](https://triniwiz.github.io/nativescript-mason/frameworks/svelte)) |
| React, Solid | register `getMasonKitElements()` with your renderer ([React](https://triniwiz.github.io/nativescript-mason/frameworks/react), [Solid](https://triniwiz.github.io/nativescript-mason/frameworks/solid)) |

Vue 3 example:

```ts
// app.ts
import { createApp } from 'nativescript-vue';
import { installMasonKit } from '@triniwiz/nativescript-masonkit/vue';
import App from './App.vue';

installMasonKit();
createApp(App).start();
```

```vue
<template>
  <div class="card">
    <h2>{{ title }}</h2>
    <p>Styled with <strong>real</strong> CSS.</p>
  </div>
</template>

<style>
.card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 1rem;
  border-radius: 12px;
  background-color: #3d5afe;
  color: white;
}
</style>
```

Plain NativeScript XML:

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:web="@triniwiz/nativescript-masonkit/web">
  <web:Div class="card">
    <web:H2 text="Hello Mason" />
    <web:P text="Styled with real CSS." />
  </web:Div>
</Page>
```

## Highlights

- **CSS that means what it means on the web.** `px` is a CSS pixel, and `rem`, `em`, `vw`, `vh`, `calc()`, `min()`, `max()` and `clamp()` resolve. [Units](https://triniwiz.github.io/nativescript-mason/styling/units)
- **Flexbox, grid, block, inline, float, `position: fixed` and `sticky`.** [Styling](https://triniwiz.github.io/nativescript-mason/styling/)
- **Rich visuals:** gradients, box shadows, border images, corner shapes, filters, backdrop filters, masks, clip paths and transforms. [Effects](https://triniwiz.github.io/nativescript-mason/styling/effects)
- **Scrollable block containers** with a web-shaped scroll API (`scrollTop`, `scrollTo`, `scrollIntoView`). [Scrolling](https://triniwiz.github.io/nativescript-mason/guide/scrolling)
- **Mixes with existing NativeScript views** in both directions. [Mixing views](https://triniwiz.github.io/nativescript-mason/guide/mixing-views)
- **CSS diagnostics** that report what was dropped and why. [Diagnostics](https://triniwiz.github.io/nativescript-mason/guide/diagnostics)

## Contributing

Building the native libraries from source, running the tests and the repo layout are covered in the [contributing guide](https://triniwiz.github.io/nativescript-mason/contributing/).

## License

Apache License Version 2.0
## Build-time feature profiles for downstream frameworks

The standard MasonKit package includes every feature. A framework can build a
package with the same package name and its selected features.
The application uses that one package through the framework's dependency setup.

| Feature | Includes | Requires |
| --- | --- | --- |
| `inputs` | Input, TextArea and their native controls | Layout |
| `rich-text` | Text, TextNode, Br, styled runs and live inline views | Layout |
| `images` | Img | Layout |
| `buttons` | Button and rich labels | `rich-text` |
| `lists` | Data-bound ordered and unordered lists | `rich-text` |
| `web-elements` | HTML-shaped elements, including static lists and Details | `rich-text` |
| `html` | Native parsing and `innerHTML` | `web-elements` |

Layout, scrolling, box styles, and foreign-view hosting are always included.
The `layout` preset starts with just those capabilities. The `full` preset
starts with every feature. The resolver adds prerequisites and rejects an
explicit `disable` that conflicts with an enabled feature. HTML tags such as
`<input>` and `<img>` require their corresponding widget feature.

Run this from the repository root with Android SDK Platform 36 and Java 21 available.

```sh
MASONKIT_FEATURES='{"preset":"layout","enable":["inputs"]}' \
  npx nx run nativescript-masonkit:verify.profile.android
npm pack ./dist/packages/masonkit-android-profiles/layout-inputs
```

The build generates Android bridge types from the selected AAR. The verification
target checks the packed JavaScript exports, declarations, native classes and
matching JNI library for each supported ABI. Frameworks can use `getMasonKitElements` from the
`@triniwiz/nativescript-masonkit/elements` entry point for registration.
Keep the selected tarball in a profile-specific location when locking it in a
framework's consumer tooling. The generated profiles cover all four Android ABIs.

On macOS with the iOS Rust targets and Xcode installed, use `verify.profile.mobile`
to build and verify one tarball with both Android and iOS artifacts.

```sh
MASONKIT_FEATURES='{"preset":"layout","enable":["rich-text"]}' \
  npx nx run nativescript-masonkit:verify.profile.mobile
npm pack ./dist/packages/masonkit-mobile-profiles/layout-rich-text
```

The mobile target generates Apple bridge declarations from the selected
XCFramework. Verification checks the packed Objective-C classes and symbols
for the arm64 device slice and the arm64/x86_64 simulator slice.

For a four-platform tarball, run the native targets on their build hosts with
the same `MASONKIT_FEATURES` value.

1. Run `npx nx run nativescript-masonkit:build.native.linux.profile` on x64
   and arm64 Linux hosts with GTK 4 development files and NativeScript
   font-manager installed. Collect the profile under
   `dist/native/masonkit-linux-profiles`.
2. Run `npx nx run nativescript-masonkit:build.native.windows.profile` on
   Windows with the x64 and ARM64 Rust targets and C++/WinRT build tools.
   Collect the DLLs, WinMDs, and manifests under
   `dist/native/masonkit-windows-profiles`.
3. Copy both output directories to the same relative locations on the macOS
   build host. Run `npx nx run nativescript-masonkit:verify.profile.universal`
   with the same selection. Pack the resulting directory under
   `dist/packages/masonkit-universal-profiles`.

The packager checks feature selections and hashes across all artifacts before
assembling the tarball. Frameworks own that build and pin the resulting package
in their dependency setup. Each app installs a single MasonKit build.

Frameworks migrating from Mason Core can switch their dependency and imports
to the MasonKit `layout` profile, then enable the features their adapters use.
When an app uses several framework integrations, build one profile with the
combined feature requirements.
