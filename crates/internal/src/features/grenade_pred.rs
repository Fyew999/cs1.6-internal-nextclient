//! 3D Grenade Prediction:
//! - Renders depth-tested 3D trajectories, bounce markers, and HE blast rings inside
//!   `HUD_DrawTransparentTriangles`.
//! - Renders 2D damage/fuse badges in the ImGui overlay pass from cached endpoints.
//! - Uses GoldSrc throw/bounce/gravity physics with point-hull `PM_STUDIO_BOX` traces.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use imgui::Ui;

use crate::config::Config;
use crate::core::offsets::{Offsets, movevars as mv_off, trace};
use crate::features::aimbot::forward_from_angles;
use crate::features::esp::project_world;
use crate::sdk::cl_entity::{
    ThrownGrenadeKind, collect_thrown_grenades, is_point_visible, local_player_eye,
    local_player_index, local_viewmodel_name,
};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::pmove;
use crate::sdk::vec::Vec3;
use crate::system::gl;

const DEFAULT_SV_GRAVITY: f32 = 800.0;
const SIM_STEP_DT: f32 = 0.01;
const HE_GRAVITY_SCALE: f32 = 0.55;
const FLASH_SMOKE_GRAVITY_SCALE: f32 = 0.50;
const BOUNCE_DAMPING: f32 = 0.75;
const HE_BLAST_RADIUS: f32 = 350.0;
const HE_MAX_DAMAGE: f32 = 98.0;
const GRENADE_FUSE_SECS: f32 = 1.50;
const SMOKE_ROLL_SECS: f32 = 3.0;

#[inline]
const fn grenade_gravity_scale(kind: ThrownGrenadeKind) -> f32 {
    match kind {
        ThrownGrenadeKind::He => HE_GRAVITY_SCALE,
        ThrownGrenadeKind::Flash | ThrownGrenadeKind::Smoke => FLASH_SMOKE_GRAVITY_SCALE,
    }
}

#[derive(Clone, Copy)]
struct TrackedGrenade {
    last_change_pos: Vec3,
    last_change_time: f32,
    last_seen_time: f32,
    spawn_time: f32,
    vel: Vec3,
    moving: bool,
}

#[derive(Clone)]
struct PendingLabel {
    pos: Vec3,
    kind: ThrownGrenadeKind,
    tag: Option<String>,
    self_dmg: i32,
}

struct GrenadeState {
    in_flight: HashMap<i32, TrackedGrenade>,
    labels: Vec<PendingLabel>,
}

static STATE: OnceLock<Mutex<GrenadeState>> = OnceLock::new();

fn state() -> &'static Mutex<GrenadeState> {
    STATE.get_or_init(|| {
        Mutex::new(GrenadeState {
            in_flight: HashMap::new(),
            labels: Vec::new(),
        })
    })
}

fn held_grenade(api: EngineApi) -> Option<ThrownGrenadeKind> {
    let name = local_viewmodel_name(api)?.to_ascii_lowercase();
    if name.contains("hegrenade") {
        Some(ThrownGrenadeKind::He)
    } else if name.contains("flashbang") {
        Some(ThrownGrenadeKind::Flash)
    } else if name.contains("smokegrenade") {
        Some(ThrownGrenadeKind::Smoke)
    } else {
        None
    }
}

fn current_sv_gravity(api: EngineApi) -> f32 {
    let mv_ptr = crate::hooks::calc_refdef::last_movevars();
    if mv_ptr != 0 {
        let g = unsafe { ((mv_ptr + mv_off::GRAVITY) as *const f32).read_unaligned() };
        if g.is_finite() && (50.0..=4000.0).contains(&g) {
            return g;
        }
    }
    api.server_gravity().unwrap_or(DEFAULT_SV_GRAVITY)
}

/// Estimates self-damage from an HE detonation at `blast_pos` relative to `player_pos`.
#[inline]
pub fn estimate_he_self_damage(player_pos: Vec3, blast_pos: Vec3, clear_los: bool) -> i32 {
    let dist = player_pos.sub(blast_pos).length_3d();
    if dist >= HE_BLAST_RADIUS {
        return 0;
    }
    let raw = (1.0 - dist / HE_BLAST_RADIUS) * HE_MAX_DAMAGE;
    let dmg = if clear_los { raw } else { raw * 0.35 };
    dmg.round().max(0.0) as i32
}

