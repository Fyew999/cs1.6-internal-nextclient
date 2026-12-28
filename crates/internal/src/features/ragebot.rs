//! Ragebot: AutoWall damage scan, multipoints, hitchance, AutoStop, AutoScope,
//! Min Damage override, `CanAttack` gating, and `SilentAngles` integration.

use std::cell::Cell;

use crate::config::Config;
use crate::core::silent_angles::{AnglePriority, SilentAngles};
use crate::features::aimbot::{angles_to_point, forward_from_angles, wrap_angle};
use crate::features::autopistol::is_pistol;
use crate::features::autowall;
use crate::features::nospread::{compensate_spread, estimate_weapon_spread};
use crate::features::targeting::{HitboxMask, TargetBox, collect_target_boxes};
use crate::sdk::studio::transform_point;
use crate::sdk::cl_entity::{collect_players, local_player_eye};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::usercmd::UserCmd;
use crate::sdk::vec::Vec3;
use crate::sdk::weapons::WeaponSlot;
use crate::sdk::{buttons, consts};

const HITCHANCE_SAMPLES: usize = 64;

thread_local! {
    static SCOPE_COOLDOWN_TICKS: Cell<u8> = const { Cell::new(0) };
    static LAST_PISTOL_FIRED: Cell<bool> = const { Cell::new(false) };
}

/// Generates target points for a hitbox: always includes `center`, plus 6 scaled surface
/// multipoints (`±X, ±Y, ±Z`) when `enabled` is true.
pub fn generate_multipoints(tb: TargetBox, enabled: bool, point_scale_pct: f32) -> Vec<Vec3> {
    if !enabled {
        return vec![tb.center];
    }
    let scale = (point_scale_pct.clamp(10.0, 95.0) * 0.01) * 0.5;
    if let Some(m) = tb.bone {
        // Generate multipoints in bone-local space and transform by the exact bone matrix,
        // so every point stays inside the rotated server hitbox.
        let lc = Vec3::new(
            (tb.local_min.x + tb.local_max.x) * 0.5,
            (tb.local_min.y + tb.local_max.y) * 0.5,
            (tb.local_min.z + tb.local_max.z) * 0.5,
        );
        let hx = (tb.local_max.x - tb.local_min.x).max(0.0) * scale;
        let hy = (tb.local_max.y - tb.local_min.y).max(0.0) * scale;
        let hz = (tb.local_max.z - tb.local_min.z).max(0.0) * scale;
        return vec![
            tb.center,
            transform_point(Vec3::new(lc.x, lc.y, lc.z + hz), &m),
            transform_point(Vec3::new(lc.x, lc.y, lc.z - hz), &m),
            transform_point(Vec3::new(lc.x + hx, lc.y, lc.z), &m),
            transform_point(Vec3::new(lc.x - hx, lc.y, lc.z), &m),
            transform_point(Vec3::new(lc.x, lc.y + hy, lc.z), &m),
            transform_point(Vec3::new(lc.x, lc.y - hy, lc.z), &m),
        ];
    }
    let hx = (tb.maxs.x - tb.mins.x).max(0.0) * scale;
    let hy = (tb.maxs.y - tb.mins.y).max(0.0) * scale;
    let hz = (tb.maxs.z - tb.mins.z).max(0.0) * scale;

    vec![
        tb.center,
        Vec3::new(tb.center.x, tb.center.y, tb.center.z + hz),
        Vec3::new(tb.center.x, tb.center.y, tb.center.z - hz),
        Vec3::new(tb.center.x + hx, tb.center.y, tb.center.z),
        Vec3::new(tb.center.x - hx, tb.center.y, tb.center.z),
        Vec3::new(tb.center.x, tb.center.y + hy, tb.center.z),
        Vec3::new(tb.center.x, tb.center.y - hy, tb.center.z),
    ]
}

