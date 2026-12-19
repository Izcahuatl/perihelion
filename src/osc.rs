use eframe::egui;
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub const CHATBOX_MAX_CHARS: usize = 144;
pub const CHATBOX_PACE_INTERVAL: Duration = Duration::from_millis(1500);
const READ_TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscEvent {
    Listening(bool),
    Error(String),
}

/// Splits `text` into chunks of at most `max_chars` Unicode scalar values,
/// preferring word boundaries and falling back to character boundaries for
/// single words longer than `max_chars`.
pub fn split_chatbox_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return Vec::new();
    }
    if trimmed.chars().count() <= max_chars {
        return vec![trimmed.to_string()];
    }

    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;

    for word in trimmed.split_whitespace() {
        let word_len = word.chars().count();
        if word_len > max_chars {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
                current_len = 0;
            }
            let mut slice_start = 0;
            let mut count = 0;
            for (idx, ch) in word.char_indices() {
                if count == max_chars {
                    chunks.push(word[slice_start..idx].to_string());
                    slice_start = idx;
                    count = 0;
                }
                let _ = ch;
                count += 1;
            }
            let tail = &word[slice_start..];
            if !tail.is_empty() {
                current.push_str(tail);
                current_len = tail.chars().count();
            }
            continue;
        }

        let needed = if current.is_empty() {
            word_len
        } else {
            current_len + 1 + word_len
        };
        if needed <= max_chars {
            if !current.is_empty() {
                current.push(' ');
                current_len += 1;
            }
            current.push_str(word);
            current_len += word_len;
        } else {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            current.push_str(word);
            current_len = word_len;
        }
    }

    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn extract_perihelion_value(packet: &rosc::OscPacket, param_path: &str) -> Option<bool> {
    match packet {
        rosc::OscPacket::Message(msg) => {
            if msg.addr == param_path {
                return match &msg.args[..] {
                    [rosc::OscType::Float(v)] => Some(*v > 0.5),
                    [rosc::OscType::Bool(v)] => Some(*v),
                    [rosc::OscType::Int(v)] => Some(*v > 0),
                    _ => None,
                };
            }
            None
        }
        rosc::OscPacket::Bundle(bundle) => {
            let mut latest = None;
            for packet in &bundle.content {
                if let Some(v) = extract_perihelion_value(packet, param_path) {
                    latest = Some(v);
                }
            }
            latest
        }
    }
}

