# Platform support

MasonKit runs on iOS, Android, Windows, Xbox, Linux and HarmonyOS. The Rust layout engine (`mason-core`, built on [taffy](https://github.com/DioxusLabs/taffy)) is shared by all of them; each platform has its own native view layer that draws, measures text and handles input.

## Requirements

| Platform | NativeScript runtime | OS minimum | Native library shipped in the package |
| --- | --- | --- | --- |
| iOS | `@nativescript/ios` 8.0+ | iOS 15.6 | `platforms/ios/Mason/Mason.xcframework.zip`, a Swift package (iOS, visionOS and Mac Catalyst slices) |
| Android | `@nativescript/android` 8.0+ | API 21 | `platforms/android/masonkit-release.aar` (arm, arm64, x86, x86_64) |
| Windows | `@nativescript/windows` 9.1+ | Windows 10/11 with the Windows App SDK (WinUI 3) | `platforms/windows/{x64,arm64}/NativeScript.Mason.{dll,winmd}` |
| Xbox | `@nativescript/xbox` 0.1.0-alpha.0+ ([in alpha](/platforms/xbox#setup)) | Xbox One or Series X\|S in Developer Mode | `platforms/xbox/x64/NativeScript.Mason.{dll,winmd}` |
| Linux | `@nativescript/linux` 0.1.0-alpha.0+ | GTK 4.6 | `platforms/linux/lib/{x64,arm64}/libmasonkit.so` and `platforms/linux/include/mason_linux.h` |
| HarmonyOS | `@nativescript/harmonyos` 0.1.0-alpha.0+ ([not on npm yet](/platforms/harmonyos#setup)) | HarmonyOS 5.0.0 (API 12) | `platforms/harmonyos/lib/{arm64,x64}/libmasonkit.so` and `platforms/harmonyos/include` |

The runtime minimums come from the `nativescript.platforms` field of the package's `package.json`. The OS minimums come from the native projects: `MinimumOSVersion` in the xcframework and `minSdk` in the AAR's Gradle build.

The Android library also depends on Glide (images), declared in `platforms/android/include.gradle` and resolved by Gradle when you build your app.

Fonts come from `@nativescript/font-manager`, a dependency of MasonKit. It adds its native library on each platform (Maven on Android, SPM on iOS, NuGet on Windows); on Linux it registers fonts with fontconfig, which MasonKit's text reads, and on HarmonyOS MasonKit reads the font files it loaded.

## Feature differences

Almost everything in these docs behaves the same on every platform. The differences below are the ones confirmed in the native code. Xbox shares the code of Windows; the few things that differ there are on [its page](/platforms/xbox#differences-from-windows).

| Feature | iOS | Android | Windows | Linux | HarmonyOS |
| --- | --- | --- | --- | --- | --- |
| Flexbox, grid, block, inline flow, float | Yes | Yes | Yes | Yes | Yes |
| `position: fixed` / `sticky` | Yes | Yes | Yes | Yes | Yes |
| `writing-mode: vertical-rl` / `vertical-lr`, vertical containers | Yes | Yes | Yes | Yes (Pango vertical gravity) | Yes |
| `text-orientation`, `text-combine-upright` | Yes | Yes | Yes | `text-orientation` only (see [Linux](/platforms/linux)) | `text-orientation` only (see [HarmonyOS](/platforms/harmonyos)) |
| `text-spacing-trim` | Yes | Yes (font's `halt`) | Yes (fonts with `halt`/`vhal`) | No | No |
| Floats in vertical text | Yes | Yes | Yes | No | No |
| `mask-*`, `clip-path`, `mask-border-*`, `border-image` | Yes | Yes | Yes (see notes) | Yes (see [Linux](/platforms/linux)) | Yes (see [HarmonyOS](/platforms/harmonyos)) |
| SVG `url()` backgrounds and `Img` | Built-in static SVG reader | Built-in static SVG reader | Built-in static SVG reader, drawn with Direct2D | Built-in static SVG reader, drawn with Cairo | Built-in static SVG reader |
| `backdrop-filter` | Yes (snapshot of the content behind) | Yes (live on the GPU from API 31, snapshot below) | Yes | Mason content only | Yes (blur by the system from API 15, else Mason content only) |
| `mix-blend-mode` | Yes | Yes (most modes need API 29) | No | Yes | Yes |
| Selecting text (`user-select`) | Yes | Yes | No | Yes | Yes |
| Keyboard focus on any element (`tabindex`) | Yes, with a hardware keyboard | No | Yes | Yes | Yes, with a hardware keyboard from API 14 |
| Tooltips (`title`) | Mac Catalyst | No | Yes | Yes | No |
| `box-shadow` backend switch (`setBoxShadowRenderMode`) | No-op | Yes | No-op (always Composition) | No-op | No-op |
| `<details>` / `<summary>` | Native | Native | Native | Native | Native |
| `<input>` types | All types in `InputType` are mapped | All types mapped | All types mapped | All types mapped (GTK controls) | All types mapped (ArkUI controls and pickers) |

Notes:

- **`backdrop-filter` on iOS** renders a snapshot of what is behind the element through Core Image, again each time that content changes. The snapshot also includes content painted above the element, skips Metal-backed layers, and does not refresh for animations that run only on the render server. [`-mason-backdrop: system`](/styling/effects#system-blur) uses the system's blur instead.
- **`backdrop-filter` on Android** filters what is behind the element live, on the GPU, from Android 12 (API 31). Video in a `TextureView` is included; `SurfaceView` content is not. Older versions filter a small software snapshot, taken again each time the screen changes, which misses both.
- **Mask hit testing.** As in browsers, `clip-path` limits where an element can be tapped and masks do not.
- **`url(#id)` masks and clip paths.** There is no in-document SVG to reference, so they are `none` on every platform.
- **SVG.** Shapes, paths, groups, transforms, fills, strokes, opacity, gradients, patterns, masks, markers, text, `<use>`, `<symbol>`, `<clipPath>`, `<style>` sheets with simple selectors and raster data-URL `<image>` work on every platform. Filters and `<textPath>` are not supported anywhere.
- **SVG text** uses the platform's fonts, so glyphs differ between platforms as fonts do. iOS, Android, Linux (Pango) and HarmonyOS find app fonts by family name; Windows uses installed fonts only, with `serif`, `sans-serif` and `monospace` mapped to Times New Roman, Arial and Consolas as Chrome does.
- **Vertical writing modes.** Cell sizes come from the font's vertical metrics where it has them, so they can differ between platforms as the fonts do. See [Writing modes](/styling/flow#writing-modes).

## Platform-specific APIs

The box-shadow backend can be switched on Android (the other platforms export both functions as no-ops):

```ts
import { setBoxShadowRenderMode, setBoxShadowSoftwareRasterScale } from '@triniwiz/nativescript-masonkit';

if (__ANDROID__) {
  // 'auto' | 'render-node' | 'software'
  setBoxShadowRenderMode('auto');
  setBoxShadowSoftwareRasterScale(null);
}
```

## More

- [Windows](/platforms/windows): how the Windows component is packaged and what differs there.
- [Xbox](/platforms/xbox): how to run on a console and what differs from Windows.
- [Linux](/platforms/linux): how the Linux library is packaged and what differs there.
- [HarmonyOS](/platforms/harmonyos): how the HarmonyOS library is packaged and what differs there.
- [Using Mason natively](/platforms/native): driving the Kotlin and Swift libraries without NativeScript.
