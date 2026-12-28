//! Declarative UI section/feature registry with automatic `ElementId` allocation,
//! `CollapsibleSection` grouping, declaration-order rendering, and `SettingsWindow` popups.

use imgui::{FontId, StyleColor, Ui};
use simona_ui::backend::settings::{
    BoolSetting, BoolStyle, ColorSetting, ModeSetting, MultiBoolSetting,
};
use simona_ui::style::colors;
use simona_ui::style::icons::{self, IconKind};
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::ui_collapsible::CollapsibleSection;
use simona_ui::style::ui_divider::Divider;
use simona_ui::wrapper::element::{Element, ElementId, Widget};
use simona_ui::wrapper::windows::header::DEFAULT_POPUP_WIDTH;
use simona_ui::wrapper::windows::settings_window::SettingsWindow;
use simona_ui::wrapper::windows::shell::spawn_at_cursor;

use crate::config::Config;
use crate::config::config::{BoolFeature, NumberFeature};
use crate::ui::components::{BindableSlider, PlainSlider, bind_or_default};

type BoolGet = fn(&Config) -> &BoolFeature;
type BoolGetMut = fn(&mut Config) -> &mut BoolFeature;
type PlainBoolGet = fn(&Config) -> bool;
type PlainBoolGetMut = fn(&mut Config) -> &mut bool;
type NumGet = fn(&Config) -> &NumberFeature;
type NumGetMut = fn(&mut Config) -> &mut NumberFeature;
type ColorGet = fn(&Config) -> [f32; 4];
type ColorGetMut = fn(&mut Config) -> &mut [f32; 4];
type ModeGet = fn(&Config) -> usize;
type ModeGetMut = fn(&mut Config) -> &mut usize;
type MultiBoolItem = (&'static str, fn(&Config) -> bool, fn(&mut Config) -> &mut bool);
type Predicate = fn(&Config) -> bool;

#[allow(dead_code)]
enum RegisteredSetting {
    Toggle {
        widget: BoolSetting,
        get: BoolGet,
        get_mut: BoolGetMut,
    },
    UnboundToggle {
        widget: BoolSetting,
        get: BoolGet,
        get_mut: BoolGetMut,
    },
    PlainToggle {
        widget: BoolSetting,
        get: PlainBoolGet,
        get_mut: PlainBoolGetMut,
    },
    Slider {
        widget: Box<BindableSlider>,
        get: NumGet,
        get_mut: NumGetMut,
    },
    PlainSlider {
        widget: PlainSlider,
        get: NumGet,
        get_mut: NumGetMut,
    },
    Color {
        widget: ColorSetting,
        visible_when: Option<Predicate>,
        get: ColorGet,
        get_mut: ColorGetMut,
    },
    Mode {
        widget: ModeSetting,
        get: ModeGet,
        get_mut: ModeGetMut,
    },
    MultiBool {
        widget: MultiBoolSetting,
        items: Vec<MultiBoolItem>,
    },
    Divider {
        widget: Divider,
        visible_when: Option<Predicate>,
    },
}

impl RegisteredSetting {
    fn pull(&mut self, cfg: &Config) {
        match self {
            Self::Toggle { widget, get, .. } => {
                let f = get(cfg);
                widget.value = f.value;
                widget.bind = f.bind;
            }
            Self::UnboundToggle { widget, get, .. } => {
                widget.value = get(cfg).value;
            }
            Self::PlainToggle { widget, get, .. } => {
                widget.value = get(cfg);
            }
            Self::Slider { widget, get, .. } => {
                widget.pull(get(cfg));
            }
            Self::PlainSlider { widget, get, .. } => {
                widget.pull(get(cfg));
            }
            Self::Color { widget, get, .. } => {
                widget.color = get(cfg);
            }
            Self::Mode { widget, get, .. } => {
                let max = widget.options.len().saturating_sub(1);
                widget.selected = get(cfg).min(max);
            }
            Self::MultiBool { widget, items } => {
                for (w_item, &(_, get, _)) in widget.items.iter_mut().zip(items.iter()) {
                    w_item.1 = get(cfg);
                }
            }
            Self::Divider { .. } => {}
        }
    }

    fn draw(&mut self, ui: &Ui, cfg: &mut Config) -> bool {
        match self {
            Self::Toggle {
                widget, get_mut, ..
            } => {
                widget.draw(ui);
                let f = get_mut(cfg);
                f.value = widget.value;
                f.bind = widget.bind;
                true
            }
            Self::UnboundToggle {
                widget, get_mut, ..
            } => {
                widget.draw(ui);
                get_mut(cfg).value = widget.value;
                true
            }
            Self::PlainToggle {
                widget, get_mut, ..
            } => {
                widget.draw(ui);
                *get_mut(cfg) = widget.value;
                true
            }
            Self::Slider {
                widget, get_mut, ..
            } => {
                widget.draw(ui, get_mut(cfg));
                true
            }
            Self::PlainSlider {
                widget, get_mut, ..
            } => {
                widget.draw(ui, get_mut(cfg));
                true
            }
            Self::Color {
                widget,
                visible_when,
                get_mut,
                ..
            } => {
                if visible_when.is_some_and(|pred| !pred(cfg)) {
                    return false;
                }
                widget.draw(ui);
                *get_mut(cfg) = widget.color;
                true
            }
            Self::Mode {
                widget, get_mut, ..
            } => {
                widget.draw(ui);
                *get_mut(cfg) = widget.selected;
                true
            }
            Self::MultiBool { widget, items } => {
                widget.draw(ui);
                for (w_item, &(_, _, get_mut)) in widget.items.iter().zip(items.iter()) {
                    *get_mut(cfg) = w_item.1;
                }
                true
            }
            Self::Divider {
                widget,
                visible_when,
            } => {
                if visible_when.is_some_and(|pred| !pred(cfg)) {
                    return false;
                }
                widget.draw(ui);
                true
            }
        }
    }

    fn right_control_width(&self, m: &UiMetrics) -> f32 {
        match self {
            Self::Toggle { .. } | Self::UnboundToggle { .. } | Self::PlainToggle { .. } => {
                (m.toggle_height * m.scale) * m.toggle_aspect
            }
            Self::Color { .. } => m.toggle_height * m.scale * m.toggle_aspect,
            Self::Slider { .. } | Self::PlainSlider { .. } => 120.0 * m.scale,
            Self::Mode { .. } | Self::MultiBool { .. } => 120.0 * m.scale,
            Self::Divider { .. } => 0.0,
        }
    }
}

/// Draws a compact `...` (`IconKind::More`) trigger button to the left of a row's right-hand
/// control and restores the cursor afterwards. Returns `true` when clicked.
pub(crate) fn draw_more_button(
    ui: &Ui,
    id: u64,
    row_start: [f32; 2],
    right_control_w: f32,
) -> bool {
    let after = ui.cursor_pos();
    let m = UiMetrics::default();
    let row_h = m.row_h();
    let icon_s = m.icon_btn_size * m.scale;
    let btn_x = ui.window_content_region_max()[0] - right_control_w - m.padding() - icon_s;
    let btn_y = row_start[1] + (row_h - icon_s) * 0.5;

    ui.set_cursor_pos([btn_x, btn_y]);
    let _id = ui.push_id_int(id as i32);
    let spos = ui.cursor_screen_pos();
    let clicked = ui.invisible_button("##sub_cfg", [icon_s, icon_s]);
    let hovered = ui.is_item_hovered();
    if hovered {
        let hover_bg = ui.style_color(StyleColor::FrameBgHovered);
        ui.get_window_draw_list()
            .add_rect(
                spos,
                [spos[0] + icon_s, spos[1] + icon_s],
                colors::apply_alpha(hover_bg),
            )
            .rounding(m.rounding_for(icon_s, false))
            .filled(true)
            .build();
    }
    let icon_col = if hovered {
        ui.style_color(StyleColor::Text)
    } else {
        ui.style_color(StyleColor::TextDisabled)
    };
    let pad = icon_s * 0.20;
    icons::draw_icon(
        ui,
        IconKind::More,
        [spos[0] + pad, spos[1] + pad],
        icon_s - pad * 2.0,
        colors::apply_alpha(icon_col),
    );

    ui.set_cursor_pos(after);
    clicked
}

struct SettingEntry {
    id: u64,
    title: &'static str,
    setting: RegisteredSetting,
    sub_settings: Vec<SettingEntry>,
}

impl SettingEntry {
    fn pull(&mut self, cfg: &Config) {
        self.setting.pull(cfg);
        for sub in &mut self.sub_settings {
            sub.pull(cfg);
        }
    }

    /// Draws the setting row and, if `sub_settings` is non-empty, draws a `...` button to the
    /// left of its right-hand control. Returns `Some((id, title, sub_count))` if clicked.
    fn draw(&mut self, ui: &Ui, cfg: &mut Config) -> Option<(u64, &'static str, usize)> {
        let start = ui.cursor_pos();
        let drawn = self.setting.draw(ui, cfg);
        if !drawn || self.sub_settings.is_empty() {
            return None;
        }

        let m = UiMetrics::default();
        let ctrl_w = self.setting.right_control_width(&m);
        draw_more_button(ui, self.id, start, ctrl_w)
            .then_some((self.id, self.title, self.sub_settings.len()))
    }
}

struct RegisteredSection {
    section: CollapsibleSection,
    settings: Vec<SettingEntry>,
}

/// Ordered collection of collapsible sections bound declaratively to `Config`.
pub struct SectionList {
    next_id: u64,
    sections: Vec<RegisteredSection>,
    active_popup: Option<(u64, SettingsWindow)>,
}

impl SectionList {
    pub fn new(id_base: u64) -> Self {
        Self {
            next_id: id_base,
            sections: Vec::new(),
            active_popup: None,
        }
    }

    fn alloc_id(next_id: &mut u64) -> u64 {
        let id = *next_id;
        *next_id += 1;
        id
    }

    /// Appends a new collapsible section in exact declaration order and returns its builder.
    pub fn section<'a>(
        &'a mut self,
        title: &'static str,
        icon: IconKind,
        default_open: bool,
        cfg: &'a Config,
    ) -> SettingListBuilder<'a> {
        let id = Self::alloc_id(&mut self.next_id);
        self.sections.push(RegisteredSection {
            section: CollapsibleSection::new(id, title, default_open).with_icon(icon),
            settings: Vec::new(),
        });
        let last = self.sections.last_mut().expect("section just pushed");
        SettingListBuilder {
            next_id: &mut self.next_id,
            entries: &mut last.settings,
            cfg,
        }
    }

    pub fn pull(&mut self, cfg: &Config) {
        for sec in &mut self.sections {
            for entry in &mut sec.settings {
                entry.pull(cfg);
            }
        }
    }

    pub fn has_open_popup(&self) -> bool {
        self.active_popup.is_some()
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut Config) {
        let mut open_req: Option<(u64, &'static str, usize)> = None;
        for sec in &mut self.sections {
            sec.section.draw(ui, &[], |ui| {
                for entry in &mut sec.settings {
                    if let Some(req) = entry.draw(ui, cfg) {
                        open_req = Some(req);
                    }
                }
            });
        }

        if let Some((target_id, title, count)) = open_req {
            if self
                .active_popup
                .as_ref()
                .is_some_and(|(id, _)| *id == target_id)
            {
                self.active_popup = None;
            } else {
                let est_h = (72.0 + count as f32 * 36.0).clamp(110.0, 360.0);
                let [x, y] = spawn_at_cursor(ui, DEFAULT_POPUP_WIDTH, est_h);
                let popup_id = Self::alloc_id(&mut self.next_id);
                let popup = SettingsWindow::new(
                    Element::new(ElementId(popup_id), x, y, DEFAULT_POPUP_WIDTH, 0.0),
                    ElementId(1),
                )
                .with_title(title);
                self.active_popup = Some((target_id, popup));
            }
        }
    }

    /// Renders any active sub-settings `SettingsWindow` popup. Must be called outside the
    /// parent `Window::draw_with` closure so it layers and blocks input properly.
    pub fn draw_popup(&mut self, ui: &Ui, title_font: Option<FontId>, cfg: &mut Config) {
        let Some((target_id, mut popup)) = self.active_popup.take() else {
            return;
        };
        let mut keep_open = false;
        if let Some(entry) = self.find_entry_mut(target_id) {
            keep_open = popup.draw_window_with(ui, title_font, false, |ui| {
                for sub in &mut entry.sub_settings {
                    let _ = sub.draw(ui, cfg);
                }
            });
        }
        if keep_open {
            self.active_popup = Some((target_id, popup));
        }
    }

    fn find_entry_mut(&mut self, target_id: u64) -> Option<&mut SettingEntry> {
        for sec in &mut self.sections {
            for entry in &mut sec.settings {
                if entry.id == target_id {
                    return Some(entry);
                }
            }
        }
        None
    }
}

