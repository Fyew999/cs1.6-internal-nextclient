//! Linux ELF32 GOT (`R_386_JMP_SLOT`) and PC32 (`R_386_PC32`) symbol patching.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Mutex;

use crate::linux::module::DlPhdrInfo;

const PT_DYNAMIC: u32 = 2;
const DT_NULL: i32 = 0;
const DT_PLTRELSZ: i32 = 2;
const DT_STRTAB: i32 = 5;
const DT_SYMTAB: i32 = 6;
const DT_REL: i32 = 17;
const DT_RELSZ: i32 = 18;
const DT_JMPREL: i32 = 23;
const R_386_PC32: u32 = 2;
const R_386_JMP_SLOT: u32 = 7;

#[repr(C)]
struct Elf32Dyn {
    d_tag: i32,
    d_val: u32,
}

#[repr(C)]
struct Elf32Sym {
    st_name: u32,
    st_value: u32,
    st_size: u32,
    st_info: u8,
    st_other: u8,
    st_shndx: u16,
}

#[repr(C)]
struct Elf32Rel {
    r_offset: u32,
    r_info: u32,
}

enum SavedPatch {
    GotSlot { slot: usize, orig: usize },
    Pc32Site { site: usize, orig: i32 },
}

static SAVED_PATCHES: Mutex<Vec<SavedPatch>> = Mutex::new(Vec::new());

pub struct SymbolHook {
    pub name: &'static [u8],
    pub target: usize,
}

unsafe fn patch_rel_table(
    base: usize,
    rel_addr: usize,
    rel_sz: usize,
    symtab: usize,
    strtab: usize,
    hooks: &[SymbolHook],
) {
    if rel_addr == 0 || rel_sz == 0 {
        return;
    }

    let count = rel_sz / size_of::<Elf32Rel>();
    let rels = unsafe { std::slice::from_raw_parts(rel_addr as *const Elf32Rel, count) };

    for rel in rels {
        let r_type = rel.r_info & 0xFF;
        if r_type != R_386_JMP_SLOT && r_type != R_386_PC32 {
            continue;
        }

        let sym_idx = (rel.r_info >> 8) as usize;
        let sym = unsafe { &*(symtab as *const Elf32Sym).add(sym_idx) };
        let sym_name_ptr = (strtab + sym.st_name as usize) as *const c_char;
        let sym_name = unsafe { CStr::from_ptr(sym_name_ptr) }.to_bytes();

        let Some(hook_addr) = hooks.iter().find(|h| h.name == sym_name).map(|h| h.target) else {
            continue;
        };

        let target_addr = base + rel.r_offset as usize;
        if r_type == R_386_JMP_SLOT {
            let slot = target_addr as *mut usize;
            if unsafe { crate::linux::memory::make_rw(slot.cast::<u8>(), size_of::<usize>()) }
                .is_err()
            {
                continue;
            }
            let orig = unsafe { slot.read() };
            if orig == hook_addr {
                continue;
            }
            if let Ok(mut saved) = SAVED_PATCHES.lock() {
                saved.push(SavedPatch::GotSlot {
                    slot: target_addr,
                    orig,
                });
            }
            unsafe { slot.write(hook_addr) };
        } else {
            let site = target_addr as *mut i32;
            if unsafe { crate::linux::memory::make_rwx(site.cast::<u8>(), size_of::<i32>()) }
                .is_err()
            {
                continue;
            }
            let orig = unsafe { site.read_unaligned() };
            let new_disp = ((hook_addr as isize) - ((target_addr as isize) + 4)) as i32;
            if orig == new_disp {
                continue;
            }
            if let Ok(mut saved) = SAVED_PATCHES.lock() {
                saved.push(SavedPatch::Pc32Site {
                    site: target_addr,
                    orig,
                });
            }
            unsafe { site.write_unaligned(new_disp) };
        }
    }
}

