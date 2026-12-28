use imgui::{FontId, Ui};
use simona_ui::backend::settings::{BoolSetting, BoolStyle, ModeSetting, MultiBoolSetting};
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::ui_divider::Divider;
use simona_ui::wrapper::element::{Element, ElementId, Widget};
use simona_ui::wrapper::windows::header::DEFAULT_POPUP_WIDTH;
use simona_ui::wrapper::windows::settings_window::SettingsWindow;
use simona_ui::wrapper::windows::shell::spawn_at_cursor;

use super::{PlainSlider, bind_or_default};
use crate::config::config::{AimConfig, TriggerConfig, WeaponAimProfile};
use crate::sdk::weapons::WeaponSlot;
use crate::ui::registry::draw_more_button;

pub struct AimUi {
    id_base: u64,
    weapon_selector: ModeSetting,
    last_selected: usize,
    override_global: BoolSetting,
    enabled: BoolSetting,
    silent: BoolSetting,
    backtrack: BoolSetting,
    hitboxes: MultiBoolSetting,
    checks: MultiBoolSetting,
    divider_aim: Divider,
    fov: PlainSlider,
    speed: PlainSlider,
    divider_rcs: Divider,
    rcs_enabled: BoolSetting,
    rcs_standalone: BoolSetting,
    rcs_pitch: PlainSlider,
    rcs_yaw: PlainSlider,
    rcs_popup: Option<SettingsWindow>,
}

