use std::ffi::{c_int, c_void};

pub const PROT_READ: i32 = 0x1;
pub const PROT_WRITE: i32 = 0x2;
pub const PROT_EXEC: i32 = 0x4;
const MAP_PRIVATE: c_int = 0x02;
const MAP_ANONYMOUS: c_int = 0x20;
const MAP_FAILED: *mut c_void = (-1isize) as *mut c_void;
const _SC_PAGESIZE: i32 = 30;

unsafe extern "C" {
    fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: isize,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> c_int;
    fn sysconf(name: i32) -> isize;
}

fn page_bounds(addr: *const u8, len: usize) -> (*mut c_void, usize) {
    let page = unsafe { sysconf(_SC_PAGESIZE) }.max(4096) as usize;
    let start = (addr as usize) & !(page - 1);
    let end = (addr as usize + len + page - 1) & !(page - 1);
    (start as *mut c_void, end - start)
}

unsafe fn set_prot(addr: *mut u8, len: usize, prot: i32) -> Result<(), i32> {
    if len == 0 {
        return Ok(());
    }
    let (start, size) = page_bounds(addr, len);
    let rc = unsafe { mprotect(start, size, prot) };
    if rc == 0 { Ok(()) } else { Err(rc) }
}

/// Aligns `[addr, addr + len)` to OS page boundaries and sets RW protection.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn make_rw(addr: *mut u8, len: usize) -> Result<(), i32> {
    unsafe { set_prot(addr, len, PROT_READ | PROT_WRITE) }
}

fn query_page_prot(addr: usize) -> Option<i32> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    for line in maps.lines() {
        let mut parts = line.split_whitespace();
        let range = parts.next()?;
        let perms = parts.next()?;
        let (start_s, end_s) = range.split_once('-')?;
        let start = usize::from_str_radix(start_s, 16).ok()?;
        let end = usize::from_str_radix(end_s, 16).ok()?;
        if addr >= start && addr < end {
            let mut prot = 0;
            if perms.as_bytes().first() == Some(&b'r') {
                prot |= PROT_READ;
            }
            if perms.as_bytes().get(1) == Some(&b'w') {
                prot |= PROT_WRITE;
            }
            if perms.as_bytes().get(2) == Some(&b'x') {
                prot |= PROT_EXEC;
            }
            return Some(prot);
        }
    }
    None
}

/// Aligns `[addr, addr + len)` to OS page boundaries and sets RWX protection,
/// returning the previous page protection bitmask for `restore_prot`.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn make_rwx(addr: *mut u8, len: usize) -> Result<u32, ()> {
    let old = query_page_prot(addr as usize).unwrap_or(PROT_READ | PROT_WRITE | PROT_EXEC);
    unsafe { set_prot(addr, len, PROT_READ | PROT_WRITE | PROT_EXEC) }
        .map(|()| old as u32)
        .map_err(|_| ())
}

/// Restores the page protection bitmask returned by `make_rwx`.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn restore_prot(addr: *mut u8, len: usize, old_prot: u32) {
    if old_prot != 0 {
        let _ = unsafe { set_prot(addr, len, old_prot as i32) };
    }
}

/// Allocates a private RWX memory region suitable for a trampoline.
pub fn alloc_exec(len: usize) -> Option<*mut u8> {
    if len == 0 {
        return None;
    }
    let ptr = unsafe {
        mmap(
            std::ptr::null_mut(),
            len,
            PROT_READ | PROT_WRITE | PROT_EXEC,
            MAP_PRIVATE | MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if ptr == MAP_FAILED || ptr.is_null() {
        None
    } else {
        Some(ptr.cast::<u8>())
    }
}

/// Frees a region previously returned by `alloc_exec`.
///
/// # Safety
/// `ptr` and `len` must match a live allocation from `alloc_exec`.
pub unsafe fn free_exec(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe { munmap(ptr.cast::<c_void>(), len) };
    }
}

/// No-op on x86 Linux where the instruction cache is coherent with stores.
#[inline]
pub unsafe fn flush_icache(_addr: *const u8, _len: usize) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_prot_preserves_rw_page_permissions() {
        let len = 4096;
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        assert!(ptr != MAP_FAILED && !ptr.is_null());
        let byte_ptr = ptr.cast::<u8>();

        let old = unsafe { make_rwx(byte_ptr, 16) }.expect("make_rwx failed");
        assert_eq!(old, (PROT_READ | PROT_WRITE) as u32);
        unsafe { restore_prot(byte_ptr, 16, old) };
        assert_eq!(query_page_prot(byte_ptr as usize), Some(PROT_READ | PROT_WRITE));
        unsafe {
            std::ptr::write_volatile(byte_ptr, 0x42);
            assert_eq!(std::ptr::read_volatile(byte_ptr), 0x42);
            munmap(ptr, len);
        }
    }

    #[test]
    fn restore_prot_preserves_rx_page_permissions() {
        let len = 4096;
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ | PROT_EXEC,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        assert!(ptr != MAP_FAILED && !ptr.is_null());
        let byte_ptr = ptr.cast::<u8>();

        let old = unsafe { make_rwx(byte_ptr, 16) }.expect("make_rwx failed");
        assert_eq!(old, (PROT_READ | PROT_EXEC) as u32);
        unsafe { restore_prot(byte_ptr, 16, old) };
        assert_eq!(query_page_prot(byte_ptr as usize), Some(PROT_READ | PROT_EXEC));
        unsafe {
            munmap(ptr, len);
        }
    }
}
