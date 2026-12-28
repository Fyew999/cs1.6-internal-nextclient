use imgui::{Context, TextureId};
use simona_ui::backend::draw_util::DrawUtil;
use simona_ui::backend::input::{InputHandler, KeyInputEvent};
use simona_ui::backend::settings::{BoolSetting, BoolStyle};
use simona_ui::backend::svg::IconAtlas;
use simona_ui::style::colors::{SimonaTheme, active_theme};
use simona_ui::style::icons::{self, IconKind};
use simona_ui::style::metrics::{FontSet, ui_scale};
use simona_ui::style::shadow::ShadowStyle;
use simona_ui::style::ui_collapsible::CollapsibleSection;
use simona_ui::wrapper::element::{Element, ElementId, Widget};
use simona_ui::wrapper::frames::Frame;
use simona_ui::wrapper::layout::{Alignment, Insets, Placement, Rect};
use simona_ui::wrapper::navigation::{NavItem, NavItemStyle, NavOrientation, Navigation};
use simona_ui::wrapper::notifications::NotificationManager;
use simona_ui::wrapper::windows::{Window, WindowButtons};

const DEFAULT_MENU_SIZE: [f32; 2] = [800.0, 620.0];
const VIEWPORT_MARGIN: f32 = 16.0;
const ESP_PREVIEW_W: u32 = 120;
const ESP_PREVIEW_H: u32 = 260;
const ESP_PREVIEW_RGBA: &[u8] = include_bytes!("../../../assets/esp_preview.rgba");

use super::aim::{AimUi, TriggerUi};
use super::esp::{DropsUi, EspGroupUi};
use super::rage::{AntiAimUi, RageUi};
use super::settings::SettingsUi;
use crate::config::Config;
use crate::core::analytics::FrameMetrics;
use crate::core::entity_list::EntityList;
use crate::core::offsets::Offsets;
use crate::ui::gl_renderer::GlRenderer;
use crate::ui::hud::HudWidgets;
use crate::ui::registry::SectionList;

pub struct OverlayUi {
    imgui: Context,
    renderer: GlRenderer,
    input_handler: InputHandler,
    fonts: FontSet,
    atlas_uploaded: bool,
    esp_preview_tex: Option<TextureId>,
    menu_positioned: bool,
    applied_accent_rgb: u32,

    window: Window,
    frame: Frame,
    nav: Navigation,
    notifications: NotificationManager,
    hud_widgets: HudWidgets,

    visuals_left: SectionList,
    visuals_right: SectionList,
    esp_frame: Frame,
    esp_nav: Navigation,
    esp_enemy: EspGroupUi,
    esp_teammate: EspGroupUi,
    esp_drops: DropsUi,
    legit_master: BoolSetting,
    aim_section: CollapsibleSection,
    aim_ui: AimUi,
    trigger_section: CollapsibleSection,
    trigger_ui: TriggerUi,
    rage_master: BoolSetting,
    rage_section: CollapsibleSection,
    rage_ui: RageUi,
    antiaim_section: CollapsibleSection,
    antiaim_ui: AntiAimUi,
    misc: SectionList,
    settings: SettingsUi,
}

