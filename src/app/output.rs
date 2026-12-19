use super::{MAX_TRANSCRIPT_ENTRIES, PerihelionApp};
use crate::osc::{CHATBOX_MAX_CHARS, CHATBOX_PACE_INTERVAL, split_chatbox_chunks};
use eframe::egui;
use std::borrow::Cow;
use std::time::Instant;

impl PerihelionApp {
    pub(super) fn copy_to_clipboard(&mut self, text: &str) {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        if let Some(clipboard) = &mut self.clipboard
            && clipboard.set_text(text).is_ok()
        {
            return;
        }
        // Retry once with a fresh clipboard handle in case the OS handle went stale.
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(text);
            self.clipboard = Some(clipboard);
        }
    }

    pub(super) fn latest_utterance(&self) -> &str {
        self.recognized_entries
            .back()
            .map(String::as_str)
            .unwrap_or(self.recognized_text.as_str())
    }

    fn rebuild_recognized_text(&mut self) {
        self.recognized_text.clear();
        for (idx, entry) in self.recognized_entries.iter().enumerate() {
            if idx > 0 {
                self.recognized_text.push('\n');
            }
            self.recognized_text.push_str(entry);
        }
    }

    pub(super) fn append_text(&mut self, text: &str) {
        self.append_text_with_osc(text, true);
    }

    pub(super) fn append_text_with_osc(&mut self, text: &str, emit_osc: bool) {
        if self.settings.append_mode {
            if self.recognized_entries.is_empty() && !self.recognized_text.is_empty() {
                self.recognized_entries
                    .push_back(std::mem::take(&mut self.recognized_text));
            }
            self.recognized_entries.push_back(text.to_string());
            let mut trimmed = false;
            while self.recognized_entries.len() > MAX_TRANSCRIPT_ENTRIES {
                self.recognized_entries.pop_front();
                trimmed = true;
            }
            if trimmed {
                self.rebuild_recognized_text();
            } else {
                if !self.recognized_text.is_empty() {
                    self.recognized_text.push('\n');
                }
                self.recognized_text.push_str(text);
            }
        } else {
            self.recognized_entries.clear();
            self.recognized_entries.push_back(text.to_string());
            self.recognized_text = text.to_string();
        }
        if emit_osc && !text.is_empty() {
            self.send_osc_chatbox(text);
        }
        if self.settings.auto_copy {
            self.copy_to_clipboard(text);
            self.status_message = Cow::Borrowed("Copied");
        }
    }

    pub(super) fn clear_text(&mut self) {
        self.recognized_entries.clear();
        self.recognized_text.clear();
        self.status_message = Cow::Borrowed("Cleared");
    }

    pub(super) fn send_osc_message(&self, addr: &str, args: Vec<rosc::OscType>) {
        if let Some(socket) = &self.osc_socket {
            let msg = rosc::OscPacket::Message(rosc::OscMessage {
                addr: addr.to_string(),
                args,
            });
            if let Ok(bytes) = rosc::encoder::encode(&msg) {
                let _ = socket.send(&bytes);
            }
        }
    }

    pub(super) fn send_osc_chatbox(&mut self, text: &str) {
        if !self.settings.osc_chatbox_enabled {
            self.osc_pending_chunks.clear();
            self.osc_next_send_at = None;
            return;
        }
        let chunks = split_chatbox_chunks(text, CHATBOX_MAX_CHARS);
        let mut iter = chunks.into_iter();
        let Some(first) = iter.next() else { return };
        self.osc_pending_chunks.clear();
        self.send_chatbox_chunk(first);
        self.osc_pending_chunks.extend(iter);
        self.osc_next_send_at = if self.osc_pending_chunks.is_empty() {
            None
        } else {
            Some(Instant::now() + CHATBOX_PACE_INTERVAL)
        };
    }

    fn send_chatbox_chunk(&self, chunk: String) {
        self.send_osc_message(
            "/chatbox/input",
            vec![
                rosc::OscType::String(chunk),
                rosc::OscType::Bool(true),
                rosc::OscType::Bool(self.settings.osc_chatbox_sfx),
            ],
        );
    }

    pub(super) fn flush_pending_osc_chunks(&mut self, ctx: &egui::Context) {
        if !self.settings.osc_chatbox_enabled {
            self.osc_pending_chunks.clear();
            self.osc_next_send_at = None;
            return;
        }
        let Some(next_at) = self.osc_next_send_at else {
            return;
        };
        let now = Instant::now();
        if now >= next_at {
            if let Some(chunk) = self.osc_pending_chunks.pop_front() {
                self.send_chatbox_chunk(chunk);
            }
            if self.osc_pending_chunks.is_empty() {
                self.osc_next_send_at = None;
            } else {
                self.osc_next_send_at = Some(now + CHATBOX_PACE_INTERVAL);
                ctx.request_repaint_after(CHATBOX_PACE_INTERVAL);
            }
        } else {
            ctx.request_repaint_after(next_at.duration_since(now));
        }
    }

    pub(super) fn update_osc_typing_state(&mut self) {
        let should_type =
            self.settings.osc_chatbox_enabled && (self.is_speech_active || self.is_processing);
        if should_type != self.osc_typing_sent {
            self.send_osc_typing(should_type);
        }
    }

    pub(super) fn send_osc_typing(&mut self, typing: bool) {
        if typing && !self.settings.osc_chatbox_enabled {
            return;
        }
        self.osc_typing_sent = typing;
        self.send_osc_message("/chatbox/typing", vec![rosc::OscType::Bool(typing)]);
    }
}
