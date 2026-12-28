//! Cross-platform SDL2 clipboard backend for ImGui (`Ctrl+C`, `Ctrl+X`, `Ctrl+V`).

use std::ffi::{CStr, CString, c_char, c_int, c_void};

use imgui::ClipboardBackend;

type SdlGetClipboardTextFn = unsafe extern "C" fn() -> *mut c_char;
type SdlSetClipboardTextFn = unsafe extern "C" fn(*const c_char) -> c_int;
type SdlFreeFn = unsafe extern "C" fn(*mut c_void);

#[cfg(target_os = "linux")]
fn resolve_sdl_sym(name: &CStr) -> usize {
    const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
    unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) as usize }
}

#[cfg(target_os = "windows")]
fn resolve_sdl_sym(name: &CStr) -> usize {
    unsafe extern "system" {
        fn GetModuleHandleA(lp_module_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
    }
    unsafe {
        let sdl = GetModuleHandleA(c"SDL2.dll".as_ptr());
        if sdl.is_null() {
            return 0;
        }
        GetProcAddress(sdl, name.as_ptr()) as usize
    }
}

/// SDL2-backed clipboard with an in-memory fallback when SDL2 clipboard symbols are unavailable.
pub struct SdlClipboard {
    get_fn: usize,
    set_fn: usize,
    free_fn: usize,
    fallback: String,
}

impl SdlClipboard {
    pub fn new() -> Self {
        Self {
            get_fn: resolve_sdl_sym(c"SDL_GetClipboardText"),
            set_fn: resolve_sdl_sym(c"SDL_SetClipboardText"),
            free_fn: resolve_sdl_sym(c"SDL_free"),
            fallback: String::new(),
        }
    }
}

impl Default for SdlClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardBackend for SdlClipboard {
    fn get(&mut self) -> Option<String> {
        if self.get_fn != 0 && self.free_fn != 0 {
            let get: SdlGetClipboardTextFn = unsafe { std::mem::transmute(self.get_fn) };
            let free: SdlFreeFn = unsafe { std::mem::transmute(self.free_fn) };
            let ptr = unsafe { get() };
            if !ptr.is_null() {
                let text = unsafe { CStr::from_ptr(ptr) }
                    .to_str()
                    .ok()
                    .map(str::to_owned);
                unsafe { free(ptr.cast()) };
                if let Some(t) = text {
                    self.fallback = t.clone();
                    return Some(t);
                }
            }
        }
        (!self.fallback.is_empty()).then(|| self.fallback.clone())
    }

    fn set(&mut self, value: &str) {
        self.fallback.clear();
        self.fallback.push_str(value);
        if self.set_fn != 0
            && let Ok(cstr) = CString::new(value)
        {
            let set: SdlSetClipboardTextFn = unsafe { std::mem::transmute(self.set_fn) };
            unsafe {
                let _ = set(cstr.as_ptr());
            }
        }
    }
}