pub struct SettingListBuilder<'a> {
    next_id: &'a mut u64,
    entries: &'a mut Vec<SettingEntry>,
    cfg: &'a Config,
}

#[allow(dead_code)]
impl SettingListBuilder<'_> {
    /// Adds a bindable toggle (`BoolFeature`) in declaration order.
    pub fn toggle(self, label: &'static str, get: BoolGet, get_mut: BoolGetMut) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let f = get(self.cfg);
        let widget = BoolSetting::new(
            Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
            label,
            f.value,
        )
        .with_style(BoolStyle::Toggle)
        .with_bind(bind_or_default(f.bind));
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::Toggle {
                widget,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds an unbindable toggle backed by a `BoolFeature` in declaration order.
    pub fn toggle_no_bind(self, label: &'static str, get: BoolGet, get_mut: BoolGetMut) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let widget = BoolSetting::new(
            Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
            label,
            get(self.cfg).value,
        )
        .with_style(BoolStyle::Toggle);
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::UnboundToggle {
                widget,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds a plain toggle (`bool`, no bind) in declaration order.
    pub fn plain_toggle(
        self,
        label: &'static str,
        get: PlainBoolGet,
        get_mut: PlainBoolGetMut,
    ) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let widget = BoolSetting::new(
            Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
            label,
            get(self.cfg),
        )
        .with_style(BoolStyle::Toggle);
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::PlainToggle {
                widget,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds a bindable slider (`NumberFeature` with target-value `BindWindow`) in declaration order.
    #[allow(dead_code)]
    pub fn slider(self, label: &'static str, get: NumGet, get_mut: NumGetMut) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let widget = Box::new(BindableSlider::new(id, label, get(self.cfg)));
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::Slider {
                widget,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds a plain slider (`NumberFeature`, no keybind icon) in declaration order.
    pub fn plain_slider(self, label: &'static str, get: NumGet, get_mut: NumGetMut) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let widget = PlainSlider::new(id, label, get(self.cfg));
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::PlainSlider {
                widget,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds an RGBA color picker with optional conditional visibility.
    pub fn color(
        self,
        label: &'static str,
        visible_when: Option<Predicate>,
        get: ColorGet,
        get_mut: ColorGetMut,
    ) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let widget = ColorSetting::new(
            Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
            label,
            get(self.cfg),
        )
        .with_alpha(true);
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::Color {
                widget,
                visible_when,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds a single-select dropdown mode setting.
    pub fn mode(
        self,
        label: &'static str,
        options: Vec<String>,
        get: ModeGet,
        get_mut: ModeGetMut,
    ) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let mut widget = ModeSetting::new(
            Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
            label,
            options,
        );
        let max = widget.options.len().saturating_sub(1);
        widget.selected = get(self.cfg).min(max);
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::Mode {
                widget,
                get,
                get_mut,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds a multi-select dropdown setting bound to a list of config booleans.
    pub fn multi_bool(self, label: &'static str, items: Vec<MultiBoolItem>) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let init = items
            .iter()
            .map(|&(name, get, _)| (name.to_owned(), get(self.cfg)))
            .collect();
        let widget = MultiBoolSetting::new(
            Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
            label,
            init,
        );
        self.entries.push(SettingEntry {
            id,
            title: label,
            setting: RegisteredSetting::MultiBool { widget, items },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Adds a horizontal divider with optional conditional visibility.
    pub fn divider(self, visible_when: Option<Predicate>) -> Self {
        let id = SectionList::alloc_id(self.next_id);
        let widget = Divider::new(Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0));
        self.entries.push(SettingEntry {
            id,
            title: "",
            setting: RegisteredSetting::Divider {
                widget,
                visible_when,
            },
            sub_settings: Vec::new(),
        });
        self
    }

    /// Attaches a `...` sub-settings popup (`SettingsWindow`) to the most recently added setting.
    pub fn with_settings(self, build: impl FnOnce(SettingListBuilder<'_>)) -> Self {
        if let Some(last) = self.entries.last_mut() {
            let sub = SettingListBuilder {
                next_id: self.next_id,
                entries: &mut last.sub_settings,
                cfg: self.cfg,
            };
            build(sub);
        }
        self
    }
}
