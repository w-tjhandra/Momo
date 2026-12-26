#ifndef MOMO_FFI_H
#define MOMO_FFI_H

#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MomoEngineHandle MomoEngineHandle;
typedef void (*MomoCallback)(void *user_data);

MomoEngineHandle *momo_engine_new(void);
void momo_engine_free(MomoEngineHandle *handle);
void momo_engine_set_callback(MomoEngineHandle *handle, MomoCallback cb, void *user_data);
void momo_engine_start(MomoEngineHandle *handle);
void momo_engine_stop(MomoEngineHandle *handle);
void momo_engine_configure(MomoEngineHandle *handle, const char *config_json);
void momo_engine_set_popup_open(MomoEngineHandle *handle, bool open);
void momo_engine_rescan(MomoEngineHandle *handle);
void momo_engine_refresh_now(MomoEngineHandle *handle);

char *momo_engine_get_compact_json(MomoEngineHandle *handle);
char *momo_engine_get_popup_json(MomoEngineHandle *handle);
char *momo_engine_get_hardware_json(MomoEngineHandle *handle);

char *momo_profiles_load_json(void);
bool momo_profiles_save_json(const char *json_ptr);
void momo_launch_system_monitor(void);
void momo_string_free(char *ptr);

#ifdef __cplusplus
}
#endif

#endif // MOMO_FFI_H
