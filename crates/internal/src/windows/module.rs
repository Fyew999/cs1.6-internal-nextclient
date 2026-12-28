//! Pure Windows PE module & export lookup primitives.

use std::ffi::{CString, c_char, c_void};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(module_name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, proc_name: *const c_char) -> *mut c_void;
}

/// Returns the base address of a loaded DLL matching `module_name` (e.g. `"client.dll"`).
pub fn find_module_base(module_name: &str) -> Option<usize> {
    let c_name = CString::new(module_name).ok()?;
    let h = unsafe { GetModuleHandleA(c_name.as_ptr()) } as usize;
    (h != 0).then_some(h)
}

/// Returns `(base, bytes)` for the mapped PE image of `module_name`.
pub fn module_bytes(module_name: &str) -> Option<(usize, &'static [u8])> {
    let base = find_module_base(module_name)?;
    let ptr = base as *const u8;
    let mz = unsafe { ptr.cast::<u16>().read_unaligned() };
    if mz != 0x5A4D {
        return None;
    }
    let pe_off = unsafe { ptr.add(0x3C).cast::<u32>().read_unaligned() } as usize;
    if pe_off < 0x40 || pe_off > 0x1000 {
        return None;
    }
    let pe_sig = unsafe { ptr.add(pe_off).cast::<u32>().read_unaligned() };
    if pe_sig != 0x0000_4550 {
        return None;
    }
    let size_of_image = unsafe { ptr.add(pe_off + 0x50).cast::<u32>().read_unaligned() } as usize;
    if size_of_image == 0 || size_of_image > 0x1000_0000 {
        return None;
    }
    Some((base, unsafe { std::slice::from_raw_parts(ptr, size_of_image) }))
}

/// Resolves an exported symbol address from a loaded DLL.
pub fn find_export(module_name: &str, symbol: &str) -> Option<usize> {
    let c_name = CString::new(module_name).ok()?;
    let c_sym = CString::new(symbol).ok()?;
    let h = unsafe { GetModuleHandleA(c_name.as_ptr()) };
    if h.is_null() {
        return None;
    }
    let addr = unsafe { GetProcAddress(h, c_sym.as_ptr()) } as usize;
    (addr != 0).then_some(addr)
}
