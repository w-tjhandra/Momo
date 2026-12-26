use momo_core::{profiles, EngineConfig, MomoEngine};
use std::ffi::{c_char, c_void, CStr, CString};
use std::process::{Command, Stdio};

pub type MomoCallback = extern "C" fn(user_data: *mut c_void);

pub struct MomoEngineHandle {
    engine: MomoEngine,
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("").unwrap())
        .into_raw()
}

#[no_mangle]
pub extern "C" fn momo_engine_new() -> *mut MomoEngineHandle {
    Box::into_raw(Box::new(MomoEngineHandle {
        engine: MomoEngine::new(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_free(handle: *mut MomoEngineHandle) {
    if !handle.is_null() {
        let mut boxed = Box::from_raw(handle);
        boxed.engine.stop();
        drop(boxed);
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_set_callback(
    handle: *mut MomoEngineHandle,
    cb: Option<MomoCallback>,
    user_data: *mut c_void,
) {
    if handle.is_null() {
        return;
    }
    let h = &*handle;
    if let Some(callback) = cb {
        let addr = user_data as usize;
        h.engine.set_callback(move || {
            callback(addr as *mut c_void);
        });
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_start(handle: *mut MomoEngineHandle) {
    if !handle.is_null() {
        (*handle).engine.start();
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_stop(handle: *mut MomoEngineHandle) {
    if !handle.is_null() {
        (*handle).engine.stop();
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_configure(
    handle: *mut MomoEngineHandle,
    config_json: *const c_char,
) {
    if handle.is_null() || config_json.is_null() {
        return;
    }
    let Ok(raw) = CStr::from_ptr(config_json).to_str() else {
        return;
    };
    if let Ok(cfg) = serde_json::from_str::<EngineConfig>(raw) {
        (*handle).engine.configure(cfg);
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_set_popup_open(handle: *mut MomoEngineHandle, open: bool) {
    if !handle.is_null() {
        (*handle).engine.set_popup_open(open);
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_rescan(handle: *mut MomoEngineHandle) {
    if !handle.is_null() {
        (*handle).engine.rescan();
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_refresh_now(handle: *mut MomoEngineHandle) {
    if !handle.is_null() {
        (*handle).engine.refresh_now();
    }
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_get_compact_json(
    handle: *mut MomoEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    to_c_string((*handle).engine.compact_json())
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_get_popup_json(
    handle: *mut MomoEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    to_c_string((*handle).engine.popup_json())
}

#[no_mangle]
pub unsafe extern "C" fn momo_engine_get_hardware_json(
    handle: *mut MomoEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("{}".into());
    }
    to_c_string((*handle).engine.hardware_json())
}

#[no_mangle]
pub extern "C" fn momo_profiles_load_json() -> *mut c_char {
    to_c_string(profiles::load_profiles_json())
}

#[no_mangle]
pub unsafe extern "C" fn momo_profiles_save_json(json_ptr: *const c_char) -> bool {
    if json_ptr.is_null() {
        return false;
    }
    let Ok(raw) = CStr::from_ptr(json_ptr).to_str() else {
        return false;
    };
    profiles::save_profiles_json(raw)
}

#[no_mangle]
pub extern "C" fn momo_launch_system_monitor() {
    let _ = Command::new("plasma-systemmonitor")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[no_mangle]
pub unsafe extern "C" fn momo_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}
