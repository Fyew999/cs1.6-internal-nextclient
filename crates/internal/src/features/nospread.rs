//! GoldSrc NoSpread: reproduces `UTIL_SharedRandomFloat` (`seed_table[256]`) and applies
//! movement-corrected (`FixMove`) silent angle compensation while firing.

use std::cell::Cell;

use crate::config::Config;
use crate::features::aimbot::wrap_angle;
use crate::sdk::usercmd::UserCmd;
use crate::sdk::vec::Vec3;
use crate::sdk::weapons::WeaponSlot;
use crate::sdk::{buttons, consts};

thread_local! {
    static SHOTS_FIRED: Cell<f32> = const { Cell::new(0.0) };
}

const SEED_TABLE: [u32; 256] = [
    28985, 27138, 26457, 9451, 17764, 10909, 28790, 8716, 6361, 4853, 17798, 21977, 19643, 20662,
    10834, 20103, 27067, 28634, 18623, 25849, 8576, 26234, 23887, 18228, 32587, 4836, 3306, 1811,
    3035, 24559, 18399, 315, 26766, 907, 24102, 12370, 9674, 2972, 10472, 16492, 22683, 11529,
    27968, 30406, 13213, 2319, 23620, 16823, 10013, 23772, 21567, 1251, 19579, 20313, 18241,
    30130, 8402, 20807, 27354, 7169, 21211, 17293, 5410, 19223, 10255, 22480, 27388, 9946, 15628,
    24389, 17308, 2370, 9530, 31683, 25927, 23567, 11694, 26397, 32602, 15031, 18255, 17582, 1422,
    28835, 23607, 12597, 20602, 10138, 5212, 1252, 10074, 23166, 19823, 31667, 5902, 24630, 18948,
    14330, 14950, 8939, 23540, 21311, 22428, 22391, 3583, 29004, 30498, 18714, 4278, 2437, 22430,
    3439, 28313, 23161, 25396, 13471, 19324, 15287, 2563, 18901, 13103, 16867, 9714, 14322, 15197,
    26889, 19372, 26241, 31925, 14640, 11497, 8941, 10056, 6451, 28656, 10737, 13874, 17356, 8281,
    25937, 1661, 4850, 7448, 12744, 21826, 5477, 10167, 16705, 26897, 8839, 30947, 27978, 27283,
    24685, 32298, 3525, 12398, 28726, 9475, 10208, 617, 13467, 22287, 2376, 6097, 26312, 2974,
    9114, 21787, 28010, 4725, 15387, 3274, 10762, 31695, 17320, 18324, 12441, 16801, 27376, 22464,
    7500, 5666, 18144, 15314, 31914, 31627, 6495, 5226, 31203, 2331, 4668, 12650, 18275, 351,
    7268, 31319, 30119, 7600, 2905, 13826, 11343, 13053, 15583, 30055, 31093, 5067, 761, 9685,
    11070, 21369, 27155, 3663, 26542, 20169, 12161, 15411, 30401, 7580, 31784, 8985, 29367, 20989,
    14203, 29694, 21167, 10337, 1706, 28578, 887, 3373, 19477, 14382, 675, 7033, 15111, 26138,
    12252, 30996, 21409, 25678, 18555, 13256, 23316, 22407, 16727, 991, 9236, 5373, 29402, 6117,
    15241, 27715, 19291, 19888, 19847,
];

#[inline]
fn u_random(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(69069);
    *seed = seed.wrapping_add(SEED_TABLE[(*seed & 0xFF) as usize] + 1);
    *seed & 0x0FFF_FFFF
}

/// Exact GoldSrc `UTIL_SharedRandomFloat`.
pub fn shared_random_float(seed: u32, low: f32, high: f32) -> f32 {
    let range = high - low;
    let init = seed.wrapping_add(low.to_bits()).wrapping_add(high.to_bits());
    let mut state = SEED_TABLE[(init & 0xFF) as usize];
    let _ = u_random(&mut state);
    let _ = u_random(&mut state);
    if range != 0.0 {
        let r = (u_random(&mut state) & 0xFFFF) as f32 / 65536.0;
        low + r * range
    } else {
        low
    }
}