impl AimUi {
    pub fn new(id_base: u64, cfg: &AimConfig) -> Self {
        let options: Vec<String> = WeaponSlot::ALL
            .iter()
            .map(|w| w.display_name().to_owned())
            .collect();
        let p = cfg.global();
        Self {
            id_base,
            weapon_selector: ModeSetting::new(
                Element::new(ElementId(id_base), 0.0, 0.0, 0.0, 0.0),
                "Weapon",
                options,
            ),
            last_selected: 0,
            override_global: BoolSetting::new(
                Element::new(ElementId(id_base + 1), 0.0, 0.0, 0.0, 0.0),
                "Override Global",
                false,
            )
            .with_style(BoolStyle::Toggle),
            enabled: BoolSetting::new(
                Element::new(ElementId(id_base + 2), 0.0, 0.0, 0.0, 0.0),
                "Enabled",
                p.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(p.enabled.bind)),
            silent: BoolSetting::new(
                Element::new(ElementId(id_base + 15), 0.0, 0.0, 0.0, 0.0),
                "Silent Aim",
                p.silent,
            )
            .with_style(BoolStyle::Toggle),
            backtrack: BoolSetting::new(
                Element::new(ElementId(id_base + 16), 0.0, 0.0, 0.0, 0.0),
                "Backtrack",
                p.backtrack,
            )
            .with_style(BoolStyle::Toggle),
            hitboxes: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 3), 0.0, 0.0, 0.0, 0.0),
                "Hitboxes",
                vec![
                    ("Head".into(), p.head),
                    ("Chest".into(), p.chest),
                    ("Stomach".into(), p.stomach),
                    ("Legs".into(), p.legs),
                ],
            ),
            checks: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 4), 0.0, 0.0, 0.0, 0.0),
                "Checks",
                vec![
                    ("Wall Check".into(), p.wall_check),
                    ("Smoke Check".into(), p.smoke_check),
                    ("Flash Check".into(), p.flash_check),
                    ("Team Check".into(), p.team_check),
                ],
            ),
            divider_aim: Divider::new(Element::new(ElementId(id_base + 5), 0.0, 0.0, 0.0, 0.0)),
            fov: PlainSlider::new(id_base + 6, "FOV", &p.fov),
            speed: PlainSlider::new(id_base + 7, "Speed", &p.speed),
            divider_rcs: Divider::new(Element::new(ElementId(id_base + 8), 0.0, 0.0, 0.0, 0.0)),
            rcs_enabled: BoolSetting::new(
                Element::new(ElementId(id_base + 9), 0.0, 0.0, 0.0, 0.0),
                "Recoil Control",
                p.rcs.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(p.rcs.enabled.bind)),
            rcs_standalone: BoolSetting::new(
                Element::new(ElementId(id_base + 10), 0.0, 0.0, 0.0, 0.0),
                "Standalone",
                p.rcs.standalone,
            )
            .with_style(BoolStyle::Toggle),
            rcs_pitch: PlainSlider::new(id_base + 11, "Pitch %", &p.rcs.pitch),
            rcs_yaw: PlainSlider::new(id_base + 12, "Yaw %", &p.rcs.yaw),
            rcs_popup: None,
        }
    }

    pub fn has_open_popup(&self) -> bool {
        self.rcs_popup.is_some()
    }

    fn pull_profile(&mut self, p: &WeaponAimProfile) {
        self.override_global.value = p.override_global;
        self.enabled.value = p.enabled.value;
        self.enabled.bind = p.enabled.bind;
        self.silent.value = p.silent;
        self.backtrack.value = p.backtrack;
        let hitboxes = [p.head, p.chest, p.stomach, p.legs];
        for (item, value) in self.hitboxes.items.iter_mut().zip(hitboxes) {
            item.1 = value;
        }
        let checks = [p.wall_check, p.smoke_check, p.flash_check, p.team_check];
        for (item, value) in self.checks.items.iter_mut().zip(checks) {
            item.1 = value;
        }
        self.fov.pull(&p.fov);
        self.speed.pull(&p.speed);
        self.rcs_enabled.value = p.rcs.enabled.value;
        self.rcs_enabled.bind = p.rcs.enabled.bind;
        self.rcs_standalone.value = p.rcs.standalone;
        self.rcs_pitch.pull(&p.rcs.pitch);
        self.rcs_yaw.pull(&p.rcs.yaw);
    }

    fn push_profile(&self, p: &mut WeaponAimProfile, is_weapon: bool) {
        if is_weapon {
            p.override_global = self.override_global.value;
        }
        p.enabled.value = self.enabled.value;
        p.enabled.bind = self.enabled.bind;
        p.silent = self.silent.value;
        p.backtrack = self.backtrack.value;
        p.head = self.hitboxes.items.first().map(|i| i.1).unwrap_or(false);
        p.chest = self.hitboxes.items.get(1).map(|i| i.1).unwrap_or(false);
        p.stomach = self.hitboxes.items.get(2).map(|i| i.1).unwrap_or(false);
        p.legs = self.hitboxes.items.get(3).map(|i| i.1).unwrap_or(false);
        p.wall_check = self.checks.items.first().map(|i| i.1).unwrap_or(false);
        p.smoke_check = self.checks.items.get(1).map(|i| i.1).unwrap_or(false);
        p.flash_check = self.checks.items.get(2).map(|i| i.1).unwrap_or(false);
        p.team_check = self.checks.items.get(3).map(|i| i.1).unwrap_or(false);
        p.rcs.enabled.value = self.rcs_enabled.value;
        p.rcs.enabled.bind = self.rcs_enabled.bind;
        p.rcs.standalone = self.rcs_standalone.value;
    }

    pub fn pull(&mut self, cfg: &AimConfig) {
        let idx = self.weapon_selector.selected.min(WeaponSlot::COUNT - 1);
        self.pull_profile(&cfg.profiles[idx]);
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut AimConfig) {
        self.weapon_selector.draw(ui);
        let idx = self.weapon_selector.selected.min(WeaponSlot::COUNT - 1);
        if idx != self.last_selected {
            self.last_selected = idx;
            self.pull_profile(&cfg.profiles[idx]);
        }

        let is_weapon = idx != WeaponSlot::Global.index();
        if is_weapon {
            self.override_global.draw(ui);
            if !self.override_global.value {
                cfg.profiles[idx].override_global = false;
                self.rcs_popup = None;
                return;
            }
        }

        let prof = &mut cfg.profiles[idx];
        self.enabled.draw(ui);
        self.silent.draw(ui);
        self.backtrack.draw(ui);
        self.hitboxes.draw(ui);
        self.checks.draw(ui);
        self.divider_aim.draw(ui);
        self.fov.draw(ui, &mut prof.fov);
        self.speed.draw(ui, &mut prof.speed);
        self.divider_rcs.draw(ui);

        let rcs_row_start = ui.cursor_pos();
        self.rcs_enabled.draw(ui);
        let m = UiMetrics::default();
        let pill_w = (m.toggle_height * m.scale) * m.toggle_aspect;
        if draw_more_button(ui, self.id_base + 13, rcs_row_start, pill_w) {
            if self.rcs_popup.is_some() {
                self.rcs_popup = None;
            } else {
                let [x, y] = spawn_at_cursor(ui, DEFAULT_POPUP_WIDTH, 180.0);
                let popup = SettingsWindow::new(
                    Element::new(ElementId(self.id_base + 14), x, y, DEFAULT_POPUP_WIDTH, 0.0),
                    ElementId(1),
                )
                .with_title("Recoil Control");
                self.rcs_popup = Some(popup);
            }
        }

        self.push_profile(prof, is_weapon);
    }

    /// Renders the Recoil Control `SettingsWindow` popup outside the main `Window::draw_with`.
    pub fn draw_popup(&mut self, ui: &Ui, title_font: Option<FontId>, cfg: &mut AimConfig) {
        let Some(mut popup) = self.rcs_popup.take() else {
            return;
        };
        let idx = self.weapon_selector.selected.min(WeaponSlot::COUNT - 1);
        let prof = &mut cfg.profiles[idx];
        let keep_open = popup.draw_window_with(ui, title_font, false, |ui| {
            self.rcs_standalone.draw(ui);
            prof.rcs.standalone = self.rcs_standalone.value;
            self.rcs_pitch.draw(ui, &mut prof.rcs.pitch);
            self.rcs_yaw.draw(ui, &mut prof.rcs.yaw);
        });
        if keep_open {
            self.rcs_popup = Some(popup);
        }
    }
}

