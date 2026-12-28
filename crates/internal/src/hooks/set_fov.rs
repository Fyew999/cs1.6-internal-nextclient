//! Inline detour for `client.so::__MsgFunc_SetFOV` suppressing sniper scope overlays cleanly.

use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::offsets::Offsets;
use crate::system::memory::InlineDetour;

type SetFovFn = unsafe extern "C" fn(name: *const c_char, size: c_int, pbuf: *mut c_void) -> c_int;

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static SERVER_SCOPED: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();

/// Returns `true` when the last `SetFOV` message from the server indicated an active sniper zoom.
#[inline]
pub fn is_server_scoped() -> bool {
    SERVER_SCOPED.load(Ordering::Acquire)
}

unsafe extern "C" fn hooked_set_fov(name: *const c_char, size: c_int, pbuf: *mut c_void) -> c_int {
    let mut forwarded_pbuf = pbuf;
    let mut override_fov: u8 = 90;

    if HOOK_ACTIVE.load(Ordering::Acquire) && !pbuf.is_null() && size >= 1 {
        let raw_fov = unsafe { *pbuf.cast::<u8>() };
        let scoped = raw_fov > 0 && raw_fov < 90;
        SERVER_SCOPED.store(scoped, Ordering::Release);
        if scoped && crate::core::runtime::config_snapshot().visuals.no_scope.value {
            forwarded_pbuf = (&raw mut override_fov).cast::<c_void>();
        }
    }

    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: SetFovFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig(name, size, forwarded_pbuf) };
    }
    1
}

/// Installs the `__MsgFunc_SetFOV` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }
    let target = offsets.msg_func_set_fov as *mut u8;
    if target.is_null() {
        return false;
    }
    if !unsafe { DETOUR.install(target, hooked_set_fov as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `__MsgFunc_SetFOV` prologue and clears tracked scope state.
pub fn uninstall() {
    SERVER_SCOPED.store(false, Ordering::Release);
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }
    unsafe { DETOUR.uninstall() };
}
