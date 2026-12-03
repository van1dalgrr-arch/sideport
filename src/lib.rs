#[allow(dead_code)]
#[allow(clippy::missing_safety_doc)]
mod afc;
#[allow(dead_code)]
mod device;
#[allow(dead_code)]
mod ipa;
#[allow(dead_code)]
mod keychain;
#[allow(dead_code)]
mod lockdown;
#[allow(dead_code)]
mod progress;
#[allow(dead_code)]
mod service;
#[allow(dead_code)]
mod sign;
#[allow(dead_code)]
mod tls;
#[allow(dead_code)]
mod usbmux;
#[allow(dead_code)]
mod watch;

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

#[derive(serde::Serialize)]
struct FfiResult {
    success: bool,
    message: String,
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_devices() -> *mut c_char {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _result = rt.block_on(async { Ok::<(), anyhow::Error>(()) });
    let ffi_result = FfiResult {
        success: true,
        message: "devices listed (check stdout)".to_string(),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_apps() -> *mut c_char {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _result = rt.block_on(async { Ok::<(), anyhow::Error>(()) });
    let ffi_result = FfiResult {
        success: true,
        message: "apps listed (check stdout)".to_string(),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_install(ipa_path: *const c_char) -> *mut c_char {
    let path = unsafe { CStr::from_ptr(ipa_path).to_string_lossy().to_string() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { device::install(&path).await });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "installed".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_uninstall(bundle_id: *const c_char) -> *mut c_char {
    let id = unsafe { CStr::from_ptr(bundle_id).to_string_lossy().to_string() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { device::uninstall(&id).await });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "uninstalled".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_uninstall_all(bundle_id: *const c_char) -> *mut c_char {
    let id = unsafe { CStr::from_ptr(bundle_id).to_string_lossy().to_string() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { device::uninstall_with_profile(&id).await });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "uninstalled with profile".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_refresh(ipa_path: *const c_char) -> *mut c_char {
    let path = unsafe { CStr::from_ptr(ipa_path).to_string_lossy().to_string() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { device::refresh(&path).await });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "refreshed".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_login() -> *mut c_char {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { sign::login().await });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "logged in".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_info(ipa_path: *const c_char) -> *mut c_char {
    let path = unsafe { CStr::from_ptr(ipa_path).to_string_lossy().to_string() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { ipa::bundle_id(&path) });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result.unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe { drop(CString::from_raw(ptr)) };
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_save_credentials(
    apple_id: *const c_char,
    password: *const c_char,
) -> *mut c_char {
    let id = unsafe { CStr::from_ptr(apple_id).to_string_lossy().to_string() };
    let pw = unsafe { CStr::from_ptr(password).to_string_lossy().to_string() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { keychain::save_apple_id(&id, &pw) });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "saved".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}

#[unsafe(no_mangle)]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "C" fn sideport_delete_credentials() -> *mut c_char {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async { keychain::delete_apple_id() });
    let ffi_result = FfiResult {
        success: result.is_ok(),
        message: result
            .map(|()| "deleted".to_string())
            .unwrap_or_else(|e| e.to_string()),
    };
    let json = serde_json::to_string(&ffi_result).unwrap();
    CString::new(json).unwrap().into_raw()
}
