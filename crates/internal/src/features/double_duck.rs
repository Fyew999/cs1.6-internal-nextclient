//! Double-duck / Stand-up Ground Strafe (SGS) movement acceleration feature.

use crate::config::Config;
use crate::core::offsets::trace;
use crate::sdk::event_api::EventApi;
use crate::sdk::vec::Vec3;
use crate::sdk::{buttons, consts, usercmd::UserCmd};

const SGS_PREDUCK_HEIGHT: f32 = 16.0;

/// Traces vertical height from the player's current hull feet to any solid surface below.
/// Note: `EV_PlayerTrace` already uses the player's active `usehull`, so `origin.z - tr.endpos.z`
/// is the exact feet-to-floor clearance without subtracting `hull_half_z` a second time.
pub fn height_to_ground(origin: Vec3, flags: i32, event_api: Option<EventApi>) -> Option<f32> {
    let ev = event_api?;
    ev.set_trace_hull(if (flags & consts::FL_DUCKING) != 0 { 1 } else { 0 });
    let end = Vec3::new(origin.x, origin.y, origin.z - 8192.0);
    let tr = ev.player_trace(origin, end, trace::PM_NORMAL, -1)?;
    Some((origin.z - tr.endpos.z).max(0.0))
}

/// Pulses `IN_DUCK` on fresh ground ticks (`old_buttons & IN_DUCK == 0`, standing hull)
/// and pre-ducks right before landing when `ground_height < SGS_PREDUCK_HEIGHT`.
#[inline]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    flags: i32,
    in_duck: bool,
    usehull: i32,
    old_buttons: i32,
    ground_height: Option<f32>,
) {
    if !cfg.movement.double_duck.value {
        return;
    }
    let on_ground = (flags & consts::FL_ONGROUND) != 0;
    let ducking = (flags & consts::FL_DUCKING) != 0 || usehull != 0;
    let held_prev = (old_buttons & (buttons::IN_DUCK as i32)) != 0;

    if on_ground {
        if !ducking && !in_duck && !held_prev {
            cmd.buttons |= buttons::IN_DUCK;
        } else {
            cmd.buttons &= !buttons::IN_DUCK;
        }
    } else if ground_height.is_some_and(|h| h > 0.5 && h < SGS_PREDUCK_HEIGHT) && !ducking {
        // SGS pre-duck right before touchdown for smoother ground-strafe chaining.
        cmd.buttons |= buttons::IN_DUCK;
    } else {
        cmd.buttons &= !buttons::IN_DUCK;
    }
}
