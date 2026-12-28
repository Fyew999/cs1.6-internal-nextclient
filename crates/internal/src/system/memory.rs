//! OS-agnostic low-level memory primitives (protection, executable allocation, and safe x86-32
//! inline detours with instruction-boundary measurement, thunk-following, and `E8` relocation).

use std::sync::atomic::{AtomicU8, AtomicU32, AtomicUsize, Ordering};

#[cfg(target_os = "linux")]
use crate::linux::memory as os_mem;
#[cfg(target_os = "windows")]
use crate::windows::memory as os_mem;

const TRAMPOLINE_ALLOC_SIZE: usize = 64;
pub const MAX_DETOUR_PROLOGUE: usize = 16;

/// Sets read/write/execute on `[addr, addr + len)` and returns an opaque previous-protection token.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn make_rwx(addr: *mut u8, len: usize) -> Result<u32, ()> {
    unsafe { os_mem::make_rwx(addr, len) }
}

/// Restores executable page protection using the token returned by `make_rwx`.
///
/// # Safety
/// Caller must ensure the address range belongs to valid mapped memory in the current process.
pub unsafe fn restore_prot(addr: *mut u8, len: usize, old_prot: u32) {
    unsafe { os_mem::restore_prot(addr, len, old_prot) };
}

/// Allocates a private RWX region of at least `len` bytes.
pub fn alloc_exec(len: usize) -> Option<*mut u8> {
    os_mem::alloc_exec(len)
}

/// Frees a region previously returned by `alloc_exec`.
///
/// # Safety
/// `ptr` and `len` must match a live allocation from `alloc_exec`.
pub unsafe fn free_exec(ptr: *mut u8, len: usize) {
    unsafe { os_mem::free_exec(ptr, len) };
}

/// Flushes the instruction cache for `[addr, addr + len)`.
///
/// # Safety
/// Caller must ensure `[addr, addr + len)` is a valid mapped code range.
pub unsafe fn flush_icache(addr: *const u8, len: usize) {
    unsafe { os_mem::flush_icache(addr, len) };
}

/// Measures the ModRM + optional SIB + displacement byte length starting at `code[pos]`.
fn modrm_len(code: &[u8], pos: usize) -> Option<usize> {
    let modrm = *code.get(pos)?;
    let mode = modrm >> 6;
    let rm = modrm & 0x07;
    match mode {
        0b11 => Some(1),
        0b00 => {
            if rm == 0b100 {
                let sib = *code.get(pos + 1)?;
                if (sib & 0x07) == 0b101 {
                    Some(6) // modrm + sib + disp32
                } else {
                    Some(2) // modrm + sib
                }
            } else if rm == 0b101 {
                Some(5) // modrm + disp32
            } else {
                Some(1)
            }
        }
        0b01 => {
            if rm == 0b100 {
                Some(3) // modrm + sib + disp8
            } else {
                Some(2) // modrm + disp8
            }
        }
        _ => {
            if rm == 0b100 {
                Some(6) // modrm + sib + disp32
            } else {
                Some(5) // modrm + disp32
            }
        }
    }
}

/// Decodes one x86-32 instruction at `code[off..]` and returns `(byte_len, is_rel32_call)`.
/// Returns `None` for returns, short/conditional branches, or unrecognised opcodes so callers
/// never split an instruction or copy un-relocatable control flow.
fn decode_x86_insn(code: &[u8], start: usize) -> Option<(usize, bool)> {
    let mut off = start;
    let mut opsize_16 = false;
    // Consume up to 2 standard prefixes (segment override, operand size, SSE repeat).
    for _ in 0..2 {
        let b = *code.get(off)?;
        match b {
            0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65 | 0xF2 | 0xF3 => off += 1,
            0x66 => {
                opsize_16 = true;
                off += 1;
            }
            _ => break,
        }
    }
    let op = *code.get(off)?;
    let prefix_len = off - start;

    let (body_len, is_call) = match op {
        // 1-byte push/pop/nop/inc/dec
        0x40..=0x5F | 0x90 => (1, false),
        // `push imm8`, `mov r8, imm8`
        0x6A | 0xB0..=0xB7 => (2, false),
        // `push imm32`, `mov eax,[imm32]`, `mov [imm32],eax`, `mov r32, imm32`
        0x68 | 0xA1 | 0xA3 | 0xB8..=0xBF => (if opsize_16 { 3 } else { 5 }, false),
        // `call rel32` (relocated in trampoline)
        0xE8 if prefix_len == 0 => (5, true),
        // Standard ALU / MOV / LEA / TEST / CMP with ModRM (no immediate)
        0x01 | 0x03 | 0x09 | 0x0B | 0x21 | 0x23 | 0x29 | 0x2B | 0x31 | 0x33 | 0x39 | 0x3B
        | 0x84 | 0x85 | 0x88..=0x8B | 0x8D => (1 + modrm_len(code, off + 1)?, false),
        // `grp1 r/m32, imm8` (`sub/add/and/cmp esp, imm8`, etc.)
        0x83 => (1 + modrm_len(code, off + 1)? + 1, false),
        // `grp1 r/m32, imm32` (`sub esp, imm32`, etc.)
        0x81 => (1 + modrm_len(code, off + 1)? + if opsize_16 { 2 } else { 4 }, false),
        // `mov r/m32, imm32` (only /0)
        0xC7 => {
            let modrm = *code.get(off + 1)?;
            if ((modrm >> 3) & 7) != 0 {
                return None;
            }
            (1 + modrm_len(code, off + 1)? + if opsize_16 { 2 } else { 4 }, false)
        }
        // `mov r/m8, imm8` (only /0)
        0xC6 => {
            let modrm = *code.get(off + 1)?;
            if ((modrm >> 3) & 7) != 0 {
                return None;
            }
            (1 + modrm_len(code, off + 1)? + 1, false)
        }
        // `flds`/`fsts`/`fldl` x87 memory ops (`D9`/`DD` with ModRM)
        0xD9 | 0xDD => (1 + modrm_len(code, off + 1)?, false),
        // `push r/m32` (`FF /6`)
        0xFF => {
            let modrm = *code.get(off + 1)?;
            if ((modrm >> 3) & 7) == 6 {
                (1 + modrm_len(code, off + 1)?, false)
            } else {
                return None;
            }
        }
        // Two-byte `0F` SSE/movzx/movsx/setcc (reject `0F 80..=8F` conditional near jumps)
        0x0F => {
            let op2 = *code.get(off + 1)?;
            if (0x80..=0x8F).contains(&op2) {
                return None;
            }
            match op2 {
                0x10..=0x17 | 0x28..=0x2F | 0x57..=0x5F | 0xB6 | 0xB7 | 0xBE | 0xBF => {
                    (2 + modrm_len(code, off + 2)?, false)
                }
                _ => return None,
            }
        }
        _ => return None,
    };

    let total = prefix_len + body_len;
    if start + total > code.len() {
        return None;
    }
    Some((total, is_call))
}

