//! Modular HUD widgets built on `simona-ui::wrapper::hud` (`Watermark`, `Keybinds`,
//! `Spectators`, `Bomb Timer`) with `can_drag` editing while the menu is open and config persistence.

use imgui::Ui;
use simona_ui::style::colors::active_theme;
use simona_ui::style::icons::IconKind;
use simona_ui::style::metrics::ui_scale;
use simona_ui::style::shadow::ShadowStyle;
use simona_ui::wrapper::element::ElementId;
use simona_ui::wrapper::hud::{HudContainer, HudRow, HudRowStyle, TimerWidget, Watermark};
use simona_ui::wrapper::layout::{Alignment, Insets, Placement, Rect};

use crate::config::Config;
use crate::core::offsets::Offsets;
use crate::sdk::cl_entity::collect_spectators;
use crate::sdk::engine::EngineApi;

const EDGE_MARGIN: f32 = 14.0;

pub struct HudWidgets {
    watermark: Watermark,
    keybinds: HudContainer,
    spectators: HudContainer,
    bomb_timer: TimerWidget,
    positioned: bool,
}

impl HudWidgets {
    pub fn new() -> Self {
        Self {
            watermark: Watermark::new(ElementId(9001), EDGE_MARGIN, EDGE_MARGIN)
                .with_shadow(ShadowStyle::subtle()),
            keybinds: HudContainer::new(ElementId(9002), "Keybinds", EDGE_MARGIN, 68.0)
                .with_icon(IconKind::Key)
                .with_min_width(180.0),
            spectators: HudContainer::new(ElementId(9003), "Spectators", EDGE_MARGIN, 210.0)
                .with_icon(IconKind::Users)
                .with_min_width(170.0),
            bomb_timer: TimerWidget::new(ElementId(9004), "Bomb Timer", EDGE_MARGIN, 340.0)
                .with_icon(IconKind::Bomb)
                .with_width(190.0),
            positioned: false,
        }
    }

    fn sync_positions(&mut self, ui: &Ui, cfg: &Config) {
        let viewport = Rect::from_viewport(ui);
        let margin = (EDGE_MARGIN * ui_scale()).round();

        if !self.positioned {
            if let Some(pos) = cfg.hud.watermark_pos {
                self.watermark.draggable.set_pos(pos);
            } else {
                let p = Placement::inside(viewport, [160.0, 32.0])
                    .align(Alignment::TopLeft)
                    .insets(Insets::all(margin))
                    .resolve();
                self.watermark.draggable.set_pos(p.min());
            }

            if let Some(pos) = cfg.hud.keybinds_pos {
                self.keybinds.draggable.set_pos(pos);
            } else {
                let p = Placement::inside(viewport, [180.0, 96.0])
                    .align(Alignment::TopRight)
                    .insets(Insets::all(margin))
                    .resolve();
                self.keybinds.draggable.set_pos(p.min());
            }

            if let Some(pos) = cfg.hud.spectators_pos {
                self.spectators.draggable.set_pos(pos);
            } else {
                let p = Placement::inside(viewport, [170.0, 80.0])
                    .align(Alignment::CenterRight)
                    .insets(Insets::all(margin))
                    .resolve();
                self.spectators.draggable.set_pos(p.min());
            }

            if let Some(pos) = cfg.hud.bomb_timer_pos {
                self.bomb_timer.draggable.set_pos(pos);
            } else {
                let p = Placement::inside(viewport, [190.0, 56.0])
                    .align(Alignment::TopCenter)
                    .insets(Insets::all(margin))
                    .resolve();
                self.bomb_timer.draggable.set_pos(p.min());
            }

            self.positioned = true;
        } else {
            if !self.watermark.draggable.dragging
                && let Some(pos) = cfg.hud.watermark_pos
            {
                self.watermark.draggable.set_pos(pos);
            }
            if !self.keybinds.draggable.dragging
                && let Some(pos) = cfg.hud.keybinds_pos
            {
                self.keybinds.draggable.set_pos(pos);
            }
            if !self.spectators.draggable.dragging
                && let Some(pos) = cfg.hud.spectators_pos
            {
                self.spectators.draggable.set_pos(pos);
            }
            if !self.bomb_timer.draggable.dragging
                && let Some(pos) = cfg.hud.bomb_timer_pos
            {
                self.bomb_timer.draggable.set_pos(pos);
            }
        }
    }

