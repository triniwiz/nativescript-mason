#pragma once
// Required BEFORE any C++/WinRT header. Also pulls in combaseapi's DllCanUnloadNow declaration
// (HRESULT, no dllexport) that exports.cpp's definition must match.
#include <unknwn.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
// The XAML stack (see XamlNamespace.h): WinUI 3 (Windows App SDK) on Windows, UWP system XAML
// on Xbox. Every header of it the sources use is here, so files include no XAML-stack headers.
#ifdef NS_XAML_UWP
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Controls.Primitives.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Media.Imaging.h>
#include <winrt/Windows.UI.Xaml.Hosting.h>
#include <winrt/Windows.UI.Xaml.Input.h>
#include <winrt/Windows.UI.Xaml.Documents.h>
#include <winrt/Windows.UI.Xaml.Automation.h>
#include <winrt/Windows.UI.Xaml.Automation.Peers.h>
#include <winrt/Windows.UI.Xaml.Automation.Provider.h>
#include <winrt/Windows.UI.Composition.h>
#include <winrt/Windows.System.h>
#include <winrt/Windows.UI.Input.h>
#include <winrt/Windows.Devices.Input.h>
#include <winrt/Windows.Graphics.DirectX.h>
#else
#include <winrt/Microsoft.UI.Xaml.h>
#include <winrt/Microsoft.UI.Xaml.Controls.h>
#include <winrt/Microsoft.UI.Xaml.Controls.Primitives.h>
#include <winrt/Microsoft.UI.Xaml.Media.h>
#include <winrt/Microsoft.UI.Xaml.Media.Imaging.h>
#include <winrt/Microsoft.UI.Xaml.Hosting.h>
#include <winrt/Microsoft.UI.Xaml.Input.h>
#include <winrt/Microsoft.UI.Xaml.Documents.h>
#include <winrt/Microsoft.UI.Xaml.Automation.h>
#include <winrt/Microsoft.UI.Xaml.Automation.Peers.h>
#include <winrt/Microsoft.UI.Xaml.Automation.Provider.h>
#include <winrt/Microsoft.UI.Composition.h>
#include <winrt/Microsoft.UI.Dispatching.h>
#include <winrt/Microsoft.UI.Input.h>
#include <winrt/Microsoft.Graphics.DirectX.h>
#include <winrt/Microsoft.UI.Content.h>
#include <winrt/Microsoft.UI.Interop.h>
#endif
#include "XamlNamespace.h"
#include <array>
#include <memory>
#include <mutex>
#include <string>
#include <vector>
// SIMD for the computed-layout tree (parity with the iOS `simd` SIMD4/SIMD2 storage). Header-only
// in the Windows SDK; portable across x64 (SSE) and ARM64 (NEON), unlike raw <xmmintrin.h>.
#include <DirectXMath.h>

// mason-c C ABI. The component links masonnative.lib (built from crates/mason-windows) and reaches
// the Rust Taffy engine purely through these `extern "C"` functions. Only cross-platform entry
// points are referenced (no apple-only helpers), so the static archive resolves cleanly.
#include "include/mason_native.h"

namespace winrt::ns_xaml
{
    // The dispatcher queue an element's thread runs. WinUI exposes it per element; UWP's system
    // XAML doesn't, but there an element always belongs to the current (UI) thread.
    inline winrt::xaml_dispatching::DispatcherQueue DispatcherQueueOf([[maybe_unused]] winrt::xaml::UIElement const& element)
    {
#ifdef NS_XAML_UWP
        return winrt::Windows::System::DispatcherQueue::GetForCurrentThread();
#else
        return element.DispatcherQueue();
#endif
    }
}
