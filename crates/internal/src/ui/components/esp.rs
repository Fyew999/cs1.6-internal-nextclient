use imgui::{Condition, FontId, StyleVar, TextureId, Ui, WindowFlags};
use simona_ui::backend::dnd::{DndItemId, DropShape, DropZoneId, DropZoneSpec, ZoneAlign, ZoneLayout};
use simona_ui::backend::draw_util::DrawUtil;
use simona_ui::backend::settings::{BoolSetting, BoolStyle, ColorSetting, ModeSetting, MultiBoolSetting};
use simona_ui::style::colors::{active_theme, apply_alpha};
use simona_ui::style::icons::IconKind;
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::shadow::ShadowStyle;
use simona_ui::style::ui_divider::Divider;
use simona_ui::wrapper::dnd::{DndBoard, DndItem};
use simona_ui::wrapper::element::{Element, ElementId, Widget};
use simona_ui::wrapper::layout::Rect;
use simona_ui::wrapper::windows::header::DEFAULT_POPUP_WIDTH;
use simona_ui::wrapper::windows::settings_window::SettingsWindow;
use simona_ui::wrapper::windows::shell::spawn_at_cursor;

use super::bind_or_default;
use crate::config::config::{DropsConfig, ESP_DISPLAY_MODES, EspGroupConfig, EspZone};

const BOXES: usize = 0;
const TRACERS: usize = 1;
const CHAMS: usize = 2;
const CHAMS_WALL: usize = 3;
const ONLY_VISIBLE: usize = 4;
const DORMANT: usize = 5;
const SOUND_RINGS: usize = 6;
const OOF_ARROWS: usize = 7;

const DROP_WEAPONS: usize = 0;
const DROP_GRENADES: usize = 1;
const DROP_BOMB: usize = 2;
const DROP_DEFUSE: usize = 3;
const DROP_ITEMS: usize = 4;

const ZONE_TOP: DropZoneId = DropZoneId(1);
const ZONE_BOTTOM: DropZoneId = DropZoneId(2);
const ZONE_LEFT: DropZoneId = DropZoneId(3);
const ZONE_RIGHT: DropZoneId = DropZoneId(4);
const ZONE_POOL: DropZoneId = DropZoneId(5);

const ITEM_NAME: DndItemId = DndItemId(1);
const ITEM_HEALTH: DndItemId = DndItemId(2);
const ITEM_DIST: DndItemId = DndItemId(3);
const ITEM_DUCK: DndItemId = DndItemId(4);
const ITEM_DORMANT: DndItemId = DndItemId(5);
const ITEM_HP_TEXT: DndItemId = DndItemId(6);
const ITEM_VISIBLE: DndItemId = DndItemId(7);
const ITEM_WEAPON: DndItemId = DndItemId(8);
const ITEM_BOMB: DndItemId = DndItemId(9);

const PREVIEW_WIN_W: f32 = 368.0;
const PREVIEW_GAP: f32 = 12.0;

fn zone_to_id(zone: Option<EspZone>) -> DropZoneId {
    match zone {
        Some(EspZone::Top) => ZONE_TOP,
        Some(EspZone::Bottom) => ZONE_BOTTOM,
        Some(EspZone::Left) => ZONE_LEFT,
        Some(EspZone::Right) => ZONE_RIGHT,
        None => ZONE_POOL,
    }
}

fn id_to_zone(id: DropZoneId) -> Option<EspZone> {
    match id {
        ZONE_TOP => Some(EspZone::Top),
        ZONE_BOTTOM => Some(EspZone::Bottom),
        ZONE_LEFT => Some(EspZone::Left),
        ZONE_RIGHT => Some(EspZone::Right),
        _ => None,
    }
}

fn color(id: u64, label: &str, rgba: [f32; 4]) -> ColorSetting {
    ColorSetting::new(
        Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
        label,
        rgba,
    )
    .with_alpha(true)
}