/// Triggerbot UI controls rendered inside its own collapsible section in the `Legit` tab.
pub struct TriggerUi {
    enabled: BoolSetting,
    backtrack: BoolSetting,
    hitboxes: MultiBoolSetting,
    checks: MultiBoolSetting,
    delay_ms: PlainSlider,
}

impl TriggerUi {
    pub fn new(id_base: u64, cfg: &TriggerConfig) -> Self {
        Self {
            enabled: BoolSetting::new(
                Element::new(ElementId(id_base), 0.0, 0.0, 0.0, 0.0),
                "Enabled",
                cfg.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(cfg.enabled.bind)),
            backtrack: BoolSetting::new(
                Element::new(ElementId(id_base + 4), 0.0, 0.0, 0.0, 0.0),
                "Backtrack",
                cfg.backtrack,
            )
            .with_style(BoolStyle::Toggle),
            hitboxes: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 1), 0.0, 0.0, 0.0, 0.0),
                "Hitboxes",
                vec![
                    ("Head".into(), cfg.head),
                    ("Chest".into(), cfg.chest),
                    ("Stomach".into(), cfg.stomach),
                    ("Legs".into(), cfg.legs),
                ],
            ),
            checks: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 2), 0.0, 0.0, 0.0, 0.0),
                "Checks",
                vec![
                    ("Wall Check".into(), cfg.wall_check),
                    ("Smoke Check".into(), cfg.smoke_check),
                    ("Flash Check".into(), cfg.flash_check),
                    ("Team Check".into(), cfg.team_check),
                    ("Only Scoped".into(), cfg.only_scoped),
                ],
            ),
            delay_ms: PlainSlider::new(id_base + 3, "Delay (ms)", &cfg.delay_ms),
        }
    }

    pub fn pull(&mut self, cfg: &TriggerConfig) {
        self.enabled.value = cfg.enabled.value;
        self.enabled.bind = cfg.enabled.bind;
        self.backtrack.value = cfg.backtrack;
        for (item, v) in self
            .hitboxes
            .items
            .iter_mut()
            .zip([cfg.head, cfg.chest, cfg.stomach, cfg.legs])
        {
            item.1 = v;
        }
        for (item, v) in self.checks.items.iter_mut().zip([
            cfg.wall_check,
            cfg.smoke_check,
            cfg.flash_check,
            cfg.team_check,
            cfg.only_scoped,
        ]) {
            item.1 = v;
        }
        self.delay_ms.pull(&cfg.delay_ms);
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut TriggerConfig) {
        self.enabled.draw(ui);
        self.backtrack.draw(ui);
        self.hitboxes.draw(ui);
        self.checks.draw(ui);
        self.delay_ms.draw(ui, &mut cfg.delay_ms);

        cfg.enabled.value = self.enabled.value;
        cfg.enabled.bind = self.enabled.bind;
        cfg.backtrack = self.backtrack.value;
        cfg.head = self.hitboxes.items.first().map(|i| i.1).unwrap_or(false);
        cfg.chest = self.hitboxes.items.get(1).map(|i| i.1).unwrap_or(false);
        cfg.stomach = self.hitboxes.items.get(2).map(|i| i.1).unwrap_or(false);
        cfg.legs = self.hitboxes.items.get(3).map(|i| i.1).unwrap_or(false);
        cfg.wall_check = self.checks.items.first().map(|i| i.1).unwrap_or(false);
        cfg.smoke_check = self.checks.items.get(1).map(|i| i.1).unwrap_or(false);
        cfg.flash_check = self.checks.items.get(2).map(|i| i.1).unwrap_or(false);
        cfg.team_check = self.checks.items.get(3).map(|i| i.1).unwrap_or(false);
        cfg.only_scoped = self.checks.items.get(4).map(|i| i.1).unwrap_or(false);
    }
}
