//! Omnidirectional Air Strafer: steers airborne movement in any WASD direction while
//! keeping `dot(vel, wishdir) <= 0` so GoldSrc `PM_AirAccelerate` applies full lateral
//! acceleration (`addspeed = 30 - currentspeed > 0`).

use std::cell::Cell;

use crate::config::Config;
use crate::features::aimbot::wrap_angle;
use crate::sdk::vec::Vec3;
use crate::sdk::{buttons, consts, usercmd::UserCmd};

const MAX_STRAFE_SPEED: f32 = 450.0;
const MOVETYPE_WALK: i32 = 3;

thread_local! {
    static PREV_YAW: Cell<Option<f32>> = const { Cell::new(None) };
}

/// Computes desired relative yaw offset (degrees) from WASD movement buttons.
#[inline]
pub fn wish_yaw_offset(btn: u16) -> f32 {
    let fwd = ((btn & buttons::IN_FORWARD) != 0) as i32 - ((btn & buttons::IN_BACK) != 0) as i32;
    let side =
        ((btn & buttons::IN_MOVELEFT) != 0) as i32 - ((btn & buttons::IN_MOVERIGHT) != 0) as i32;
    if fwd == 0 && side == 0 {
        return 0.0;
    }
    (side as f32).atan2(fwd as f32).to_degrees()
}

/// Pure omnidirectional air-strafe step for `(velocity, yaw_delta, buttons)`.
/// Uses `>= 90 deg` relative to velocity so `PM_AirAccelerate` receives full `addspeed = 30`.
#[inline]
pub fn compute_strafe(cmd: &mut UserCmd, velocity: Vec3, yaw_delta: f32) {
    let speed_2d = velocity.length_2d();
    let wish_offset = wish_yaw_offset(cmd.buttons);
    let wish_yaw = wrap_angle(cmd.viewangles.y + wish_offset);

    let move_yaw = if speed_2d < 15.0 {
        wish_yaw
    } else {
        let vel_yaw = velocity.y.atan2(velocity.x).to_degrees();
        let delta = wrap_angle(wish_yaw - vel_yaw);
        // Slightly past 90 deg guarantees `currentspeed <= 0`, giving full `accelspeed` each tick.
        // For reversals (> 90 deg), lean further toward `wish_yaw` to reduce turn radius.
        let turn_angle = 90.0 + (delta.abs() - 90.0).clamp(0.0, 35.0);

        if delta.abs() > 1.5 {
            wrap_angle(vel_yaw + delta.signum() * turn_angle)
        } else if yaw_delta.abs() > 0.05 {
            wrap_angle(vel_yaw + yaw_delta.signum() * 90.0)
        } else {
            wish_yaw
        }
    };

    let rel = wrap_angle(move_yaw - cmd.viewangles.y).to_radians();
    let (s, c) = rel.sin_cos();
    cmd.forwardmove = c * MAX_STRAFE_SPEED;
    cmd.sidemove = -s * MAX_STRAFE_SPEED;
}

/// Runs Omnidirectional Air Strafer while airborne in `MOVETYPE_WALK`.
#[inline]
pub fn run(cfg: &Config, cmd: &mut UserCmd, flags: i32, movetype: i32, velocity: Vec3) {
    let cur_yaw = cmd.viewangles.y;
    let prev = PREV_YAW.with(|c| c.replace(Some(cur_yaw)));

    if !cfg.movement.airstrafer.value
        || (flags & consts::FL_ONGROUND) != 0
        || (movetype != 0 && movetype != MOVETYPE_WALK)
    {
        return;
    }

    let delta = prev.map(|p| wrap_angle(cur_yaw - p)).unwrap_or(0.0);
    compute_strafe(cmd, velocity, delta);
}
