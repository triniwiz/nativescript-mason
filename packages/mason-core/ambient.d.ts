// Compile-time platform constants injected by bundlers / test runners.
declare const __ANDROID__: boolean;
declare const __APPLE__: boolean;
declare const __IOS__: boolean;
declare const __VISIONOS__: boolean;
declare const __WINDOWS__: boolean;
declare const __LINUX__: boolean;
declare const __HARMONYOS__: boolean;
declare const __DEV__: boolean;

// Minimal ambient platform declarations for standalone typechecking of packages/mason-core.
// Runtime accesses remain strictly behind compile-time platform guards.
declare namespace NativeScript {
  namespace Mason {
    type Mason = any;
    type IMasonElement = any;
    const Mason: any;
    const Css: any;
  }
}

declare namespace org {
  namespace nativescript {
    namespace mason {
      namespace masonkit {
        type Style = any;
        type Element = any;
        type NodeHelper = any;
        type Mason = any;
        const Style: any;
        const NodeHelper: any;
        const Mason: any;
        const AppFonts: any;
        const Geometry: any;
        const TextSelection: any;
        namespace events {
          const FileInputEvent: any;
        }
      }
    }
  }
}

declare namespace java {
  namespace nio {
    type ByteBuffer = any;
  }
}

declare const android: any;
declare const NSCMason: any;
declare const UIFont: any;
declare const MasonTextSelection: any;
declare const MasonFileInputEvent: any;
declare const interop: any;
declare type MasonStyle = any;
declare type MasonElementObjc = any;
declare type MasonNode = any;
declare type NSMutableData = any;
declare function mason_gtk_register_fonts(dir: string): void;
declare function mason_ohos_set_system_backdrop(view: any, enabled: boolean): void;
