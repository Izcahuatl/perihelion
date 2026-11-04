use crate::engine::AsrEngine;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum DownloadEvent {
    Checking(String),
    Progress {
        file: Arc<str>,
        bytes: u64,
        total: u64,
    },
    FileDone(String),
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
    Processing,
    Stopped,
    FinalResult(String),
    Error(String),
}