pub(crate) fn run_osc_listener_on(
    addr: &str,
    param_path: &str,
    tx: Sender<OscEvent>,
    ctx: egui::Context,
    running: Arc<AtomicBool>,
) {
    let socket = match UdpSocket::bind(addr) {
        Ok(s) => s,
        Err(e) => {
            let _ = tx.send(OscEvent::Error(format!(
                "OSC listener failed to bind {addr}: {e}"
            )));
            ctx.request_repaint();
            return;
        }
    };
    if let Err(e) = socket.set_read_timeout(Some(READ_TIMEOUT)) {
        let _ = tx.send(OscEvent::Error(format!(
            "OSC listener failed to configure timeout on {addr}: {e}"
        )));
        ctx.request_repaint();
        return;
    }
    let mut buf = [0u8; rosc::decoder::MTU];
    while running.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buf) {
            Ok((size, _)) => {
                if let Ok((_, packet)) = rosc::decoder::decode_udp(&buf[..size])
                    && let Some(on) = extract_perihelion_value(&packet, param_path)
                {
                    if tx.send(OscEvent::Listening(on)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(e) => {
                let _ = tx.send(OscEvent::Error(format!("OSC listener error: {e}")));
                ctx.request_repaint();
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_OSC_PARAM_PATH;
    use rosc::{OscBundle, OscMessage, OscPacket, OscTime, OscType};

    fn perihelion_msg(args: Vec<OscType>) -> OscPacket {
        OscPacket::Message(OscMessage {
            addr: "/avatar/parameters/perihelion".to_string(),
            args,
        })
    }

    fn other_msg(args: Vec<OscType>) -> OscPacket {
        OscPacket::Message(OscMessage {
            addr: "/avatar/parameters/other".to_string(),
            args,
        })
    }

    #[test]
    fn extract_handles_supported_types_and_ignores_unknown_args() {
        let p = DEFAULT_OSC_PARAM_PATH;
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::Bool(true)]), p),
            Some(true)
        );
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::Bool(false)]), p),
            Some(false)
        );
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::Float(0.8)]), p),
            Some(true)
        );
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::Float(0.5)]), p),
            Some(false)
        );
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::Int(1)]), p),
            Some(true)
        );
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::Int(0)]), p),
            Some(false)
        );
        assert_eq!(
            extract_perihelion_value(&perihelion_msg(vec![OscType::String("true".into())]), p),
            None
        );
        assert_eq!(extract_perihelion_value(&perihelion_msg(vec![]), p), None);
        assert_eq!(
            extract_perihelion_value(
                &perihelion_msg(vec![OscType::Bool(true), OscType::Bool(false)]),
                p
            ),
            None
        );
        assert_eq!(
            extract_perihelion_value(&other_msg(vec![OscType::Bool(true)]), p),
            None
        );
        assert_eq!(
            extract_perihelion_value(
                &other_msg(vec![OscType::Bool(true)]),
                "/avatar/parameters/other"
            ),
            Some(true)
        );
    }

    #[test]
    fn extract_bundle_returns_latest_valid_match() {
        let p = DEFAULT_OSC_PARAM_PATH;
        let bundle = OscPacket::Bundle(OscBundle {
            timetag: OscTime::from((0, 0)),
            content: vec![
                perihelion_msg(vec![OscType::Bool(false)]),
                other_msg(vec![OscType::Bool(false)]),
                perihelion_msg(vec![OscType::Bool(true)]),
                perihelion_msg(vec![OscType::String("ignored".into())]),
            ],
        });
        assert_eq!(extract_perihelion_value(&bundle, p), Some(true));

        let nested = OscPacket::Bundle(OscBundle {
            timetag: OscTime::from((0, 0)),
            content: vec![
                bundle,
                OscPacket::Bundle(OscBundle {
                    timetag: OscTime::from((0, 0)),
                    content: vec![perihelion_msg(vec![OscType::Int(0)])],
                }),
            ],
        });
        assert_eq!(extract_perihelion_value(&nested, p), Some(false));
    }

    #[test]
    fn split_chatbox_chunks_respects_word_boundaries_and_unicode() {
        assert!(split_chatbox_chunks("   ", 144).is_empty());
        assert_eq!(
            split_chatbox_chunks("hello world", 144),
            vec!["hello world"]
        );

        let words = "alpha beta gamma delta epsilon";
        let chunks = split_chatbox_chunks(words, 11);
        assert_eq!(chunks, vec!["alpha beta", "gamma delta", "epsilon"]);
        assert!(chunks.iter().all(|c| c.chars().count() <= 11));

        let emoji_phrase = "🌞".repeat(146);
        let emoji_chunks = split_chatbox_chunks(&emoji_phrase, CHATBOX_MAX_CHARS);
        assert_eq!(emoji_chunks.len(), 2);
        assert_eq!(emoji_chunks[0], "🌞".repeat(144));
        assert_eq!(emoji_chunks[1], "🌞".repeat(2));

        let mixed = format!("prefix {} suffix", "a".repeat(20));
        let mixed_chunks = split_chatbox_chunks(&mixed, 10);
        assert_eq!(
            mixed_chunks,
            vec!["prefix", "aaaaaaaaaa", "aaaaaaaaaa", "suffix"]
        );
    }

    #[test]
    fn listener_reports_bind_errors_and_rebinds_cleanly_after_stop() {
        let occupied = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = occupied.local_addr().unwrap().to_string();

        let (tx, rx) = std::sync::mpsc::channel();
        let running = Arc::new(AtomicBool::new(true));
        run_osc_listener_on(
            &addr,
            DEFAULT_OSC_PARAM_PATH,
            tx,
            egui::Context::default(),
            running,
        );
        assert!(matches!(
            rx.try_recv().unwrap(),
            OscEvent::Error(msg) if msg.contains("failed to bind")
        ));

        drop(occupied);

        for _ in 0..2 {
            let (tx, rx) = std::sync::mpsc::channel();
            let running = Arc::new(AtomicBool::new(true));
            let running_clone = running.clone();
            let addr_clone = addr.clone();
            let handle = std::thread::spawn(move || {
                run_osc_listener_on(
                    &addr_clone,
                    DEFAULT_OSC_PARAM_PATH,
                    tx,
                    egui::Context::default(),
                    running_clone,
                );
            });
            std::thread::sleep(Duration::from_millis(20));
            running.store(false, Ordering::Relaxed);
            handle.join().unwrap();
            assert!(
                rx.try_recv().is_err(),
                "expected clean stop without bind error"
            );
        }
    }
}