pub struct EspGroupUi {
    id_base: u64,
    enabled: BoolSetting,
    elements: MultiBoolSetting,
    divider: Divider,
    box_visible: ColorSetting,
    box_through_wall: ColorSetting,
    name_color: ColorSetting,
    health_color: ColorSetting,
    weapon_color: ColorSetting,
    weapon_display: ModeSetting,
    flags_color: ColorSetting,
    tracer_color: ColorSetting,
    chams_visible: ColorSetting,
    chams_through_wall: ColorSetting,
    sound_ring_color: ColorSetting,
    oof_color: ColorSetting,
    layout_board: DndBoard,
    context_popup: Option<(DndItemId, SettingsWindow)>,
    popup_name_color: ColorSetting,
    popup_health_color: ColorSetting,
    popup_weapon_color: ColorSetting,
    popup_dist_color: ColorSetting,
    popup_duck_color: ColorSetting,
    popup_dormant_color: ColorSetting,
    popup_hp_text_color: ColorSetting,
    popup_visible_color: ColorSetting,
    popup_bomb_color: ColorSetting,
}

struct PreviewLayout {
    box_rect: Rect,
    pool_label_y: f32,
    zones: [DropZoneSpec; 5],
}

fn preview_zones(ui: &Ui, scene: Rect, m: &UiMetrics) -> PreviewLayout {
    let zgap = m.half_padding();
    let top_h = (36.0 * m.scale).round();
    let bot_h = (36.0 * m.scale).round();
    let pool_label_h = ui.text_line_height() + zgap * 0.5;
    let pool_h = (84.0 * m.scale).round().min(scene.h * 0.22);
    let preview_h = (scene.h - pool_h - pool_label_h - zgap * 2.0).max(220.0 * m.scale);

    let mid_y = scene.y + top_h + zgap;
    let mid_h = (preview_h - top_h - bot_h - zgap * 2.0).max(120.0 * m.scale);
    let min_side_w = (82.0 * m.scale).round();
    let max_box_w = (scene.w - min_side_w * 2.0 - zgap * 2.0).max(80.0 * m.scale);
    let box_w = (mid_h * (120.0 / 260.0) + 12.0 * m.scale)
        .round()
        .min(max_box_w);
    let side_w = ((scene.w - box_w - zgap * 2.0) * 0.5).floor();
    let box_x = scene.x + side_w + zgap;
    let right_x = box_x + box_w + zgap;
    let right_w = (scene.x + scene.w - right_x).max(0.0);
    let box_rect = Rect::new(box_x, mid_y, box_w, mid_h);

    let top_rect = Rect::new(scene.x, scene.y, scene.w, top_h);
    let bot_rect = Rect::new(scene.x, mid_y + mid_h + zgap, scene.w, bot_h);
    let left_rect = Rect::new(scene.x, mid_y, side_w, mid_h);
    let right_rect = Rect::new(right_x, mid_y, right_w, mid_h);

    let pool_label_y = scene.y + preview_h + zgap;
    let pool_rect = Rect::new(
        scene.x,
        pool_label_y + pool_label_h,
        scene.w,
        (scene.y + scene.h - (pool_label_y + pool_label_h)).max(56.0 * m.scale),
    );

    let zones = [
        DropZoneSpec::new(ZONE_TOP, DropShape::Rect(top_rect))
            .with_layout(ZoneLayout::Horizontal)
            .with_main_align(ZoneAlign::Center)
            .with_cross_align(ZoneAlign::Center)
            .with_padding(4.0)
            .with_gap(4.0),
        DropZoneSpec::new(ZONE_BOTTOM, DropShape::Rect(bot_rect))
            .with_layout(ZoneLayout::Horizontal)
            .with_main_align(ZoneAlign::Center)
            .with_cross_align(ZoneAlign::Center)
            .with_padding(4.0)
            .with_gap(4.0),
        DropZoneSpec::new(ZONE_LEFT, DropShape::Rect(left_rect))
            .with_layout(ZoneLayout::Vertical)
            .with_main_align(ZoneAlign::Start)
            .with_cross_align(ZoneAlign::End)
            .with_padding(4.0)
            .with_gap(4.0),
        DropZoneSpec::new(ZONE_RIGHT, DropShape::Rect(right_rect))
            .with_layout(ZoneLayout::Vertical)
            .with_main_align(ZoneAlign::Start)
            .with_cross_align(ZoneAlign::Start)
            .with_padding(4.0)
            .with_gap(4.0),
        DropZoneSpec::new(ZONE_POOL, DropShape::Rect(pool_rect))
            .with_layout(ZoneLayout::Wrap)
            .with_main_align(ZoneAlign::Center)
            .with_cross_align(ZoneAlign::Start)
            .with_padding(6.0)
            .with_gap(4.0),
    ];

    PreviewLayout {
        box_rect,
        pool_label_y,
        zones,
    }
}