impl OverlayUi {
    pub fn new(cfg: &Config) -> Self {
        let mut imgui = Context::create();
        imgui.set_clipboard_backend(crate::system::clipboard::SdlClipboard::new());
        let theme = SimonaTheme::matte_dark().with_accent(cfg.accent_rgb);
        let fonts = simona_ui::init_context(&mut imgui, 1.0, theme);

        let window = Window::new(
            Element::new(
                ElementId(1),
                0.0,
                0.0,
                DEFAULT_MENU_SIZE[0],
                DEFAULT_MENU_SIZE[1],
            ),
            "##simona_cs16",
            WindowButtons::default(),
        )
        .with_title_bar(false)
        .with_resizable(false);

        let frame = Frame::new(Element::new(ElementId(2), 0.0, 0.0, 0.0, 0.0), "main")
            .with_shadow(ShadowStyle::none());
        let mut nav = Navigation::new(
            Element::new(ElementId(3), 0.0, 0.0, 0.0, 0.0),
            NavOrientation::Vertical,
            NavItemStyle::IconAndText,
        );
        nav.push(NavItem::new("legit", "Legit").with_icon(IconKind::Aim));
        nav.push(NavItem::new("rage", "Rage").with_icon(IconKind::Skull));
        nav.push(NavItem::new("esp", "ESP").with_icon(IconKind::Player));
        nav.push(NavItem::new("visuals", "Visuals").with_icon(IconKind::Eye));
        nav.push(NavItem::new("misc", "Misc").with_icon(IconKind::Movement));
        nav.push(NavItem::new("settings", "Settings").with_icon(IconKind::Gear));

        let mut esp_frame = Frame::new(Element::new(ElementId(50), 0.0, 0.0, 0.0, 0.0), "esp_box")
            .with_shadow(ShadowStyle::none());
        esp_frame.show_brand_mark = false;
        esp_frame.border = true;
        let mut esp_nav = Navigation::new(
            Element::new(ElementId(51), 0.0, 0.0, 0.0, 0.0),
            NavOrientation::Horizontal,
            NavItemStyle::IconAndText,
        );
        esp_nav.push(NavItem::new("enemy", "Enemy").with_icon(IconKind::Aim));
        esp_nav.push(NavItem::new("teammate", "Teammate").with_icon(IconKind::Shield));
        esp_nav.push(NavItem::new("drops", "Drops").with_icon(IconKind::Package));

        let mut visuals_left = SectionList::new(1000);
        visuals_left
            .section("Camera", IconKind::Eye, true, cfg)
            .toggle(
                "Thirdperson",
                |c| &c.visuals.thirdperson,
                |c| &mut c.visuals.thirdperson,
            )
            .with_settings(|sub| {
                sub.plain_slider(
                    "Distance",
                    |c| &c.visuals.thirdperson_dist,
                    |c| &mut c.visuals.thirdperson_dist,
                );
            })
            .toggle_no_bind(
                "Viewmodel Offset",
                |c| &c.visuals.viewmodel_offset,
                |c| &mut c.visuals.viewmodel_offset,
            )
            .with_settings(|sub| {
                sub.plain_slider(
                    "Offset X",
                    |c| &c.visuals.viewmodel_x,
                    |c| &mut c.visuals.viewmodel_x,
                )
                .plain_slider(
                    "Offset Y",
                    |c| &c.visuals.viewmodel_y,
                    |c| &mut c.visuals.viewmodel_y,
                )
                .plain_slider(
                    "Offset Z",
                    |c| &c.visuals.viewmodel_z,
                    |c| &mut c.visuals.viewmodel_z,
                );
            });
        visuals_left
            .section("World", IconKind::World, true, cfg)
            .toggle_no_bind(
                "World Fog",
                |c| &c.visuals.world_fog,
                |c| &mut c.visuals.world_fog,
            )
            .with_settings(|sub| {
                sub.color(
                    "Color",
                    None,
                    |c| c.visuals.fog_color,
                    |c| &mut c.visuals.fog_color,
                )
                .plain_slider(
                    "Start",
                    |c| &c.visuals.fog_start,
                    |c| &mut c.visuals.fog_start,
                )
                .plain_slider(
                    "End",
                    |c| &c.visuals.fog_end,
                    |c| &mut c.visuals.fog_end,
                );
            })
            .toggle_no_bind(
                "Nightmode",
                |c| &c.visuals.nightmode,
                |c| &mut c.visuals.nightmode,
            )
            .with_settings(|sub| {
                sub.color(
                    "Color",
                    None,
                    |c| c.visuals.nightmode_color,
                    |c| &mut c.visuals.nightmode_color,
                )
                .plain_slider(
                    "Brightness",
                    |c| &c.visuals.nightmode_brightness,
                    |c| &mut c.visuals.nightmode_brightness,
                );
            })
            .toggle_no_bind(
                "Skybox Changer",
                |c| &c.visuals.skybox,
                |c| &mut c.visuals.skybox,
            )
            .with_settings(|sub| {
                let sky_opts = crate::config::config::SKYBOX_PRESETS
                    .iter()
                    .map(|&(label, _)| label.to_owned())
                    .collect();
                sub.mode(
                    "Sky",
                    sky_opts,
                    |c| c.visuals.skybox_preset,
                    |c| &mut c.visuals.skybox_preset,
                );
            })
            .toggle_no_bind(
                "Player Trail",
                |c| &c.visuals.trail,
                |c| &mut c.visuals.trail,
            )
            .with_settings(|sub| {
                let styles = crate::config::config::TRAIL_STYLES
                    .iter()
                    .map(|&s| s.to_owned())
                    .collect();
                sub.mode(
                    "Style",
                    styles,
                    |c| c.visuals.trail_style,
                    |c| &mut c.visuals.trail_style,
                )
                .plain_slider(
                    "Lifetime",
                    |c| &c.visuals.trail_lifetime,
                    |c| &mut c.visuals.trail_lifetime,
                )
                .plain_slider(
                    "Width",
                    |c| &c.visuals.trail_width,
                    |c| &mut c.visuals.trail_width,
                )
                .plain_toggle(
                    "Rainbow",
                    |c| c.visuals.trail_rainbow,
                    |c| &mut c.visuals.trail_rainbow,
                )
                .color(
                    "Color",
                    Some(|c| !c.visuals.trail_rainbow),
                    |c| c.visuals.trail_color,
                    |c| &mut c.visuals.trail_color,
                );
            })
            .toggle_no_bind(
                "Bullet Tracers",
                |c| &c.visuals.bullet_tracers,
                |c| &mut c.visuals.bullet_tracers,
            )
            .with_settings(|sub| {
                sub.color(
                    "Color",
                    None,
                    |c| c.visuals.bullet_tracer_color,
                    |c| &mut c.visuals.bullet_tracer_color,
                )
                .plain_slider(
                    "Lifetime",
                    |c| &c.visuals.bullet_tracer_lifetime,
                    |c| &mut c.visuals.bullet_tracer_lifetime,
                );
            })
            .toggle_no_bind(
                "Grenade Prediction",
                |c| &c.visuals.grenade_pred,
                |c| &mut c.visuals.grenade_pred,
            )
            .with_settings(|sub| {
                sub.color(
                    "Color",
                    None,
                    |c| c.visuals.grenade_pred_color,
                    |c| &mut c.visuals.grenade_pred_color,
                );
            });

        let mut visuals_right = SectionList::new(1500);
        visuals_right
            .section("HUD", IconKind::Grid, true, cfg)
            .toggle_no_bind(
                "Watermark",
                |c| &c.hud.watermark,
                |c| &mut c.hud.watermark,
            )
            .toggle_no_bind(
                "Keybinds",
                |c| &c.hud.keybinds,
                |c| &mut c.hud.keybinds,
            )
            .toggle_no_bind(
                "Spectators",
                |c| &c.hud.spectators,
                |c| &mut c.hud.spectators,
            )
            .toggle_no_bind(
                "Bomb Timer",
                |c| &c.hud.bomb_timer,
                |c| &mut c.hud.bomb_timer,
            );
        visuals_right
            .section("Removals & Model", IconKind::Player, true, cfg)
            .toggle_no_bind(
                "No Flash",
                |c| &c.visuals.no_flash,
                |c| &mut c.visuals.no_flash,
            )
            .toggle_no_bind(
                "No Scope",
                |c| &c.visuals.no_scope,
                |c| &mut c.visuals.no_scope,
            )
            .toggle_no_bind(
                "Hands Chams",
                |c| &c.visuals.hands_chams,
                |c| &mut c.visuals.hands_chams,
            )
            .with_settings(|sub| {
                sub.color(
                    "Color",
                    None,
                    |c| c.visuals.hands_chams_color,
                    |c| &mut c.visuals.hands_chams_color,
                );
            })
            .toggle_no_bind(
                "Animation Fixer",
                |c| &c.anim_fixer.enabled,
                |c| &mut c.anim_fixer.enabled,
            );

        let mut misc = SectionList::new(2000);
        misc.section("Movement", IconKind::Movement, true, cfg)
            .toggle("Bunny Hop", |c| &c.movement.bhop, |c| &mut c.movement.bhop)
            .toggle(
                "Double Duck",
                |c| &c.movement.double_duck,
                |c| &mut c.movement.double_duck,
            )
            .toggle(
                "Fast Run",
                |c| &c.movement.fastrun,
                |c| &mut c.movement.fastrun,
            )
            .toggle(
                "Air Strafer",
                |c| &c.movement.airstrafer,
                |c| &mut c.movement.airstrafer,
            )
            .toggle(
                "JumpBug",
                |c| &c.movement.jumpbug,
                |c| &mut c.movement.jumpbug,
            );
        misc.section("Combat", IconKind::Flame, true, cfg)
            .toggle(
                "Auto Pistol",
                |c| &c.combat.auto_pistol,
                |c| &mut c.combat.auto_pistol,
            )
            .toggle(
                "No Recoil",
                |c| &c.combat.no_recoil,
                |c| &mut c.combat.no_recoil,
            )
            .toggle(
                "No Spread",
                |c| &c.combat.no_spread,
                |c| &mut c.combat.no_spread,
            )
            .toggle(
                "Fake Lag",
                |c| &c.combat.fakelag,
                |c| &mut c.combat.fakelag,
            )
            .with_settings(|sub| {
                let modes = crate::config::config::FAKELAG_MODES
                    .iter()
                    .map(|&s| s.to_owned())
                    .collect();
                sub.mode(
                    "Mode",
                    modes,
                    |c| c.combat.fakelag_mode,
                    |c| &mut c.combat.fakelag_mode,
                )
                .plain_slider(
                    "Limit",
                    |c| &c.combat.fakelag_limit,
                    |c| &mut c.combat.fakelag_limit,
                )
                .plain_toggle(
                    "Chams",
                    |c| c.combat.fakelag_chams,
                    |c| &mut c.combat.fakelag_chams,
                )
                .color(
                    "Chams Color",
                    Some(|c| c.combat.fakelag_chams),
                    |c| c.combat.fakelag_chams_color,
                    |c| &mut c.combat.fakelag_chams_color,
                );
            })
            .toggle(
                "Backtrack",
                |c| &c.combat.backtrack,
                |c| &mut c.combat.backtrack,
            )
            .with_settings(|sub| {
                sub.plain_slider(
                    "Max (ms)",
                    |c| &c.combat.backtrack_ms,
                    |c| &mut c.combat.backtrack_ms,
                )
                .plain_toggle(
                    "Chams",
                    |c| c.combat.backtrack_chams,
                    |c| &mut c.combat.backtrack_chams,
                )
                .color(
                    "Chams Color",
                    Some(|c| c.combat.backtrack_chams),
                    |c| c.combat.backtrack_chams_color,
                    |c| &mut c.combat.backtrack_chams_color,
                );
            });

        let legit_master = BoolSetting::new(
            Element::new(ElementId(20), 0.0, 0.0, 0.0, 0.0),
            "Legit Master",
            cfg.aim.master.value,
        )
        .with_style(BoolStyle::Toggle);

        let rage_master = BoolSetting::new(
            Element::new(ElementId(21), 0.0, 0.0, 0.0, 0.0),
            "Rage Master",
            cfg.rage.master.value,
        )
        .with_style(BoolStyle::Toggle);

        Self {
            imgui,
            renderer: GlRenderer::new(),
            input_handler: InputHandler::new(),
            fonts,
            atlas_uploaded: false,
            esp_preview_tex: None,
            menu_positioned: false,
            applied_accent_rgb: cfg.accent_rgb,
            window,
            frame,
            nav,
            notifications: NotificationManager::new(),
            hud_widgets: HudWidgets::new(),
            visuals_left,
            visuals_right,
            esp_frame,
            esp_nav,
            esp_enemy: EspGroupUi::new(100, &cfg.esp.enemy),
            esp_teammate: EspGroupUi::new(120, &cfg.esp.teammate),
            esp_drops: DropsUi::new(140, &cfg.esp.drops),
            legit_master,
            aim_section: CollapsibleSection::new(22, "Aimbot", true).with_icon(IconKind::Aim),
            aim_ui: AimUi::new(200, &cfg.aim),
            trigger_section: CollapsibleSection::new(23, "Triggerbot", true).with_icon(IconKind::Zap),
            trigger_ui: TriggerUi::new(250, &cfg.trigger),
            rage_master,
            rage_section: CollapsibleSection::new(24, "Ragebot", true).with_icon(IconKind::Skull),
            rage_ui: RageUi::new(2500, &cfg.rage),
            antiaim_section: CollapsibleSection::new(25, "Anti-Aim", true)
                .with_icon(IconKind::Shield),
            antiaim_ui: AntiAimUi::new(2800, &cfg.antiaim),
            misc,
            settings: SettingsUi::new(cfg),
        }
    }