/// Estimates hit probability (`0..=100%`) by casting 64 deterministic rays matching GoldSrc's
/// triangular `SharedRandomFloat(-0.5, 0.5) + SharedRandomFloat(-0.5, 0.5)` spread distribution.
pub fn compute_hitchance(eye: Vec3, tb: TargetBox, aim_angles: Vec3, spread: f32) -> f32 {
    if spread <= 1e-5 {
        return 100.0;
    }
    let fwd = forward_from_angles(aim_angles);
    let yaw = aim_angles.y.to_radians();
    let pitch = aim_angles.x.to_radians();
    let right = Vec3::new(yaw.sin(), -yaw.cos(), 0.0);
    let up = Vec3::new(
        pitch.sin() * yaw.cos(),
        pitch.sin() * yaw.sin(),
        pitch.cos(),
    );

    let mut hits = 0usize;
    const GOLDEN_ANGLE: f32 = 2.399_963_2;
    for i in 0..HITCHANCE_SAMPLES {
        // Triangular radial distribution (sum of two uniform [-0.5, 0.5] variables has E[r] ~= 0.38*spread).
        let u = (i as f32 + 0.5) / HITCHANCE_SAMPLES as f32;
        let r = (1.0 - (1.0 - u).sqrt()) * spread;
        let theta = i as f32 * GOLDEN_ANGLE;
        let sx = r * theta.cos();
        let sy = r * theta.sin();
        let dir = fwd.add(right.scale(sx)).add(up.scale(sy));
        let Some(dir_n) = dir.normalized() else {
            continue;
        };
        if tb.hits_ray(eye, dir_n).is_some() {
            hits += 1;
        }
    }
    (hits as f32 / HITCHANCE_SAMPLES as f32) * 100.0
}

/// Full-magnitude counter-strafe against horizontal ground velocity so inaccuracy drops in 1–2 ticks.
#[inline]
pub fn apply_auto_stop(cmd: &mut UserCmd, flags: i32, velocity: Vec3) {
    if (flags & consts::FL_ONGROUND) == 0 {
        return;
    }
    let speed_2d = velocity.length_2d();
    if speed_2d <= 15.0 {
        cmd.forwardmove = 0.0;
        cmd.sidemove = 0.0;
        return;
    }
    let inv = 450.0 / speed_2d;
    let brake_x = -velocity.x * inv;
    let brake_y = -velocity.y * inv;
    let yaw = cmd.viewangles.y.to_radians();
    let (sy, cy) = yaw.sin_cos();
    cmd.forwardmove = (brake_x * cy + brake_y * sy).clamp(-450.0, 450.0);
    cmd.sidemove = (brake_x * sy - brake_y * cy).clamp(-450.0, 450.0);
}

const MAX_DORMANT_AIM_AGE_SECS: f32 = 0.75;

