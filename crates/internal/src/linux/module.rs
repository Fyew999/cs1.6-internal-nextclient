//! Pure Linux ELF32 dynamic module & symbol lookup primitives.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

const RTLD_LAZY: c_int = 0x1;
const RTLD_NOLOAD: c_int = 0x4;

#[repr(C)]
pub struct Elf32Phdr {
    pub p_type: u32,
    pub p_offset: u32,
    pub p_vaddr: u32,
    pub p_paddr: u32,
    pub p_filesz: u32,
    pub p_memsz: u32,
    pub p_flags: u32,
    pub p_align: u32,
}

#[repr(C)]
pub struct DlPhdrInfo {
    pub dlpi_addr: usize,
    pub dlpi_name: *const c_char,
    pub dlpi_phdr: *const Elf32Phdr,
    pub dlpi_phnum: u16,
}

unsafe extern "C" {
    pub fn dl_iterate_phdr(
        callback: unsafe extern "C" fn(info: *mut DlPhdrInfo, size: usize, data: *mut c_void) -> c_int,
        data: *mut c_void,
    ) -> c_int;
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

fn find_module(module_name: &str) -> Option<(usize, String)> {
    struct Query<'a> {
        needle: &'a [u8],
        base: usize,
        path: Option<String>,
    }

    unsafe extern "C" fn cb(
        info: *mut DlPhdrInfo,
        _size: usize,
        data: *mut c_void,
    ) -> c_int {
        let name_ptr = unsafe { (*info).dlpi_name };
        if name_ptr.is_null() {
            return 0;
        }
        let name = unsafe { CStr::from_ptr(name_ptr) };
        let bytes = name.to_bytes();
        let q = unsafe { &mut *(data.cast::<Query<'_>>()) };
        let matches = bytes == q.needle
            || (bytes.ends_with(q.needle)
                && bytes.len() > q.needle.len()
                && bytes[bytes.len() - q.needle.len() - 1] == b'/');
        if matches {
            q.base = unsafe { (*info).dlpi_addr };
            q.path = name.to_str().ok().map(|s| s.to_owned());
            return 1;
        }
        0
    }

    let mut q = Query {
        needle: module_name.as_bytes(),
        base: 0,
        path: None,
    };
    unsafe {
        dl_iterate_phdr(cb, (&mut q as *mut Query<'_>).cast::<c_void>());
    }
    q.path.map(|p| (q.base, p))
}

/// Returns the load base address of a loaded shared object matching `module_name` (e.g. `"client.so"`).
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn find_module_base(module_name: &str) -> Option<usize> {
    find_module(module_name).map(|(base, _)| base)
}

/// Returns `(base, bytes)` for the primary executable `PT_LOAD` segment of `module_name`.
pub fn module_bytes(module_name: &str) -> Option<(usize, &'static [u8])> {
    const PT_LOAD: u32 = 1;
    const PF_X: u32 = 1;

    struct Query<'a> {
        needle: &'a [u8],
        result: Option<(usize, usize)>,
    }

    unsafe extern "C" fn cb(
        info: *mut DlPhdrInfo,
        _size: usize,
        data: *mut c_void,
    ) -> c_int {
        let name_ptr = unsafe { (*info).dlpi_name };
        if name_ptr.is_null() {
            return 0;
        }
        let bytes = unsafe { CStr::from_ptr(name_ptr) }.to_bytes();
        let q = unsafe { &mut *(data.cast::<Query<'_>>()) };
        let matches = bytes == q.needle
            || (bytes.ends_with(q.needle)
                && bytes.len() > q.needle.len()
                && bytes[bytes.len() - q.needle.len() - 1] == b'/');
        if !matches {
            return 0;
        }
        let base = unsafe { (*info).dlpi_addr };
        let phdr = unsafe { (*info).dlpi_phdr };
        let phnum = unsafe { (*info).dlpi_phnum } as usize;
        if phdr.is_null() {
            return 1;
        }
        for i in 0..phnum {
            let ph = unsafe { &*phdr.add(i) };
            if ph.p_type == PT_LOAD && (ph.p_flags & PF_X) != 0 && ph.p_memsz > 0 {
                q.result = Some((base + ph.p_vaddr as usize, ph.p_memsz as usize));
                break;
            }
        }
        1
    }

    let mut q = Query {
        needle: module_name.as_bytes(),
        result: None,
    };
    unsafe {
        dl_iterate_phdr(cb, (&mut q as *mut Query<'_>).cast::<c_void>());
    }
    let (addr, len) = q.result?;
    Some((addr, unsafe {
        std::slice::from_raw_parts(addr as *const u8, len)
    }))
}

/// Resolves an exported symbol address from a loaded shared object without increasing its refcount.
pub fn find_export(module_name: &str, symbol: &str) -> Option<usize> {
    let (_, path) = find_module(module_name)?;
    let c_path = CString::new(path).ok()?;
    let c_sym = CString::new(symbol).ok()?;
    let handle = unsafe { dlopen(c_path.as_ptr(), RTLD_NOLOAD | RTLD_LAZY) };
    if handle.is_null() {
        return None;
    }
    let addr = unsafe { dlsym(handle, c_sym.as_ptr()) } as usize;
    unsafe { dlclose(handle) };
    (addr != 0).then_some(addr)
}