/// Estimates CS 1.6 `m_flSpread` for a weapon slot given shots fired, ground/duck, speed, and scope state.
pub fn estimate_weapon_spread(
    slot: WeaponSlot,
    flags: i32,
    speed_2d: f32,
    shots_fired: f32,
    scoped: bool,
) -> f32 {
    let on_ground = (flags & consts::FL_ONGROUND) != 0;
    let ducking = (flags & consts::FL_DUCKING) != 0;
    let s3 = shots_fired * shots_fired * shots_fired;
    match slot {
        WeaponSlot::Ak47 => {
            let acc = (s3 / 200.0 + 0.35).min(1.25);
            if !on_ground {
                0.40 * acc + 0.04
            } else if speed_2d > 140.0 {
                0.07 * acc + 0.04
            } else {
                0.0275 * acc
            }
        }
        WeaponSlot::M4a1 | WeaponSlot::Famas | WeaponSlot::Galil => {
            let acc = (s3 / 220.0 + 0.30).min(1.0);
            if !on_ground {
                0.40 * acc + 0.035
            } else if speed_2d > 140.0 {
                0.07 * acc + 0.035
            } else {
                0.02 * acc
            }
        }
        WeaponSlot::Aug | WeaponSlot::Sg552 => {
            let acc = (s3 / 215.0 + 0.30).min(1.0);
            if !on_ground {
                0.40 * acc + 0.035
            } else if speed_2d > 140.0 {
                0.07 * acc + 0.035
            } else {
                0.02 * acc
            }
        }
        WeaponSlot::Deagle => {
            let acc = (0.9 - shots_fired * 0.12).clamp(0.55, 0.9);
            if !on_ground {
                1.5 * (1.0 - acc)
            } else if speed_2d > 5.0 {
                0.25 * (1.0 - acc)
            } else if ducking {
                0.115 * (1.0 - acc)
            } else {
                0.13 * (1.0 - acc)
            }
        }
        WeaponSlot::Usp | WeaponSlot::Glock | WeaponSlot::P228 | WeaponSlot::FiveSeven | WeaponSlot::Elite => {
            let acc = (0.9 - shots_fired * 0.08).clamp(0.6, 0.92);
            if !on_ground {
                1.2 * (1.0 - acc)
            } else if speed_2d > 5.0 {
                0.22 * (1.0 - acc)
            } else if ducking {
                0.08 * (1.0 - acc)
            } else {
                0.10 * (1.0 - acc)
            }
        }
        WeaponSlot::Mp5 | WeaponSlot::P90 | WeaponSlot::Ump45 | WeaponSlot::Mac10 | WeaponSlot::Tmp => {
            let acc = (s3 / 220.0 + 0.45).min(0.75);
            if on_ground { 0.04 * acc } else { 0.25 * acc }
        }
        WeaponSlot::Awp => {
            let base = if !on_ground {
                0.85
            } else if speed_2d > 140.0 {
                0.25
            } else if speed_2d > 10.0 {
                0.10
            } else if ducking {
                0.0
            } else {
                0.001
            };
            base + if scoped { 0.0 } else { 0.08 }
        }
        WeaponSlot::Scout => {
            let base = if !on_ground {
                0.20
            } else if speed_2d > 170.0 {
                0.075
            } else if ducking {
                0.0
            } else {
                0.007
            };
            base + if scoped { 0.0 } else { 0.025 }
        }
        WeaponSlot::G3sg1 | WeaponSlot::Sg550 => {
            let base = if !on_ground {
                0.45
            } else if speed_2d > 5.0 {
                0.15
            } else if ducking {
                0.02
            } else {
                0.025
            };
            base + if scoped { 0.0 } else { 0.025 }
        }
        WeaponSlot::M249 => {
            let acc = (s3 / 175.0 + 0.40).min(0.9);
            if !on_ground { 0.50 * acc + 0.045 } else { 0.03 * acc }
        }
        WeaponSlot::Global | WeaponSlot::M3 | WeaponSlot::Xm1014 => 0.0,
    }
}

