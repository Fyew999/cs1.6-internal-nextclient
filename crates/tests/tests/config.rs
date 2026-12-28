use simona_cs16::config::Config;
use simona_cs16::config::config::EspZone;
use simona_cs16::config::storage::{deserialize_into, sanitize_name, serialize};
use simona_cs16::sdk::weapons::WeaponSlot;

#[test]
fn defaults_and_clamping() {
    let mut cfg = Config::new();
    assert!(cfg.hud.watermark.value);
    assert!(!cfg.movement.bhop.value);
    assert!(!cfg.movement.double_duck.value);
    assert!(!cfg.esp.enemy.enabled.value);
    assert!(!cfg.esp.teammate.enabled.value);

    let g = cfg.aim.global_mut();
    assert!(!g.enabled.value);
    assert!(g.head && g.chest);
    assert!(g.flash_check);
    assert!(!g.rcs.enabled.value);
    g.fov.set(500.0);
    assert_eq!(g.fov.value, 180.0);
    g.speed.set(0.0);
    assert_eq!(g.speed.value, 1.0);
    g.rcs.pitch.set(150.0);
    assert_eq!(g.rcs.pitch.value, 100.0);

    g.fov.set(25.0);
    g.fov.set_bind_target(5.0);
    assert_eq!(g.fov.effective_value(), 25.0);
    if let Some(b) = &mut g.fov.bind {
        b.key = Some(imgui::Key::F);
        b.active = true;
    }
    assert_eq!(g.fov.effective_value(), 5.0);
}

#[test]
fn per_weapon_override_falls_back_to_global() {
    let mut cfg = Config::new();
    cfg.aim.global_mut().fov.set(22.0);
    assert_eq!(cfg.aim.active_profile(Some(WeaponSlot::Ak47)).fov.value, 22.0);

    let ak = &mut cfg.aim.profiles[WeaponSlot::Ak47.index()];
    ak.override_global = true;
    ak.fov.set(8.5);
    assert_eq!(cfg.aim.active_profile(Some(WeaponSlot::Ak47)).fov.value, 8.5);
    assert_eq!(cfg.aim.active_profile(Some(WeaponSlot::M4a1)).fov.value, 22.0);
}

#[test]
fn sanitize_rejects_traversal_and_empty() {
    assert_eq!(sanitize_name("legit_1"), Some("legit_1".to_owned()));
    assert_eq!(sanitize_name("  rage-cfg  "), Some("rage-cfg".to_owned()));
    assert_eq!(sanitize_name("../evil"), Some("evil".to_owned()));
    assert_eq!(sanitize_name("   "), None);
}

#[test]
fn roundtrip_serialize_deserialize() {
    let mut src = Config::new();
    src.accent_rgb = 0x79E2A8;
    src.esp.enemy.enabled.value = true;
    src.esp.enemy.tracers = true;
    src.esp.enemy.dormant = false;
    src.esp.teammate.enabled.value = true;
    src.esp.teammate.health_zone = Some(EspZone::Right);
    src.esp.enemy.flag_distance = Some(EspZone::Bottom);
    src.esp.drops.enabled.value = true;
    src.esp.drops.weapons = false;
    src.esp.drops.items = true;
    src.esp.drops.bomb_color = [1.0, 0.1, 0.2, 0.9];

    let g = src.aim.global_mut();
    g.enabled.value = true;
    g.legs = true;
    g.smoke_check = false;
    g.flash_check = true;
    g.fov.set(42.5);
    g.fov.set_bind_target(7.5);
    if let Some(b) = &mut g.fov.bind {
        b.key = Some(imgui::Key::F);
    }
    g.speed.set(77.0);
    g.rcs.enabled.value = true;
    g.rcs.pitch.set(95.0);

    let ak = &mut src.aim.profiles[WeaponSlot::Ak47.index()];
    ak.override_global = true;
    ak.fov.set(9.0);
    ak.rcs.enabled.value = true;
    ak.rcs.yaw.set(60.0);

    src.movement.bhop.value = true;
    src.movement.double_duck.value = true;
    if let Some(b) = &mut src.movement.double_duck.bind {
        b.key = Some(imgui::Key::LeftAlt);
        b.mode = simona_ui::backend::bind::BindMode::Hold;
    }
    src.esp.enemy.only_visible = true;
    src.esp.enemy.box_through_wall = [0.1, 0.2, 0.3, 0.4];
    src.esp.enemy.chams = true;
    src.esp.enemy.chams_through_wall = false;
    src.esp.enemy.chams_visible = [0.2, 0.4, 0.6, 0.8];
    src.esp.enemy.sound_rings = true;
    src.esp.enemy.sound_ring_color = [0.9, 0.5, 0.1, 0.75];
    src.esp.teammate.chams = true;
    src.anim_fixer.enabled.value = true;

    let text = serialize(&src);
    let mut dst = Config::new();
    deserialize_into(&text, &mut dst);

    assert_eq!(dst.accent_rgb, 0x79E2A8);
    assert!(dst.esp.enemy.enabled.value);
    assert!(dst.esp.enemy.tracers);
    assert!(!dst.esp.enemy.dormant);
    assert!(dst.esp.teammate.enabled.value);
    assert_eq!(dst.esp.teammate.health_zone, Some(EspZone::Right));
    assert_eq!(dst.esp.enemy.flag_distance, Some(EspZone::Bottom));
    assert!(dst.esp.drops.enabled.value);
    assert!(!dst.esp.drops.weapons);
    assert!(dst.esp.drops.items);
    assert!((dst.esp.drops.bomb_color[1] - 0.1).abs() < 0.001);

    let dg = dst.aim.global();
    assert!(dg.enabled.value);
    assert!(dg.legs);
    assert!(!dg.smoke_check);
    assert!(dg.flash_check);
    assert!((dg.fov.value - 42.5).abs() < 0.01);
    assert!((dg.fov.bind_target - 7.5).abs() < 0.01);
    assert_eq!(dg.fov.bind.and_then(|b| b.key), Some(imgui::Key::F));
    assert!((dg.speed.value - 77.0).abs() < 0.01);
    assert!(dg.rcs.enabled.value);
    assert!((dg.rcs.pitch.value - 95.0).abs() < 0.01);

    let dak = dst.aim.active_profile(Some(WeaponSlot::Ak47));
    assert!(dak.override_global);
    assert!((dak.fov.value - 9.0).abs() < 0.01);
    assert!((dak.rcs.yaw.value - 60.0).abs() < 0.01);

    assert!(dst.movement.bhop.value);
    assert!(dst.movement.double_duck.value);
    let dd_bind = dst.movement.double_duck.bind.expect("double duck bind");
    assert_eq!(dd_bind.key, Some(imgui::Key::LeftAlt));
    assert_eq!(dd_bind.mode, simona_ui::backend::bind::BindMode::Hold);
    assert!(dst.esp.enemy.only_visible);
    assert!((dst.esp.enemy.box_through_wall[3] - 0.4).abs() < 0.001);
    assert!(dst.esp.enemy.chams);
    assert!(!dst.esp.enemy.chams_through_wall);
    assert!(dst.esp.enemy.sound_rings);
    assert!((dst.esp.enemy.sound_ring_color[1] - 0.5).abs() < 0.001);
    assert!((dst.esp.enemy.chams_visible[2] - 0.6).abs() < 0.001);
    assert!(dst.esp.teammate.chams);
    assert!(dst.anim_fixer.enabled.value);
}
