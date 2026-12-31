# Mason — Contributor Context

A working guide for anyone picking up this codebase. It covers architecture, build flow, known gotchas, and bugs that have already been fixed (so you don't re-investigate them).

---

## What Mason Is

Mason is a CSS-layout engine for NativeScript. It wraps a Rust core (`crates/mason-core`, built on [taffy](https://github.com/DioxusLabs/taffy)) with native bindings for Android (Kotlin, via JNI) and iOS (Swift, via a static lib). The NativeScript plugin layer (`packages/nativescript-masonkit`) exposes a set of view primitives — `View`, `Scroll`, `Text`, `Img`, `Button` — that host Mason nodes and delegate layout to the Rust engine.

The demo app at `apps/demo-solid` uses a SolidJS renderer (`@nativescript-community/solid-js`) and is the primary integration test surface.

---

## Repository Layout

```
crates/
  mason-core/         Rust layout engine (taffy-based)
  mason-android/      Rust JNI bindings for Android
  mason-ios/          Rust FFI bindings for iOS

packages/nativescript-masonkit/
  src/                TypeScript plugin (common + platform)
  style.ts            CSS property → mason-core style buffer
  scroll/             Scroll view (iOS/Android split)
  platforms/
    android/          masonkit-release.aar (pre-built)
    ios/              Mason.xcframework (pre-built)

  src-native/
    mason-android/    Kotlin source → produces the AAR
    mason-ios/        Swift source → produces the xcframework

apps/demo-solid/      SolidJS demo / integration harness
```

---

## Build Flow

### Android AAR

```bash
cd packages/nativescript-masonkit/src-native/mason-android
./gradlew :masonkit:assembleRelease -Prust.targets=all
# Copy output:
cp masonkit/build/outputs/aar/masonkit-release.aar \
   ../../platforms/android/
```

- Gradle's cargo plugin builds the Rust crate (`mason-android`) automatically.
- Omit `-Prust.targets=all` (host arch only) for faster iteration during development.
- **Two environment traps**, both of which surface as a one-line `BUILD FAILED`
  that says nothing about the cause:
  - `rustc`/`cargo` must be on the **Gradle daemon's** `PATH`, not just the
    calling shell's. Failure reads `A problem occurred starting process 'command
    'rustc''`. Use `--no-daemon` after changing the environment.
  - A Rust build script invokes **`python`**, not `python3`. On a machine with
    only `python3`, `~/.cargo/bin/python` may symlink to `/usr/bin/python3`,
    which is an Xcode shim that fails when invoked under the name `python`
    (`python: error: Failed to locate 'python'`). Put a real `python` shim
    (`#!/bin/sh` + `exec /usr/bin/python3 "$@"`) ahead of it on `PATH`.
- **`assembleRelease` can leave a stale AAR in place on failure.** Check the
  artifact's timestamp before copying it to `platforms/android/` — a failed build
  copied blind ships the previous binary and looks like a mystery regression.

### iOS xcframework

```bash
# Build Rust static libs (reuses cached output):
cargo build --release -p mason-ios \
  --target aarch64-apple-ios \
  --target aarch64-apple-ios-sim \
  --target x86_64-apple-ios

# Package the framework:
cd packages/nativescript-masonkit/src-native/mason-ios
./build.sh   # produces dist/Mason.xcframework

# Copy output:
cp -R dist/Mason.xcframework ../../platforms/ios/
```

- `tools/scripts/masonkit-build-ios-native.sh` is **stale** (references a non-existent path). Use `build.sh` directly.
- visionOS builds are supported (`INCLUDE_VISIONOS=1 ./build.sh`) but require adding `SUPPORTED_PLATFORMS = "... xros xrsimulator"` to `Mason.xcodeproj` before they'll link.

### Running the demo

```bash
cd apps/demo-solid
ANDROID_HOME=$HOME/Library/Android/sdk ns run android
# or
LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 ns run ios
```

- `ANDROID_HOME` is **not** in the shell profile — you must export it.
- `ns run ios` requires `LANG`/`LC_ALL` set or CocoaPods doctor check fails (exit 127).
- The plugin is **symlinked** into `node_modules`, so TypeScript changes hot-apply via livesync.
- AAR or xcframework changes require **stopping and restarting** `ns run` — livesync does not reload native code.

### Verifying on device/simulator

**Android:**
```bash
# Screenshot
$ANDROID_HOME/platform-tools/adb exec-out screencap -p > screen.png
# Tap
adb shell input tap X Y   # screen is 1080×2400
# Logs
adb logcat -s MASON_TXTDBG
adb logcat -G 16M -c     # enlarge + clear ring buffer before a single action
```

**iOS:**
```bash
xcrun simctl io booted screenshot screen.png
# Tapping the simulator from a script is hard (no idb/cliclick).
# Workaround: set initialRouteName in app.tsx and let livesync open that page.
```

- The `Read` tool rejects device screenshots once many images are in-session — resize with `sips -Z 760` first.
- After force-stop + relaunch, Android may crash with "No view found for id … for fragment Page" — `adb shell am force-stop <pkg>` then `am start` avoids it (not a Mason bug).

### Test suites

See **Testing** below. `cargo test -p mason-core --all-targets` is green (65
binaries) — the old note here about `wpt_css_align_batch1.rs` not compiling and
`display_contents_text_only_smoke` failing is stale, both were fixed.

Android: `./gradlew :masonkit:testReleaseUnitTest` runs the JVM tests (they need
`unitTests.returnDefaultValues`, since `Background.kt` builds a `Paint` at class
load). Anything that loads `libmasonnative` or uses framework text classes lives in
`androidTest` and runs on a device or emulator via
`./gradlew :masonkit:connectedReleaseAndroidTest`. Node-only trees have no views,
so tests that read child layouts link nodes to the root's flat tree themselves
(see `linkLayout` in `LayoutTests.kt`). iOS: `xcodebuild test -scheme Mason` in
`src-native/mason-ios/Mason`.

---

## Architecture Invariants

### 1. Dirty propagation must reach the root

In `crates/mason-core/src/tree.rs`, every structural or style mutation must mark dirty **all the way up the ancestor chain** via `Tree::mark_dirty_inner(tree, parent)`, **not** just the immediate parent via `node.mark_dirty()`.

`compute_layout` from the root returns a node's **cached** layout when it isn't dirty and never recurses into it. If only the immediate parent is dirtied, the root cache stays valid and the subtree is never re-laid-out.

**Symptom when wrong:** add items → remove → re-add leaves re-added flex children at `x=0 y=0 w=0 h=0` (ghost squares at the container's top-left).

**All of these** must call `mark_dirty_inner`: `detach_inner`, `add_child_at_index`, `insert_before`, `insert_after`, `remove_all`, `with_style_mut`.

### 2. Inline segment packed array stride is 4

`TextEngine.kt collectAndCacheSegments` ↔ Rust `NodeNativeSetSegmentsPacked` (`crates/mason-android/src/node.rs`).

The float array stride is **4 per segment** on both sides:
- Text segment: `width / ascent / descent / flags`
- InlineChild: baseline at `i*4`

iOS uses typed `CMasonSegment` structs — no stride issue there.

### 3. `_nativeIndexFor` for child indexing

NativeScript views attach to the mason node tree **lazily** (on `loaded`). But placeholders (`<br>`) and text nodes attach immediately. So `_children` JS indices run ahead of native children.

`common.ts _nativeIndexFor()` maps a JS index to the native index by counting only natively-attached preceding siblings. Any new native-attach call site must go through it.

### 4. Non-text child insert/remove must invalidate the parent text engine

Inserting or removing a non-text child (e.g. `<br>`) under a `TextContainer` must call `engine.invalidateInlineSegments()` on the **parent** — `invalidateDescendantTextViews(child, …)` only touches the child subtree.

This is handled in `Node.kt` and `MasonNode.swift` `addChildAt/appendChild/removeChildAt/replaceChildAt`. New call sites must do the same.

### 5. `removeView` must unlink the mason node — not just the Android/iOS view

**Android:** `View.addView`/`removeView` (and `Scroll`) mutate the **mason node tree**, not the Android view tree directly. `addView` → `node.appendChild/addChildAt` → `NodeUtils.addView` → `super.addView` under `node.suppressChildOps`. Removal must mirror this: `removeView` → `node.removeChild(childNode)` (detaches the Android view + Rust node + invalidates layout).

**iOS:** `MasonUIView` and `Scroll` expose `removeView(_:)`/`removeView(at:)` which call `node.removeChild` (detaches subview + `mason_node_remove_child` + invalidates). `_removeViewFromNativeVisualTree` in `view/index.ios.ts` and `scroll/index.ios.ts` must call `nativeView.removeView(child.nativeViewProtected)` — **not** just `removeFromSuperview`.

Bug pattern: a bare `super.removeView`/`removeFromSuperview` orphans the mason node → stale layout slots, ghost backgrounds, corruption after add-then-remove.

### 6. iOS `MasonNode.parent` setter does NOT detach the Rust node

Explicit `mason_node_remove_child` calls are required on all removal paths. The setter alone is not enough.

### 7. Overflow and border-radius clipping are independent

**Border-radius alone must not clip child content.** Only the element's own background/border are rounded. Children clip only when `overflow != visible`.

- iOS: `MasonElement.swift` — no `else if hasRadii` mask branch on overflow-visible views.
- Android: `ViewUtils.kt render()` — the `if (hasRadii) canvas.clipPath(innerPath)` content clip is guarded by an `overflowClipsContent` per-axis test.

### 8. iOS CSS transform + frame assignment

CSS `transform` is applied as `view.transform` in `MasonUIView.layoutSubviews`. Assigning `view.frame` on a view that already carries a non-identity transform is undefined in UIKit — it collapses/skews the view.

When a view has a non-identity transform: position via `view.bounds` (size only) + `view.center` (= `newFrame.midX/midY`). Only use the `view.frame = newFrame` fast path when `view.transform.isIdentity && CATransform3DIsIdentity(view.layer.transform)`.

### 9. iOS shadow layers are hosted in the child's own layer (non-clipping views)

`MasonStyle.syncShadowLayer` hosts `mShadowLayer` in the **view's own layer** (`view.layer.insertSublayer(_, at: 0)`) for non-clipping views. This means the shadow moves, frees, and animates with the view by construction — no orphan tracking needed.

**Clipping views** (`masksToBounds == true`, overflow hidden/scroll/clip) keep the superview-hosted path so the shadow can escape the clip. That path retains the reconcile sweep (`reconcileShadowLayers`), per-frame reposition from `applyToView`, and disabled implicit animation (`action(forKey:)` → `NSNull()`).

`MasonShadowLayer.draw` clips out the view interior and only paints outside. The inner-clip and caster paths must be in exact agreement — an inflation gap (even 1px) opens a corner wedge where the opaque caster fill leaks through.

On Windows the outer shadow likewise paints only outside the box: `BuildShadow` (`Css.cpp`) draws the caster through a `MaskBrush` whose mask is a nine-grid with a hollow rounded centre (`RoundedHole` in `RoundedMask.h`). The shadow visual sits over the element's children, so an unmasked one greys whatever it covers.

### 10. Typed style setters must `prepareMut()` before writing

Unstyled nodes share one copy-on-write style buffer. A Kotlin or Swift setter that
writes `values` without `prepareMut()` writes into every node sharing it (one
text view's font became every text view's font). NativeScript never hit this
because `style.ts` copies first; the native typed APIs (`Style.kt`,
`MasonStyle.swift`) must do the same.

### 11. Android: `Node.appendChild` flags the root's compute cache

`Element.computeAndLayout` returns the cached layout tree while the root's
`computeCacheDirty` is clear. Appending under a non-root node (Scroll content)
must also flag the root, or the new subtree is never laid out and stays 0x0.

### 12. Android: `applyLayoutFlat` never skips a child with a pending request

The unchanged-frame skip also checks `isLayoutRequested`; skipping a child that
asked for layout leaves its request (and its children) stuck.

### 13. Android: `invalidateLayout` requests layout directly

When attached and not mid-compute or mid-layout it calls `requestLayout()` so the
current traversal computes; the posted compute is only for the other cases.
Posting first cost a frame on every mutation.

### 14. Android pixel snapping

Box edges round to the nearest device pixel, as taffy and browsers do, so siblings
share edges. Text views still snap outward (floor the near edge, ceil the far one),
since a view narrower than its measured width re-wraps the last word.

### 15. Float and scroll-container hints come from `mark_dirty`

`collect_floats` and `fix_scroll_container_sizes` only run when the tree's sticky
`has_floats` / `has_scroll_containers` hint is set. Buffer writes reach Rust via
`mark_dirty`, not `with_style_mut`, so `mark_dirty` refreshes both hints.

### 16. iOS node ownership

The Rust `AppleNode` points at its Swift `MasonNode` without retaining it (it is
cleared in `deinit`); a text node's container is weak. Either one strong turns
every node into a leak. `NSCMason.shared.debugStats()` reports live nodes and
style buffers for checking.

### 17. The shipped `.swiftinterface` must compile

NativeScript reads Mason through the ObjC runtime, but Swift apps import the
textual interface. Overloads Swift accepts in-module can be invalid there (an enum
with an `Int8` raw type and an `Int32` `rawValue` overload broke every Swift
consumer). Build a Swift app against the release xcframework when changing public
Swift API.

---

## Benchmarking

Performance numbers come from the `xplat-benchmarks` repo, which runs the same
scenarios on NativeScript core, NativeScript + Mason and Mason used directly from
Swift/Kotlin. Its README covers how to build and run each app. Two things matter
when measuring Mason changes:

- Compare A/B builds interleaved across rounds and take the median of per-round
  medians; one stalled round can otherwise move a result.
- On the Android emulator, compile apps ahead of time after every install
  (`adb shell cmd package compile -m speed -f <pkg>`); a fresh install runs
  interpreted and is several times slower.

Where the time goes (iOS, styled-cards M, NativeScript + Mason): NativeScript
core's CSS apply ~31%, its native replay through masonkit setters ~27%, UIKit
`addSubview` ~14%. Mason driven directly from Swift mounts the same scene about
2.6x faster, so the NativeScript layer is the remaining gap.

---

## Testing

```bash
npm test           # the CSS value layer, in Node, no device, no native build
npm run test:keys  # generated StyleKeys/StateKeys match tools/scripts/style-keys/style-keys.schema
npm run test:rust  # cargo test -p mason-core --all-targets  (65 binaries, green)
```

**The rule that keeps bugs cheap: a unit or parsing bug must fail in `npm test`
before it is allowed to reach a device.** Historically almost every bug found in
this repo lived in `style.ts`/`properties.ts` — percent off by 100×, a
percent-blind converter, a shorthand mislabelling a bare number — and each was
found by running an app. They are all catchable in milliseconds.

### How the Node tests reach `style.ts` at all

`tools/testing/` (config in `vitest.config.ts`, helpers in `mason-test-kit/`).
Three things make it work, and all three are worth knowing before you extend it:

1. **The `Style` seam needs no production change.** `Style` has no constructor of
   its own, `prepareMut()` is a no-op while `REF_COUNT === 1`, and `commitState()`
   only ORs bits into `isDirty` while `inBatch` is true. So
   `style-under-test.ts` hands a `new Style()` a plain `ArrayBuffer`, sized from
   the style keys schema, and no platform branch is ever taken.
2. **Offsets are parsed out of the source, not copied.** `style-keys.ts` reads
   `enum StyleKeys` from `style.ts`; `utils-stub.ts` reads the enums from
   `utils/index.d.ts`. A copied table would be one more place to drift — it
   drifted twice while these tests were being written.
3. **`@nativescript/core` is loadable in Node, but only just.** The barrel pulls
   in the application lifecycle and the HTTP stack, so `ns-core-stub.ts` aliases
   it and re-exports the *real* classes from their leaf modules;
   `platform-suffix-resolver.ts` resolves core's platform-suffixed and
   directory-style imports (Node's resolver rejects both) and swaps the two
   modules that define `NSObject`/`java` subclasses at import time; `setup.ts`
   installs a self-similar proxy for the `android`/`java`/`androidx` namespaces
   that core reads module-scope constants from.

   It resolves to core's `.android` variants — an arbitrary but deliberate pick:
   the iOS ones need a real Objective-C runtime (`NSObject` subclassing at module
   scope in `timer`, `fps-meter`, `application`), while Android's only read
   constants off namespaces the proxy can stand in for. Mason itself is
   platform-neutral here — `__ANDROID__`/`__APPLE__` are both `false`.

**Not testable in Node, don't try:** core's selector engine and `CssState`. They
need `application`, `platform/screen`, `fps-meter` and a live `ViewBase` tree;
stubbing far enough to load them means the thing under test is no longer core.
Real selector matching stays on-device.

### Known duplicate CSS registrations

`properties.spec.ts` carries an allow-list of 16 CSS names registered by **both**
core and masonkit (`margin`, `padding`, `background`, `border-radius`,
`vertical-align`, `flex`, ...). Two properties answer the same declaration and
which one runs depends on registration order. Pre-existing, and not obviously
safe to collapse — deduping `margin` would swap mason's whole-shorthand handler
for core's expand-to-four-longhands one. The allow-list exists so a *new* clash
fails in CI rather than on a device.

## Mixing with plain NativeScript views

Mason views and plain `{N}` views nest **both** ways, and all four
(platform × direction) combinations have explicit code:

- **A `{N}` view inside a mason container** — `View.addView` calls
  `node.mason.nodeForView(child)` (`Mason.kt`), which for a non-`Element` view
  creates a mason **leaf** with `setDefaultMeasureFunction()`. A `<Label>` or
  `StackLayout` participates in flex/grid as one atomic box, and NativeScript
  lays out its own children. iOS is at parity (`MasonElement.swift`,
  `MasonUIView.swift`).
- **A mason view inside a `{N}` layout** — `View.kt`'s `onMeasure` takes the
  `if (parent !is Element)` branch and acts as a layout root; iOS mirrors it in
  `view/index.ios.ts` (`if (!parentIsMason)`).

### The CSS boundary: web semantics inside a mason subtree

A mason element is a mason element; **a plain `{N}` view keeps core's semantics,
including core's `px`**. That is deliberate — it is the only way to avoid
redefining `px` for every plain NativeScript app that merely installs masonkit.

Two mechanisms enforce it, and both exist because getting this wrong broke plain
views app-wide:

1. **`registerAlongsideCore(property)`** in `properties.ts`. `CssProperty.register()`
   installs its accessors with `Object.defineProperty`, so for a CSS name core
   already owns the *last* registration wins outright — masonkit's. That silently
   shadowed core's handling of `margin`, `padding`, `background`, `background-*`,
   `border-color`, `border-radius`, `box-shadow`, `transform`, `vertical-align`,
   `text-overflow`, `align-content`, `flex`, `flex-flow`, `font-family` and
   `white-space` for **every view in the app**: a plain `StackLayout` with
   `margin: 10` in a stylesheet got nothing at all. This helper keeps core's
   descriptor and picks by `isMasonView(this)` at assignment time.
2. **`overrideForMasonViews(property, …)`**, for the 13 core properties mason
   narrows with `overrideHandlers`. `overrideHandlers` *replaces* core's handlers
   and core keeps the originals in a closure, so the fallback has to be named
   explicitly (hence `FlexWrapParse`, `TextAlignmentParse`, … in `properties.ts`).
   Before this, the converters handed core's `setNative` a raw CSS string, and
   the `valueChanged` bodies *reverted* the value (`target.x = oldValue`) whenever
   there was no mason style — i.e. on every plain view.

`tools/testing/core-view-unaffected.spec.ts` is the guard. **Any new property that
collides with a core CSS name must go through `registerAlongsideCore`** —
`properties.spec.ts` fails on an unrouted collision.

`isMasonView()` deliberately asks whether the view *is* a mason element, not
whether it sits inside one: a plain view parented into a mason tree has no mason
style buffer, so its value still has to be converted for core. (There was a
`isMasonChild_` Symbol read here that nothing ever assigned — the 17 write sites
set a string `_isMasonChild` instead. Removed; the guard now says what it does.)

### Layout styles on plain children

A plain view inside a Mason container keeps core's Style, parsing and cascade.
`foreign-layout.ts` mirrors its layout longhands (size, min/max, margins, flex,
self-alignment, position and insets, grid placement) into its Mason leaf. While
attached, its Style sits on a shared prototype whose setters call core's and then
copy the effective value; release on native removal restores the prototype. Core
`px` objects (device pixels) are converted to dip first. Unsetting a local
`CssProperty` falls back to its default, not the class value, as it does on any
core view. On Windows the leaf lives on the XAML element (`PanelCore.h`
`ForeignLeaf`), since JS holds a view of its style buffer; panels and Text
inline boxes copy size, min/max and margins from the element on each measure,
so the bridge skips those there.

**Known gap:** font inheritance does not cross into mason.
`common.ts`'s `[fontInternalProperty.setNative]` is `if (!__WINDOWS__) return;`,
and `fontInternal` is core's *inheritable* aggregate font property — so a
`font-family`/size/weight set on a plain `{N}` ancestor is dropped on a mason
descendant. Mason's own `font-family` works (see below); inheritance across the
boundary does not.

## Units: `px` is a CSS pixel

**`px` means a CSS pixel — the same size as a dip — exactly as on the web.** A bare
number is dip too. `dppx` is the escape hatch for a literal device pixel.

This deliberately differs from `@nativescript/core`, where `px` *is* a device
pixel. Mason's whole surface is web elements styled with web CSS, so pasted CSS
has to mean what it means in a browser. A plain NativeScript view in the same app
keeps core's semantics.

Buffer units, which is where this gets confusing:

| Field | Buffer holds | So a dip input is |
|---|---|---|
| geometry (width, padding, inset, gap, border width) | device px | multiplied by the screen scale |
| `FONT_SIZE`, `LETTER_SPACING`, absolute `LINE_HEIGHT` (TYPE 1) | dip | stored as-is (iOS reads points, Android's spans apply the density) |

A unitless `line-height` (TYPE 0) is a multiplier of the font size. Native callers of
the typed APIs follow the same rule: `setLineHeight(20, false)` means 20 dip/pt.

The getters return CSS px in both cases, so `style.width` round-trips.

Every layer that parses a length has to agree, and there are five:
`style.ts` (the three `*FromString` helpers plus each `case 'px'`),
`utils/index.{ios,android}.ts` (the older JSON compat path),
`Border.kt`, `BorderParser.swift`, and `crates/mason-core/src/utils/grid.rs`.
Guarded by `packages/nativescript-masonkit/style.spec.ts`, which runs the whole
table at screen scales 1, 2 and 3 — **at scale 1 a px/dip confusion is invisible,
which is why several of them shipped.** `crates/mason-core/tests/grid_track_units.rs`
pins the Rust end.

Two traps this replaced, worth knowing about if you find old code or notes:
- Android's `Border.kt` treated `px` as a device pixel while iOS's `BorderParser.swift`
  already scaled it, so `border: 2px` rendered 3× thinner on Android at 3×.
- `apps/demo-solid/src/webspec/cssToStyle.ts` used to rewrite every `Npx` token to
  `Ndip` before handing a fixture to mason. WebSpec was 374/374 green without a
  single `px` value ever reaching the engine.

### Relative units

`rem`, `em`, `pt`, `vw`, `vh`, `vmin`, `vmax` all resolve. Two things they need
that a style buffer cannot supply — a root font size and the viewport — live in
`packages/nativescript-masonkit/units.ts` (`cssUnits`), pushed in by the platform
at init (`tree/index.android.ts`, `tree/index.ios.ts`); Android mirrors them on
`Mason.shared`, iOS on `NSCMason`. Defaults are the CSS defaults: a 16px root
font size, and a zero viewport so an unresolvable `vw` collapses to 0 rather than
silently becoming a bare number in the wrong unit.

Suffix order matters in every one of the five parsers: **`rem` also ends with
`em`, and `dppx` with `px`.**

`em` on a length resolves against the element's own font size (threaded through
as `emBasis`), as CSS computes it: a `%`/`em` font size (stored as a percentage)
is a share of the parent's, and an element with none inherits its nearest Mason
ancestor's (read only from styles that already exist); `em` on **`font-size` itself** becomes a *percentage*, because
that is exactly what the buffer's percent type already means — `1.5em` is stored
as `150%` and native inheritance resolves it against the parent.

`calc()`, `min()`, `max()` and `clamp()` are evaluated by Mason itself
(`css-math.ts`), with the same units: core only evaluates `calc(`, with
`@csstools/css-calc`, which can't mix `rem` with `px` and knows no viewport. The
length parsers in `style.ts` evaluate a whole-value function; string values the
natives parse (`border-radius`, `box-shadow`, `transform`, ...) have every
function that resolves substituted first (`resolveCssMathIn`). A percentage's
basis is only known at layout, so `calc(100% - 20px)` stays unresolved (0, with
a diagnostic); a pure-`%` result stays a percentage. On `font-size`, `em` is
parent-relative like `%`, so an em-only expression becomes a percentage.

`rem` was the sharpest edge after `px`: core falls through to
`parseFloat('1rem')` → `1`, so `padding: 1rem` became **1 dip instead of 16**.
`@nativescript/tailwind` pre-multiplies rem by 16 before mason ever sees it,
which is why Tailwind users never hit it and hand-written CSS always did.

## Diagnostics: what CSS was dropped

Every parser used to drop what it didn't understand in silence — not one
`console.warn` in `style.ts`, not one log line in the native HTML parser.

```ts
import { setCssDiagnostics, formatCssDiagnostics } from '@triniwiz/nativescript-masonkit';
setCssDiagnostics(true);
// ... render ...
console.log(formatCssDiagnostics());
```

Reports unknown units, unresolvable viewport units, unparsable values, and
function values Mason can't evaluate: `var()` (core substitutes it in a
stylesheet) and a `calc()`/`min()`/`max()`/`clamp()` that mixes `%` with a
length.

It is also a **test oracle**: `diagnostics.spec.ts` feeds a stylesheet's worth of
declarations through and snapshots the drop list, so a regression that starts
dropping something shows up as a new line — no fixture per property, no device.

## Style / JS → Native Dispatch

`style.ts` properties write into a shared 64-bit state buffer and signal native via:

```
commitState(StateKeys.X)
  → microtask flushStyleSyncs
  → syncStyleParts(lowLow, lowHigh, highLow, highHigh)   // 128-bit dirty mask as four int32 words
      Android: Element.syncStyleParts   iOS: mason_syncStyleParts
  → Style.setStateFromHalves
  → updateNativeStyle
  → updateTextStyle
  → notifyTextStyleChanged(state)
  → styleChangeListener?.onChange(low, high)
```

**The JS setters bypass the native Swift/Kotlin property setters entirely.** Do not rely on a Swift `MasonStyle.fontSize` setter firing when JS sets `fontSize`. The `setStateFromHalves` path is the one that runs.

**StateKeys.SIZE ≠ StateKeys.FONT_SIZE.** `SIZE` is the width/height flag (flag 20). `FONT_SIZE` is flag 56. They are distinct; confusing them is a latent footgun — the `number` case in `style.ts set fontSize` historically committed `SIZE` instead of `FONT_SIZE`.

**Android `styleChangeListener` may be an ancestor.** The listener for a child node is often a parent `Scroll` or `View`. `onChange` only calls `invalidateDescendantTextViews` on the listener's own node and has no reference to which node actually changed. Visual-only changes (backgroundColor, border, shadow) must also call `(node.view as? View)?.invalidate()` directly on the changed node's own Style — not rely on the listener to propagate.

---

## Text Engine

### Android

- `includeFontPadding` defaults to **`false`**. Web/iOS don't add Android's extra font metrics padding — defaulting to true inflates line boxes to ~1.33×; false gives ~1.17× (natural Roboto).
- Letter-spacing uses `LetterSpacingSpan` (a `MetricAffectingSpan` that sets `tp.letterSpacing = px / tp.textSize`), **not** `ScaleXSpan`. `ScaleXSpan` scales glyph width — it does not add tracking.
- Letter-spacing must be fixed in **both** `TextEngine.kt` (~line 1694) and `TextNode.kt` (~line 204). Fixing only one leaves the other broken.
- Line boxes with inline boxes: `ViewSpan.getSize` reports the box's extent as the run's font metrics, and the line-height spans (`TextNode.FixedLineHeightSpan`, `NormalLineHeightSpan`) then size each line. A fixed line-height sizes the text's strut, and a box taller than it grows the line (CSS 2.1 §10.8); `ViewSpan` records its extent as a `TextNode.InlineBox` for this. A paragraph's height is the larger of the StaticLayout height and mason-core's inline layout, and the box views are placed from the StaticLayout, so a line that doesn't grow shows as a box drawn over the line above.
- **StaticLayout leaks line metrics.** A line that breaks inside a text run starts from the `FontMetricsInt` the previous line's `LineHeightSpan`s left behind, so the text line after a box line starts as tall as the box. `LineBoxes.afterBoxLine` flags that line and the spans size it from the text's own metrics.

### iOS

- Regular-weight text must render via `CTRunDraw`, not `drawRunWithFakeBold`. The fake-bold condition is `!isBold && weight >= 600` (CSS weight cutoff), **not** `>= 0.4` (CoreText trait scale). Every regular run has CSS weight 400; `400 >= 0.4` fires the fake-bold path → fuzzy, too-heavy glyphs.
- Single-line block text height is floored to `CTFontGetSize(font) * 1.2`. CoreText's single-line typographic bounds come out ~1.0× (SF/Helvetica report leading=0 and ascent+descent ≈ 1em). The 1.2× floor makes a single line match the web/Android `line-height: normal` box. It applies only to `line-height: normal`: an explicit line-height is the line box, n lines are n line boxes, and the ink that overflows a tight one is drawn by `MasonInkLayer`, a sublayer of the text layer outset by the overflow. CJK fonts' CTLines are spaced by the font's height past `maximumLineHeight` unless the paragraph's maximum line spacing is 0, which only a CTParagraphStyle can say, so `TextEngine.framesetter(_:)` converts fixed line boxes to one. CoreText also keeps a fixed line box one line-height from the next when it holds an inline box taller than it (the box overlaps the next line); `grownBoxLines` moves those lines and the ones after them so the line grows to fit, as in CSS, in both measure and `drawMultiLine`, and text segments of a fixed line box report its extents rather than the font's, so mason-core's IFC stacks the lines the same way.
- Font metrics (`syncFontMetricsNow`) must be read from a font sized to `resolvedFontSize`, not a fixed `UIFont.labelFontSize` (17pt) stub. Use `baseFont.withSize(CGFloat(resolvedFontSize))` before reading ascent/descent/xHeight/capHeight/leading.

### UA default styles (both platforms)

Both platforms implement CSS user-agent default margins for block elements. They must stay **in sync**. Current values (CSS px):

| Element | Font size | Top/bottom margin |
|---------|-----------|-------------------|
| `<p>`   | 16px | 1em (16px) |
| `<h1>`  | 32px | 0.67em (21.44px) |
| `<h2>`  | 24px | 0.83em (19.92px) |
| `<h3>`  | 19px | 1em (18.72px) |
| `<h4>`  | 16px | 1.33em (21.28px) |
| `<h5>`  | 13px | 1.67em (22.18px) |
| `<h6>`  | 11px | 2.33em (24.98px) |
| `<blockquote>` | — | 1em top/bottom, 40px left/right |
| `<pre>` | — | 1em |

**iOS** (`MasonText.swift`): uses `.Points(cssPx * scale)`.
**Android** (`TextView.kt`): `margin()` helper multiplies by `resources.displayMetrics.density`.

---

## Adding a style buffer field

Byte offsets (`StyleKeys`) and dirty bits (`StateKeys`) for Rust, Kotlin, Swift,
TypeScript and the Windows shell are generated from one file,
`tools/scripts/style-keys/style-keys.schema`. To add a field:

1. Append it to `[style]` (and a bit to `[state]` if it needs its own dirty flag).
   Never move or resize an existing field.
2. `npm run gen:style-keys` rewrites the blocks between the `<style-keys:...>`
   markers in `mod.rs`, `arena.rs`, `Style.kt`, `MasonStyle.swift` and `style.ts`,
   and the whole of `windows/Mason/StyleKeys.h`.
3. Write the setter in `style.ts` (straight into the buffer, then `commitState`),
   register the CSS property in `properties.ts`, and read the bytes natively.

`npm run test:keys` (and CI) fail when a generated block is stale or was edited
by hand. C++ names are `kPascalCase` because Win32 headers define macros such as
`OVERFLOW`.

## CSS property coverage

NativeScript's own CSS engine does the stylesheet work — selectors, classes,
`@media`, `@keyframes`, `var()`, `calc()`, specificity — and mason plugs into it
by registering its properties onto core's `Style` (`properties.ts`). So `.css` /
`.scss` files genuinely cascade onto `<div>`/`<p>`/`<h1>`.

**Reserved-but-unwritable keys are the recurring bug shape here.** A `StyleKeys`
offset exists, the natives read it, and nothing in JS ever writes it — so the
property looks supported and silently does nothing. `list-style-type` was one
(item 9); five more were found and fixed:

| Property | Why it was unreachable |
|---|---|
| `font-family` | The natives keep the family on a `FontFace`, not in the buffer — `FONT_FAMILY_STATE` exists with **no value slot**. And core's `fontInternalProperty.setNative` hook is Windows-only. **It was unsettable from CSS *and* TS on both mobile platforms.** Now routed through `NodeHelper.setFontFamily` / `MasonStyle.fontFamily`. |
| `white-space` | Read by TextEngine, TextView and TextNode all along (`<pre>` depends on it), written only by the native inline-style parser. |
| `object-fit` | Read by `Img`. |
| `text-justify` | Read by `TextView`. |
| `text-decoration-thickness` | Read by `TextNode`. |

Left alone on purpose: **`font-variant-numeric`**. Its offset exists but nothing
reads it in Rust, so exposing it from CSS would write bytes into the void.
(`text-indent` was in the same state until the text engines learned to read it.)

**18 registrations were dead** — declared, `register(Style)`ed, and then dropped,
because they had no `valueChanged` and no `setNative` hook even though `style.ts`
had a working setter for every one: `background-position/size/repeat/clip`,
`backdrop-filter`, `object-position`, `border-image`, `font-stretch`,
`font-feature-settings`, `word-spacing`, `hyphens`, `writing-mode`,
`unicode-bidi`, `caret-color` and the four `corner-shape-*` longhands. All wired.

**Pseudo-classes.** `:hover` had a mask in `style.ts` but no
`@PseudoClassHandler`, so it never fired at all. And `_applyPseudoClassStyles`
assigned the **kebab-case** declaration name onto mason's `Style`, which only has
camelCase accessors — `:active { background-color: red }` stamped a dead expando.
Only the accidentally-identical names (`color`, `display`, `padding`, …) ever
worked. Both fixed.

**Logical properties.** Margin, padding, inset and size sides (`margin-block-start`,
`inline-size`, ...) are longhands of their own, stored in logical slots of the style
buffer (`*_BLOCK_START_*`, `INLINE_SIZE_*`). Each group has ORDER bytes: one write
stamp per physical and per logical slot from a per-node `LOGICAL_SEQ` counter
(renumbered by rank when it wraps). mason-core's `get_margin`/`get_padding`/
`get_inset`/`get_size`/... map each logical slot onto the physical side it lands on
for the node's resolved writing mode (`Style::writing_mode`, kept by
`sync_writing_mode`) and `direction`, and use it when it was stamped after that
side's physical value: the later declaration wins, as in CSS. TS stamps physical
writes only while the group has logical values, so horizontal-only use never touches
the stamps. Native typed setters (iOS/Android `setOrAppendState`) clear the group's
logical stamps instead: a native write overrides the UA margins. UA margins of text
types and web.ts blocks are written as logical sides (oldest stamp). Logical longhands
write through `setNative` (common.ts) so the native view isn't created early. Borders,
corner radii and `overflow-inline/block` are logical longhands too, but the painters
read physical slots, so `logical-boxes.ts` resolves them in TS: per view and group it
keeps write stamps for the physical and logical longhands, writes each physical side the
later declaration (by the box's own or nearest Mason ancestor's writing mode and
direction) through the physical setNative, and redoes it for the view and its
descendants when `writing-mode` or `direction` is set on a view.

**`flex` shorthand.** The converter tested `value.length` (the *string's* length)
instead of `values.length`, then pushed an object where core destructures a
`[property, value]` tuple — so **any three-part `flex` threw** "not iterable",
on mason and plain views alike. `flex: 1 1 auto` is about as common as CSS gets.

## Elements: what `web.ts` exposes

`web.ts` exports **61** `@CSSType` classes; `elements.ts` (`getMasonKitElements()`)
is the single registry every framework integration builds its `registerElement`
loop from, and `elements.spec.ts` guards it.

Three things worth knowing:

- **`TextType` is closed at 18 members**, so a new phrasing element cannot get
  its own native flavour without a native rebuild. `small`, `mark`, `sub`, `sup`,
  `u`, `ins`, `s`, `del`, `abbr`, `cite`, `dfn`, `q`, `kbd`, `samp`, `var`,
  `time`, `label`, `output`, `bdi`, `bdo` therefore all reuse `Span` and get their
  distinguishing look from ordinary properties (`text-decoration`,
  `vertical-align`, `font-size`, `font-family`, `background-color`). Before this
  they were all *literally indistinguishable* from surrounding text.
- **UA defaults go through `applyUaCss()`, which writes the `css:` tier**, never
  local style values. A local value outranks every stylesheet rule in
  NativeScript's cascade, so a UA default set as `view.style.x` cannot be
  overridden — `ul { margin: 0 }` and Tailwind's `list-none` both silently lost.
- **JSX types ship in the package** (`react/jsx.d.ts`, used through
  `jsxImportSource`). `react.spec.ts` compares its tags with the registry.

`<a href>` now works — the native side always made the element clickable
(`TextView.kt`'s `TextType.A` case) but nothing gave the click a destination.
`A` registers its own `click` listener and calls `Utils.openUrl`; an in-page
`#fragment` is left to the app.

## `innerHTML`

The native HTML parser (`HTMLParser.kt` / `HTMLParser.swift`, one per platform,
no shared source) maps ~60 tags. Fixed this round:

- **It was a permanent no-op on iOS.** `common.ts` guards the setter on the
  getter being truthy, and the getter was `//todo return ""`.
- **It appended instead of replacing** — assigning twice concatenated. Both
  platforms now clear the subtree first (`removeChildren` / `removeAllChildren`).
- **`<ul>`/`<ol>`/`<li>` used the wrong mechanism**: `createListView`/
  `createListItem` build the data-bound RecyclerView widget, whose marker system
  is wired for row binding and draws nothing for static markup. They now build a
  plain container with `TextType.Li` children — the only arrangement
  `ListMarkers` can draw a bullet for (see item 9 below).
- **`<!doctype html>` became a stray `<div>`** (the comment check only caught
  `<!--`, so `!doctype` fell through as a tag name).
- **`<style>`/`<script>`/`<textarea>`/`<title>` are raw-text elements** now; a
  `<style>` block's CSS used to be tokenized as markup and rendered as text.
- **Whitespace is collapsed** per HTML rules, so pretty-printed markup no longer
  injects an indentation text node between every pair of block children.
- **Inline `style` splitting is quote- and paren-aware**, so
  `background-image: url(data:image/png;base64,…)` and `font-family: "A;B"` no
  longer come apart on the `;` or the `:`.
- `class`, `id`, `href`, `alt`, `title`, `width`, `height`, `value`,
  `placeholder` and `disabled` are applied; previously **only** `style` and `src`
  were.

**Known limitation:** `class`/`id` are recorded on the node
(`Node.htmlAttributes`) but do **not** drive the CSS cascade. A node the HTML
parser builds is a native view with a mason node, not a NativeScript `ViewBase`,
so NativeScript's selector engine never sees it. Making `innerHTML` content
cascade properly means building `{N}` elements from the parser's token stream in
JS instead — worth doing, and a separate piece of work.

## Scroll

**Every block container in `web.ts` extends `Scroll`, not `View`** — `div`,
`section`, `header`, `footer`, `article`, `main`, `nav`, `aside`, `ul`, `ol` — so
any of them can scroll when `overflow` says so, as in a browser where every block
box is scrollable. Nested scroll is the norm.

This is affordable because neither platform uses the system scroll view: Android's
`Scroll` extends a custom `TwoDScrollView` (a `FrameLayout` with two-dimensional
and nested-scroll support), and on iOS the scroll component hosts a `MasonUIView`
with its own scroll handling — `scroll/index.ios.ts` says why: *"UIKit's
UIScrollView breaks with multiple nested scroll views."*

**Consequence to remember:** `Scroll.dispatchDraw` is a different method from
`View.dispatchDraw`, so anything drawn at the container level has to live in both.
List markers are the case in point — they moved out of `View.kt` into
`ListMarkers.kt` for exactly this reason. A marker mechanism that lives only in
`View` silently drops every bullet once `<ul>` is a Scroll.

### Default overflow behavior

A scroll container treats unset (`visible`) overflow as `auto` on the **Y axis only**. Horizontal stays non-scrolling unless an explicit `overflowX` is set — enabling X-auto on all divs causes surprise horizontal scrolling (any wide flex row would scroll the page sideways).

### The auto-overflow viewport trap

For a `height: auto` scroll container, `computedHeight == contentHeight` (the engine sizes the node to its content). Comparing `contentHeight > computedHeight` is always false → the container never enables scrolling. The `auto` check must compare content vs the **viewport** (the measured/laid-out box size), not the mason computed size.

- **Android**: `updateScrollState(viewportW, viewportH)` — `onMeasure` passes measured dims; `onLayout` passes `r-l, b-t`.
- **iOS**: `contentSize` is computed inside `_hasScrollOverflow`, feeding `MasonUIView._canScrollV` which handles `case .Visible: isScrollContainer && contentSize.height > bounds.height`.

### `isScrollContainer` flag

Set from the JS scroll component:
- iOS: `(view as any).isScrollContainer = true` in `scroll/index.ios.ts`
- Android: `Scroll.isAutoY()` treats `Overflow.Visible` as auto

---

## WebSpec

`tools/scripts/webspec-tests/generate.mjs` renders each vendored taffy/WPT fixture
in headless Chromium and records the real layout rects; the demo-solid WebSpec
page replays them on device and compares.

```bash
npm run gen:webspec            # regenerate the committed ground truth
npm run gen:webspec -- --check  # fail if it is stale (nightly CI)
```

**416 fixtures, 0 skipped.** It used to be 383 with 33 skipped, all for one
reason: the fixtures size boxes with runs of Ahem "X" glyphs, and without that
font the device's text metrics could never match the browser's. Ahem now ships at
`apps/demo-solid/src/fonts/Ahem.ttf`, declared in `app.css`, which was only
possible once `font-family` became settable at all.

Getting the font took a detour worth recording: the only copy in the repo is a
**woff2** inlined as base64 in `tools/scripts/webspec-tests/base.css`, and neither
platform's font loader accepts woff2. `fontTools` can convert it but needs a
`brotli` module Python 3.9 doesn't ship; Node's `zlib.brotliDecompressSync` does
the job behind a four-line shim module named `brotli`. The result is a valid TTF:
family `Ahem`, 1000 upem, ascent 800 / descent −200, and an "X" advance of exactly
1000 — i.e. a 1em square glyph, which is the whole point.

The device runner applies `base.css`'s `#test-root` rule
(`font-family: ahem; font-size: 10px; line-height: 1`) via `ROOT_DEFAULTS` in
`cssToStyle.ts`, and `FixtureTree.tsx` renders each node's own text.

**`cssToStyle.ts` no longer rewrites `px` to `dip`.** That rewrite is why the
suite could sit at 374/374 while the `px` path was completely broken.

### Whitespace in fixture text

`buildStyleTree` records each element's own text, and it **must apply HTML's
whitespace rules first** — collapse runs, drop whitespace-only. Pretty-printed
markup puts a newline and indentation between every pair of child elements; the
browser collapses that to nothing, so recording it verbatim hands the device a
text node the ground truth never had. Getting this wrong took the suite from
381/416 to **48/416** — a whitespace text node inside a flex container squeezes
every child. Cheap to spot in the fixture JSON: look for `"text": "\n  \n  "`.

### Current state

**416 / 416 on both iOS (simulator) and Android (emulator).** The last one,
`grid_relayout_vertical_text`, passes since `writing-mode` support (see below).

### writing-mode

`vertical-rl` / `vertical-lr` work for vertical text, vertical containers (block,
flex and grid children flow in the container's writing mode) and
`text-orientation: mixed | upright | sideways`.

- **Layout lives in mason-core.** For text, Rust only sizes boxes; the platform
  breaks and draws lines. So `cached_leaf_measure` (`tree_inline.rs`) and the
  leaf measure path (`tree.rs`) transpose known/available sizes into the
  platform's horizontal frame and transpose the result back. The platform
  measure and every measure cache stay horizontal. `is_vertical_writing_mode`
  walks parents, since anonymous text containers inherit. A vertical box's own
  height is its children's line length, and vertical nodes opt out of
  `ignores_offered_height`.
- **Drawing is per platform.** The layout is built with the content height as
  its line length, then turned 90° clockwise. vertical-rl is one transform
  (first line at the right). vertical-lr keeps the clockwise glyphs but stacks
  lines from the left, which no single rotation does: Android draws each line on
  its own (`TextView.drawVertical`), iOS mirrors line origins within the content
  box (`TextEngine.drawMultiLine`), Windows draws vertical-rl as one rotated
  layout and vertical-lr line by line, each clipped to its band (`TextAtlas.h`).
  Windows reads the resolved mode through `mason_node_get_writing_mode`, and
  hit testing, inline boxes and UIA bounds go through `Text::ToLayout` /
  `FromLayout`.
- **Orthogonal-flow sizing.** A vertical box's line length is its own height, a
  known height, or a definite containing-block height (taffy's percentage
  basis), including a fixed-height parent's content height when block layout
  offers none (`containing_block_height`); an available height offered by an
  auto-height parent doesn't count (`orthogonal_flow_inputs`). Failing all of those it falls back to the
  viewport height, as CSS does. In horizontal block flow its auto width is its
  line stack, not the parent's width: block items report `justify-self: start`
  for it, which taffy sizes as fit-content.
- **Mixed inline content** (text runs plus inline-blocks, buttons, images)
  inside a vertical box runs the inline layout in the box's own frame: sizes
  and margins transposed, line length = height, items centred on each line,
  placements turned back (`transpose_prepared_item`). Inline-blocks holding
  text are measured at their inherent size before the text is, so a box isn't
  shrunk to its min-content.
- **Vertical containers** (`writing_mode.rs`). Taffy only knows horizontal-tb,
  so a vertical container runs its flex, grid or block algorithm (and the
  out-of-flow pass) in a transposed frame: `StyleGuard` reads sizes and sides
  in the frame of the asking algorithm (a thread-local `LayoutFrame`), the
  child boundary in `compute_block_child_layout` turns inputs back to physical,
  and the layouts set during the algorithm are turned to physical afterwards
  (mirrored across the width for vertical-rl). Everything below the boundary
  stays physical, so the vertical-text code above is unchanged. A child in the
  container's own writing mode (`is_parallel_flow`) skips the orthogonal-flow
  fallbacks; an orthogonal one (a vertical box in horizontal flow or the
  reverse) gets a fit-content inline size (`fit_orthogonal_inline_size`).
- **text-orientation** (`VerticalText.kt/.swift/.h`, one table per platform).
  Upright graphemes get a cell along the sideways line (1em full-width, else
  the font's height) and are drawn turned back. Android scales the advance with
  `textScaleX` (Minikin drops letter spacing at a line's start); iOS kerns it
  (run delegates broke CoreText line breaking, and split runs miss an exact
  fit, hence a 1/64pt wrap slack); Windows uses inline objects. Tr characters
  (brackets, ー, 〜) are drawn sideways, which is how their vertical forms look;
  only 、。，． take vertical alternates (on iOS via
  `kCTVerticalFormsAttributeName`, filled as an outline).
  Superseded: full-width graphemes (and Tr characters the font has a vertical
  form for) now draw the font's vertical form; cells use the font's vertical
  advance (vmtx; on Android read from `Font.getBuffer()` on API 31+), else that
  font's height. A Tr character without a vertical form stays sideways.
- **Per-span text-orientation / text-combine-upright.** iOS: run attributes from
  each node's default attributes; Android: innermost `NodeSpan`'s style; Windows:
  `Span.upright`/`Span.combine` from the span's owner node. A flattened child's
  piece is built `nested` (no upright marking) so the paragraph marks the whole
  text once; marking twice doubled kerns on iOS.
- **text-combine-upright** (`all`, `digits N`): one upright 1em cell per run,
  text drawn horizontally and squeezed (iOS kern spread over the run: CoreText caps
  a negative kern at one glyph's advance).
- **text-spacing-trim**: `SpacingTrim.swift/.kt/.h`. Adjacent punctuation, paragraph
  edges and trim-all are marked when the text is built; iOS kerns (an opening or middle
  mark also draws back by `GLYPH_SHIFT_KEY`), Windows uses negative character spacing
  for marks whose drawn font lists `halt` in GPOS (`vhal` for upright cells), as Chrome,
  Android the font's `halt` (Minikin applies 'chws' by default on API 35+, so
  `space-all` adds `'chws' 0`). Upright cells in vertical text are halved instead.
  Soft line breaks (iOS `trimmingLineEdges` in `framesetter(for:)`, Android
  `layoutTrimmingLineEdges` in `newTrimmedStaticLayout`, not beside floats) lay the
  text out, trim line-start opening marks and line-end closing marks, and redo it up
  to three times until the breaks settle; a closing bracket the line broke before is
  set half-width when that lets it end the line (as Chrome; not `、。`). Windows
  (`FitLineEdges`, run from `Configure` for the Text's cached layout only, so not
  beside floats) does the same on the DirectWrite layout per width: character
  spacing for sideways marks, a resized `UprightCell` for upright ones. Its
  `LineEdgeRegistry` holds each layout so an address isn't reused while registered.
- **vertical-rl scroll containers** (overflow-x scroll/auto): `writing_mode.rs`
  moves the content right by its left overflow; iOS/Android keep the offset's
  distance from the right end (starting there), Windows uses a right-to-left
  ScrollViewer with left-to-right content. Web `scrollLeft` is 0 at the start and
  negative to the left.
- **Floats** in a vertical container: taffy places them in the transposed frame;
  the exclusion pre-pass (`measure_place_floats`) also runs in the frame and exports
  frame coordinates, which iOS/Android text uses directly in its sideways layout.
  Windows `Text::FloatExclusions` moves them into the text's sideways frame, and
  `FloatWrap` lines (built with upright cells) are drawn turned by
  `DrawVerticalLines`.
- **Inline layout of a vertical text container with inline children**
  (`tree_inline.rs`, text-container branch) runs transposed too; it used to run
  horizontally, putting each upright cell on its own line and growing the box.
- **Not supported yet:** vertical text in native text fields (`<input>`,
  `<textarea>`).

`FixtureTree.tsx` decides when a fixture has settled by polling sizes. An
all-zero snapshot does **not** count as settled: a fresh tree holds steady at 0x0
until its first layout pass, and on a slow device the old "stable for 3 polls"
rule recorded unlaid fixtures as 0x0 failures (this was the old "cold-start race",
and it produced runs of 100+ false failures on a loaded emulator). An all-zero
fixture settles after ~2 s stable; the poll cap is ~10 s and the watchdog 15 s.

## Inline flow in blocks

A block's inline children (text, `<b>`, `<a>`, inline-blocks, buttons) form one
inline flow, as on the web, so text wraps across element boundaries.

- **Runs.** `Node.normalizeInlineRuns` (Android) / `MasonNode` (iOS) group each
  run of consecutive inline-level children of a block container into one
  anonymous text container (`display: block`, CSS's anonymous block box). Block
  children stay direct children. Runs rebuild on append, insert, remove and when
  a child's or the parent's display, position or float changes. Flex and grid
  parents keep one item per child. `parent` skips anonymous nodes;
  `layoutParent` is the real parent and must be used for invalidation and native
  removal.
- **Whitespace** collapses across the pieces of a flow: no doubled space at an
  element boundary, none at a line start. HTML parsers keep whitespace-only text
  between inline elements as one space (not in flex or grid containers).
- **Inline boxes are real child views.** Inline-blocks, buttons, images and
  inputs inside text are children of the text view (the Android `TextView` is a
  ViewGroup; iOS `MasonText` adds them as subviews). The text only leaves room
  for them (Android `ViewSpan`, iOS run delegates) and the text view lays each
  one out where that room is: from the drawn text once drawn, else from Mason's
  placement (`TextView.layoutInlineBox`, `MasonText.placeInlineBox`, called from
  the layout pass). They inherit the text's opacity, transform and clip and get
  touches, gestures and accessibility like any view. In vertical text, sizes run
  along the line by height. Text views (buttons included) draw their own text
  vertically; a form control is turned clockwise with the text, so its text runs
  down the page as in a browser's vertical form controls.
- **Android text views are ViewGroups.** `TextView` (and `Button`, which
  extends it) owns its `TextPaint` and text instead of extending
  `android.widget.TextView`. Setting `text` to a `Spanned` shows it as given,
  spans drawn over the element's style, as the platform view did.
- **Taps on text pieces.** Flattened elements (`<a>`, `<b>`, `<span>` merged
  into the string) have no views. The container records which element produced
  each range of text (`NodeSpan` / `TextEngine.inlineNodeKey`), hit tests taps,
  sets `:active` on the element while pressed, and dispatches `click` to it. Events bubble through node
  parents on both platforms and honour `stopPropagation`. On iOS a
  `MasonGestureRecognizer` only fires when no deeper element handles the touch.
- **Accessibility.** Android exposes links as virtual nodes through
  `getAccessibilityNodeProvider` (NativeScript core replaces view delegates),
  wrapping an `ExploreByTouchHelper` and adding the real children it can't hold.
  iOS text views read as static text, or, when they hold links or inline boxes,
  expose text pieces, links and the box views as `accessibilityElements`.

### Windows

- **Runs** are grouped in `common.ts` (`_windowsAttach`, `_windowsInsertMember`,
  `_windowsReflow`): each run gets an anonymous `NativeScript.Mason.Text`
  (`IsAnonymous`), stamped on its members as `anonymousText_`. An inline text
  element without a border, padding or explicit size is flattened into the run
  (`SetInlineText`); any other inline-level element is an inline box
  (`SetInlineBox`). A `<p>` places its non-text children the same way. Display,
  position or float changes reach the runs from `Style._sendSync`
  (`_windowsFlowTypeChanged`).
- **Inline boxes** stay live XAML children of the Text, so they get real input.
  Their nodes are the Text node's children, the core sizes them before measuring
  the text, and DirectWrite places each as a U+FFFC inline object
  (`DWriteText.h`); `Text::ArrangeBoxes` arranges them where it put them. A
  baseline-aligned inline-block sits on its last line's baseline
  (`Text::LastBaseline`), one without text on its bottom edge. A Text on the
  TextBlock fallback (`Text.DirectWrite = false`) switches to DirectWrite when
  it first hosts a box, since a TextBlock can't leave room for one.
- **Click** goes through `Mason.AddEventListener` (`Events.cpp`): one `Tapped`
  handler per listening element or text holding inline elements, the target hit
  tested in the DirectWrite layout, then dispatched up the element tree (a
  flattened element's parent is the Text drawing it) as one cancelable Mason
  `Event` with `Target`. `stopPropagation` also marks the tap handled. A
  button's Enter, Space and UI Automation Invoke dispatch the same click.
- **`:active`** on a flattened element comes from the Text's pointer handlers as
  a `mason:active` event, which JS turns into the visual state.
- **Accessibility.** `TextAutomationPeer` exposes links and elements listening
  for clicks as `InlineAutomationPeer` children (hyperlink or text, with bounds
  and Invoke), and inline boxes as their own peers.

## Generated content (`::before`, `::after`)

`generated-content.ts` and `GeneratedElement` in `web.ts`. Core rewrites `a::before` to
`a > ::before` when it parses the selector and exposes the rules as
`StyleScope.getTypeSelectors('::before')`; on a core without that method everything here is
inert. Mason patches `CssState.updateMatch`: an element some rule could match in any state
(`accumulateChanges`, because `mayMatch` is always false on complex selectors) gets a real
`<span>` in `_before` / `_after`. Its own cascade then decides, so `:active::before` needs no
extra wiring. It has a style scope that only lets rules naming the slot through (`*` doesn't
match), stays out of `childNodes`, and joins the native tree only while `content` gives text.

### Margins on inline elements

Inline elements drawn as part of their parent's text have no box, so a side margin is a
character without ink whose advance is the margin. `mason_node_inline_margins(node, basis)`
resolves the four sides (logical, percent, calc, em). Images and inline-blocks report their
margin box to the line instead, on which their vertical margins count.

| Platform | Spacer | Trap |
| --- | --- | --- |
| iOS | U+200C with a `CTRunDelegate` | U+2064 is missing from the glyph runs, U+2800 has ink |
| Android | U+2064 with a `ReplacementSpan` | `collapseFlowSpaces` has to look past it |
| Linux | U+2064 with a `pango::AttrShape` | needs the font's ascent and descent or `line-height` grows |

`plainText` / `plain()` strip spacers from copied and accessible text.

### A line in a taller box

A lone line starts at the top of its box, as on the web. Only buttons centre it; otherwise the
element's own `align-items` (or a column's `justify-content`) moves it.

## Stacking contexts

A child's place among its siblings is its `z-index` where that applies (positioned, or a flex
or grid item, looking through `display: contents`), else between 0 and 1 for a box that paints
with the positioned ones, else 0. `z-index: auto` and `0` differ, so the style buffer has a
`STACKING` byte (`STACKING_Z_INDEX`, `STACKING_ISOLATE`) next to `Z_INDEX`.

A box with a `z-index` whose parent isn't a stacking context is *lifted*: its view moves to the
nearest ancestor that is one, or that clips or scrolls, with the machinery of `position: fixed`.
Its node, layout, events and accessibility stay where it was written. iOS and Android lift only
a box that reaches outside its parent, has a negative `z-index` or blends, and then every ordered
box of the same context that overlaps a lifted one, so that it stays over or under it. Lifted
boxes of one order paint in document order. Linux decides by style.

| Platform | File | Order | Trap |
| --- | --- | --- | --- |
| iOS | `MasonStacking.swift` | `layer.zPosition` | transforms reach the layer a turn late: read them from the style |
| Android | `MasonStacking.kt` | `getChildDrawingOrder` | a `<div>` is a `Scroll`, so it needs `OrdersChildren` too |
| Linux | `stacking.rs`, `order.rs` | GTK sibling order | reordering while allocating makes GTK measure without allocating: `settle_measured` before painting |

### Blending and opacity groups

`MIX_BLEND_MODE` in the style buffer is an index into `BLEND_MODES` (`background.rs`), and shares
the `Z_INDEX` state bit, so a change goes through the stacking code.

- iOS: `layer.compositingFilter`. Core Animation blends a layer with its superlayer's group only,
  which is why a blended box is lifted into its context.
- Android: `drawChildAndOutline` draws the child into a `saveLayer` with the mode; a context that
  holds a blended box gets a plain one. A `saveLayer` without bounds is as large as the view and
  clips what sticks out of it.
- Linux: `push_blend`, with the groups opened before anything is painted (`begin_blends`). GTK's
  shader mixes translucent sources too dark, so they are laid over the grey the mode leaves alone
  (`neutral`). It aborts on a blend of nothing with nothing.

Android clips a translucent view to its bounds. `Opacity.kt` gives the platform an alpha of 1 and
lets the parent fade the element when its shadow or a descendant sticks out. An ordered element
draws its own outset shadow, so that it follows the transform; the parent draws those of plain
ones. On iOS the shadow is a layer beside the element: `MasonElementLayer` hands it the element's
opacity, transform and animations.

GTK takes a transform made from a matrix for a 3D one, which its software renderer draws as a pink
box: parse it (`transform_2d`). Its GL renderer before 4.18 turns groups in a rotated element
twice, see `turns_groups_twice`.

## Container queries

`container-rules.js` rewrites the CSS text before any parser sees it (the `css` package throws on
`@container`): rules inside get a `--mason-container: <query>` declaration each, and declarations
with `cq*` units become `--mason-cq-<name>`. It runs in `container-loader.js` at build time and
around `addCss` / `setCss` / `appendCss` at run time.

`container-queries.ts` takes the markers off a ruleset the first time it is matched, and wraps
`CssState.updateDynamicState` to hand core only the selectors whose containers answer yes, with
`cq*` values in px. Each element keeps the answers it was styled with. When a container raises
`layoutChanged` its size is read in a microtask, and only elements whose answers differ are styled
again, so running keyframes aren't restarted.

Size containment is in the engine: `CONTAIN` in the style buffer, `contain_size` in `tree.rs`
gives a box its empty size where its content would have set it. Vertical boxes aren't contained.

## Direction (right to left)

- **Core** resolves `direction` down the tree in `sync_writing_mode` (`Flow` in `tree.rs`),
  because loose text and native-API trees never set it themselves. `Style::get_direction()`
  is own or inherited, `own_direction()` only the element's.
- **Scrollers:** `writing_mode::reach_left_overflow` moves the content of an rtl scroll
  container right by its left overflow, so platforms scroll `0..max` as always.
  `mason_node_scrolls_from_right` says when to start at the end; the web's `scrollLeft` is the
  physical offset minus the maximum.
- **Text** reads the resolved direction (`resolvedDirection` on iOS and Android,
  `TextStyle.direction` on Linux) as the paragraph's base direction. Alignment per platform:
  CoreText is physical, StaticLayout relative to the paragraph, Pango physical with `auto_dir`
  off. Android's one-line fast paths (BoringLayout, prepared text) only run left to right.
- **Unwrapped lines** are laid out wider than the box and then moved: the start edge stays in
  the box and the rest sticks out at the end side. iOS draws what sticks out in the ink layer.
- **Loose text** has no `text-overflow` of its own: it takes its block's when that clips.
- **Fields:** Android ignores a view's text direction in apps without `supportsRtl`, so
  `TextInput` overrides `getTextDirectionHeuristic`. A single-line `EditText` is laid out a
  million pixels wide and scrolls itself to its text (`showLine`). GTK flips an entry's
  alignment when the text itself runs right to left.
- **TypeScript:** logical declarations are written to the physical sides (`logical-boxes.ts`),
  which `restoreDefault` skips through `logicallySet_`: the physical property itself was never
  set, and going back to its default would wipe the side.

## 3D transforms

`crates/mason-core/src/space.rs`. A box is a plane, so perspective and the 3D
space of its ancestors come to one projective map of that plane (3x3).

- Platforms hand the raw `transform` to the core (`set_transform`) and ask
  `placed_in_3d(node)` for the map of the box inside its parent, about its top
  left corner. The parent is mapped itself, so its map is divided out.
- `None` or `is_3d` false: the platform keeps its own 2D path.
- `depth` orders the children of a `preserve-3d` box, before `z-index`. Planes
  that cross are not split. A space seen edge-on is tilted by 0.0009 rad, since
  its children can't be mapped back from a line.
- `StyleKeys.SPACE_3D` holds `SPACE_*` bits. `SPACE_TRANSFORMED` is written by the
  platform with the transform; with it, `perspective` or `preserve-3d` the box is
  a containing block for absolute ones (`Style::holds_absolute`).
- A turned `preserve-3d` box moves its children's maps too: they have to be
  placed again though nothing of theirs changed.

Per platform:

- **Android** (`MasonSpace.kt`): a view can't hold a matrix, so the parent draws
  each child through `canvas.concat`, and touches are dispatched by Mason. An
  outermost element uses `setAnimationMatrix` (API 29).
- **iOS** (`MasonSpace.swift`): the map embedded in a `CATransform3D`; depth goes
  into `zPosition`. UIKit's `convert` clips at each level, so client rects use
  `MasonSpace.inWindow`.
- **Linux** (`space.rs`): the map embedded in a `gsk::Transform`. GTK maps picked
  points without dividing by w, which `space::picked_point` puts right in
  `contains`. The software renderer paints 3D nodes pink: it gets the flat map
  that agrees at the middle of the box.
- **Windows** (`Space.h`): the map embedded in a `Matrix3DProjection` on
  `UIElement.Projection`, which XAML also hit tests through; depth goes into
  `Canvas.ZIndex`. `TransformToVisual` leaves projections out, so client rects use
  `mason_space::InWindow`.
- Core's own `css:perspective` can't be redefined, so a stylesheet's `perspective`
  reaches Mason through a shorthand onto `-mason-perspective`.

## Subgrid

The work is in our taffy fork (`compute/grid/subgrid.rs`): the parent places the items of its
subgrids, lends them to its own track sizing, and hands each subgrid the sized tracks through
`subgrid_tracks` / `set_subgrid_tracks` in `tree.rs`. `TreeInner::is_subgrid` decides whether a
template of `subgrid` counts. Template strings reach the core as they were written, so no platform
parses them.

- `gap: normal` is +0 in the style buffer and a gap of zero is -0 (`Style::gap_is_normal`): every
  gap setter has to keep them apart.
- The items of a subgrid can move while its own box stays the same and nothing in it is dirty. A
  host that skips such boxes asks `moves_children` and places its children again (GTK; WinUI's
  arrange pass does the same).
- `tests/data/grid_pages.txt` holds grids with the rects Chrome gives them, for `grid_pages.rs`.

## Tables

`table.rs` in the core is the whole layout: grid of cells, column widths, row heights, captions,
collapsed borders. In the style buffer a part of a table is `display: block` plus `TABLE_PART`, so
native code that only knows blocks keeps working; a native `display` setter has to put
`TABLE_PART` back to 0. `TABLE_FLAGS`, `COL_SPAN`, `ROW_SPAN` and `BORDER_SPACING_*` hold the rest.

- `VERTICAL_ALIGN_SET` tells an authored `baseline` from the initial one: `<table>` centres the
  cells that have neither their own, their row's nor their group's (`TABLE_CELLS_MIDDLE`).
- Rows, groups and columns have empty layout caches; dirt climbs past them to the table.
- `table_backdrop` gives the rects a row, a group or a column paints its background in. `None`
  means all of its box, as with collapsed borders.
- Text elements with a table `display` lay their child elements out as boxes, as flex ones do
  (`runs::lays_out_items`).
- `tests/data/table_pages.txt` holds tables with the rects Chrome gives them, for `tables.rs`.

### First baselines

Cells, and flex and grid items with `align-items: baseline`, line up on the first line of their
text (`first_baseline` in `tree_inline.rs`). A text leaf answers a measure call with
`BASELINE_QUERY` as the available width: its last line's baseline, or its first line's when the
available height is `FIRST_BASELINE`.

### Taller text in a line

A line makes room for inline text whose line-height is more than its paragraph's. iOS marks the
runs with `LINE_BOX_KEY` and moves the lines itself (`grownBoxLines`), since CoreText keeps a
fixed line height. Android asks every line-height span of a paragraph about each of its lines;
`LineScan` finds the spans that are on the line and `mixedHeight` adds up what they need.

## SVG background images

`url("data:image/svg+xml,...")` images (and local `.svg` files) are drawn by a small static-SVG
reader, one per platform: `SvgParser.kt` / `SvgParser.swift` (pure parsing; `SvgParserTest.kt` /
`SvgParserTests.swift` mirror each other, keep both in step) plus a renderer in each `Background`
file. Glyph outlines for `<text>` come from `SvgText.kt` / `SvgText.swift` (Paint / CoreText).
Windows draws `url()` backgrounds with Direct2D's SVG renderer (see CSS masks (Windows));
`Css::ApplyBackgroundImage` and WinUI's `SvgImageSource` are the fallback.

- **Supported:** the full path grammar (arcs become cubics per SVG F.6), basic shapes,
  `<g>` inheritance, `transform`, `style=""` and `<style>` sheets (simple selectors),
  fill/stroke paint, `fill-rule`, opacity (group opacity composites as one layer),
  caps/joins/miterlimit/dashes, `preserveAspectRatio`, gradients, `<use>`/`<symbol>`,
  `<clipPath>`, raster data-URL `<image>`, `<pattern>`, `<mask>`, markers and `<text>`/`<tspan>`.
- **Not supported:** filters, `<textPath>`, text `rotate`/`textLength`, nested `<svg>`, SVG in
  `<image>`, external references.
- **Op list.** The builder flattens the tree into `SvgOp`s (shape, begin/end group and clip,
  image, `masked(mask, content)`). Paint servers resolve per shape: a pattern becomes
  `SvgPaint.pattern` holding its own op list for one tile. Nested lists share the op budget
  (`nestedOps`).
- **Patterns** draw a tile raster at the device scale it lands at (CG `draw(byTiling:)`, Android
  `BitmapShader`). Contents inherit from the `<pattern>` (`documentStyle`), not the shape. A
  pattern that can't paint (no size/content, a cycle) returns nil and the paint's fallback is
  used, as Chrome does.
- **Masks** render content and mask offscreen in device pixels (iOS: two bitmap contexts and
  `clip(to:mask:)` with a luminance/alpha coverage image; Android: `saveLayer` + `DST_IN`, the
  luminance layer drawn over black through `LUMINANCE_MATRIX`). The region is the mask's
  x/y/width/height (default -10%/120% of the bbox) as a clip.
- **Markers** sit on `svgMarkerVertices`: arcs' inner cubics are not vertices
  (`parseSvgPathData(_:vertexEnds:)`), a closed subpath's ends take the bisector at its start.
- **Text** is laid out by the builder (x/y/dx/dy lists per element, chunks and `text-anchor`,
  white space collapse, `dominant-baseline`) and shaped per run by `svgTextShaper`, which tests
  swap for a box shaper. Outlines are taken at 100px and scaled. Runs become ordinary shapes, so
  text fills, strokes, clips and masks like any path.
- **`currentColor`** is the element's resolved CSS `color` (`style.resolvedColor`), else the
  SVG's own `color`. iOS/Android re-rasterize when it changes; Windows resolves it once.
- **Raster size:** the drawn size (after `background-size`) at device scale, cached on the
  `BackgroundLayer` until that size or the colour changes.
- **`<img>`** with an SVG `src` (data URL, file, `.svg` URL) uses the same reader: iOS
  `MasonImageLayer.svg` rasterizes at the object-fit box (clipped to the element through
  `contentsRect`), Android `SvgDrawable` at the device size it is drawn at, Windows a sprite with a
  `PaintSurface` drawn by `mason_cssmask::DrawImage`.

### SVG on Windows

Direct2D's SVG renderer has no text, markers, patterns or masks, so `SvgRewrite.h` rewrites
them in `mason_svg::Resolve` after `<style>`/`<symbol>`: text becomes DirectWrite glyph outline
paths (system fonts only), markers become transformed groups, a pattern fill becomes the shape's
clip around tiled copies (a pattern stroke uses its fallback), and each masked element is wrapped
in `__mason_mask_k` with a hidden copy of its mask content (`__mason_maskc_k`, or `maska` for
alpha). `CssMask.h`'s `DrawSvgSegments` draws the document in segments by toggling `display`,
compositing each masked element with its mask offscreen. Copies moved out of their definition
get the definition's inherited paint set explicitly (`CopyInheritedPaint`).

## CSS masks (iOS)

`mask-*` longhands, `clip-path` and `mask-border-*` are string properties on `MasonStyle`
(shorthands are split in JS; pseudo values arrive through
`MasonNode.setPseudoString` under the CSS names). All of them feed one `Mask`
(`Mask.swift`), rasterized into a `MasonMaskLayer` installed as `view.layer.mask`, so it
masks the whole element (background, border, content, children).

- **Layers** are parsed by the background parser and painted with the background painter
  (`Background.drawLayerContent`), so images, SVG data URLs, gradients, size, position,
  repeat and origin behave as for backgrounds. Bottom layer first; `mask-composite` maps
  to source-over / source-out / source-in / xor; `luminance` is luminance x alpha.
- **Sync.** `MasonStyle.syncMask` runs from `applyToView` (every layout), the setters and
  pseudo-state changes; with no mask ever set it returns at once and no layer exists. The
  layer redraws through Core Animation `display()`, with implicit animations disabled.
- **Overflow clip.** Overflow clipping also uses `layer.mask`; while a CSS mask is set the
  clip path is folded into the mask image (`routeOverflowClip`), and removing the mask
  restores the plain `CAShapeLayer`.
- **Scrolling** moves `bounds.origin`, so `MasonUIView._updateScrollMask` and
  `Scroll.layoutSubviews` keep the mask layer on the element box (`follow(viewBounds:)`).
- **Shadows.** The outset `box-shadow` lives in the superview's layer, outside the mask, so
  a masked element hides it (`isMasked`).
- **Gradients.** The shared gradient code draws `conic-gradient` (thin wedges) and
  `repeating-*` (stops unrolled across the line), for backgrounds too. Length (`px`) stop
  positions are not supported.
- **`url()`** parsing is quote-aware (`findImageURL`) and the layer splitter skips quoted
  text, so unencoded SVG data URLs containing `(`, `)` or `,` work.
- **Limits.** `mask-clip: no-clip` covers the box plus its children's frames (at most one
  box size past each edge). `url(#id)` references to SVG `<mask>` paint nothing. Hit
  testing ignores the mask but honours `clip-path`.

### clip-path, mask-border and border-image (iOS)

- **clip-path** (`ClipPath.swift`): all basic shapes (`inset`/`rect`/`xywh` with `round`,
  `circle`/`ellipse` with `at`, `polygon`/`path` with a fill rule) and reference boxes;
  `url()` and invalid values are `none`. Resolved against the computed layout boxes
  (`clipReferenceBoxes`; a box alone uses the border radii) on every layout. A clip path
  alone stays a vector `CAShapeLayer`; otherwise it clips the mask raster. The mask
  layer's frame is the clip's bounds, so `inset(-10px)` shows overflow.
- **Hit testing:** `MasonStyle.clipPathAllows` tests the clip shape; every Mason view
  overrides `point(inside:with:)` with it and `MasonElementHelpers.hitTest` checks it.
- **NineSlice.swift** is the 9-slice painter shared by `mask-border` and `border-image`:
  `NineSliceSpec` (parsing), `NineSlice.resolve` (slices in image units, widths in points,
  scaled down when opposite sides overlap), `NineSlice.tiles` (stretch / centred repeat /
  round / space; middle only with `fill`), `NineSliceSource` (raster pixels, SVG viewBox
  units, or a gradient drawn at the area). `NineSlice.draw` snaps rects to device pixels
  and draws aliased so tiles abut without seams.
- **mask-border** is multiplied into the mask (`destinationIn`), or alone is the mask;
  `luminance` converts it first. A source still loading contributes nothing.
- **border-image:** `CSSBorderRenderer.draw` calls `MasonStyle.drawBorderImage` first; a
  ready source paints the 9-slice instead of the border styles, otherwise the normal
  border draws, as in CSS. `Button` and `MasonText` draw it before their text so a `fill`
  middle stays underneath. `hasBorderImage` keeps `MasonUIView` off its CALayer paint
  path. The outset area is clipped to the view's bounds.

## CSS masks (Android)

`NodeHelper.get/setMask{Image,Size,Position,Repeat,Origin,Clip,Mode,Composite}` write
string properties on `Style`; pseudo values go through `Node.setPseudoString` under the
`mask-*` names. `Mask.kt` turns the longhands into `MaskLayer`s, each holding a
`BackgroundLayer`, so mask layers are painted by `drawBackground` like backgrounds.

- **Hook.** Every Mason view overrides `draw(canvas)` as `beginMask` → `super.draw` →
  `endMask` (one null check without a mask). `beginMask` `saveLayer`s the mask area;
  `endMask` draws the composed mask with `DST_IN`. A ViewGroup with `willNotDraw` skips
  `draw()`, so setting a mask calls `setWillNotDraw(false)`. The mask is offset by
  `scrollX/scrollY` to stay on the box.
- **Composition.** Bottom layer first, each in its own `saveLayer` carrying the
  `mask-composite` operator (SRC_OVER / SRC_OUT / SRC_IN / XOR); `luminance` is a
  ColorMatrix over black. The result is an ARGB bitmap (ALPHA_8 is drawn as coverage,
  which `DST_IN` ignores), cached per size, boxes, `currentColor`, longhands and loaded
  images; Glide's arrival invalidates the view.
- **Clip.** The saveLayer is the union of the layers' clip boxes (rectangular). `no-clip`
  grows it to the outset shadow and children's frames (at most 1024px past each edge).
- **Shadows.** The parent skips outset shadows of masked or clip-path'd children
  (`ViewUtils.drawChildrenOutsetShadows`); a masked element draws its own inside the mask
  layer when the mask reaches past the border box.
- **Gradients.** `drawGradient` handles `conic-gradient` (`SweepGradient` rotated so 0deg
  is up), `repeating-*` (`repeatGradientStops`) and length stop positions. The background
  parser produces only linear/radial, so conic and repeating gradients reach masks only.
- **`url()`** is quote- and escape-aware (`extractCssUrl`) and `splitMaskList` skips quoted
  text; the background parser's `IMAGE_REGEX` stops at the first `)`.
- **Semantics.** `space`/`round` repeat as `repeat`. A `none` layer is transparent (it
  matters for `subtract`/`intersect`); all-`none` is no mask; an unsupported image
  invalidates the list. The mask applies before a view-level `filter` RenderEffect,
  the reverse of CSS order.
- Tests: `MaskParsingTest` (JVM), `MaskInstrumentedTest` (pixels, software and HWUI).

### clip-path, mask-border and border-image (Android)

`NodeHelper.get/set{ClipPath,MaskBorderSource,…,MaskBorderMode}` write `style.clipPath` /
`style.maskBorder*`; pseudo values arrive through `Node.setPseudoString`. `border-image` is
one shorthand string, `Style.borderImage`, parsed natively on set. `HTMLParser` splits
`mask-border` / `-webkit-mask-box-image` itself.

- **clip-path** (`ClipPath.kt`, pure Kotlin): lengths stay `CssLength` until draw time
  (`LengthContext.forStyle`). All basic shapes and boxes; `url()` and invalid values are
  `none`. A box alone is its rounded rect; `border-box` reuses
  `BorderRenderer.getOuterClipPath`. The path is cached per size, boxes, radii, font size
  and value.
- **Anti-aliased clip.** `canvas.clipPath` is aliased on Android (software and HWUI), so
  the element draws into a `saveLayer` bounded by the shape and `endMask` erases outside
  with the inverse path, AA, `DST_OUT`. The mask's own layer nests inside.
- **Hit testing.** Each Mason view's `dispatchTouchEvent` refuses an `ACTION_DOWN`
  outside the shape (`clipPathRejectsTouch`), and `HitTesting.clippedOutside` drops the
  subtree for `elementFromPoint`. Point tests use a `Region` from the cached path.
- **NineSlice.kt** is the shared 9-slice painter: `BorderImageSpec` →
  `layoutNineSlice` (area, slices, used widths, up to nine `NineSlicePiece`s via
  `axisTiles`). `NineSliceSource` loads SVG data URLs (viewBox units), rasters via Glide
  (1 unit = 1 CSS px) and gradients (drawn at the area); vector sources rasterize at the
  largest piece scale, capped at 2048px. Uses `RectBox` because `RectF` is a stub in JVM
  tests.
- **mask-border** (`Mask` longhands 8–13) is composed into the same cached bitmap with
  `DST_IN`, or alone is the mask. While its image loads everything is masked; an
  undisplayable image ignores the mask border.
- **border-image:** `ViewUtils.render` asks `BorderImage.draw` first; a ready source
  paints the 9-slice (not clipped by border-radius; the outset draws past the box) and
  skips the border styles. `none`, invalid, loading or failed draws the normal border.
- Tests: `ClipPathParsingTest`, `NineSliceTest` (JVM), `ClipPathInstrumentedTest` (pixels
  and touch pass-through).

## CSS masks (Windows)

Windows parses in TS, as for the rest of its styling: `mask.windows.ts` turns the `mask-*`,
`clip-path` and `mask-border-*` longhands (gathered once per microtask in
`Style.scheduleWindowsMask`) into a JSON spec for `Css.SetMask`, `border-image` into one for
`Css.SetBorderImage`, and a `url()` background into one for `Css.SetBackgroundLayers`. Units,
colours and gradients are resolved there; `Css.cpp` decodes images (SVG text for Direct2D's
SVG renderer, rasters through WIC). `CssMask.h` lays out and paints, in device pixels.

- **Masks.** Layers composite bottom-up into an alpha surface with D2D composite modes
  (SOURCE_OVER / SOURCE_OUT / SOURCE_IN / XOR; `luminance` is `LuminanceToAlpha`), then the
  clip-path and mask-border are kept with DESTINATION_IN. `FilterEffects::Sync` shows the
  element through a `CompositionMaskBrush` on the sprite that carries `filter` (one sprite
  for both, the source visual hidden as for filters). A mask change repaints the surface in
  place; the sprite is rebuilt only when the mask comes or goes.
- **Gradients:** linear and radial from the existing TS parsers; conic is parsed in
  `mask.windows.ts` and drawn as one wedge per degree. `repeating-*` draw as non-repeating.
- **clip-path:** every basic shape and box. `path()` is drawn by the SVG renderer, so for
  hit testing it counts as its whole box. `Events.cpp` sends a tap outside the shape (on
  the element or an ancestor) to whatever is under it, and `ElementFromPoint` skips it.
- **mask-border / border-image** share `DrawNine`: each slice is copied to its own bitmap
  (after a `Flush`, since `CopyFromBitmap` reads pixels directly) and tiled with a clamped
  image brush on device-pixel edges. border-image is a sprite in the decoration layers and
  replaces the border.
- **url() backgrounds** paint `background-color` under the image layers in one surface,
  installed rounded like other composition backgrounds; a Panel's single `Background`
  brush would otherwise drop the colour. Gradients keep the XAML brush path.
- **Inputs:** `Input.AppearanceNone` keeps a checkbox's or radio's WinUI control
  (opacity 0, filling the box, so taps and keys still work) and reports no size, so the CSS
  box shows at its CSS size. `:checked` follows the native `change` event. The Windows UA
  defaults (`applyUaStyle`) no longer overwrite values the stylesheet set first.
- **SVG `currentColor`** stays a placeholder in the decoded SVG and becomes the element's CSS
  `color` (`mason_visual::CurrentColor`) when painted; the colour is part of `Apply`'s inputs,
  so a theme switch repaints. Paint on the root `<svg>` (Bootstrap Icons' `fill`) moves to a
  `<g>` around the shapes (`HoistRootPaint`): Direct2D's SVG renderer doesn't pass it down.
- Tests: `mask.windows.spec.ts`.

## Transforms and font sizes (Windows)

- **View.scale/rotate/translate.** Core's Windows `TransformGroup` (`_ensureNativeTransforms`)
  never renders on a Mason element, while a `MatrixTransform` does. `ViewBase.updateNativeTransform`
  sends them to `Css.SetTransforms`, one matrix composed in `Positioning.h` with the CSS
  `transform` and the positioning offset (`TransformParts`; each part is kept, not read back
  from `RenderTransform`). CSS keyframes of transforms run on the per-frame driver in
  `css-keyframes.ts` (`splitTransforms`), and `View.animate()` plays them per frame too
  (`animateTransforms`; the rest of the definition stays with core), since core's storyboards
  target its own group.
- **Percent and em font sizes** (`FONT_SIZE_TYPE` 1) resolve against the parent: inline runs in
  `Text::Resolve`, a Text's own size (`OwnFontSize`) against the nearest Mason ancestor with an
  absolute size. Percent ancestors are skipped because core hands the same raw value down.
- **Build clock.** MSBuild skips stale-looking sources: if the system clock moves backwards,
  delete `Mason/NativeSc.*/<arch>/Release` and `Mason/bin/<arch>/Release` before `publish.ps1`.

## <details> and <summary>

`web.ts`. `Details.open` is a core `Property`, so setting it emits `openChange` and core
re-matches `details[open]` (a plain JS attribute, as nativescript-vue sets one, never
notifies). Closed is `undefined`, not `false`: core's `[open]` matches any value that isn't
null or undefined. While closed, every child but the first `<summary>` gets a local
`display: none` (cleared on open); it also gets the `:open` pseudo-class and fires `toggle`
(`oldState`/`newState`). Opening one closes the loaded `<details>` with the same `name`
(module-level groups, joined on load). A `<summary>` tap toggles its parent.
Tests: `details.spec.ts`.

**Native (all three platforms).** The native view does the behaviour and JS only mirrors `open`
(`web.ts` `NATIVE_DETAILS`; the JS path above runs only without a platform, as in vitest):
- The role (0 none, 1 details, 2 summary) is set in `initNativeView` and `open` mirrors
  `Details.open`; set from JS, neither raises an event. Windows: `View.Role`/`View.Open`. iOS:
  `mason_detailsRole`/`mason_detailsOpen` on any Mason element (`MasonDetails`, `Details.swift`).
  Android: `Element.detailsRole`/`detailsOpen` (`Details.kt`).
- A closed details hides every child but its first summary, with its own reason, so
  `display: none` and details don't undo each other. Windows: `HideClosedContent` through
  `mason_leaf::SetHidden`. iOS/Android: mason-core (`Mason::set_details`, FFI
  `mason_node_set_details` / `NativeHelpers.nativeNodeSetDetails`). Before each layout pass
  `Tree::sync_details` marks those children `Style::hidden` (`get_display()` reports `None`, the
  style buffer keeps the author's value) and writes `NodeStateKeys::IS_HIDDEN` (state byte 5).
  Whatever a details stops hiding (opened, moved out, role cleared) is shown again. After layout,
  iOS `applyToView` and the `display` setter treat that byte like `display: none` (`isHidden`).
  Android's `applyLayoutFlat` calls `Details.syncVisibility`, which sets INVISIBLE and on show puts
  back the visibility from before.
- A summary tap, or the screen reader's action, toggles its details and dispatches `toggle` on
  it. JS listens and sets `open`, which runs the `[open]` restyle, `:open`, the JS `toggle` event
  and `name` groups as above. JS skips its own tap and hiding there. Windows: Tapped, and UI
  Automation's Expand/Collapse/Invoke (`SummaryAutomationPeer`, a Button with the ExpandCollapse
  pattern). iOS/Android: the toggle is the default action of `click`, run after dispatch unless
  `preventDefault()` was called (`NSCMason.dispatch` / `Mason.dispatch`). It walks up from the
  target to the summary and stops at a link, button or input. A summary gets a click recognizer
  / `OnClickListener` when its role is set. Accessibility: iOS makes the summary one button
  (`MasonUIView`: label from its text, `accessibilityExpandedStatus` on iOS 18+,
  `accessibilityActivate`). Android sets Button class and EXPAND/COLLAPSE actions, plus
  `expandedState` (API 36) or `stateDescription` (API 30+), in `View`/`Scroll`
  `onInitializeAccessibilityNodeInfo`. That's an override, not a delegate: core replaces
  delegates.
- The summary's first text draws the disclosure marker inside (U+25B8 closed, U+25BE open)
  unless `list-style-type` is set to `none` (Bootstrap does). Windows: `Text::SummaryMarker`.
  iOS/Android: the list `insideMarker` path (`MasonDetails.marker` / `Details.marker`). It's left
  out of the accessible name, as list markers are.
- The native HTML parsers set the roles and `open` for `<details>`/`<summary>`, so parsed markup
  toggles too. `name` groups are JS-only.
- Un-applying `[open]`/`:open` rules relies on `style.ts` treating a reset (`undefined`) of
  `color`/`background-color` as unset (state 0) on every platform. It used to keep the old value
  everywhere but Windows.

On Windows, `display: none` collapses the element (`mason_leaf::SyncDisplay`, from every
`SyncStyle`): Mason gave it an empty box but its XAML content still drew. A `ScrollViewer`
host is collapsed in place of its content, and the parent re-syncs its Mason children. Hiding
goes through `SetHidden(target, reason, …)`: it shows again once no reason is left, and only if
it was collapsed there (core's `visibility` is left alone).

## Backdrop Filter

### Android

`backdrop-filter` uses `BackdropHelper.kt` (API 31+). A `ViewTreeObserver.OnPreDrawListener` snapshots the root view into a `RenderNode`, applies the filter chain via `effectNode.setRenderEffect`, and draws the result clipped to the element's border-radius path **before** the element's own content.

During snapshot capture, `ViewUtils.render()` short-circuits to nothing for the target view (`isCapturing == true`) — its region is the "hole" the blurred backdrop fills.

**`view.setRenderEffect(null)` is always called on the view itself** — applying the effect to the view's own output blurs children, which is the wrong behavior for backdrop-filter.

### iOS

`CSSFilters.applyAsBackdrop` inserts a `UIVisualEffectView` at index 0 plus a `backgroundFilters` CALayer. Content on top stays sharp.

**Caveat:** `CALayer.backgroundFilters` is a no-op on iOS (it works on macOS only). Only `UIBlurEffect` (blur) actually works on iOS. Brightness, saturate, contrast, etc. are no-ops today — a snapshot + CIFilter pipeline (like Android's BackdropHelper) would be needed to fix this.

`MasonStyle.updateBackdropFrames(for:)` is called from `MasonUIView.layoutSubviews` to keep the effect view/layer sized to the host view's bounds (the filter is usually set before the first layout, when bounds is still `.zero`).

---

## CI

`.github/workflows/pr.yml` — every PR, plain ubuntu, no device, no browser:

| Job | What it guards |
|---|---|
| `style-keys` | The generated `StyleKeys`/`StateKeys` blocks match the schema |
| `ts-unit` | `npm test`, the JSX-intrinsics check, and the plugin typecheck |
| `rust` | `cargo fmt --check` and `cargo test -p mason-core --all-targets` |

`.github/workflows/nightly.yml` — the slow half: `gen:webspec --check` against a
real Chromium, Kotlin unit tests, Swift unit tests.

There was no `.github/` at all before this; the only CI artefact was a
`.travis.yml` from 2023 that built and never tested.

## Screen Scale

All iOS code uses `NSCMason.scale` — **not** `UIScreen.main.scale`. `NSCMason.scale` reads from `window.traitCollection.displayScale` (correct for multi-screen and visionOS scenarios). Using `UIScreen.main.scale` is incorrect on visionOS and potentially on external displays.

`NSCMason.scale` is a computed property (no longer a `let` constant).

---

## SolidJS Demo — Known Pitfalls

### Events use `on:` namespace

The NS SolidJS renderer only wires event listeners for props starting with `on:`. Using `onClick`/`onTap` silently falls through to `setAttribute` and never attaches a listener.

```tsx
// Wrong — never fires:
<view onClick={handler} />

// Correct:
// @ts-ignore
<view on:click={handler} />
```

Each usage needs a `// @ts-ignore` on the line above (JSX has no types for the `on:` namespace).

Also required: `set target`/`set currentTarget` no-op setters on Mason's `Event` class in `common.ts` — undom-ng stamps these during dispatch.

### Scroll requires `overflowY: 'scroll'` or relies on auto-default

A plain `<scroll>` now auto-scrolls vertically when content overflows (the auto-default). To force always-scroll, set `overflowY: 'scroll'`.

---

## HarmonyOS

`crates/mason-linux` also builds for `aarch64-unknown-linux-ohos` and `x86_64-unknown-linux-ohos`. There `gtk` is `crates/mason-arkui`,
the parts of gtk4, gdk, gsk, pango and cairo the crate uses, over ArkUI nodes and OH_Drawing. A widget
pointer is its `ArkUI_NodeHandle`. `ohos/` holds what differs: inputs, dialogs, aria, fonts, SVG text.

- Core lays out in device pixels there; `element.rs` converts with `core_px()`.
- Functions newer than API 12 are looked up at run time (`platform::symbol`, `symbol_in`), so the
  library still loads on older systems.
- The build script adds emulated TLS to the target: without it each Rust thread local takes a
  pthread key, and a process has 128.
- ArkUI drops the focus of an empty container, so painted elements focus a zero-size text (`key_node`).
- A placeholder's baseline offset counts from its bottom in ArkUI and from its top in Skia; `pango.rs`
  measures which one it has.
- Nested scrollers: `ScrolledWindow::pan` claims a drag, and the gesture interrupter lets only the
  claimer pan. Its node is known from API 18 on.

---

## font-manager Integration

Mason consumes font-manager as a **published** dependency, not local source:

- Android: `api 'org.nativescript:fontmanager:1.0.7'` in `masonkit/build.gradle`
- iOS: remote SwiftPM `XCRemoteSwiftPackageReference` pointing to `github.com/NativeScript/font-manager`

A source fix in the font-manager repo does **nothing** until font-manager is rebuilt + published and masonkit bumps the version, then the AAR/xcframework is rebuilt.

**Known latent font-manager issue (not Mason's bug):** `FontFace.kt:566` has a typo `"san-serif"` (should be `"sans-serif"`). The default sans-serif family misses the `Typeface.SANS_SERIF` fast path and falls through to `Typeface.create("Roboto", style)`. Mostly harmless (Roboto is the default anyway) but technically wrong.

---

## Open Items (as of 2026-06-19, triaged 2026-08-26)

1. **iOS backdrop non-blur filters** — brightness/saturate/contrast/etc. are no-ops (`CALayer.backgroundFilters` is macOS-only). **Fixed 2026-08-26**: `CSSFilters.swift`'s `applyAsBackdrop` now snapshots the content behind the view (`captureBackdropToCIImage`, walking to the root view and excluding the element's own subtree), runs the CSS filter chain through the existing Metal/`CIContext` pipeline (reused from `apply(to:)`), and re-renders on a `CADisplayLink` throttled to ~30fps while the view is on-window. Pure blur (no other filters) still uses the compositor-backed `UIVisualEffectView` path unchanged — it's cheaper and already live. Border-radius clip (independent of `overflow`, per invariant #7) is re-queried each frame via a `clipPathProvider` closure. Compiles clean; full xcframework rebuilt successfully.
2. **Gradient backgrounds in deeply-nested scroll children** — they don't paint until an external repaint trigger. Solid color backgrounds work. **Fixed 2026-08-26**: root cause was a missing follow-up draw pass, not a cache-invalidation bug — `drawGradient` in `Background.kt` now calls `view?.postInvalidateOnAnimation()` right after (re)building a `Shader`, since a freshly-built gradient `Shader` can miss painting on the very draw call that constructs it (a deeply nested scroll child's first real-size `onDraw` can race the shader's GPU texture upload), while solid-color `Paint.color` fills need no such upload and always painted correctly first-try. Verified via Kotlin compile + full AAR rebuild.
3. **visionOS xcframework** — Rust compiles cleanly. `SUPPORTED_PLATFORMS = "xrsimulator xros iphonesimulator iphoneos"` and `XROS_DEPLOYMENT_TARGET = 1.0` are now both set on the framework target in `Mason.xcodeproj` (2026-08-26). Still untested: nobody has run `INCLUDE_VISIONOS=1 ./build.sh` end-to-end against a visionOS SDK to confirm it links.
4. **`<p>` inside a tight pill is taller on iOS than Android** — residual ~1.17× vs ~1.20× line-height difference (natural SF-vs-Roboto variation, same as web). **Accepted as a platform limitation, not a Mason bug** (2026-08-26) — the iOS 1.2× single-line floor exists specifically to fix a prior tight-line-height clipping bug (see [[mason-ios-tight-lineheight-clip]]); shrinking it to match Android risks reopening glyph clipping on tight pills for a marginal cross-platform delta that real browsers exhibit too. Set `margin: 0` on the `<p>` as the workaround for tight layouts.
5. **UA default styles are duplicated per platform** — `MasonText.swift` and `TextView.kt` must be kept in sync manually. **Fixed 2026-08-26**: the (font-size, margin) numbers for `p`/`h1`-`h6`/`blockquote`/`pre` now live in one place, `crates/mason-core/src/utils/ua_defaults.rs::ua_default_for_tag` (unit-tested per tag), exposed via `mason_ua_default_for_tag` (mason-c → iOS, cbindgen-generated header) and `Mason.nativeUaDefaultForTag` (mason-android JNI). Both `MasonText.swift` and `TextView.kt` now call through to native for the numeric values; each platform still applies its own scale/density multiplier locally (unchanged). Non-numeric per-tag styling (`display`, `fontWeight`, `fontFamily`, gesture wiring, etc.) was left untouched — only the shared numeric table moved. Verified: cross-platform value diff found the two platforms already agreed (no drift bug); `cargo test -p mason-core` (10/10); Kotlin compile + full AAR rebuild; full xcframework rebuild; on-device smoke test on both platforms (no crashes, JNI call confirmed working, headings/margins render as before).
6. **`Button.kt:215` latent flag bug** — `activeTextKeys != StateKeys.NONE` after an `and` is always true. **Fixed 2026-08-26**: `StateKeys` (`Style.kt`) now has a proper `equals`/`hashCode` override based on `low`/`high`, so `!= StateKeys.NONE` compares by value instead of by reference. This was the only place in the codebase comparing `StateKeys` with `==`/`!=`, so the fix is contained — it also incidentally fixed the same latent bug at the two sibling call sites (`disabledTextKeys`, `focusTextKeys`) that weren't in the original note.
7. **`<em>`/`<i>`/`<pre>` were unreachable from every framework** — the native side (`TextType.kt`/`MasonText.swift`) has always fully implemented `Em`/`I` (italic) and `Pre` (monospace + `white-space:pre` + UA margin), but `web.ts` never exported classes for them, so no app could ever render `<em>`, `<i>`, or `<pre>`. **Fixed 2026-08-30**: added `Em`, `I`, `Pre` to `web.ts` (TS-only, no native rebuild needed — verified the native TextType switch already had cases for all three before adding).
8. **Element registration drifted per framework, with no shared source of truth** — demo-solid, demo-vue and demo-react each hand-maintained their own `registerElement` tag list at the app layer, independent of each other and of Angular's `registerMasonKitElements`. This is exactly how demo-react ended up mid-migration with only 4 of ~30 tags registered (`div`/`scroll`/`span`/`button`), and how demo-vue was missing a dozen tags (`ul`/`ol`/`li`/`scroll`/`blockquote`/`strong`/`em`/`i`/`pre`/`a`/`h5`/`h6`/`article`/`main`/`nav`/`header`/`footer`/`aside`) that demo-solid already had. **Fixed 2026-08-30**: extracted the canonical tag/ctor/container-flag list (previously duplicated inside `angular/src/element-registry.ts`) into `packages/nativescript-masonkit/elements.ts` (`getMasonKitElements()`), a plain data list every framework integration builds its registration loop from. Angular's `element-registry.ts` now consumes it directly; demo-solid, demo-react and demo-vue's `index.ts`/`app.ts` now loop over it instead of hand-listing tags. Preserves the "`/web`'s more specific element wins" priority (e.g. `/web`'s inline `Li` over the base package's container `Li`) and the original PascalCase spelling for MasonKit's own widgets (`View`, `TextArea`, ...) — lowercasing those up front would have silently dropped Angular's derived kebab-case spelling (`<text-area>`). Needed matching `tsconfig` path-mapping entries for the new `/elements` subpath in 5 places (`tsconfig.base.json`, the angular sub-package's `tsconfig.angular.json` which has no wildcard fallback, and demo-vue/demo-angular's own tsconfigs) — demo-solid/demo-react didn't need one, they already resolve `@triniwiz/*` via a wildcard.
9. **`<ul>`/`<ol>`/`<li>` had no UA-default box model, and rendered with no visible markers when statically nested.** **Fixed 2026-08-31**, but the initial diagnosis (and a first, abandoned implementation) were wrong — recorded here so a future session doesn't repeat the detour:
   - The **wrong turn**: `packages/nativescript-masonkit/index.d.ts`'s `Ul`/`Ol` re-export `list/index.android.ts`'s `UnorderedList`/`OrderedList` — a data-bound, RecyclerView-backed widget (`<List items=… itemTemplate=…>`), and its item type, `li/index.android.ts`'s `Li` (backed by the native `Li`/`MasonLi` classes), genuinely has a full working marker-drawing system (`Li.kt`'s `drawMarker`/`calculateMarkerMetrics`, `MasonLi.swift`'s equivalent) — but it's wired for that RecyclerView item-binding flow (`ListView.kt` sets `li.position`/`li.isOrdered` per bound row), not for plain static nesting. Reaching for that class and manually driving it (adding a Kotlin `Li.bind(position, isOrdered)`, reserving a marker gutter via `node.style.padding`) got the marker *glyph* rendering, but never got the *text* to move out of the marker's way — because that whole apparatus is irrelevant to the actual live code path (below), not because the approach needed one more fix. All of that (the `bind()` method, `li/index.*.ts`'s `bindPosition`, `Li.bindPosition` in `index.d.ts`) was reverted.
   - **The real, already-built, already-wired mechanism**: `View.kt`'s `dispatchDraw` (and the iOS `MasonUIView` equivalent) unconditionally calls `drawListItemMarkers()`, which scans a plain container's *own* children for ones whose `TextType == .Li`, and draws a bullet/circle/square/decimal marker positioned relative to each such child's own resolved `left` — reading color via `child.style.resolvedColor` (correctly) and list-style-type via `LIST_STYLE_TYPE`/`LIST_STYLE_TYPE_STATE` (falling back to `disc` if unset). This is a completely separate, simpler, purely draw-time mechanism with zero Taffy-side bookkeeping — it works as long as `<li>` content is a `TextType.Li`-flavored **inline Text** child (`web.ts`'s original `Li extends Text`, which this session had briefly deleted in favor of the wrong `Li` above — restored) of a plain container (`web.ts`'s `Ul`/`Ol extends View`).
   - Three small real gaps this exposed and fixed: (1) `web.ts` had no `Ol` at all (only `Ul`) and its `Li` — now restored — needed the browser's `margin: 1em 0; padding-inline-start: 40px` UA default, which `applyListUaDefaults()` now sets on both `Ul` and `Ol`, giving `drawListItemMarkers` a reserved gutter for free since it draws relative to each `<li>`'s (padding-shifted) own position; (2) **no JS-settable `list-style-type` property existed anywhere** (`StyleKeys.LIST_STYLE_TYPE`/`_STATE` were reserved constants nobody wrote to) — added a `listStyleType` getter/setter to `style.ts` (mirrors `boxSizing`'s exact pattern), so `Ol`'s constructor can set `'decimal'` (`Ul` needs nothing — `disc` is `drawListItemMarkers`'s own fallback); (3) both platforms' `TextType.Li` case was a no-op (`Kotlin: {}` / `Swift: break`) — real `<li>` is block-level (`display: list-item`); with no display override at all every `<li>` defaulted to inline and multiple list items ran together on one line. Added `style.display = Block` to both platforms' `Li` case (mirrors the existing `Blockquote` case) — **the fix that actually made per-item lines and correct marker-per-line possible**; the padding/listStyleType pieces alone weren't sufficient.
   - Verified on-device (Android emulator): both `<ul>` (3 discs) and `<ol>` (decimal 1./2./3.) render with correct per-item bullets/numbers, correct white (CSS `color`-following) marker color, correct left-of-text position with no overlap, one line per `<li>`. iOS got the matching `MasonText.swift` `.Li` display-block case but was **not** device-verified this session (no iOS toolchain available) — low risk since it mirrors the already-proven Android fix exactly and iOS's `drawListItemMarkers`-equivalent/marker-drawing code was already unchanged.
10. **WebSpec (`tools/scripts/webspec-tests/`) only ever tested generic `<div>` flex/grid box geometry** — despite reaching 374/374 on both platforms, it never exercised the actual custom elements (headings, paragraphs, lists, links, inline formatting) — "100% WebSpec" was never the same claim as "custom elements match mobile web." **Extended 2026-08-30**: `generate.mjs` now also walks a `custom_element_tests/` fixture directory (hand-authored, not vendored from taffy) through the same real-Chromium-ground-truth pipeline, covering `h1`-`h6`/`p`/`blockquote`/`pre`'s UA-default margins end-to-end (native tag → real layout numbers), not just the Rust-level hardcoded-constant unit tests `ua_defaults.rs` already had. `FixtureTree.tsx` gained a small per-tag JSX-literal renderer map (no `Dynamic`-by-string-tag helper exists in this custom Solid renderer) selected by a new `tree.tag` field threaded through `buildStyleTree`/`collectExpectedRects`. Deliberately did **not** attempt list markers, `img`/`button`/`a` (native-chrome differences vs. browser rendering, or asset-loading complexity), or inline-element (`span`/`b`/`em`/...) text flow (blocked by the pre-existing "Ahem font not bundled" limitation, same wall the original harness already hit) — each has its own blocker, see item 9 and the pre-existing `skipped.json` reasons.