/// GoldSrc `AngleVectors` basis `(forward, right, up)` for `(pitch, yaw, 0)`.
#[inline]
fn angle_vectors_basis(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let (sp, cp) = angles.x.to_radians().sin_cos();
    let (sy, cy) = angles.y.to_radians().sin_cos();
    let forward = Vec3::new(cp * cy, cp * sy, -sp);
    let right = Vec3::new(sy, -cy, 0.0);
    let up = Vec3::new(sp * cy, sp * sy, cp);
    (forward, right, up)
}

/// Converts a 3D direction vector to GoldSrc `(pitch, yaw, 0)` Euler angles.
#[inline]
fn vector_to_angles(dir: Vec3) -> Vec3 {
    let horiz = dir.x.hypot(dir.y);
    let pitch = (-dir.z.atan2(horiz).to_degrees()).clamp(-89.0, 89.0);
    let yaw = wrap_angle(dir.y.atan2(dir.x).to_degrees());
    Vec3::new(pitch, yaw, 0.0)
}

/// Computes exact spread-compensated viewangles for `(seed, spread, in_angles)` via a
/// 5-iteration fixed-point solver matching GoldSrc `FireBullets` (`forward + sx*right + sy*up`).
pub fn compensate_spread(seed: u32, spread: f32, in_angles: Vec3) -> Vec3 {
    if spread <= 1e-6 {
        return in_angles;
    }
    let sx = (shared_random_float(seed + 1, -0.5, 0.5) + shared_random_float(seed + 2, -0.5, 0.5))
        * spread;
    let sy = (shared_random_float(seed + 3, -0.5, 0.5) + shared_random_float(seed + 4, -0.5, 0.5))
        * spread;

    let mut out = in_angles;
    for _ in 0..5 {
        let (fwd, right, up) = angle_vectors_basis(out);
        let actual_dir = fwd.add(right.scale(sx)).add(up.scale(sy));
        let actual_angles = vector_to_angles(actual_dir);
        out.x = (out.x + wrap_angle(in_angles.x - actual_angles.x)).clamp(-89.0, 89.0);
        out.y = wrap_angle(out.y + wrap_angle(in_angles.y - actual_angles.y));
    }
    out.z = in_angles.z;
    out
}

/// Rotates `forwardmove`/`sidemove` so ground movement direction is preserved after changing `cmd.viewangles`.
/// GoldSrc basis: `forward = (cos yaw, sin yaw)`, `right = (sin yaw, -cos yaw)`.
pub fn fix_move(cmd: &mut UserCmd, old_yaw: f32, new_yaw: f32) {
    let delta = wrap_angle(new_yaw - old_yaw).to_radians();
    let (s, c) = delta.sin_cos();
    let fwd = cmd.forwardmove;
    let side = cmd.sidemove;
    cmd.forwardmove = c * fwd - s * side;
    cmd.sidemove = s * fwd + c * side;
}

/// Returns the tracked spray shot count used for GoldSrc spread estimation.
#[inline]
pub fn current_shots_fired() -> f32 {
    SHOTS_FIRED.with(Cell::get)
}

/// Applies NoSpread with `FixMove` while firing (`IN_ATTACK` + `can_attack`).
#[allow(clippy::too_many_arguments)]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    weapon: Option<WeaponSlot>,
    flags: i32,
    speed_2d: f32,
    frametime: f32,
    random_seed: u32,
    can_attack: bool,
    scoped: bool,
) {
    let dt = frametime.clamp(0.001, 0.05);
    let holding_attack = (cmd.buttons & buttons::IN_ATTACK) != 0;
    let firing = holding_attack && can_attack;
    let shots = SHOTS_FIRED.with(|c| {
        let cur = c.get();
        let next = if firing {
            (cur + 1.0).min(12.0)
        } else if holding_attack {
            cur
        } else {
            (cur - dt * 10.0).max(0.0)
        };
        c.set(next);
        next
    });

    if !cfg.combat.no_spread.value || !firing || random_seed == 0 {
        return;
    }
    let Some(slot) = weapon else {
        return;
    };
    let spread = estimate_weapon_spread(slot, flags, speed_2d, shots, scoped);
    if spread <= 1e-6 {
        return;
    }
    let old_yaw = cmd.viewangles.y;
    let next = compensate_spread(random_seed, spread, cmd.viewangles);
    cmd.viewangles = next;
    fix_move(cmd, old_yaw, next.y);
}
