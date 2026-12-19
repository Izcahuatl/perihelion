mod debug;
mod main;
mod manage;
mod settings;

use super::{ModelStatus, PerihelionApp, View};
use crate::config::{ListeningMode, Settings};
use crate::model::ModelVariant;
use eframe::egui;
use std::borrow::Cow;
use std::path::PathBuf;

const TITLE_BAR_BG: egui::Color32 = egui::Color32::from_rgb(20, 20, 20);
const RIBBON_BG: egui::Color32 = egui::Color32::from_rgb(32, 32, 34);
const RIBBON_BORDER: egui::Color32 = egui::Color32::from_rgb(52, 52, 56);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(112, 202, 158);
const CAPTION_COLOR: egui::Color32 = egui::Color32::from_rgb(130, 134, 142);

fn ribbon_divider(ui: &mut egui::Ui) {
    let height = 38.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, height), egui::Sense::hover());
    ui.painter().line_segment(
        [
            egui::pos2(rect.center().x, rect.top() + 2.0),
            egui::pos2(rect.center().x, rect.bottom() - 2.0),
        ],
        egui::Stroke::new(1.0, RIBBON_BORDER),
    );
}

fn ribbon_group(ui: &mut egui::Ui, caption: &str, content: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(0.0, 42.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
            ui.horizontal(|ui| {
                ui.set_min_height(26.0);
                content(ui);
            });
            ui.label(egui::RichText::new(caption).size(9.5).color(CAPTION_COLOR));
        },
    );
}

fn ribbon_chip(ui: &mut egui::Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let (fill, text_color, stroke) = if !enabled {
        (
            egui::Color32::from_rgb(38, 38, 41),
            egui::Color32::from_rgb(100, 102, 108),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 48, 52)),
        )
    } else if active {
        (
            egui::Color32::from_rgb(40, 72, 60),
            ACCENT,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(66, 122, 96)),
        )
    } else {
        (
            egui::Color32::from_rgb(42, 43, 47),
            egui::Color32::from_rgb(190, 193, 199),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(58, 60, 65)),
        )
    };
    let btn = egui::Button::new(egui::RichText::new(label).size(11.5).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .rounding(4.0)
        .min_size(egui::vec2(0.0, 24.0));
    ui.add_enabled(enabled, btn)
}

fn model_short_label(variant: ModelVariant) -> &'static str {
    match variant {
        ModelVariant::Small => "0.6B",
        ModelVariant::Large => "1.7B",
    }
}

impl PerihelionApp {
    fn reset_config(&mut self, ctx: &egui::Context) {
        self.confirm_reset_config = false;
        self.settings = Settings::default();
        self.selected_device = 0;
        self.preferred_model = None;
        self.rebind_osc_send_socket();
        self.restart_osc_listener(ctx);
        self.apply_window_level(ctx);
        self.save_config();
        self.status_message = Cow::Borrowed("Config reset");
    }

    fn toggle_osc_chatbox(&mut self) {
        self.settings.osc_chatbox_enabled = !self.settings.osc_chatbox_enabled;
        if !self.settings.osc_chatbox_enabled {
            self.osc_pending_chunks.clear();
            self.osc_next_send_at = None;
            self.send_osc_typing(false);
        }
        self.save_config();
    }

    fn render_ribbon(&mut self, ctx: &egui::Context) {
        let lang = self.settings.language;
        egui::TopBottomPanel::top("ribbon")
            .exact_height(56.0)
            .frame(
                egui::Frame::none()
                    .fill(RIBBON_BG)
                    .inner_margin(egui::Margin::symmetric(12.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);

                ui.horizontal_centered(|ui| match self.view {
                    View::Main => self.render_main_ribbon(ui, ctx, lang),
                    View::Manage => self.render_manage_ribbon(ui, lang),
                    View::Settings => self.render_settings_ribbon(ui, ctx, lang),
                    View::Debug => self.render_debug_ribbon(ui, ctx, lang),
                });

                // Subtle 1px bottom hairline separating the ribbon band from the body.
                let rect = ui.max_rect().expand2(egui::vec2(12.0, 6.0));
                ui.painter().line_segment(
                    [rect.left_bottom(), rect.right_bottom()],
                    egui::Stroke::new(1.0, RIBBON_BORDER),
                );
            });
    }