fn draw_preview_silhouette(
    ui: &Ui,
    box_rect: Rect,
    preview_tex: Option<TextureId>,
    show_box: bool,
    box_col: [f32; 4],
    m: &UiMetrics,
) {
    let dl = ui.get_window_draw_list();
    if let Some(tex) = preview_tex {
        let inset = 3.0 * m.scale;
        let avail_ih = (box_rect.h - inset * 2.0).max(16.0);
        let avail_iw = (box_rect.w - inset * 2.0).max(16.0);
        let aspect = 120.0 / 260.0;
        let (iw, ih) = if avail_iw / avail_ih > aspect {
            (avail_ih * aspect, avail_ih)
        } else {
            (avail_iw, avail_iw / aspect)
        };
        let ix = box_rect.x + (box_rect.w - iw) * 0.5;
        let iy = box_rect.y + (box_rect.h - ih) * 0.5;
        dl.add_image(tex, [ix, iy], [ix + iw, iy + ih]).build();
    }
    let border = if show_box {
        apply_alpha(box_col)
    } else {
        apply_alpha(active_theme().outline_variant)
    };
    dl.add_rect(box_rect.min(), box_rect.max(), border)
        .rounding(if show_box {
            0.0
        } else {
            m.rounding_for(box_rect.h, false)
        })
        .thickness(1.4 * m.scale)
        .build();
}

fn apply_preview_drop(cfg: &mut EspGroupConfig, item_id: DndItemId, to_zone: DropZoneId) {
    let target = id_to_zone(to_zone);
    match item_id {
        ITEM_NAME => cfg.name_zone = target,
        ITEM_HEALTH => cfg.health_zone = target,
        ITEM_WEAPON => cfg.weapon_zone = target,
        ITEM_BOMB => cfg.flag_bomb = target,
        ITEM_DIST => cfg.flag_distance = target,
        ITEM_DUCK => cfg.flag_duck = target,
        ITEM_DORMANT => cfg.flag_dormant = target,
        ITEM_HP_TEXT => cfg.flag_hp_text = target,
        ITEM_VISIBLE => cfg.flag_visible = target,
        _ => {}
    }
}

