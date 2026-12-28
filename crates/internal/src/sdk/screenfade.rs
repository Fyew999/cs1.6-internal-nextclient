//! White full-screen fade detection for flashbang checks.

use crate::core::offsets::screenfade as off;

/// Returns `true` while the engine is rendering a white flashbang-style screen fade.
pub fn is_local_player_flashed(screenfade_addr: usize) -> bool {
    if screenfade_addr == 0 {
        return false;
    }
    let base = screenfade_addr as *const u8;
    let read_f32 = |offset: usize| unsafe { base.add(offset).cast::<f32>().read_unaligned() };
    let read_u8 = |offset: usize| unsafe { *base.add(offset) };
    let read_i32 = |offset: usize| unsafe { base.add(offset).cast::<i32>().read_unaligned() };
    let read_f64 = |offset: usize| unsafe { base.add(offset).cast::<f64>().read_unaligned() };

    let flags = read_i32(off::FLAGS);
    if flags & (off::FFADE_IN | off::FFADE_OUT) == 0 {
        return false;
    }
    let fade_reset = read_f32(off::FADE_RESET) as f64;
    let now = read_f64(off::NOW);
    if fade_reset <= 0.0 || now > fade_reset {
        return false;
    }
    let r = read_u8(off::FADER);
    let g = read_u8(off::FADEG);
    let b = read_u8(off::FADEB);
    let alpha = read_u8(off::FADEALPHA);
    r >= off::WHITE_MIN && g >= off::WHITE_MIN && b >= off::WHITE_MIN && alpha >= off::ALPHA_MIN
}

/// Suppresses active white flashbang screen fade in place.
pub fn clear_flash(screenfade_addr: usize) {
    if !is_local_player_flashed(screenfade_addr) {
        return;
    }
    let base = screenfade_addr as *mut u8;
    unsafe {
        *base.add(off::FADEALPHA) = 0;
        base.add(off::FADE_RESET)
            .cast::<f32>()
            .write_unaligned(0.0);
    }
}
