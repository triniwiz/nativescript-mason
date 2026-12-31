/* What libmasonkit.so has on HarmonyOS besides mason_linux.h. Widgets are ArkUI_NodeHandle. */
#ifndef MASON_HARMONYOS_H
#define MASON_HARMONYOS_H

#include "mason_linux.h"

/* `kind`: 0 draws before the next frame, 1 runs with it, 2 runs after `delay` milliseconds. */
typedef void (*mason_ohos_wake_fn)(int32_t kind, double delay);
typedef void (*mason_ohos_resize_fn)(void *widget);
typedef void (*mason_ohos_text_fn)(const char *text);
typedef void (*mason_ohos_file_picker_fn)(void *element, bool multiple, const char *accept);

void mason_ohos_start(mason_ohos_wake_fn wake, mason_ohos_resize_fn resize, mason_ohos_text_fn cursor);
void mason_ohos_set_window(float density, float width, float height);
void mason_ohos_set_active(bool active);
void mason_ohos_run(int32_t kind);
void mason_ohos_layout(void *widget, float width, float height);
void mason_ohos_hold(void *object);
void mason_ohos_release(void *object);
void mason_ohos_set_view(void *node, bool exists);
void mason_ohos_set_announcer(mason_ohos_text_fn announcer);
void mason_ohos_set_file_picker(mason_ohos_file_picker_fn picker);
void mason_ohos_set_system_backdrop(void *element, bool on);
void mason_ohos_set_touch_action(void *element, int32_t flags);
void mason_ohos_input_set_files(void *element, const char *paths);

#endif
