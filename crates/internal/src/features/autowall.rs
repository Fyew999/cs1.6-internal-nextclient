//! CS 1.6 AutoWall penetration and damage prediction (`FireBullets` distance falloff +
//! wall-stepping with hitgroup multipliers).

use crate::core::offsets::trace;
use crate::sdk::event_api::EventApi;
use crate::sdk::vec::Vec3;
use crate::sdk::weapons::{WeaponBallistics, hitgroup_damage_multiplier};

const DEFAULT_WALL_DAMAGE_MOD: f32 = 0.50;
const WALL_EXIT_STEP_INCREMENT: f32 = 12.0;
const MAX_WALL_EXIT_STEPS: usize = 6;

/// Computes CS 1.6 distance-attenuated damage for a hitgroup (`damage * range_mod^(dist/500) * mult`).
#[inline]
pub fn scale_damage(base_damage: f32, range_modifier: f32, distance: f32, hitgroup: i32) -> f32 {
    if base_damage <= 0.0 || distance < 0.0 {
        return 0.0;
    }
    let atten = range_modifier.powf(distance / 500.0);
    (base_damage * atten * hitgroup_damage_multiplier(hitgroup)).max(0.0)
}

/// Simulates a CS 1.6 bullet from `eye` to `target` (optionally penetrating walls up to
/// `ballistics.penetration` layers) and returns the estimated HP damage at `hitgroup`.
pub fn simulate_damage(
    eye: Vec3,
    target: Vec3,
    hitgroup: i32,
    ballistics: WeaponBallistics,
    allow_wallbang: bool,
    ev: EventApi,
) -> f32 {
    let delta = target.sub(eye);
    let target_dist = delta.length_3d();
    if target_dist < 1.0 || target_dist > ballistics.max_range {
        return 0.0;
    }
    let dir = delta.scale(1.0 / target_dist);

    ev.set_trace_hull(2);
    let Some(first_tr) = ev.player_trace(eye, target, trace::PM_WORLD_ONLY, -1) else {
        return 0.0;
    };
    if first_tr.startsolid == 0 && first_tr.fraction >= 0.98 {
        return scale_damage(
            ballistics.damage,
            ballistics.range_modifier,
            target_dist,
            hitgroup,
        );
    }
    if !allow_wallbang || ballistics.penetration <= 0 || ballistics.pen_power <= 0.0 {
        return 0.0;
    }

    let mut src = eye;
    let mut remaining_dist = ballistics.max_range;
    let mut cur_damage = ballistics.damage;
    let mut pen_left = ballistics.penetration + 1;

    while pen_left > 0 && cur_damage >= 1.0 {
        let trace_end = src.add(dir.scale(remaining_dist));
        ev.set_trace_hull(2);
        let Some(tr) = ev.player_trace(src, trace_end, trace::PM_WORLD_ONLY, -1) else {
            return 0.0;
        };
        if tr.allsolid != 0 {
            return 0.0;
        }

        let hit_dist_from_eye = tr.endpos.sub(eye).length_3d();
        if tr.fraction >= 1.0 || hit_dist_from_eye >= target_dist - 1.5 {
            let final_seg = target.sub(src).length_3d();
            return scale_damage(cur_damage, ballistics.range_modifier, final_seg, hitgroup);
        }

        pen_left -= 1;
        let seg_dist = remaining_dist * tr.fraction;
        cur_damage *= ballistics.range_modifier.powf(seg_dist / 500.0);

        if hit_dist_from_eye > ballistics.pen_distance {
            return 0.0;
        }

        // Step through the solid wall until we exit into open air (or exceed weapon pen power).
        let max_thickness = (ballistics.pen_power * 1.5).clamp(24.0, 72.0);
        let initial_step = (ballistics.pen_power * 0.45).clamp(12.0, 24.0);
        let mut exited: Option<(Vec3, f32)> = None;
        let mut probe_dist = initial_step;
        for _ in 0..MAX_WALL_EXIT_STEPS {
            let probe = tr.endpos.add(dir.scale(probe_dist));
            if probe.sub(eye).length_3d() >= target_dist {
                exited = Some((target, probe_dist));
                break;
            }
            ev.set_trace_hull(2);
            let Some(exit_tr) = ev.player_trace(probe, target, trace::PM_WORLD_ONLY, -1) else {
                return 0.0;
            };
            if exit_tr.startsolid == 0 {
                exited = Some((probe, probe_dist));
                break;
            }
            probe_dist += WALL_EXIT_STEP_INCREMENT;
            if probe_dist > max_thickness {
                break;
            }
        }

        let Some((exit_pos, thickness)) = exited else {
            return 0.0;
        };

        src = exit_pos;
        remaining_dist = (remaining_dist - seg_dist - thickness).max(0.0);
        cur_damage *= if pen_left > 0 {
            DEFAULT_WALL_DAMAGE_MOD
        } else {
            0.75
        };
    }

    0.0
}
