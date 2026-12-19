use crate::app::PerihelionApp;
use eframe::egui;

impl PerihelionApp {
    pub(super) fn show_debug(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.settings.language;
        let muted = egui::Color32::from_rgb(155, 158, 164);

        egui::Frame::group(&ctx.style())
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(lang.tr("Path to .wav file"))
                        .size(12.0)
                        .color(muted),
                );
                ui.add_space(4.0);
                ui.add_sized(
                    [ui.available_width(), 26.0],
                    egui::TextEdit::singleline(&mut self.test_file_path)
                        .hint_text(lang.tr("Path to .wav file")),
                );
            });

        ui.add_space(10.0);
        let preview_height = (ui.available_height() - 36.0).max(80.0);
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(23, 24, 27))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 51, 55)))
            .rounding(8.0)
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_height(preview_height);
                ui.set_max_height(preview_height);
                if self.recognized_text.is_empty() {
                    ui.add_space((preview_height * 0.5 - 10.0).max(0.0));
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(lang.tr("No transcript yet"))
                                .size(13.0)
                                .color(muted),
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("debug_transcript")
                        .max_height(preview_height)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.recognized_text).size(14.5),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        });
                }
            });
    }
}
