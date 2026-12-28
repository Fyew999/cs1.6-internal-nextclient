use imgui::Ui;
use simona_ui::backend::animation::AnimValue;
use simona_ui::backend::settings::{ModeSetting, TextFieldSetting};
use simona_ui::style::colors::ACCENT_PRESETS;
use simona_ui::style::icons::IconKind;
use simona_ui::style::ui_collapsible::CollapsibleSection;
use simona_ui::style::ui_settings::{AccentPickerState, draw_accent_picker, draw_button_row};
use simona_ui::wrapper::element::{Element, ElementId, Widget};
use simona_ui::wrapper::notifications::NotificationManager;

use crate::config::{Config, storage};

fn refresh_config_options(selector: &mut ModeSetting) {
    let mut names = storage::list_configs();
    if names.is_empty() {
        names.push("default".to_owned());
    }
    selector.options = names;
    if selector.selected >= selector.options.len() {
        selector.selected = 0;
    }
}

pub struct SettingsUi {
    appearance_section: CollapsibleSection,
    accent_picker: AccentPickerState,
    configs_section: CollapsibleSection,
    config_name_input: TextFieldSetting,
    config_selector: ModeSetting,
    save_hover: AnimValue,
    load_hover: AnimValue,
    delete_hover: AnimValue,
    unload_hover: AnimValue,
}

impl SettingsUi {
    pub fn new(cfg: &Config) -> Self {
        let mut config_selector = ModeSetting::new(
            Element::new(ElementId(42), 0.0, 0.0, 0.0, 0.0),
            "Saved Configs",
            vec!["default".to_owned()],
        );
        refresh_config_options(&mut config_selector);
        Self {
            appearance_section: CollapsibleSection::new(23, "Appearance", true)
                .with_icon(IconKind::Palette),
            accent_picker: AccentPickerState::new(cfg.accent_rgb),
            configs_section: CollapsibleSection::new(24, "Configs", true).with_icon(IconKind::Save),
            config_name_input: TextFieldSetting::new(
                Element::new(ElementId(41), 0.0, 0.0, 0.0, 0.0),
                "Config Name",
                "default",
            ),
            config_selector,
            save_hover: AnimValue::fast(0.0),
            load_hover: AnimValue::fast(0.0),
            delete_hover: AnimValue::fast(0.0),
            unload_hover: AnimValue::fast(0.0),
        }
    }

    /// Draws Appearance + Configs; returns `true` when the user requested `Unload`.
    pub fn draw(
        &mut self,
        ui: &Ui,
        cfg: &mut Config,
        notifications: &mut NotificationManager,
    ) -> bool {
        let mut unload_requested = false;
        self.appearance_section.draw(ui, &[], |ui| {
            if let Some(new_rgb) = draw_accent_picker(
                ui,
                cfg.accent_rgb,
                &ACCENT_PRESETS,
                &mut self.accent_picker,
            ) {
                cfg.accent_rgb = new_rgb;
            }
        });

        self.configs_section.draw(ui, &[], |ui| {
            self.config_name_input.draw(ui);
            self.config_selector.draw(ui);

            let selected_name = self
                .config_selector
                .options
                .get(self.config_selector.selected)
                .cloned()
                .unwrap_or_default();

            if draw_button_row(
                ui,
                "##save_cfg",
                "Save Config",
                Some("Save current settings under the entered name"),
                "Save",
                Some(IconKind::Save),
                false,
                &mut self.save_hover,
                true,
            ) {
                let name = self.config_name_input.value.clone();
                if storage::save_named(&name, cfg) {
                    refresh_config_options(&mut self.config_selector);
                    notifications.success(format!("Saved '{name}'"));
                } else {
                    notifications.error("Invalid or unwritable config name");
                }
            }

            if draw_button_row(
                ui,
                "##load_cfg",
                "Load Config",
                Some("Load the selected saved config"),
                "Load",
                Some(IconKind::Refresh),
                false,
                &mut self.load_hover,
                true,
            ) {
                if storage::load_named(&selected_name, cfg) {
                    self.config_name_input.value = selected_name.clone();
                    notifications.info(format!("Loaded '{selected_name}'"));
                } else {
                    notifications.warn("Config file not found");
                }
            }

            if draw_button_row(
                ui,
                "##delete_cfg",
                "Delete Config",
                Some("Remove the selected config from disk"),
                "Delete",
                Some(IconKind::Trash),
                false,
                &mut self.delete_hover,
                true,
            ) {
                if storage::delete_named(&selected_name) {
                    refresh_config_options(&mut self.config_selector);
                    notifications.info(format!("Deleted '{selected_name}'"));
                } else {
                    notifications.warn("Nothing to delete");
                }
            }

            if draw_button_row(
                ui,
                "##unload_mod",
                "Unload",
                Some("Detach all hooks and unload overlay cleanly"),
                "Unload",
                Some(IconKind::Close),
                false,
                &mut self.unload_hover,
                false,
            ) {
                notifications.warn("Unloading module...");
                unload_requested = true;
            }
        });
        unload_requested
    }
}
