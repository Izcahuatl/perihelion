use crate::app::PerihelionApp;
use crate::config::Language;
use eframe::egui;

impl PerihelionApp {
    pub(super) fn show_main(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        let lang = self.settings.language;
        let muted = egui::Color32::from_rgb(155, 158, 164);
        let accent = egui::Color32::from_rgb(112, 202, 158);
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);

        let processing = self.status_message == "Transcribing...";
        let finishing = !self.is_listening && self.transcription_rx.is_some();
        let (state, state_color) = if self.capture_failed {
            ("Input error", egui::Color32::from_rgb(239, 170, 115))
        } else if processing {
            ("Transcribing...", egui::Color32::from_rgb(142, 182, 241))
        } else if finishing {
            ("Finishing...", egui::Color32::from_rgb(142, 182, 241))
        } else if self.is_listening {
            ("Listening", accent)
        } else if self.engine.is_some() {
            ("Ready", muted)
        } else {
            ("No model loaded", muted)
        };

        egui::Frame::none()
            .fill(egui::Color32::from_rgb(30, 32, 35))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(52, 54, 58)))
            .rounding(8.0)
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.0, state_color);
                    ui.add(
                        egui::Label::new(egui::RichText::new(lang.tr(state)).size(15.0).strong())
                            .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let input_name = self
                            .active_input
                            .as_deref()
                            .or_else(|| {
                                self.available_devices
                                    .get(self.selected_device)
                                    .map(|d| d.label.as_str())
                            })
                            .unwrap_or(lang.tr("Unknown"));
                        let max_name = (ui.available_width() - 8.0).max(80.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(max_name, 16.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(input_name).size(11.5).color(muted),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(input_name);
                            },
                        );
                    });
                });
                ui.add_space(4.0);
                let to_meter_x = |amp: f32| -> f32 {
                    let db = 20.0 * amp.max(0.000001).log10();
                    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
                };
                let level = if self.is_listening {
                    to_meter_x(self.input_level)
                } else {
                    0.0
                };
                let (meter, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 8.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(meter, 3.0, egui::Color32::from_rgb(51, 55, 59));
                if level > 0.0 {
                    let filled = egui::Rect::from_min_size(
                        meter.min,
                        egui::vec2(meter.width() * level, meter.height()),
                    );
                    let color = if self.input_level > 0.8 {
                        egui::Color32::from_rgb(239, 170, 115)
                    } else {
                        accent
                    };
                    ui.painter().rect_filled(filled, 3.0, color);
                }
                let threshold_x =
                    meter.left() + meter.width() * to_meter_x(self.settings.vad_threshold);
                ui.painter().line_segment(
                    [
                        egui::pos2(threshold_x, meter.top() - 1.0),
                        egui::pos2(threshold_x, meter.bottom() + 1.0),
                    ],
                    egui::Stroke::new(2.0, egui::Color32::from_rgb(245, 220, 130)),
                );
            });

        let transcript_height = (ui.available_height() - 60.0).max(80.0);
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(23, 24, 27))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 51, 55)))
            .rounding(8.0)
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_height(transcript_height);
                ui.set_max_height(transcript_height);
                if self.recognized_text.is_empty() {
                    ui.add_space((transcript_height * 0.5 - 12.0).max(0.0));
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(lang.tr("No transcript yet"))
                                .size(14.0)
                                .color(muted),
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("main_transcript")
                        .max_height(transcript_height)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.recognized_text).size(16.0),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        });
                }
            });

        ui.horizontal(|ui| {
            let show_status = !matches!(
                self.status_message.as_ref(),
                "Ready" | "No model loaded" | "Listening..." | "Transcribing..."
            );
            let status = if show_status {
                lang.tr(self.status_message.as_ref())
            } else {
                ""
            };
            let status_width = (ui.available_width() - 110.0).max(100.0);
            ui.allocate_ui_with_layout(
                egui::vec2(status_width, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(status_width);
                    ui.add(
                        egui::Label::new(egui::RichText::new(status).size(12.0).color(muted))
                            .truncate(),
                    )
                    .on_hover_text(status);
                },
            );
            ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
            let previous = self.settings.language;
            egui::ComboBox::from_id_salt("lang_toggle")
                .width(96.0)
                .selected_text(self.settings.language.display_name())
                .show_ui(ui, |ui| {
                    for language in [Language::English, Language::Japanese, Language::Chinese] {
                        ui.selectable_value(
                            &mut self.settings.language,
                            language,
                            language.display_name(),
                        );
                    }
                });
            if self.settings.language != previous {
                self.save_config();
            }
        });
    }
}
