pub mod aim;
pub mod esp;
pub mod overlay;
pub mod rage;
pub mod settings;

use imgui::Ui;
use simona_ui::backend::bind::{BindMode, BindState};
use simona_ui::backend::settings::SliderSetting;
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::ui_bind::{self, BindBodyOptions};
use simona_ui::wrapper::element::{Element, ElementId, Widget};

use crate::config::config::NumberFeature;

pub(crate) fn bind_or_default(bind: Option<BindState>) -> BindState {
    bind.unwrap_or_else(|| BindState::new(None, BindMode::Toggle))
}

/// Reusable plain slider row (no keybind icon) bound to a `NumberFeature`.
pub(crate) struct PlainSlider {
    main: SliderSetting,
}

impl PlainSlider {
    pub fn new(id: u64, label: &str, feature: &NumberFeature) -> Self {
        Self {
            main: SliderSetting::new(
                Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
                label,
                feature.value,
                feature.min,
                feature.max,
            ),
        }
    }

    pub fn pull(&mut self, feature: &NumberFeature) {
        self.main.value = feature.value;
    }

    pub fn draw(&mut self, ui: &Ui, feature: &mut NumberFeature) {
        self.main.draw(ui);
        feature.set(self.main.value);
    }
}

/// Reusable slider row with an attached `BindWindow` containing a target-value override slider.
#[allow(dead_code)]
pub(crate) struct BindableSlider {
    id: u64,
    main: SliderSetting,
    target: SliderSetting,
    bind: BindState,
}

impl BindableSlider {
    pub fn new(id: u64, label: &str, feature: &NumberFeature) -> Self {
        Self {
            id,
            main: SliderSetting::new(
                Element::new(ElementId(id), 0.0, 0.0, 0.0, 0.0),
                label,
                feature.value,
                feature.min,
                feature.max,
            ),
            target: SliderSetting::new(
                Element::new(ElementId(id + 10_000), 0.0, 0.0, 0.0, 0.0),
                "Target",
                feature.bind_target,
                feature.min,
                feature.max,
            ),
            bind: bind_or_default(feature.bind),
        }
    }

    pub fn pull(&mut self, feature: &NumberFeature) {
        self.main.value = feature.value;
        self.target.value = feature.bind_target;
        self.bind = bind_or_default(feature.bind);
    }

    pub fn draw(&mut self, ui: &Ui, feature: &mut NumberFeature) {
        let m = UiMetrics::default();
        self.bind.poll(ui);

        let start = ui.cursor_pos();
        self.main.draw(ui);
        let after = ui.cursor_pos();

        let label_w = ui.calc_text_size(&self.main.label)[0];
        let icon_s = m.icon_btn_size * m.scale;
        ui.set_cursor_pos([
            start[0] + label_w + m.padding(),
            start[1] + (m.row_h() - icon_s) * 0.5,
        ]);
        ui_bind::draw_bind_icon_trigger_with(
            ui,
            self.id,
            &self.main.label,
            &mut self.bind,
            BindBodyOptions::default(),
            |ui| {
                self.target.draw(ui);
            },
        );
        ui.set_cursor_pos(after);

        feature.set(self.main.value);
        feature.set_bind_target(self.target.value);
        feature.bind = Some(self.bind);
    }
}
