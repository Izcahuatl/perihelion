use crate::app::PerihelionApp;
use eframe::egui;
use std::borrow::Cow;
use std::path::Path;

impl PerihelionApp {
    pub(super) fn show_debug(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language;
        let avail = ui.available_width();
        ui.heading(egui::RichText::new(lang.tr("Debug")).size(22.0).strong());
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.add_sized(
                [avail * 0.7, 24.0],
                egui::TextEdit::singleline(&mut self.test_file_path)
                    .hint_text(lang.tr("Path to .wav file")),
            );
            if ui.button(lang.tr("Run")).clicked() {
                if let Some(engine) = &self.engine {
                    let path = Path::new(&self.test_file_path);
                    match engine.transcribe_file(path) {
                        Ok(text) => self.append_text(&text),
                        Err(e) => {
                            self.status_message = Cow::Owned(format!("Error: {}", e));
                        }
                    }
                } else {
                    self.status_message = Cow::Borrowed("Model not ready");
                }
            }
        });
    }
}