impl EspGroupUi {
    pub fn new(id_base: u64, cfg: &EspGroupConfig) -> Self {
        let mut weapon_display = ModeSetting::new(
            Element::new(ElementId(id_base + 15), 0.0, 0.0, 0.0, 0.0),
            "Display",
            ESP_DISPLAY_MODES.iter().map(|&s| s.to_owned()).collect(),
        );
        weapon_display.selected = cfg.weapon_display.min(ESP_DISPLAY_MODES.len() - 1);
        Self {
            id_base,
            enabled: BoolSetting::new(
                Element::new(ElementId(id_base), 0.0, 0.0, 0.0, 0.0),
                "Enabled",
                cfg.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(cfg.enabled.bind)),
            elements: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 1), 0.0, 0.0, 0.0, 0.0),
                "Elements",
                vec![
                    ("Boxes".into(), cfg.boxes),
                    ("Tracers".into(), cfg.tracers),
                    ("Chams".into(), cfg.chams),
                    ("Chams Through Wall".into(), cfg.chams_through_wall),
                    ("Only Visible".into(), cfg.only_visible),
                    ("Dormant".into(), cfg.dormant),
                    ("Sound Rings".into(), cfg.sound_rings),
                    ("OOF Arrows".into(), cfg.oof_arrows),
                ],
            ),
            divider: Divider::new(Element::new(ElementId(id_base + 2), 0.0, 0.0, 0.0, 0.0)),
            box_visible: color(id_base + 3, "Box Visible", cfg.box_visible),
            box_through_wall: color(id_base + 4, "Box Through Wall", cfg.box_through_wall),
            name_color: color(id_base + 5, "Name Color", cfg.name_color),
            health_color: color(id_base + 6, "Health Color", cfg.health_color),
            weapon_color: color(id_base + 14, "Weapon Color", cfg.weapon_color),
            weapon_display,
            flags_color: color(id_base + 12, "Flags Color", cfg.flags_color),
            tracer_color: color(id_base + 7, "Tracer Color", cfg.tracer_color),
            chams_visible: color(id_base + 8, "Chams Visible", cfg.chams_visible),
            chams_through_wall: color(
                id_base + 9,
                "Chams Through Wall Color",
                cfg.chams_through_wall_color,
            ),
            sound_ring_color: color(id_base + 10, "Sound Ring Color", cfg.sound_ring_color),
            oof_color: color(id_base + 13, "OOF Arrows Color", cfg.oof_color),
            layout_board: DndBoard::new(),
            context_popup: None,
            popup_name_color: color(id_base + 50, "Color", cfg.name_color),
            popup_health_color: color(id_base + 51, "Color", cfg.health_color),
            popup_weapon_color: color(id_base + 52, "Color", cfg.weapon_color),
            popup_dist_color: color(id_base + 53, "Color", cfg.flag_distance_color),
            popup_duck_color: color(id_base + 54, "Color", cfg.flag_duck_color),
            popup_dormant_color: color(id_base + 55, "Color", cfg.flag_dormant_color),
            popup_hp_text_color: color(id_base + 56, "Color", cfg.flag_hp_text_color),
            popup_visible_color: color(id_base + 57, "Color", cfg.flag_visible_color),
            popup_bomb_color: color(id_base + 58, "Color", cfg.flag_bomb_color),
        }
    }

    pub fn draw_popup(&mut self, ui: &Ui, title_font: Option<FontId>, cfg: &mut EspGroupConfig) {
        let Some((item_id, mut win)) = self.context_popup.take() else {
            return;
        };
        let keep_open = win.draw_window_with(ui, title_font, false, |ui| match item_id {
            ITEM_WEAPON => {
                self.weapon_display.draw(ui);
                self.popup_weapon_color.draw(ui);
                cfg.weapon_display = self.weapon_display.selected;
                cfg.weapon_color = self.popup_weapon_color.color;
                self.weapon_color.color = cfg.weapon_color;
            }
            ITEM_NAME => {
                self.popup_name_color.draw(ui);
                cfg.name_color = self.popup_name_color.color;
                self.name_color.color = cfg.name_color;
            }
            ITEM_HEALTH => {
                self.popup_health_color.draw(ui);
                cfg.health_color = self.popup_health_color.color;
                self.health_color.color = cfg.health_color;
            }
            ITEM_DIST => {
                self.popup_dist_color.draw(ui);
                cfg.flag_distance_color = self.popup_dist_color.color;
            }
            ITEM_DUCK => {
                self.popup_duck_color.draw(ui);
                cfg.flag_duck_color = self.popup_duck_color.color;
            }
            ITEM_DORMANT => {
                self.popup_dormant_color.draw(ui);
                cfg.flag_dormant_color = self.popup_dormant_color.color;
            }
            ITEM_HP_TEXT => {
                self.popup_hp_text_color.draw(ui);
                cfg.flag_hp_text_color = self.popup_hp_text_color.color;
            }
            ITEM_VISIBLE => {
                self.popup_visible_color.draw(ui);
                cfg.flag_visible_color = self.popup_visible_color.color;
            }
            ITEM_BOMB => {
                self.popup_bomb_color.draw(ui);
                cfg.flag_bomb_color = self.popup_bomb_color.color;
            }
            _ => {}
        });
        if keep_open {
            self.context_popup = Some((item_id, win));
        }
    }

    fn elem_flag(&self, index: usize) -> bool {
        self.elements.items.get(index).is_some_and(|i| i.1)
    }

    pub fn pull(&mut self, cfg: &EspGroupConfig) {
        self.enabled.value = cfg.enabled.value;
        self.enabled.bind = cfg.enabled.bind;
        let values = [
            cfg.boxes,
            cfg.tracers,
            cfg.chams,
            cfg.chams_through_wall,
            cfg.only_visible,
            cfg.dormant,
            cfg.sound_rings,
            cfg.oof_arrows,
        ];
        for (item, value) in self.elements.items.iter_mut().zip(values) {
            item.1 = value;
        }
        self.box_visible.color = cfg.box_visible;
        self.box_through_wall.color = cfg.box_through_wall;
        self.name_color.color = cfg.name_color;
        self.health_color.color = cfg.health_color;
        self.weapon_color.color = cfg.weapon_color;
        self.weapon_display.selected = cfg.weapon_display.min(ESP_DISPLAY_MODES.len() - 1);
        self.flags_color.color = cfg.flags_color;
        self.tracer_color.color = cfg.tracer_color;
        self.chams_visible.color = cfg.chams_visible;
        self.chams_through_wall.color = cfg.chams_through_wall_color;
        self.sound_ring_color.color = cfg.sound_ring_color;
        self.oof_color.color = cfg.oof_color;
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut EspGroupConfig) {
        self.enabled.draw(ui);
        self.elements.draw(ui);

        let (boxes, tracers, chams, chams_wall, sound_rings, oof_arrows) = (
            self.elem_flag(BOXES),
            self.elem_flag(TRACERS),
            self.elem_flag(CHAMS),
            self.elem_flag(CHAMS_WALL),
            self.elem_flag(SOUND_RINGS),
            self.elem_flag(OOF_ARROWS),
        );
        let has_name = cfg.name_zone.is_some();
        let has_health = cfg.health_zone.is_some();
        let has_flags = cfg.any_flag_enabled();

        if boxes || has_name || has_health || has_flags || tracers || chams || sound_rings || oof_arrows {
            self.divider.draw(ui);
        }
        if boxes {
            self.box_visible.draw(ui);
            self.box_through_wall.draw(ui);
        }
        if has_name {
            self.name_color.draw(ui);
        }
        if has_health {
            self.health_color.draw(ui);
        }
        if has_flags {
            self.flags_color.draw(ui);
        }
        if tracers {
            self.tracer_color.draw(ui);
        }
        if chams {
            self.chams_visible.draw(ui);
            if chams_wall {
                self.chams_through_wall.draw(ui);
            }
        }
        if sound_rings {
            self.sound_ring_color.draw(ui);
        }
        if oof_arrows {
            self.oof_color.draw(ui);
        }

        cfg.enabled.value = self.enabled.value;
        cfg.enabled.bind = self.enabled.bind;
        cfg.boxes = boxes;
        cfg.tracers = tracers;
        cfg.chams = chams;
        cfg.chams_through_wall = chams_wall;
        cfg.sound_rings = sound_rings;
        cfg.oof_arrows = oof_arrows;
        cfg.only_visible = self.elem_flag(ONLY_VISIBLE);
        cfg.dormant = self.elem_flag(DORMANT);
        cfg.box_visible = self.box_visible.color;
        cfg.box_through_wall = self.box_through_wall.color;
        cfg.name_color = self.name_color.color;
        cfg.health_color = self.health_color.color;
        cfg.flags_color = self.flags_color.color;
        cfg.tracer_color = self.tracer_color.color;
        cfg.chams_visible = self.chams_visible.color;
        cfg.chams_through_wall_color = self.chams_through_wall.color;
        cfg.sound_ring_color = self.sound_ring_color.color;
        cfg.oof_color = self.oof_color.color;
    }

    fn open_preview_context_popup(&mut self, ui: &Ui, item_id: DndItemId, cfg: &EspGroupConfig) {
        let title = match item_id {
            ITEM_WEAPON => {
                self.popup_weapon_color.color = cfg.weapon_color;
                "Weapon Settings"
            }
            ITEM_NAME => {
                self.popup_name_color.color = cfg.name_color;
                "Name Settings"
            }
            ITEM_HEALTH => {
                self.popup_health_color.color = cfg.health_color;
                "Health Settings"
            }
            ITEM_DIST => {
                self.popup_dist_color.color = cfg.flag_distance_color;
                "Distance Settings"
            }
            ITEM_DUCK => {
                self.popup_duck_color.color = cfg.flag_duck_color;
                "Duck Settings"
            }
            ITEM_DORMANT => {
                self.popup_dormant_color.color = cfg.flag_dormant_color;
                "Dormant Settings"
            }
            ITEM_HP_TEXT => {
                self.popup_hp_text_color.color = cfg.flag_hp_text_color;
                "HP Text Settings"
            }
            ITEM_VISIBLE => {
                self.popup_visible_color.color = cfg.flag_visible_color;
                "Visible Settings"
            }
            ITEM_BOMB => {
                self.popup_bomb_color.color = cfg.flag_bomb_color;
                "Bomb Settings"
            }
            _ => "Flags Settings",
        };
        let [px, py] = spawn_at_cursor(ui, DEFAULT_POPUP_WIDTH, 130.0);
        let win = SettingsWindow::new(
            Element::new(
                ElementId(self.id_base + 40),
                px,
                py,
                DEFAULT_POPUP_WIDTH,
                0.0,
            ),
            ElementId(1),
        )
        .with_title(title);
        self.context_popup = Some((item_id, win));
    }

    /// Draws the standalone ESP Preview window docked beside the main menu.
    /// Dragging chips between `Disabled` and `Top`/`Bottom`/`Left`/`Right` enables & positions them.
    pub fn draw_preview_window(
        &mut self,
        ui: &Ui,
        menu_rect: Rect,
        title: &str,
        title_font: Option<FontId>,
        cfg: &mut EspGroupConfig,
        preview_tex: Option<TextureId>,
    ) {
        let m = UiMetrics::default();
        let theme = active_theme();
        let viewport = Rect::from_viewport(ui);
        let win_w = (PREVIEW_WIN_W * m.scale).round();
        let win_h = menu_rect.h;
        let gap = (PREVIEW_GAP * m.scale).round();

        let x = if menu_rect.x + menu_rect.w + gap + win_w <= viewport.x + viewport.w - 4.0 {
            menu_rect.x + menu_rect.w + gap
        } else {
            (menu_rect.x - gap - win_w).max(viewport.x + 4.0)
        };
        let y = menu_rect.y;
        let rounding = ((theme.radius + 2.0) * m.scale).round();

        let _pad = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        let _bdr = ui.push_style_var(StyleVar::WindowBorderSize(0.0));

        ui.window("##simona_esp_preview")
            .position([x, y], Condition::Always)
            .size([win_w, win_h], Condition::Always)
            .flags(
                WindowFlags::NO_DECORATION
                    | WindowFlags::NO_MOVE
                    | WindowFlags::NO_RESIZE
                    | WindowFlags::NO_SCROLLBAR
                    | WindowFlags::NO_SAVED_SETTINGS
                    | WindowFlags::NO_BRING_TO_FRONT_ON_FOCUS,
            )
            .build(|| {
                let min = ui.window_pos();
                let max = [min[0] + win_w, min[1] + win_h];
                DrawUtil::shadow(ui, min, max, rounding, ShadowStyle::frame());
                {
                    let dl = ui.get_window_draw_list();
                    dl.add_rect(min, max, apply_alpha(theme.surface_container))
                        .rounding(rounding)
                        .filled(true)
                        .build();
                    dl.add_rect(min, max, apply_alpha(theme.outline_variant))
                        .rounding(rounding)
                        .thickness(1.0 * m.scale)
                        .build();
                }

                let pad = m.padding() * 1.1;
                let header_h = (36.0 * m.scale).round();
                {
                    let _f = title_font.map(|f| ui.push_font(f));
                    let th = ui.text_line_height();
                    ui.get_window_draw_list().add_text(
                        [min[0] + pad, min[1] + (header_h - th) * 0.5],
                        apply_alpha(theme.on_surface),
                        title,
                    );
                }
                ui.get_window_draw_list()
                    .add_line(
                        [min[0] + pad, min[1] + header_h],
                        [max[0] - pad, min[1] + header_h],
                        apply_alpha(theme.outline_variant),
                    )
                    .thickness(1.0 * m.scale)
                    .build();

                let scene = Rect::new(
                    min[0] + pad,
                    min[1] + header_h + pad * 0.8,
                    win_w - pad * 2.0,
                    win_h - header_h - pad * 1.8,
                );

                let layout = preview_zones(ui, scene, &m);
                ui.get_window_draw_list().add_text(
                    [scene.x, layout.pool_label_y],
                    apply_alpha(theme.text_muted),
                    "Disabled",
                );

                let items = [
                    DndItem::new(ITEM_NAME, "Name", zone_to_id(cfg.name_zone))
                        .with_icon(IconKind::Player),
                    DndItem::new(ITEM_HEALTH, "Health", zone_to_id(cfg.health_zone))
                        .with_icon(IconKind::Heart),
                    DndItem::new(ITEM_WEAPON, "Weapon", zone_to_id(cfg.weapon_zone))
                        .with_icon(IconKind::Aim),
                    DndItem::new(ITEM_BOMB, "Bomb", zone_to_id(cfg.flag_bomb))
                        .with_icon(IconKind::Bomb),
                    DndItem::new(ITEM_DIST, "Distance", zone_to_id(cfg.flag_distance)),
                    DndItem::new(ITEM_DUCK, "Duck", zone_to_id(cfg.flag_duck)),
                    DndItem::new(ITEM_DORMANT, "Dormant", zone_to_id(cfg.flag_dormant))
                        .with_icon(IconKind::Volume),
                    DndItem::new(ITEM_HP_TEXT, "HP Text", zone_to_id(cfg.flag_hp_text)),
                    DndItem::new(ITEM_VISIBLE, "Visible", zone_to_id(cfg.flag_visible))
                        .with_icon(IconKind::Eye),
                ];

                let box_col = cfg.box_visible;
                let show_box = cfg.boxes;
                let res = self.layout_board.draw_scene_ex(
                    ui,
                    scene,
                    &layout.zones,
                    &items,
                    |ui, _| {
                        draw_preview_silhouette(ui, layout.box_rect, preview_tex, show_box, box_col, &m);
                    },
                );
                if let Some(ev) = res.dropped {
                    apply_preview_drop(cfg, ev.item_id, ev.to_zone);
                }
                if let Some(click) = res.context_click {
                    self.open_preview_context_popup(ui, click.item_id, cfg);
                }
            });
    }
}

