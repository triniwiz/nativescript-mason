# Xbox

MasonKit runs on Xbox Series X|S and Xbox One consoles in Developer Mode through the NativeScript Xbox runtime (`@nativescript/xbox`). It uses the [Windows](/platforms/windows) component, built for the system XAML that consoles have (`Windows.UI.Xaml`) instead of WinUI 3. What these docs say about Windows applies to Xbox too, except for the differences below.

::: warning Preview
The Xbox runtime is in alpha, and the platform isn't in a stable NativeScript release yet. To try it, install the dev version of the CLI:

```bash
npm i -g nativescript@dev
```

The app also needs a `@nativescript/core` with Xbox support, which is in [NativeScript/NativeScript#11730](https://github.com/NativeScript/NativeScript/pull/11730).
:::

## Setup

Turn on *Remote Access* in the console's Dev Home and note its address, user name and password. Then install the runtime and the plugin, and run:

```bash
npm i -D @nativescript/xbox
ns plugin add @triniwiz/nativescript-masonkit

export NS_XBOX_HOST=192.168.1.20   # the console's IP address
export NS_XBOX_USER=me
export NS_XBOX_PASSWORD=secret

ns run xbox
```

Nothing is compiled for the app, so this works from macOS, Linux and Windows. The package ships `NativeScript.Mason.dll` and `NativeScript.Mason.winmd` for x64 in `platforms/xbox/x64`, and the CLI registers their classes in the app's manifest.

`__XBOX__` and `__WINDOWS__` are both `true` on Xbox. Files resolve as `x.xbox.ts`, then `x.windows.ts`, then `x.ts`.

## Differences from Windows

- **Focus.** Buttons, inputs, and links and `tabindex` elements inside a paragraph take the focus of the gamepad and keyboard. Other elements with a `tabindex` can't, because system XAML only focuses controls. The focus ring is a single white line around the element.
- **Gamepad.** <kbd>A</kbd> clicks a focused button and follows a focused link.
- **Number inputs** are text fields with a number keyboard instead of a number box.
- **`cursor`** has no effect.

## Building the component

It is built on Windows from the same sources as the Windows component, with the same [prerequisites](/platforms/windows#building-the-component). It also needs `@nativescript/font-manager` in `node_modules`, so run `npm install` first.

```powershell
cd packages/nativescript-masonkit/src-native/windows
pwsh ./publish.ps1 -Target xbox
```

From the package directory, `npm run build:xbox` does the same. The binaries go to `platforms/xbox/x64`.
