// mason_harmonyos.h, and the runtime and core APIs native-host.harmonyos.ts uses.

declare const __HARMONYOS__: boolean;

declare module 'ns:arkts' {
  export const host: any;
}

declare module '@nativescript/core/utils/arkts.harmonyos' {
  export function systemModule(name: string): any;
}

declare function mason_ohos_start(wake: interop.FunctionReference<any>, resize: interop.FunctionReference<any>, cursor: interop.FunctionReference<any>): void;

declare function mason_ohos_set_window(density: number, width: number, height: number): void;

declare function mason_ohos_set_active(active: boolean): void;

declare function mason_ohos_run(kind: number): void;

declare function mason_ohos_layout(widget: interop.Pointer, width: number, height: number): void;

declare function mason_ohos_hold(object: interop.Pointer): void;

declare function mason_ohos_release(object: interop.Pointer): void;

declare function mason_ohos_set_view(node: interop.Pointer, exists: boolean): void;

declare function mason_ohos_set_system_backdrop(element: interop.Pointer, on: boolean): void;
declare function mason_ohos_set_touch_action(element: interop.Pointer, flags: number): void;

declare function mason_ohos_set_announcer(announcer: interop.FunctionReference<any>): void;

declare function mason_ohos_set_file_picker(picker: interop.FunctionReference<any>): void;

declare function mason_ohos_input_set_files(element: interop.Pointer, paths: string): void;