/// Simulates a CS 1.6 `SV_Physics_Toss` + `CGrenade::BounceTouch` trajectory using
/// velocity-Verlet half-gravity integration and point-hull `PM_STUDIO_BOX` traces.
#[allow(clippy::too_many_arguments)]
fn simulate_arc(
    start_pos: Vec3,
    start_vel: Vec3,
    sv_grav: f32,
    grav_scale: f32,
    duration: f32,
    local_ent: i32,
    ev: EventApi,
) -> (Vec<Vec3>, Vec<Vec3>) {
    let mut pos = start_pos;
    let mut vel = start_vel;
    let grav = sv_grav * grav_scale;
    // GoldSrc `MOVETYPE_BOUNCE` overbounce is `2.0 - pev->gravity` (`1.45` HE, `1.50` Flash/Smoke).
    let overbounce = 2.0 - grav_scale;
    let max_iters = ((duration / SIM_STEP_DT).ceil() as usize).clamp(4, 320);
    let mut path = Vec::with_capacity(max_iters + 1);
    let mut bounces = Vec::with_capacity(8);
    path.push(pos);

    ev.set_trace_hull(2);
    let mut collisions = 0u32;
    let mut elapsed = 0.0f32;
    let mut guard = 0usize;

    while elapsed < duration && guard < 360 {
        guard += 1;
        let dt = (duration - elapsed).min(SIM_STEP_DT);
        // Half-gravity before move (exact `SV_AddGravity` / `SV_Physics_Toss` split).
        vel.z -= 0.5 * grav * dt;
        let next = pos.add(vel.scale(dt));

        if let Some(tr) = ev.player_trace(pos, next, trace::PM_STUDIO_BOX, -1)
            && tr.ent != local_ent
            && tr.fraction < 1.0
        {
            let frac = tr.fraction;
            let hit = pos.add(vel.scale(dt * frac));
            path.push(hit);
            bounces.push(hit);

            let n = tr.plane_normal;
            let proj = vel.dot(n);
            vel = vel.sub(n.scale(overbounce * proj)).scale(BOUNCE_DAMPING);
            if n.z > 0.7 && vel.z.abs() < 20.0 && vel.length_2d() < 20.0 {
                break;
            }

            collisions += 1;
            if collisions > 30 {
                break;
            }
            pos = hit.add(n.scale(0.5));
            vel.z -= 0.5 * grav * dt * frac;
            elapsed += dt * frac;
            continue;
        }

        pos = next;
        vel.z -= 0.5 * grav * dt;
        path.push(pos);
        elapsed += dt;
    }

    (path, bounces)
}

fn draw_3d_arc(path: &[Vec3], bounces: &[Vec3], kind: ThrownGrenadeKind, col: [f32; 4]) {
    if path.len() < 2 {
        return;
    }

    let glow_col = [col[0], col[1], col[2], col[3] * 0.35];
    let core_col = [
        (col[0] + 0.25).min(1.0),
        (col[1] + 0.25).min(1.0),
        (col[2] + 0.25).min(1.0),
        col[3],
    ];
    let glow_verts: Vec<_> = path.iter().map(|p| ([p.x, p.y, p.z], glow_col)).collect();
    let core_verts: Vec<_> = path.iter().map(|p| ([p.x, p.y, p.z], core_col)).collect();
    gl::draw_3d_line_strip(&glow_verts, 5.5);
    gl::draw_3d_line_strip(&core_verts, 2.0);

    // 3D bounce cross markers.
    let mut markers = Vec::with_capacity((bounces.len() + 1) * 3);
    let bounce_col = [1.0, 1.0, 1.0, col[3] * 0.9];
    for &b in bounces {
        let r = 3.5;
        markers.push(([b.x - r, b.y, b.z], [b.x + r, b.y, b.z], bounce_col));
        markers.push(([b.x, b.y - r, b.z], [b.x, b.y + r, b.z], bounce_col));
        markers.push(([b.x, b.y, b.z - r], [b.x, b.y, b.z + r], bounce_col));
    }
    if let Some(&end) = path.last() {
        let r = 5.5;
        markers.push(([end.x - r, end.y, end.z], [end.x + r, end.y, end.z], col));
        markers.push(([end.x, end.y - r, end.z], [end.x, end.y + r, end.z], col));
        markers.push(([end.x, end.y, end.z - r], [end.x, end.y, end.z + r], col));

        if kind == ThrownGrenadeKind::He {
            const SEGS: usize = 48;
            let ring_col = [0.96, 0.38, 0.38, 0.72];
            let mut ring = Vec::with_capacity(SEGS + 1);
            for i in 0..=SEGS {
                let ang = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
                ring.push((
                    [
                        end.x + ang.cos() * HE_BLAST_RADIUS,
                        end.y + ang.sin() * HE_BLAST_RADIUS,
                        end.z + 2.0,
                    ],
                    ring_col,
                ));
            }
            gl::draw_3d_line_strip(&ring, 2.2);
        }
    }
    gl::draw_3d_lines(&markers, 2.0);
}