/// Measures whole x86-32 prologue instructions until at least `min_len` bytes (capped at
/// `MAX_DETOUR_PROLOGUE`), returning `(copy_len, rel32_call_offsets, call_count)`.
/// Returns `None` if an unsupported or non-relocatable instruction appears before `min_len`.
pub fn measure_x86_prologue(code: &[u8], min_len: usize) -> Option<(usize, [usize; 4], usize)> {
    let mut off = 0usize;
    let mut calls = [0usize; 4];
    let mut call_count = 0usize;
    while off < min_len {
        let (step, is_call) = decode_x86_insn(code, off)?;
        if is_call {
            if call_count >= calls.len() {
                return None;
            }
            calls[call_count] = off;
            call_count += 1;
        }
        off += step;
        if off > MAX_DETOUR_PROLOGUE {
            return None;
        }
    }
    Some((off, calls, call_count))
}

/// Reusable, thread-safe x86-32 inline `E9 rel32` detour with thunk-following, automatic
/// instruction-boundary measurement, and `E8 rel32` call relocation.
pub struct InlineDetour {
    target: AtomicUsize,
    trampoline: AtomicUsize,
    copy_len: AtomicUsize,
    old_prot: AtomicU32,
    saved: [AtomicU8; MAX_DETOUR_PROLOGUE],
}

impl InlineDetour {
    pub const fn new() -> Self {
        Self {
            target: AtomicUsize::new(0),
            trampoline: AtomicUsize::new(0),
            copy_len: AtomicUsize::new(0),
            old_prot: AtomicU32::new(0),
            saved: [const { AtomicU8::new(0) }; MAX_DETOUR_PROLOGUE],
        }
    }

    #[inline]
    pub fn trampoline(&self) -> usize {
        self.trampoline.load(Ordering::Acquire)
    }