    /// Renders all enabled HUD widgets and persists moved positions into `cfg`.
    pub fn render(&mut self, ui: &Ui, cfg: &mut Config, fps: f32, offsets: &Offsets) {
        self.sync_positions(ui, cfg);
        let can_drag = cfg.menu_open;
        let api = EngineApi::from_addr(offsets.g_engfuncs);

        if cfg.hud.watermark.value {
            let fps_str = format!("{:.0} fps", fps.max(0.0));
            self.watermark.draggable.can_drag = can_drag;
            let res = self.watermark.draw(ui, &["simona", &fps_str]);
            if res.moved {
                cfg.hud.watermark_pos = Some(res.pos);
            }
        }

        if cfg.hud.keybinds.value {
            let entries = cfg.collect_keybinds();
            if !entries.is_empty() || cfg.menu_open {
                let rows: Vec<HudRow<'_>> = if entries.is_empty() {
                    vec![HudRow::new("No binds set").with_style(HudRowStyle::Muted)]
                } else {
                    entries
                        .iter()
                        .map(|e| {
                            HudRow::new(e.name)
                                .with_right(&e.badge)
                                .with_style(if e.active {
                                    HudRowStyle::Accent
                                } else {
                                    HudRowStyle::Muted
                                })
                        })
                        .collect()
                };
                self.keybinds.draggable.can_drag = can_drag;
                let res = self.keybinds.draw_rows(ui, &rows);
                if res.moved {
                    cfg.hud.keybinds_pos = Some(res.pos);
                }
            }
        }

        if cfg.hud.spectators.value {
            let names = api.map(collect_spectators).unwrap_or_default();
            if !names.is_empty() || cfg.menu_open {
                let rows: Vec<HudRow<'_>> = if names.is_empty() {
                    vec![HudRow::new("None").with_style(HudRowStyle::Muted)]
                } else {
                    names
                        .iter()
                        .map(|n| HudRow::new(n.as_str()).with_style(HudRowStyle::Normal))
                        .collect()
                };
                self.spectators.draggable.can_drag = can_drag;
                let res = self.spectators.draw_rows(ui, &rows);
                if res.moved {
                    cfg.hud.spectators_pos = Some(res.pos);
                }
            }
        }

        if cfg.hud.bomb_timer.value {
            let now = api.and_then(|e| e.client_time()).unwrap_or(0.0);

            if let Some((remaining, duration)) = crate::features::bomb_timer::poll(now) {
                let frac = (remaining / duration.max(1.0)).clamp(0.0, 1.0);
                let theme = active_theme();
                self.bomb_timer.bar_color = Some(if remaining <= 5.0 {
                    theme.danger
                } else if remaining <= 10.0 {
                    theme.warn
                } else {
                    theme.primary
                });
                let label = format!("{remaining:.1}s");
                self.bomb_timer.draggable.can_drag = can_drag;
                let res = self.bomb_timer.draw(ui, &label, frac);
                if res.moved {
                    cfg.hud.bomb_timer_pos = Some(res.pos);
                }
            } else if cfg.menu_open {
                let theme = active_theme();
                self.bomb_timer.bar_color = Some(theme.primary);
                self.bomb_timer.draggable.can_drag = can_drag;
                let res = self.bomb_timer.draw(ui, "No C4", 0.0);
                if res.moved {
                    cfg.hud.bomb_timer_pos = Some(res.pos);
                }
            }
        }
    }
}