/// Renders 3D grenade trajectories inside `HUD_DrawTransparentTriangles` and caches endpoints for 2D labels.
pub fn render_3d(cfg: &Config, engfuncs: usize, pmove_ptr: usize) {
    let Ok(mut st) = state().lock() else {
        return;
    };
    st.labels.clear();

    if !cfg.visuals.grenade_pred.value {
        st.in_flight.clear();
        return;
    }
    let Some(api) = EngineApi::from_addr(engfuncs) else {
        return;
    };
    let Some(ev) = EventApi::from_engine(api) else {
        return;
    };
    let pm_state = unsafe { pmove::read_state_from_ptr_var(pmove_ptr) };
    let eye = pm_state
        .map(|s| s.origin.add(s.view_ofs))
        .filter(|e| e.x != 0.0 || e.y != 0.0 || e.z != 0.0)
        .or_else(|| local_player_eye(api));
    let Some(eye) = eye else {
        return;
    };

    let local_ent = local_player_index(api);
    let col = cfg.visuals.grenade_pred_color;
    let sv_grav = current_sv_gravity(api);
    let now = api.client_time().unwrap_or(0.0);

    // 1. Live in-flight grenades.
    let world_nades = collect_thrown_grenades(api);
    st.in_flight.retain(|idx, entry| {
        now >= entry.last_seen_time
            && (now - entry.last_seen_time) < 0.35
            && world_nades.iter().any(|g| g.index == *idx)
    });
    for g in &world_nades {
        let entry = st.in_flight.entry(g.index).or_insert(TrackedGrenade {
            last_change_pos: g.origin,
            last_change_time: now,
            last_seen_time: now,
            spawn_time: now,
            vel: Vec3::default(),
            moving: false,
        });
        entry.last_seen_time = now;

        let grav_scale = grenade_gravity_scale(g.kind);
        let delta = g.origin.sub(entry.last_change_pos);
        let dt = now - entry.last_change_time;
        if delta.length_3d() > 1.0 && (0.008..0.35).contains(&dt) {
            let mut inst_vel = delta.scale(1.0 / dt);
            // Midpoint-to-endpoint gravity correction so in-flight velocity matches held arc.
            inst_vel.z -= 0.5 * sv_grav * grav_scale * dt;
            if inst_vel.length_3d() > 25.0 {
                entry.moving = true;
            }
            entry.vel = inst_vel;
            entry.last_change_pos = g.origin;
            entry.last_change_time = now;
        }
        if !entry.moving {
            continue;
        }
        let fuse = match g.kind {
            ThrownGrenadeKind::Smoke => SMOKE_ROLL_SECS,
            ThrownGrenadeKind::He | ThrownGrenadeKind::Flash => GRENADE_FUSE_SECS,
        };
        let remaining = (fuse - (now - entry.spawn_time)).clamp(0.05, fuse);
        let (path, bounces) =
            simulate_arc(g.origin, entry.vel, sv_grav, grav_scale, remaining, local_ent, ev);
        draw_3d_arc(&path, &bounces, g.kind, col);

        if let Some(&end) = path.last() {
            let self_dmg = if g.kind == ThrownGrenadeKind::He {
                ev.set_trace_hull(2);
                let clear = is_point_visible(eye, end.add(Vec3::new(0.0, 0.0, 4.0)), Some(ev));
                estimate_he_self_damage(eye, end, clear)
            } else {
                0
            };
            let name = match g.kind {
                ThrownGrenadeKind::He => "HE",
                ThrownGrenadeKind::Flash => "FLASH",
                ThrownGrenadeKind::Smoke => "SMOKE",
            };
            st.labels.push(PendingLabel {
                pos: end,
                kind: g.kind,
                tag: Some(format!("{name} {remaining:.1}s")),
                self_dmg,
            });
        }
    }

    // 2. Held-grenade preview arc (exact CS 1.6 `CGrenade` throw formula: `(90 - pitch) * 6`, cap `750`).
    let Some(kind) = held_grenade(api) else {
        return;
    };
    let Some(view_angles) = api.get_view_angles() else {
        return;
    };

    let throw_pitch = if view_angles.x < 0.0 {
        -10.0 + view_angles.x * (80.0 / 90.0)
    } else {
        -10.0 + view_angles.x * (100.0 / 90.0)
    };
    let throw_speed = ((90.0 - throw_pitch) * 6.0).clamp(80.0, 750.0);
    let throw_dir = forward_from_angles(Vec3::new(throw_pitch, view_angles.y, 0.0));
    let player_vel = pm_state.map(|s| s.velocity).unwrap_or_default();

    let start_pos = eye.add(throw_dir.scale(16.0));
    let start_vel = throw_dir.scale(throw_speed).add(player_vel);
    let grav_scale = grenade_gravity_scale(kind);
    let dur = match kind {
        ThrownGrenadeKind::Smoke => SMOKE_ROLL_SECS,
        ThrownGrenadeKind::He | ThrownGrenadeKind::Flash => GRENADE_FUSE_SECS,
    };
    let (path, bounces) =
        simulate_arc(start_pos, start_vel, sv_grav, grav_scale, dur, local_ent, ev);
    draw_3d_arc(&path, &bounces, kind, col);

    if let Some(&end) = path.last() {
        let self_dmg = if kind == ThrownGrenadeKind::He {
            ev.set_trace_hull(2);
            let clear = is_point_visible(eye, end.add(Vec3::new(0.0, 0.0, 4.0)), Some(ev));
            estimate_he_self_damage(eye, end, clear)
        } else {
            0
        };
        st.labels.push(PendingLabel {
            pos: end,
            kind,
            tag: None,
            self_dmg,
        });
    }
}