    fn render_main_ribbon(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        lang: crate::config::Language,
    ) {
        let finishing = !self.is_listening && self.transcription_rx.is_some();

        ribbon_group(ui, lang.tr("Capture"), |ui| {
            if self.engine.is_none() {
                let btn = egui::Button::new(
                    egui::RichText::new(lang.tr("Manage Models"))
                        .size(12.0)
                        .strong(),
                )
                .fill(egui::Color32::from_rgb(56, 72, 88))
                .rounding(4.0)
                .min_size(egui::vec2(104.0, 26.0));
                if ui.add(btn).clicked() {
                    self.set_view(View::Manage);
                }
            } else {
                let manual = self.settings.listening_mode == ListeningMode::ToggleButton;
                let (label, fill) = if manual {
                    if self.is_listening {
                        ("Stop listening", egui::Color32::from_rgb(42, 80, 64))
                    } else {
                        ("Start listening", egui::Color32::from_rgb(58, 78, 96))
                    }
                } else {
                    match self.settings.listening_mode {
                        ListeningMode::AlwaysOn => {
                            ("Always On", egui::Color32::from_rgb(46, 56, 52))
                        }
                        _ => ("OSC (VRChat)", egui::Color32::from_rgb(48, 54, 64)),
                    }
                };
                let btn =
                    egui::Button::new(egui::RichText::new(lang.tr(label)).size(12.0).strong())
                        .fill(fill)
                        .rounding(4.0)
                        .min_size(egui::vec2(104.0, 26.0));
                if ui.add_enabled(manual && !finishing, btn).clicked() {
                    self.set_listening(!self.is_listening, ctx);
                }
            }

            let pill_text = self
                .active_model
                .map(model_short_label)
                .unwrap_or(lang.tr("No model"));
            let pill_color = if self.active_model.is_some() {
                ACCENT
            } else {
                egui::Color32::from_rgb(150, 153, 160)
            };
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(42, 43, 47))
                .stroke(egui::Stroke::new(1.0, RIBBON_BORDER))
                .rounding(4.0)
                .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(pill_text).size(11.0).color(pill_color));
                });
        });

        ribbon_divider(ui);

        ribbon_group(ui, "VRChat OSC", |ui| {
            if ribbon_chip(ui, "OSC", self.settings.osc_chatbox_enabled, true)
                .on_hover_text(lang.tr("Send to VRChat Chatbox"))
                .clicked()
            {
                self.toggle_osc_chatbox();
            }
            if ribbon_chip(
                ui,
                "SFX",
                self.settings.osc_chatbox_sfx && self.settings.osc_chatbox_enabled,
                self.settings.osc_chatbox_enabled,
            )
            .on_hover_text(lang.tr("Play Chatbox SFX"))
            .clicked()
            {
                self.settings.osc_chatbox_sfx = !self.settings.osc_chatbox_sfx;
                self.save_config();
            }
        });

        ribbon_divider(ui);

        ribbon_group(ui, lang.tr("Transcript"), |ui| {
            let has_text = !self.recognized_text.is_empty();
            let copy_btn = egui::Button::new(egui::RichText::new(lang.tr("Copy")).size(11.5))
                .rounding(4.0)
                .min_size(egui::vec2(46.0, 24.0));
            if ui.add_enabled(has_text, copy_btn).clicked() {
                let latest = self.latest_utterance().to_string();
                self.copy_to_clipboard(&latest);
                self.status_message = Cow::Borrowed("Copied");
            }
            if self.recognized_entries.len() > 1 {
                let copy_all_btn =
                    egui::Button::new(egui::RichText::new(lang.tr("Copy All")).size(11.5))
                        .rounding(4.0)
                        .min_size(egui::vec2(58.0, 24.0));
                if ui.add_enabled(has_text, copy_all_btn).clicked() {
                    let all = self.recognized_text.clone();
                    self.copy_to_clipboard(&all);
                    self.status_message = Cow::Borrowed("Copied");
                }
            }
            let clear_btn = egui::Button::new(egui::RichText::new(lang.tr("Clear")).size(11.5))
                .rounding(4.0)
                .min_size(egui::vec2(46.0, 24.0));
            if ui.add_enabled(has_text, clear_btn).clicked() {
                self.clear_text();
            }
        });
    }

    fn render_manage_ribbon(&mut self, ui: &mut egui::Ui, lang: crate::config::Language) {
        ribbon_group(ui, lang.tr("Active Model"), |ui| {
            let (label, color) = if let Some(variant) = self.active_model {
                if self.engine.is_some() {
                    (
                        format!("{} - {}", variant.label(), lang.tr("Running")),
                        ACCENT,
                    )
                } else {
                    (
                        variant.label().to_string(),
                        egui::Color32::from_rgb(190, 193, 199),
                    )
                }
            } else {
                (
                    lang.tr("No model loaded").to_string(),
                    egui::Color32::from_rgb(155, 158, 164),
                )
            };
            let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, color);
            ui.label(egui::RichText::new(label).size(12.0).color(color));
        });

        ribbon_divider(ui);

        let downloading_info = self.downloading_variant.and_then(|v| {
            if let ModelStatus::Downloading {
                file_index,
                file_count,
                overall_bytes,
                overall_total,
                ..
            } = self.model_status(v)
            {
                let pct = if *overall_total > 0 {
                    ((*overall_bytes as f32 / *overall_total as f32) * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                Some((v, *file_index, *file_count, pct))
            } else {
                None
            }
        });

        ribbon_group(ui, lang.tr("Download"), |ui| {
            if let Some((variant, idx, count, pct)) = downloading_info {
                ui.add_sized([12.0, 12.0], egui::Spinner::new());
                let summary = if idx > 0 {
                    format!("{} {idx}/{count} ({pct:.0}%)", model_short_label(variant))
                } else {
                    lang.tr("Downloading...").to_string()
                };
                ui.label(egui::RichText::new(summary).size(11.5));
                ui.add_space(4.0);
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(lang.tr("Cancel")).size(11.5))
                            .rounding(4.0)
                            .min_size(egui::vec2(54.0, 24.0)),
                    )
                    .clicked()
                {
                    self.cancel_download();
                }
            } else {
                let state_text = |v: ModelVariant| match self.model_status(v) {
                    ModelStatus::Ready => lang.tr("Downloaded"),
                    ModelStatus::Downloading { .. } => lang.tr("Downloading..."),
                    ModelStatus::Initializing => lang.tr("Starting..."),
                    ModelStatus::Error(_) => lang.tr("Error"),
                    ModelStatus::NotDownloaded => lang.tr("Not downloaded"),
                };
                ui.label(
                    egui::RichText::new(format!(
                        "0.6B: {}  |  1.7B: {}",
                        state_text(ModelVariant::Small),
                        state_text(ModelVariant::Large)
                    ))
                    .size(11.5)
                    .color(egui::Color32::from_rgb(175, 178, 184)),
                );
            }
        });
    }

    fn render_settings_ribbon(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        lang: crate::config::Language,
    ) {
        ribbon_group(ui, lang.tr("Quick Toggles"), |ui| {
            if ribbon_chip(ui, lang.tr("Auto-Copy"), self.settings.auto_copy, true)
                .on_hover_text(lang.tr("Auto-copy to clipboard"))
                .clicked()
            {
                self.settings.auto_copy = !self.settings.auto_copy;
                self.save_config();
            }
            if ribbon_chip(ui, lang.tr("Append"), self.settings.append_mode, true)
                .on_hover_text(lang.tr("Append transcriptions"))
                .clicked()
            {
                self.settings.append_mode = !self.settings.append_mode;
                self.save_config();
            }
            if ribbon_chip(ui, "OSC", self.settings.osc_chatbox_enabled, true)
                .on_hover_text(lang.tr("Send to VRChat Chatbox"))
                .clicked()
            {
                self.toggle_osc_chatbox();
            }
            if ribbon_chip(
                ui,
                "SFX",
                self.settings.osc_chatbox_sfx && self.settings.osc_chatbox_enabled,
                self.settings.osc_chatbox_enabled,
            )
            .on_hover_text(lang.tr("Play Chatbox SFX"))
            .clicked()
            {
                self.settings.osc_chatbox_sfx = !self.settings.osc_chatbox_sfx;
                self.save_config();
            }
        });

        ribbon_divider(ui);

        ribbon_group(ui, lang.tr("Config"), |ui| {
            let label = if self.confirm_reset_config {
                lang.tr("Confirm Reset?")
            } else {
                lang.tr("Reset Config")
            };
            let btn = egui::Button::new(
                egui::RichText::new(label)
                    .size(11.5)
                    .color(egui::Color32::from_rgb(235, 110, 110)),
            )
            .fill(if self.confirm_reset_config {
                egui::Color32::from_rgb(80, 36, 36)
            } else {
                egui::Color32::from_rgb(46, 38, 38)
            })
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(110, 56, 56)))
            .rounding(4.0)
            .min_size(egui::vec2(88.0, 24.0));
            if ui.add(btn).clicked() {
                if self.confirm_reset_config {
                    self.reset_config(ctx);
                } else {
                    self.confirm_reset_config = true;
                }
            }
        });
    }

    fn render_debug_ribbon(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        lang: crate::config::Language,
    ) {
        let busy = self.debug_rx.is_some();
        ribbon_group(ui, lang.tr("WAV Test"), |ui| {
            let run_label = if busy {
                lang.tr("Running...")
            } else {
                lang.tr("Run")
            };
            let run_btn = egui::Button::new(egui::RichText::new(run_label).size(12.0).strong())
                .fill(egui::Color32::from_rgb(56, 76, 94))
                .rounding(4.0)
                .min_size(egui::vec2(64.0, 24.0));
            if ui.add_enabled(!busy, run_btn).clicked() {
                let path = PathBuf::from(&self.test_file_path);
                self.start_debug_transcription(path, ctx);
            }
            if busy {
                ui.add_sized([12.0, 12.0], egui::Spinner::new());
            }
            let clear_btn = egui::Button::new(egui::RichText::new(lang.tr("Clear")).size(11.5))
                .rounding(4.0)
                .min_size(egui::vec2(52.0, 24.0));
            if ui
                .add_enabled(!self.recognized_text.is_empty(), clear_btn)
                .clicked()
            {
                self.clear_text();
            }
        });

        ribbon_divider(ui);

        ribbon_group(ui, lang.tr("Active Model"), |ui| {
            let (text, color) = match self.active_model {
                Some(v) if self.engine.is_some() => (v.label(), ACCENT),
                _ => (
                    lang.tr("No model loaded"),
                    egui::Color32::from_rgb(155, 158, 164),
                ),
            };
            ui.label(egui::RichText::new(text).size(11.5).color(color));
        });
    }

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

        // Top Title + Connected Tab Strip
        egui::TopBottomPanel::top("navbar")
            .exact_height(34.0)
            .frame(
                egui::Frame::none()
                    .fill(TITLE_BAR_BG)
                    .inner_margin(egui::Margin {
                        left: 12.0,
                        right: 10.0,
                        top: 6.0,
                        bottom: 0.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
                let title_bar_rect = ui.max_rect();
                let title_bar_response = ui.interact(
                    title_bar_rect,
                    ui.id().with("title_bar"),
                    egui::Sense::click_and_drag(),
                );
                if title_bar_response.is_pointer_button_down_on() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::BOTTOM), |ui| {
                        ui.add_space(2.0);
                        // Title vertically centered against tabs.
                        ui.allocate_ui_with_layout(
                            egui::vec2(0.0, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    egui::RichText::new("Perihelion")
                                        .font(egui::FontId::proportional(15.0))
                                        .strong()
                                        .color(egui::Color32::from_rgb(225, 227, 232)),
                                );
                            },
                        );

                        ui.add_space(12.0);
                        ui.spacing_mut().item_spacing.x = 2.0;

                        let tab_rounding = egui::Rounding {
                            nw: 5.0,
                            ne: 5.0,
                            sw: 0.0,
                            se: 0.0,
                        };
                        let mut sel = |ui: &mut egui::Ui, label: &str, view: View| {
                            let active = self.view == view;
                            let bg_color = if active {
                                RIBBON_BG
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            let text_color = if active {
                                egui::Color32::WHITE
                            } else {
                                egui::Color32::from_rgb(150, 153, 160)
                            };
                            let btn = egui::Button::new(
                                egui::RichText::new(label).size(12.5).color(text_color),
                            )
                            .fill(bg_color)
                            .stroke(egui::Stroke::NONE)
                            .rounding(tab_rounding)
                            .min_size(egui::vec2(0.0, 26.0));
                            let resp = ui.add(btn);
                            if active {
                                let top = resp.rect;
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_max(
                                        egui::pos2(top.left() + 6.0, top.top()),
                                        egui::pos2(top.right() - 6.0, top.top() + 2.0),
                                    ),
                                    1.0,
                                    ACCENT,
                                );
                            }
                            if resp.clicked() {
                                self.set_view(view);
                            }
                        };

                        sel(ui, lang.tr("Main"), View::Main);
                        sel(ui, lang.tr("Manage"), View::Manage);
                        sel(ui, lang.tr("Settings"), View::Settings);
                        sel(ui, lang.tr("Debug"), View::Debug);
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().button_padding = egui::vec2(7.0, 3.0);
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let close_btn = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("X")
                                        .size(12.5)
                                        .color(egui::Color32::from_rgb(190, 193, 199)),
                                )
                                .frame(false),
                            )
                            .on_hover_text(lang.tr("Close"));
                        if close_btn.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let min_btn = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("_")
                                        .size(12.5)
                                        .color(egui::Color32::from_rgb(190, 193, 199)),
                                )
                                .frame(false),
                            )
                            .on_hover_text(lang.tr("Minimize"));
                        if min_btn.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        let pin_active = self.settings.always_on_top;
                        let pin_btn = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(lang.tr("Pin")).size(11.0).color(
                                        if pin_active {
                                            ACCENT
                                        } else {
                                            egui::Color32::from_rgb(150, 153, 160)
                                        },
                                    ),
                                )
                                .fill(if pin_active {
                                    egui::Color32::from_rgb(40, 68, 56)
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .stroke(egui::Stroke::NONE)
                                .rounding(4.0),
                            )
                            .on_hover_text(lang.tr("Always on Top"));
                        if pin_btn.clicked() {
                            self.settings.always_on_top = !self.settings.always_on_top;
                            self.apply_window_level(ctx);
                            self.save_config();
                        }
                    });
                });
            });

        // Contextual Ribbon Band directly below the connected tab strip.
        self.render_ribbon(ctx);

        let frame = egui::Frame::central_panel(&ctx.style())
            .inner_margin(egui::Margin::symmetric(16.0, 12.0));

        egui::CentralPanel::default()
            .frame(frame)
            .show(ctx, |ui| match self.view {
                View::Main => self.show_main(ui, ctx),
                View::Manage => self.show_manage(ui, ctx),
                View::Settings => self.show_settings(ui, ctx),
                View::Debug => self.show_debug(ui, ctx),
            });
    }
}