unsafe fn patch_module(info: *mut DlPhdrInfo, hooks: &[SymbolHook]) {
    let base = unsafe { (*info).dlpi_addr };
    let name_ptr = unsafe { (*info).dlpi_name };
    if !name_ptr.is_null() {
        let name = unsafe { CStr::from_ptr(name_ptr) }.to_bytes();
        // Never patch our own module.
        if name.windows(16).any(|w| w == b"libsimona_cs16.s") {
            return;
        }
    }

    let phdr_ptr = unsafe { (*info).dlpi_phdr };
    let phnum = unsafe { (*info).dlpi_phnum } as usize;
    if phdr_ptr.is_null() {
        return;
    }

    let mut dyn_addr: usize = 0;
    for i in 0..phnum {
        let ph = unsafe { &*phdr_ptr.add(i) };
        if ph.p_type == PT_DYNAMIC {
            dyn_addr = base + ph.p_vaddr as usize;
            break;
        }
    }
    if dyn_addr == 0 {
        return;
    }

    let mut jmprel: usize = 0;
    let mut pltrelsz: usize = 0;
    let mut rel: usize = 0;
    let mut relsz: usize = 0;
    let mut symtab: usize = 0;
    let mut strtab: usize = 0;

    let mut dyn_ptr = dyn_addr as *const Elf32Dyn;
    loop {
        let d = unsafe { &*dyn_ptr };
        match d.d_tag {
            DT_NULL => break,
            DT_JMPREL => jmprel = d.d_val as usize,
            DT_PLTRELSZ => pltrelsz = d.d_val as usize,
            DT_REL => rel = d.d_val as usize,
            DT_RELSZ => relsz = d.d_val as usize,
            DT_SYMTAB => symtab = d.d_val as usize,
            DT_STRTAB => strtab = d.d_val as usize,
            _ => {}
        }
        dyn_ptr = unsafe { dyn_ptr.add(1) };
    }

    if symtab == 0 || strtab == 0 {
        return;
    }

    let fix = |v: usize| if v == 0 { 0 } else if v < base { base + v } else { v };
    let symtab = fix(symtab);
    let strtab = fix(strtab);
    let jmprel = fix(jmprel);
    let rel = fix(rel);

    unsafe {
        patch_rel_table(base, jmprel, pltrelsz, symtab, strtab, hooks);
        patch_rel_table(base, rel, relsz, symtab, strtab, hooks);
    }
}

/// Patches all loaded ELF modules' GOT/PC32 references matching `hooks`.
pub fn patch_all_modules(hooks: &[SymbolHook]) {
    struct Ctx<'a> {
        hooks: &'a [SymbolHook],
    }

    unsafe extern "C" fn cb(info: *mut DlPhdrInfo, _size: usize, data: *mut c_void) -> c_int {
        let ctx = unsafe { &*(data.cast::<Ctx<'_>>()) };
        unsafe { patch_module(info, ctx.hooks) };
        0
    }

    let mut ctx = Ctx { hooks };
    unsafe {
        crate::linux::module::dl_iterate_phdr(cb, (&mut ctx as *mut Ctx<'_>).cast::<c_void>());
    }
}

/// Restores all previously patched GOT slots and PC32 sites.
pub fn restore_all_patches() {
    if let Ok(mut saved) = SAVED_PATCHES.lock() {
        for entry in saved.drain(..) {
            match entry {
                SavedPatch::GotSlot { slot, orig } => {
                    let ptr = slot as *mut usize;
                    unsafe {
                        if crate::linux::memory::make_rw(ptr.cast::<u8>(), size_of::<usize>())
                            .is_ok()
                        {
                            ptr.write(orig);
                        }
                    }
                }
                SavedPatch::Pc32Site { site, orig } => {
                    let ptr = site as *mut i32;
                    unsafe {
                        if crate::linux::memory::make_rwx(ptr.cast::<u8>(), size_of::<i32>())
                            .is_ok()
                        {
                            ptr.write_unaligned(orig);
                        }
                    }
                }
            }
        }
    }
}
