// Called only on the native UI thread. Menus and OS notifications share the
// Rust engine. No window identifiers, titles or process names cross this API.
#pragma once
#include <stdbool.h>
#include <stdint.h>

enum { SD_TOGGLE = 101, SD_PREVIEW, SD_RELOAD, SD_REPORT, SD_QUIT };
bool sd_enabled(void);
int sd_volume(void);
bool sd_action(int command); // 0..100 sets volume
void sd_event(const char *name);
uint32_t sd_idle_ms(void); // zero cancels the one-shot timer
void sd_report(char output[2048]);
int native_run(void);
void native_error(const char *message);