/// Renders 2D fuse/self-damage badges in the ImGui overlay pass for endpoints cached by [`render_3d`].
pub fn render(ui: &Ui, cfg: &Config, offsets: &Offsets) {
    if !cfg.visuals.grenade_pred.value {
        return;
    }
    let Some(api) = EngineApi::from_addr(offsets.g_engfuncs) else {
        return;
    };
    let [screen_w, screen_h] = ui.io().display_size;
    if screen_w <= 0.0 || screen_h <= 0.0 {
        return;
    }
    let Ok(st) = state().lock() else {
        return;
    };
    if st.labels.is_empty() {
        return;
    }

    let matrix = (offsets.g_world_to_screen != 0)
        .then(|| unsafe { (offsets.g_world_to_screen as *const [f32; 16]).read_unaligned() });
    let w2s = |pt: Vec3| project_world(pt, matrix.as_ref(), api, screen_w, screen_h);
    let dl = ui.get_background_draw_list();
    let col = cfg.visuals.grenade_pred_color;

    for item in &st.labels {
        let label = match (item.tag.as_deref(), item.kind == ThrownGrenadeKind::He && item.self_dmg > 0) {
            (Some(t), true) => format!("{t}  -{} HP", item.self_dmg),
            (None, true) => format!("-{} HP", item.self_dmg),
            (Some(t), false) => t.to_owned(),
            (None, false) => continue,
        };
        let Some(end_s) = w2s(item.pos) else {
            continue;
        };
        let ts = ui.calc_text_size(&label);
        let tx = end_s[0] - ts[0] * 0.5;
        let ty = end_s[1] - ts[1] - 8.0;
        let text_col = if item.self_dmg >= 40 {
            [0.98, 0.36, 0.36, 1.0]
        } else if item.self_dmg > 0 {
            [0.98, 0.78, 0.32, 1.0]
        } else {
            col
        };
        dl.add_text([tx + 1.0, ty + 1.0], [0.0, 0.0, 0.0, 0.85], &label);
        dl.add_text([tx, ty], text_col, &label);
    }
}