    pub fn set_mouse_pos(&mut self, x: f32, y: f32) {
        self.imgui.io_mut().add_mouse_pos_event([x, y]);
    }

    pub fn set_mouse_button(&mut self, button: usize, down: bool) {
        let btn = match button {
            0 => imgui::MouseButton::Left,
            1 => imgui::MouseButton::Right,
            2 => imgui::MouseButton::Middle,
            3 => imgui::MouseButton::Extra1,
            4 => imgui::MouseButton::Extra2,
            _ => return,
        };
        self.imgui.io_mut().add_mouse_button_event(btn, down);
    }

    pub fn set_mouse_wheel(&mut self, x: f32, y: f32) {
        self.imgui.io_mut().add_mouse_wheel_event([x, y]);
    }

    pub fn set_key(&mut self, key: imgui::Key, down: bool) {
        self.imgui.io_mut().add_key_event(key, down);
    }

    #[allow(dead_code)]
    pub fn handle_key_event(&mut self, event: KeyInputEvent) {
        let _ = self
            .input_handler
            .handle_key_event(self.imgui.io_mut(), event);
    }

    pub fn reset_input(&mut self) {
        self.input_handler.reset(self.imgui.io_mut());
    }

    pub fn add_input_char(&mut self, ch: char) {
        self.imgui.io_mut().add_input_character(ch);
    }