pub struct DropsUi {
    enabled: BoolSetting,
    display_mode: ModeSetting,
    items: MultiBoolSetting,
    divider: Divider,
    weapons_color: ColorSetting,
    grenades_color: ColorSetting,
    bomb_color: ColorSetting,
    defuse_kit_color: ColorSetting,
    items_color: ColorSetting,
}

impl DropsUi {
    pub fn new(id_base: u64, cfg: &DropsConfig) -> Self {
        let mut display_mode = ModeSetting::new(
            Element::new(ElementId(id_base + 8), 0.0, 0.0, 0.0, 0.0),
            "Display",
            ESP_DISPLAY_MODES.iter().map(|&s| s.to_owned()).collect(),
        );
        display_mode.selected = cfg.display_mode.min(ESP_DISPLAY_MODES.len() - 1);
        Self {
            enabled: BoolSetting::new(
                Element::new(ElementId(id_base), 0.0, 0.0, 0.0, 0.0),
                "Enabled",
                cfg.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(cfg.enabled.bind)),
            display_mode,
            items: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 1), 0.0, 0.0, 0.0, 0.0),
                "Categories",
                vec![
                    ("Weapons".into(), cfg.weapons),
                    ("Grenades".into(), cfg.grenades),
                    ("Bomb (C4)".into(), cfg.bomb),
                    ("Defuse Kit".into(), cfg.defuse_kit),
                    ("Armour & Items".into(), cfg.items),
                ],
            ),
            divider: Divider::new(Element::new(ElementId(id_base + 2), 0.0, 0.0, 0.0, 0.0)),
            weapons_color: color(id_base + 3, "Weapons Color", cfg.weapons_color),
            grenades_color: color(id_base + 4, "Grenades Color", cfg.grenades_color),
            bomb_color: color(id_base + 5, "Bomb Color", cfg.bomb_color),
            defuse_kit_color: color(id_base + 6, "Defuse Kit Color", cfg.defuse_kit_color),
            items_color: color(id_base + 7, "Items Color", cfg.items_color),
        }
    }

    fn flag(&self, index: usize) -> bool {
        self.items.items.get(index).is_some_and(|i| i.1)
    }

    pub fn pull(&mut self, cfg: &DropsConfig) {
        self.enabled.value = cfg.enabled.value;
        self.enabled.bind = cfg.enabled.bind;
        self.display_mode.selected = cfg.display_mode.min(ESP_DISPLAY_MODES.len() - 1);
        let values = [
            cfg.weapons,
            cfg.grenades,
            cfg.bomb,
            cfg.defuse_kit,
            cfg.items,
        ];
        for (item, value) in self.items.items.iter_mut().zip(values) {
            item.1 = value;
        }
        self.weapons_color.color = cfg.weapons_color;
        self.grenades_color.color = cfg.grenades_color;
        self.bomb_color.color = cfg.bomb_color;
        self.defuse_kit_color.color = cfg.defuse_kit_color;
        self.items_color.color = cfg.items_color;
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut DropsConfig) {
        self.enabled.draw(ui);
        self.display_mode.draw(ui);
        self.items.draw(ui);

        let (weapons, grenades, bomb, defuse, items) = (
            self.flag(DROP_WEAPONS),
            self.flag(DROP_GRENADES),
            self.flag(DROP_BOMB),
            self.flag(DROP_DEFUSE),
            self.flag(DROP_ITEMS),
        );
        if weapons || grenades || bomb || defuse || items {
            self.divider.draw(ui);
        }
        if weapons {
            self.weapons_color.draw(ui);
        }
        if grenades {
            self.grenades_color.draw(ui);
        }
        if bomb {
            self.bomb_color.draw(ui);
        }
        if defuse {
            self.defuse_kit_color.draw(ui);
        }
        if items {
            self.items_color.draw(ui);
        }

        cfg.enabled.value = self.enabled.value;
        cfg.enabled.bind = self.enabled.bind;
        cfg.display_mode = self.display_mode.selected;
        cfg.weapons = weapons;
        cfg.grenades = grenades;
        cfg.bomb = bomb;
        cfg.defuse_kit = defuse;
        cfg.items = items;
        cfg.weapons_color = self.weapons_color.color;
        cfg.grenades_color = self.grenades_color.color;
        cfg.bomb_color = self.bomb_color.color;
        cfg.defuse_kit_color = self.defuse_kit_color.color;
        cfg.items_color = self.items_color.color;
    }
}
