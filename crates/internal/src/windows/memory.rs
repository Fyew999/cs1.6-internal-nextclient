use std::ffi::c_void;

const MEM_COMMIT_RESERVE: u32 = 0x3000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualAlloc(addr: *mut c_void, size: usize, alloc_type: u32, protect: u32) -> *mut c_void;
    fn VirtualFree(addr: *mut c_void, size: usize, free_type: u32) -> i32;
    fn VirtualProtect(
        address: *mut c_void,
        size: usize,
        new_protect: u32,
        old_protect: *mut u32,
    ) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn FlushInstructionCache(process: *mut c_void, base_address: *const c_void, size: usize)
        -> i32;
}

/// Sets `PAGE_EXECUTE_READWRITE` protection on `[addr, addr + len)` and returns the previous protection.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn make_rwx(addr: *mut u8, len: usize) -> Result<u32, ()> {
    if len == 0 {
        return Ok(0);
    }
    let mut old_protect: u32 = 0;
    let ok = unsafe {
        VirtualProtect(
            addr.cast::<c_void>(),
            len,
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
    };
    if ok != 0 { Ok(old_protect) } else { Err(()) }
}

/// Restores previous page protection on `[addr, addr + len)`.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn restore_prot(addr: *mut u8, len: usize, old_prot: u32) {
    if len == 0 || old_prot == 0 {
        return;
    }
    let mut unused: u32 = 0;
    unsafe {
        VirtualProtect(addr.cast::<c_void>(), len, old_prot, &mut unused);
    }
}

/// Allocates a private RWX memory region suitable for a trampoline.
pub fn alloc_exec(len: usize) -> Option<*mut u8> {
    if len == 0 {
        return None;
    }
    let ptr = unsafe {
        VirtualAlloc(
            std::ptr::null_mut(),
            len,
            MEM_COMMIT_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    };
    if ptr.is_null() {
        None
    } else {
        Some(ptr.cast::<u8>())
    }
}

/// Frees a region previously returned by `alloc_exec`.
///
/// # Safety
/// `ptr` must match a live allocation from `alloc_exec`.
pub unsafe fn free_exec(ptr: *mut u8, _len: usize) {
    if !ptr.is_null() {
        unsafe { VirtualFree(ptr.cast::<c_void>(), 0, MEM_RELEASE) };
    }
}

/// Flushes the instruction cache for `[addr, addr + len)` after runtime code patching.
///
/// # Safety
/// Caller must ensure `[addr, addr + len)` is a valid mapped code range.
pub unsafe fn flush_icache(addr: *const u8, len: usize) {
    if !addr.is_null() && len > 0 {
        unsafe { FlushInstructionCache(GetCurrentProcess(), addr.cast::<c_void>(), len) };
    }
}
