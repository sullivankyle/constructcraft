//! The scale of a view or view template: "Custom…", then the usual scales and the current one
//! when it is not among them. "Custom…" turns the list into a field for any scale (`1:30`, `30`
//! or an imperial label, read by `cc_core::scale::parse`).

use crate::t;
use crate::theme::PALETTE;
use cc_core::MeasurementSystem;
use egui::Ui;
use std::hash::Hash;

/// Pick `scale` (the ratio N of 1:N); true when it changed this frame.
pub fn show(ui: &mut Ui, id_salt: impl Hash + std::fmt::Debug, system: MeasurementSystem, scale: &mut u32) -> bool {
    let id = ui.make_persistent_id(("scale-picker", id_salt));
    let label = |s: u32| cc_core::scale::label(system, s);
    let editing: Option<Editing> = ui.data(|d| d.get_temp(id));
    if let Some(mut edit) = editing {
        let valid = cc_core::scale::parse(&edit.text).is_some();
        let mut field =
            egui::TextEdit::singleline(&mut edit.text).hint_text("1:30").desired_width(ui.available_width());
        if !valid {
            field = field.text_color(PALETTE.danger);
        }
        let r = ui.add(field).on_hover_text(t!("scale-custom-hint"));
        if std::mem::take(&mut edit.focus) {
            r.request_focus();
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), r.id) {
                let all = egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(edit.text.chars().count()),
                );
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), r.id);
            }
            ui.data_mut(|d| d.insert_temp(id, edit));
            return false;
        }
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if escape || r.lost_focus() {
            ui.data_mut(|d| d.remove::<Editing>(id));
            // Enter or a click elsewhere takes the scale; Esc or an unreadable one keeps the old.
            if !escape
                && let Some(n) = cc_core::scale::parse(&edit.text)
                && n != *scale
            {
                *scale = n;
                return true;
            }
            return false;
        }
        ui.data_mut(|d| d.insert_temp(id, edit));
        return false;
    }

    let before = *scale;
    let mut custom = false;
    let standard = cc_core::scale::choices(system);
    let mut options: Vec<u32> = standard.to_vec();
    if !standard.contains(scale) {
        let at = options.partition_point(|s| s < scale);
        options.insert(at, *scale);
    }
    // *Custom…* first, where it is seen without scrolling a long list.
    egui::ComboBox::from_id_salt(id).selected_text(label(*scale)).show_ui(ui, |ui| {
        custom = ui.selectable_label(false, t!("scale-custom")).clicked();
        ui.separator();
        for s in options {
            ui.selectable_value(scale, s, label(s));
        }
    });
    if custom {
        let text = format!("1:{}", *scale);
        ui.data_mut(|d| d.insert_temp(id, Editing { text, focus: true }));
    }
    *scale != before
}

/// A custom scale being typed.
#[derive(Clone, Default)]
struct Editing {
    text: String,
    /// Focus the field (and select its text) on the next frame.
    focus: bool,
}
