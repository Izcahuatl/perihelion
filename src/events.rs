use crate::engine::AsrEngine;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum DownloadEvent {
    Checking {
        label: String,
        file_index: usize,
        file_count: usize,
        overall_bytes: u64,
        overall_total: u64,
    },
    Progress {
        file: Arc<str>,
        file_index: usize,
        file_count: usize,
        bytes: u64,
        total: u64,
        overall_bytes: u64,
        overall_total: u64,
        bytes_per_sec: f64,
    },
    FileDone(String),
    Cancelled,
    Error(String),
    AllDone,
}

pub enum InitEvent {
    Success(Arc<AsrEngine>),
    Error(String),
}

#[derive(Debug, Clone)]
pub enum TranscriptionEvent {
    Started(String),
    InputLevel(f32),
    SpeechActivity(bool),
    Processing,
    Stopped,
    FinalResult(String),
    Warning(String),
    Error(String),
}