    fn pull_from_config(&mut self, cfg: &Config) {
        self.visuals_left.pull(cfg);
        self.visuals_right.pull(cfg);
        self.legit_master.value = cfg.aim.master.value;
        self.rage_master.value = cfg.rage.master.value;
        self.rage_ui.pull(&cfg.rage);
        self.antiaim_ui.pull(&cfg.antiaim);
        self.esp_enemy.pull(&cfg.esp.enemy);
        self.esp_teammate.pull(&cfg.esp.teammate);
        self.esp_drops.pull(&cfg.esp.drops);
        self.aim_ui.pull(&cfg.aim);
        self.trigger_ui.pull(&cfg.trigger);
        self.misc.pull(cfg);
    }

    /// Renders one overlay frame. Returns `true` if the user requested `Unload`.
    pub fn render_frame(
        &mut self,
        display_size: [f32; 2],
        dt: f32,
        cfg: &mut Config,
        metrics: &FrameMetrics,
        entities: &EntityList,
        offsets: &Offsets,
    ) -> bool {
        let [width, height] = display_size;
        if width <= 0.0 || height <= 0.0 {
            return false;
        }

        if self.applied_accent_rgb != cfg.accent_rgb {
            SimonaTheme::matte_dark()
                .with_accent(cfg.accent_rgb)
                .apply(self.imgui.style_mut());
            self.applied_accent_rgb = cfg.accent_rgb;
        }

        if !self.atlas_uploaded {
            let atlas = self.imgui.fonts().build_rgba32_texture();
            let tex_id = self.renderer.upload_font_atlas(atlas);
            self.imgui.fonts().tex_id = tex_id;
            if let Some(icon_atlas) = IconAtlas::build_builtin(64) {
                let icon_tex = self.renderer.upload_icon_atlas(
                    icon_atlas.image.width,
                    icon_atlas.image.height,
                    &icon_atlas.image.rgba,
                );
                icons::register_atlas(icon_tex, &icon_atlas);
            }
            self.esp_preview_tex = Some(self.renderer.upload_rgba_texture(
                ESP_PREVIEW_W,
                ESP_PREVIEW_H,
                ESP_PREVIEW_RGBA,
            ));
            self.atlas_uploaded = true;
        }

        {
            let io = self.imgui.io_mut();
            io.display_size = [width, height];
            io.display_framebuffer_scale = [1.0, 1.0];
            io.delta_time = dt.clamp(1.0 / 1000.0, 0.25);
            io.mouse_draw_cursor = cfg.menu_open;
        }

        let mut unload_requested = false;

        if cfg.menu_open {
            self.pull_from_config(cfg);
        }

        let ui = self.imgui.new_frame();

        if !cfg.menu_open {
            cfg.poll_binds(ui);
        }

        self.hud_widgets.render(ui, cfg, metrics.last_fps, offsets);

        crate::hooks::render::on_render(ui, cfg, metrics, entities, offsets);

        if cfg.menu_open {
            if !self.menu_positioned {
                let scale = ui_scale();
                let margin = (VIEWPORT_MARGIN * scale).round();
                let viewport = Rect::from_viewport(ui);
                let max_w = (viewport.w - margin * 2.0).max(320.0);
                let max_h = (viewport.h - margin * 2.0).max(240.0);
                let target_size = [
                    (DEFAULT_MENU_SIZE[0] * scale).round().min(max_w),
                    (DEFAULT_MENU_SIZE[1] * scale).round().min(max_h),
                ];
                if let Some([mx, my]) = cfg.menu_pos {
                    self.window.element.x = mx;
                    self.window.element.y = my;
                    self.window.element.width = target_size[0];
                    self.window.element.height = target_size[1];
                } else {
                    Placement::inside(viewport, target_size)
                        .align(Alignment::Center)
                        .insets(Insets::all(margin))
                        .clamp_to(viewport)
                        .apply_to(&mut self.window.element);
                }
                self.menu_positioned = true;
            }

            let theme = active_theme();
            let rounding = ((theme.radius + 2.0) * ui_scale()).round();
            self.window.input_blocked = self.visuals_left.has_open_popup()
                || self.visuals_right.has_open_popup()
                || self.rage_ui.has_open_popup()
                || self.misc.has_open_popup()
                || self.aim_ui.has_open_popup();
            let win_drag = self.window.draw_with(ui, |ui| {
                let win_min = ui.window_pos();
                let win_size = ui.window_size();
                DrawUtil::shadow(
                    ui,
                    win_min,
                    [win_min[0] + win_size[0], win_min[1] + win_size[1]],
                    rounding,
                    ShadowStyle::frame(),
                );
                self.frame
                    .draw_with_nav(ui, &mut self.nav, |ui, idx| match idx {
                        0 => {
                            let prev_legit = cfg.aim.master.value;
                            self.legit_master.draw(ui);
                            cfg.aim.master.value = self.legit_master.value;
                            if cfg.aim.master.value && !prev_legit {
                                cfg.rage.master.value = false;
                                self.rage_master.value = false;
                            }
                            self.aim_section.draw(ui, &[], |ui| {
                                self.aim_ui.draw(ui, &mut cfg.aim);
                            });
                            self.trigger_section.draw(ui, &[], |ui| {
                                self.trigger_ui.draw(ui, &mut cfg.trigger);
                            });
                        }
                        1 => {
                            let prev_rage = cfg.rage.master.value;
                            self.rage_master.draw(ui);
                            cfg.rage.master.value = self.rage_master.value;
                            if cfg.rage.master.value && !prev_rage {
                                cfg.aim.master.value = false;
                                self.legit_master.value = false;
                            }
                            let gap = (12.0 * ui_scale()).round();
                            let avail = ui.content_region_avail();
                            let col_w = ((avail[0] - gap) * 0.5).max(160.0);
                            ui.child_window("##rage_col_l")
                                .size([col_w, 0.0])
                                .build(|| {
                                    self.rage_section.draw(ui, &[], |ui| {
                                        self.rage_ui.draw(ui, &mut cfg.rage);
                                    });
                                });
                            ui.same_line_with_spacing(0.0, gap);
                            ui.child_window("##rage_col_r")
                                .size([col_w, 0.0])
                                .build(|| {
                                    self.antiaim_section.draw(ui, &[], |ui| {
                                        self.antiaim_ui.draw(ui, &mut cfg.antiaim);
                                    });
                                });
                        }
                        2 => {
                            self.esp_frame.draw_with_nav(
                                ui,
                                &mut self.esp_nav,
                                |ui, sub_idx| match sub_idx {
                                    0 => self.esp_enemy.draw(ui, &mut cfg.esp.enemy),
                                    1 => self.esp_teammate.draw(ui, &mut cfg.esp.teammate),
                                    _ => self.esp_drops.draw(ui, &mut cfg.esp.drops),
                                },
                            );
                        }
                        3 => {
                            let gap = (12.0 * ui_scale()).round();
                            let avail = ui.content_region_avail();
                            let col_w = ((avail[0] - gap) * 0.5).max(160.0);
                            ui.child_window("##visuals_col_l")
                                .size([col_w, 0.0])
                                .build(|| {
                                    self.visuals_left.draw(ui, cfg);
                                });
                            ui.same_line_with_spacing(0.0, gap);
                            ui.child_window("##visuals_col_r")
                                .size([col_w, 0.0])
                                .build(|| {
                                    self.visuals_right.draw(ui, cfg);
                                });
                        }
                        4 => {
                            self.misc.draw(ui, cfg);
                        }
                        _ => {
                            unload_requested =
                                self.settings.draw(ui, cfg, &mut self.notifications);
                        }
                    });
            });
            if win_drag.moved {
                cfg.menu_pos = Some(win_drag.pos);
            }
            if self.nav.active_index == 2 && !self.window.input_blocked {
                let menu_rect = Rect::new(
                    self.window.element.x,
                    self.window.element.y,
                    self.window.element.width,
                    self.window.element.height,
                );
                match self.esp_nav.active_index {
                    0 => self.esp_enemy.draw_preview_window(
                        ui,
                        menu_rect,
                        "Enemy ESP Preview",
                        Some(self.fonts.title),
                        &mut cfg.esp.enemy,
                        self.esp_preview_tex,
                    ),
                    1 => self.esp_teammate.draw_preview_window(
                        ui,
                        menu_rect,
                        "Teammate ESP Preview",
                        Some(self.fonts.title),
                        &mut cfg.esp.teammate,
                        self.esp_preview_tex,
                    ),
                    _ => {}
                }
            }
            self.esp_enemy
                .draw_popup(ui, Some(self.fonts.title), &mut cfg.esp.enemy);
            self.esp_teammate
                .draw_popup(ui, Some(self.fonts.title), &mut cfg.esp.teammate);
            self.visuals_left.draw_popup(ui, Some(self.fonts.title), cfg);
            self.visuals_right.draw_popup(ui, Some(self.fonts.title), cfg);
            self.rage_ui
                .draw_popup(ui, Some(self.fonts.title), &mut cfg.rage);
            self.misc.draw_popup(ui, Some(self.fonts.title), cfg);
            self.aim_ui.draw_popup(ui, Some(self.fonts.title), &mut cfg.aim);
        }

        self.notifications.draw(ui);

        let draw_data = self.imgui.render();
        self.renderer.render(draw_data);
        crate::system::gl::apply_world_fog(
            cfg.visuals.world_fog.value && !unload_requested,
            cfg.visuals.fog_color,
            cfg.visuals.fog_start.effective_value(),
            cfg.visuals.fog_end.effective_value(),
        );
        unload_requested
    }
}