    /// Follows up to 4 unconditional jump thunks (`E9`, `EB`, `FF 25`), measures a safe whole-
    /// instruction prologue `>= 5` bytes, builds the relocated trampoline, and patches `target`.
    /// Returns `false` safely without modifying memory if the prologue cannot be decoded.
    ///
    /// # Safety
    /// `target` must point to readable executable code in the current process, and `hook_addr`
    /// must match the target's calling convention and signature.
    pub unsafe fn install(&self, mut target: *mut u8, hook_addr: usize) -> bool {
        if self.target.load(Ordering::Acquire) != 0 || target.is_null() {
            return false;
        }

        for _ in 0..4 {
            let b0 = unsafe { target.read() };
            if b0 == 0xE9 {
                let rel = unsafe { target.add(1).cast::<i32>().read_unaligned() };
                target = unsafe { target.add(5).offset(rel as isize) };
            } else if b0 == 0xEB {
                let rel = unsafe { target.add(1).cast::<i8>().read() };
                target = unsafe { target.add(2).offset(rel as isize) };
            } else if b0 == 0xFF && unsafe { target.add(1).read() } == 0x25 {
                let slot = unsafe { target.add(2).cast::<u32>().read_unaligned() } as *const usize;
                if slot.is_null() {
                    return false;
                }
                let next = unsafe { slot.read_unaligned() } as *mut u8;
                if next.is_null() {
                    return false;
                }
                target = next;
            } else {
                break;
            }
        }

        let mut buf = [0u8; MAX_DETOUR_PROLOGUE];
        for (i, byte) in buf.iter_mut().enumerate() {
            *byte = unsafe { target.add(i).read() };
        }
        let Some((copy_len, calls, call_count)) = measure_x86_prologue(&buf, 5) else {
            return false;
        };

        let Some(tramp) = alloc_exec(TRAMPOLINE_ALLOC_SIZE) else {
            return false;
        };

        unsafe {
            for (i, slot) in self.saved.iter().enumerate().take(copy_len) {
                let b = buf[i];
                slot.store(b, Ordering::Release);
                tramp.add(i).write(b);
            }
            // Relocate any `E8 rel32` call instruction inside the copied prologue.
            for &call_off in calls.iter().take(call_count) {
                let old_rel = i32::from_le_bytes([
                    buf[call_off + 1],
                    buf[call_off + 2],
                    buf[call_off + 3],
                    buf[call_off + 4],
                ]) as isize;
                let callee = (target.add(call_off + 5) as isize) + old_rel;
                let new_rel = callee - (tramp.add(call_off + 5) as isize);
                tramp
                    .add(call_off + 1)
                    .cast::<i32>()
                    .write_unaligned(new_rel as i32);
            }
            let back_site = tramp.add(copy_len);
            back_site.write(0xE9);
            let back_rel = (target.add(copy_len) as isize) - (back_site.add(5) as isize);
            back_site
                .add(1)
                .cast::<i32>()
                .write_unaligned(back_rel as i32);
        }

        let Ok(old_prot) = (unsafe { make_rwx(target, copy_len) }) else {
            unsafe { free_exec(tramp, TRAMPOLINE_ALLOC_SIZE) };
            return false;
        };

        // Publish trampoline before patching target bytes so concurrent callers never jump to 0.
        self.old_prot.store(old_prot, Ordering::Release);
        self.copy_len.store(copy_len, Ordering::Release);
        self.trampoline.store(tramp as usize, Ordering::Release);
        self.target.store(target as usize, Ordering::Release);

        unsafe {
            let rel = (hook_addr as isize) - (target.add(5) as isize);
            target.write(0xE9);
            target.add(1).cast::<i32>().write_unaligned(rel as i32);
            for i in 5..copy_len {
                target.add(i).write(0x90);
            }
            flush_icache(target, copy_len);
            restore_prot(target, copy_len, old_prot);
        }

        true
    }

    /// Restores the original prologue bytes and page protection.
    ///
    /// # Safety
    /// Caller must ensure no concurrent hook re-installation is racing with `uninstall`.
    pub unsafe fn uninstall(&self) {
        let target = self.target.swap(0, Ordering::AcqRel) as *mut u8;
        let copy_len = self.copy_len.swap(0, Ordering::AcqRel);
        let old_prot = self.old_prot.swap(0, Ordering::AcqRel);
        if target.is_null() || copy_len == 0 || copy_len > MAX_DETOUR_PROLOGUE {
            return;
        }
        if unsafe { make_rwx(target, copy_len) }.is_ok() {
            for (i, slot) in self.saved.iter().enumerate().take(copy_len) {
                unsafe { target.add(i).write(slot.load(Ordering::Acquire)) };
            }
            unsafe {
                flush_icache(target, copy_len);
                restore_prot(target, copy_len, old_prot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::measure_x86_prologue;

    #[test]
    fn decodes_windows_and_linux_prologues_and_bails_on_ret_or_jcc() {
        // MSVC: `push ebp; mov ebp, esp; sub esp, 0x100` (9 bytes).
        let msvc_large = [0x55, 0x8B, 0xEC, 0x81, 0xEC, 0x00, 0x01, 0x00, 0x00, 0x53];
        assert_eq!(measure_x86_prologue(&msvc_large, 5), Some((9, [0; 4], 0)));

        // Linux `HUD_DrawTransparentTriangles`: `sub $0x2c, %esp; call rel32` (8 bytes, 1 call at +3)
        let linux_trans = [0x83, 0xEC, 0x2C, 0xE8, 0x11, 0x22, 0x33, 0x44, 0x53];
        assert_eq!(measure_x86_prologue(&linux_trans, 5), Some((8, [3, 0, 0, 0], 1)));

        // Linux `Netchan_CanPacket`: `flds imm32` (6 bytes)
        let flds = [0xD9, 0x05, 0x10, 0x20, 0x30, 0x40, 0xD9, 0xEE];
        assert_eq!(measure_x86_prologue(&flds, 5), Some((6, [0; 4], 0)));

        // Short function returning before 5 bytes must bail out.
        let tiny_ret = [0x31, 0xC0, 0xC3, 0x90, 0x90, 0x90];
        assert_eq!(measure_x86_prologue(&tiny_ret, 5), None);

        // Conditional short jump before 5 bytes -> safe None bailout
        let short_jcc = [0x85, 0xC0, 0x74, 0x08, 0x53, 0x56];
        assert_eq!(measure_x86_prologue(&short_jcc, 5), None);
    }
}
