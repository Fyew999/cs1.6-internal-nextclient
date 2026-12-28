use simona_cs16::config::Config;
use simona_cs16::features::double_duck;
use simona_cs16::sdk::{buttons, consts, usercmd::UserCmd};

#[test]
fn pulses_duck_on_fresh_ground_tick_and_releases_on_repeat() {
    let mut cfg = Config::new();
    cfg.movement.double_duck.value = true;
    let mut cmd = UserCmd::default();

    double_duck::run(&cfg, &mut cmd, consts::FL_ONGROUND, false, 0, 0, Some(0.0));
    assert_ne!(cmd.buttons & buttons::IN_DUCK, 0);

    double_duck::run(
        &cfg,
        &mut cmd,
        consts::FL_ONGROUND,
        false,
        0,
        buttons::IN_DUCK as i32,
        Some(0.0),
    );
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);

    cmd.buttons = buttons::IN_DUCK;
    double_duck::run(&cfg, &mut cmd, consts::FL_ONGROUND, true, 0, 0, Some(0.0));
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);
}

#[test]
fn pre_ducks_near_ground_and_clears_high_in_air() {
    let mut cfg = Config::new();
    cfg.movement.double_duck.value = true;
    let mut cmd = UserCmd::default();

    // Near ground (SGS pre-duck): presses IN_DUCK.
    double_duck::run(&cfg, &mut cmd, 0, false, 0, 0, Some(10.0));
    assert_ne!(cmd.buttons & buttons::IN_DUCK, 0);

    // High in air: releases IN_DUCK.
    double_duck::run(&cfg, &mut cmd, 0, false, 0, 0, Some(60.0));
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);
}
