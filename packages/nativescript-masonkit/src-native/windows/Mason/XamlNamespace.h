// One source, two XAML stacks. Windows builds against WinUI 3 (Windows App SDK,
// Microsoft.UI.Xaml); Xbox builds against UWP's system XAML (Windows.UI.Xaml) with NS_XAML_UWP
// (NsXamlFlavor=UWP in the project). Same API, different namespaces; the few WinUI-only
// features are behind NS_XAML_UWP where they are used.
// Included by the IDL files (XAML_NAMESPACE) and by pch.h (the winrt::xaml* aliases).
#ifndef NS_XAML_NAMESPACE_H
#define NS_XAML_NAMESPACE_H

#ifdef NS_XAML_UWP
#define XAML_NAMESPACE Windows.UI.Xaml
#define XAML_COMPOSITION_NAMESPACE Windows.UI.Composition
#else
#define XAML_NAMESPACE Microsoft.UI.Xaml
#define XAML_COMPOSITION_NAMESPACE Microsoft.UI.Composition
#endif

#if defined(__cplusplus) && !defined(__midl)
namespace winrt
{
#ifdef NS_XAML_UWP
    namespace xaml = Windows::UI::Xaml;
    namespace xaml_composition = Windows::UI::Composition;
    namespace xaml_directx = Windows::Graphics::DirectX;
    namespace xaml_dispatching = Windows::System;
    // PointerPointProperties, PointerUpdateKind.
    namespace xaml_input = Windows::UI::Input;
    // PointerDeviceType (Pointer.PointerDeviceType).
    namespace xaml_pointer = Windows::Devices::Input;
#else
    namespace xaml = Microsoft::UI::Xaml;
    namespace xaml_composition = Microsoft::UI::Composition;
    namespace xaml_directx = Microsoft::Graphics::DirectX;
    namespace xaml_dispatching = Microsoft::UI::Dispatching;
    namespace xaml_input = Microsoft::UI::Input;
    namespace xaml_pointer = Microsoft::UI::Input;
#endif
}
#endif

#endif