#[allow(clippy::too_many_arguments)]
fn scan_candidate_boxes(
    boxes: &[TargetBox],
    mask: HitboxMask,
    rage: &crate::config::config::WeaponRageProfile,
    eye: Vec3,
    forward: Vec3,
    ballistics: crate::sdk::weapons::WeaponBallistics,
    ev: EventApi,
    hp: f32,
    min_dmg: f32,
    max_fov: f32,
    point_scale: f32,
    lerp_msec: Option<i16>,
    penalty: f32,
    best: &mut Option<(f32, f32, Vec3, TargetBox, Option<i16>)>,
) {
    for &tb in boxes {
        if !mask.matches_group(tb.group) {
            continue;
        }
        for (pt_idx, pt) in generate_multipoints(tb, rage.multipoints, point_scale)
            .into_iter()
            .enumerate()
        {
            let Some(dir) = pt.sub(eye).normalized() else {
                continue;
            };
            let fov = forward.dot(dir).clamp(-1.0, 1.0).acos().to_degrees();
            if fov > max_fov {
                continue;
            }
            let dmg = autowall::simulate_damage(eye, pt, tb.group, ballistics, rage.auto_wall, ev);
            if dmg < min_dmg && dmg < hp {
                continue;
            }
            let lethal_bonus = if dmg >= hp { 500.0 } else { 0.0 };
            let score = lethal_bonus + dmg - fov * 0.15 - penalty;
            if best.is_none_or(|(best_score, _, _, _, _)| score > best_score) {
                *best = Some((score, dmg, pt, tb, lerp_msec));
            }
            // Center point is already lethal — skip outer edge multipoints for this hitbox.
            if pt_idx == 0 && dmg >= hp {
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_best_target(
    players: &[crate::sdk::cl_entity::PlayerSnapshot],
    rage: &crate::config::config::WeaponRageProfile,
    mask: HitboxMask,
    eye: Vec3,
    forward: Vec3,
    ballistics: crate::sdk::weapons::WeaponBallistics,
    ev: EventApi,
    backtrack_ms: Option<f32>,
    now: f32,
) -> Option<(f32, f32, Vec3, TargetBox, Option<i16>)> {
    let min_dmg = rage.effective_min_damage();
    let max_fov = rage.fov.effective_value();
    let point_scale = rage.point_scale.effective_value();
    let mut best: Option<(f32, f32, Vec3, TargetBox, Option<i16>)> = None;

    for player in players {
        if player.dead || (rage.team_check && player.is_teammate) {
            continue;
        }
        if player.dormant
            && !(rage.dormant_aim && rage.auto_wall && player.dormant_age <= MAX_DORMANT_AIM_AGE_SECS)
        {
            continue;
        }
        let hp = if player.health > 0 {
            player.health as f32
        } else {
            100.0
        };
        let live_boxes = collect_target_boxes(player, mask);
        scan_candidate_boxes(
            &live_boxes,
            mask,
            rage,
            eye,
            forward,
            ballistics,
            ev,
            hp,
            min_dmg,
            max_fov,
            point_scale,
            None,
            0.0,
            &mut best,
        );
        if let Some(max_ms) = backtrack_ms
            && !player.dormant
        {
            for (lerp, hist_boxes) in
                crate::features::backtrack::records_for_player(player.index, max_ms, now, 6)
            {
                scan_candidate_boxes(
                    &hist_boxes,
                    mask,
                    rage,
                    eye,
                    forward,
                    ballistics,
                    ev,
                    hp,
                    min_dmg,
                    max_fov,
                    point_scale,
                    Some(lerp),
                    1.0,
                    &mut best,
                );
            }
        }
    }
    best
}

fn handle_auto_scope(
    cmd: &mut UserCmd,
    rage: &crate::config::config::WeaponRageProfile,
    slot: WeaponSlot,
    is_scoped: bool,
) -> bool {
    if rage.auto_scope && slot.is_sniper() && !is_scoped {
        SCOPE_COOLDOWN_TICKS.with(|c| {
            let cd = c.get();
            if cd == 0 {
                cmd.buttons |= buttons::IN_ATTACK2;
                c.set(12);
            } else {
                c.set(cd - 1);
            }
        });
        cmd.buttons &= !buttons::IN_ATTACK;
        return true;
    }
    SCOPE_COOLDOWN_TICKS.with(|c| c.set(0));
    false
}

fn handle_auto_stop(
    cmd: &mut UserCmd,
    rage: &crate::config::config::WeaponRageProfile,
    flags: i32,
    velocity: Vec3,
    speed_2d: f32,
    stop_limit: f32,
) -> bool {
    let on_ground = (flags & consts::FL_ONGROUND) != 0;
    if rage.auto_stop && on_ground && speed_2d > 15.0 {
        apply_auto_stop(cmd, flags, velocity);
        // Wait 1–2 ticks for full-power counter-strafe braking before firing.
        if speed_2d > stop_limit {
            cmd.buttons &= !buttons::IN_ATTACK;
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn fire_at_target(
    cfg: &Config,
    rage: &crate::config::config::WeaponRageProfile,
    cmd: &mut UserCmd,
    silent: &mut SilentAngles,
    api: EngineApi,
    slot: WeaponSlot,
    flags: i32,
    speed_2d: f32,
    stop_limit: f32,
    is_scoped: bool,
    eye: Vec3,
    punch: Vec3,
    random_seed: u32,
    pistol: bool,
    target_pt: Vec3,
    target_box: TargetBox,
    lerp_msec: Option<i16>,
) -> bool {
    let mut aim_angles = angles_to_point(eye, target_pt);
    let scale = crate::features::rcs::GOLDSRC_PUNCH_SCALE;
    aim_angles.x = (aim_angles.x - punch.x * scale).clamp(-89.0, 89.0);
    aim_angles.y = wrap_angle(aim_angles.y - punch.y * scale);

    let eff_spread = estimate_weapon_spread(
        slot,
        flags,
        speed_2d,
        crate::features::nospread::current_shots_fired(),
        is_scoped,
    );
    let on_ground = (flags & consts::FL_ONGROUND) != 0;
    let req_hc = rage.hitchance.effective_value();
    let fully_stabilized = on_ground && speed_2d <= stop_limit && (!slot.is_sniper() || is_scoped);
    if req_hc > 0.0 && !(cfg.combat.no_spread.value && fully_stabilized) {
        let hc = compute_hitchance(eye, target_box, aim_angles, eff_spread);
        if hc < req_hc {
            cmd.buttons &= !buttons::IN_ATTACK;
            return false;
        }
    }

    if cfg.combat.no_spread.value && random_seed != 0 && eff_spread > 1e-6 {
        aim_angles = compensate_spread(random_seed, eff_spread, aim_angles);
    }
    if rage.auto_fire {
        cmd.buttons |= buttons::IN_ATTACK;
    }

    let fired = (cmd.buttons & buttons::IN_ATTACK) != 0;
    if fired || !rage.silent {
        if let Some(lerp) = lerp_msec {
            cmd.lerp_msec = lerp;
        }
        if rage.silent {
            silent.request(AnglePriority::Ragebot, aim_angles);
        } else {
            cmd.viewangles = aim_angles;
            api.set_view_angles(aim_angles);
            silent.sync_real_angles(aim_angles);
        }
        if fired && pistol {
            LAST_PISTOL_FIRED.with(|c| c.set(true));
        }
        return fired;
    }
    false
}

/// Runs one Ragebot tick. Returns `true` when Ragebot actually fired a shot this tick (so
/// `CL_CreateMove` skips duplicate recoil/spread passes and lets Anti-Aim run on cooldown ticks).
#[allow(clippy::too_many_arguments)]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    silent: &mut SilentAngles,
    weapon: Option<WeaponSlot>,
    flags: i32,
    old_buttons: i32,
    pmove_eye: Vec3,
    velocity: Vec3,
    can_attack: bool,
    punch: Vec3,
    random_seed: u32,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
    hud_fov_addr: usize,
) -> bool {
    if !cfg.rage.master.value {
        return false;
    }
    let Some(slot) = weapon else {
        return false;
    };
    let rage = cfg.rage.active_profile(Some(slot));
    if !rage.enabled.value {
        return false;
    }
    let mask = HitboxMask {
        head: rage.head,
        chest: rage.chest,
        stomach: rage.stomach,
        legs: rage.legs,
    };
    if !mask.any() {
        return false;
    }
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return false;
    };
    if api.max_clients() <= 0 {
        return false;
    }
    let Some(ev) = EventApi::from_engine(api) else {
        return false;
    };
    let eye = if pmove_eye.x != 0.0 || pmove_eye.y != 0.0 || pmove_eye.z != 0.0 {
        pmove_eye
    } else {
        let Some(fallback) = local_player_eye(api) else {
            return false;
        };
        fallback
    };
    if eye.x == 0.0 && eye.y == 0.0 && eye.z == 0.0 {
        return false;
    }

    let pistol = is_pistol(slot);
    let pistol_release_tick = pistol
        && (LAST_PISTOL_FIRED.with(|c| c.get()) || (old_buttons & buttons::IN_ATTACK as i32) != 0);

    // Release `IN_ATTACK` during cooldown and for one tick after semi-auto pistol shots so
    // CS 1.6 resets `m_iShotsFired` instead of firing toward the camera.
    if !can_attack || pistol_release_tick {
        cmd.buttons &= !buttons::IN_ATTACK;
        LAST_PISTOL_FIRED.with(|c| c.set(false));
        SCOPE_COOLDOWN_TICKS.with(|c| c.set(0));
        return false;
    }

    let players = collect_players(api, extra_info_addr, studio_iface_addr);
    let forward = forward_from_angles(cmd.viewangles);
    let now = api.client_time().unwrap_or(0.0);
    let backtrack_ms = cfg
        .combat
        .backtrack
        .value
        .then(|| cfg.combat.backtrack_ms.effective_value());
    let Some((_, _, target_pt, target_box, lerp_msec)) = scan_best_target(
        &players,
        rage,
        mask,
        eye,
        forward,
        slot.ballistics(),
        ev,
        backtrack_ms,
        now,
    ) else {
        SCOPE_COOLDOWN_TICKS.with(|c| c.set(0));
        return false;
    };

    let is_scoped = crate::hooks::post_run_cmd::is_local_scoped(hud_fov_addr);
    if handle_auto_scope(cmd, rage, slot, is_scoped) {
        return false;
    }

    let speed_2d = velocity.length_2d();
    let stop_limit = if slot == WeaponSlot::Awp { 12.0 } else { 45.0 };
    if handle_auto_stop(cmd, rage, flags, velocity, speed_2d, stop_limit) {
        return false;
    }

    fire_at_target(
        cfg,
        rage,
        cmd,
        silent,
        api,
        slot,
        flags,
        speed_2d,
        stop_limit,
        is_scoped,
        eye,
        punch,
        random_seed,
        pistol,
        target_pt,
        target_box,
        lerp_msec,
    )
}
