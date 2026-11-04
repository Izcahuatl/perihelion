use super::PerihelionApp;
use std::borrow::Cow;

impl PerihelionApp {
    pub(super) fn copy_to_clipboard(&self, text: &str) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(text);
        }
    }

    pub(super) fn append_text(&mut self, text: &str) {
        if self.settings.append_mode {
            if !self.recognized_text.is_empty() {
                self.recognized_text.push('\n');
            }
            self.recognized_text.push_str(text);
        } else {
            self.recognized_text = text.to_string();
        }
        if !text.is_empty() {
            self.send_osc_chatbox(text);
        }
        if self.settings.auto_copy {
            self.copy_to_clipboard(&self.recognized_text);
            self.status_message = Cow::Borrowed("Copied");
        }
    }

    pub(super) fn clear_text(&mut self) {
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

    pub(super) fn send_osc_chatbox(&self, text: &str) {
        let msg = match text.char_indices().nth(140) {
            Some((idx, _)) => text[..idx].to_string(),
            None => text.to_string(),
        };
        self.send_osc_message(
            "/chatbox/input",
            vec![rosc::OscType::String(msg), rosc::OscType::Bool(true)],
        );
    }

    pub(super) fn send_osc_typing(&self, typing: bool) {
        self.send_osc_message("/chatbox/typing", vec![rosc::OscType::Bool(typing)]);
    }
}
