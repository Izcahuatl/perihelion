mod debug;
mod main;
mod manage;
mod settings;

use super::{ModelStatus, PerihelionApp, View};
use eframe::egui;

impl PerihelionApp {
    pub(super) fn render(&mut self, ctx: &egui::Context) {
        let lang = self.settings.language;
        let active_initializing = self
            .active_model
            .is_some_and(|v| *self.model_status(v) == ModelStatus::Initializing);
        if active_initializing {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::central_panel(&ctx.style()).inner_margin(egui::Margin::same(20.0)),
                )
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() / 2.0 - 40.0);
                        ui.add_sized([40.0, 40.0], egui::Spinner::new());
                        ui.add_space(20.0);
                        ui.heading(
                            egui::RichText::new(lang.tr("Hang on, the model's starting!"))
                                .size(24.0),
                        );
                    });
                });
            return;
        }

        egui::TopBottomPanel::top("navbar")
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(18, 18, 18))
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                let title_bar_rect = ui.max_rect();
                let title_bar_response = ui.interact(
                    title_bar_rect,
                    ui.id().with("title_bar"),
                    egui::Sense::click_and_drag(),
                );
                if title_bar_response.is_pointer_button_down_on() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Perihelion")
                            .font(egui::FontId::proportional(18.0))
                            .strong()
                            .color(egui::Color32::from_rgb(220, 220, 220)),
                    );

                    ui.add_space(24.0);

                    let mut sel = |ui: &mut egui::Ui, label: &str, view: View| {
                        let active = self.view == view;
                        let bg_color = if active {
                            egui::Color32::from_rgb(80, 80, 80)
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        let text_color = if active {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::GRAY
                        };

                        let btn = egui::Button::new(
                            egui::RichText::new(label).size(14.0).color(text_color),
                        )
                        .fill(bg_color)
                        .rounding(4.0)
                        .frame(true);

                        if ui.add(btn).clicked() {
                            self.view = view;
                        }
                    };

                    sel(ui, lang.tr("Main"), View::Main);
                    ui.add_space(8.0);
                    sel(ui, lang.tr("Manage"), View::Manage);
                    ui.add_space(8.0);
                    sel(ui, lang.tr("Settings"), View::Settings);
                    ui.add_space(8.0);
                    sel(ui, lang.tr("Debug"), View::Debug);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_btn = ui.add(
                            egui::Button::new(egui::RichText::new("X").size(16.0)).frame(false),
                        );
                        if close_btn.is_pointer_button_down_on() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            });

        let frame = egui::Frame::central_panel(&ctx.style()).inner_margin(egui::Margin::same(20.0));

        egui::CentralPanel::default()
            .frame(frame)
            .show(ctx, |ui| match self.view {
                View::Main => self.show_main(ui, ctx),
                View::Manage => self.show_manage(ui, ctx),
                View::Settings => self.show_settings(ui, ctx),
                View::Debug => self.show_debug(ui),
            });
    }
}
