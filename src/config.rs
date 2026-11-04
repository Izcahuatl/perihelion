#![allow(clippy::question_mark)]

use crate::model::ModelVariant;
use nanoserde::{DeJson, SerJson};
use std::path::PathBuf;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, DeJson, SerJson, Default)]
pub enum Language {
    #[default]
    English,
    Japanese,
}

impl Language {
    pub fn tr<'a>(&self, key: &'a str) -> &'a str {
        if *self == Language::English {
            return key;
        }
        match key {
            "Main" => "メイン",
            "Manual" => "手動",
            "Listening" => "リスニング中",
            "Start listening" => "録音を開始",
            "Stop listening" => "録音を停止",
            "Finishing..." => "完了処理中...",
            "Input error" => "入力エラー",
            "Transcript" => "文字起こし",
            "No transcript yet" => "文字起こしはまだありません",
            "Manage" => "管理",
            "Settings" => "設定",
            "Debug" => "デバッグ",
            "Mode:" => "モード:",
            "Model:" => "モデル:",
            "ready" => "準備完了",
            "initializing" => "初期化中",
            "error" => "エラー",
            "none" => "なし",
            "On" => "オン",
            "Off" => "オフ",
            "Output" => "出力",
            "Copy" => "コピー",
            "Clear" => "クリア",
            "Copied" => "コピーしました",
            "Cleared" => "クリアしました",
            "Listening..." => "リスニング中...",
            "Ready" => "準備完了",
            "No model loaded" => "モデルが読み込まれていません",
            "Engine not ready" => "エンジンが準備されていません",
            "Always On" => "常にオン",
            "Manage Models" => "モデルの管理",
            "Download" => "ダウンロード",
            "Verify / Repair" => "検証 / 修復",
            "Retry / Repair" => "再試行 / 修復",
            "Load remembered model at startup" => "起動時に記憶したモデルを読み込む",
            "Remembered model:" => "記憶したモデル:",
            "One term per line / 32 terms / 256 characters max" => {
                "1行に1語句 / 最大32語句 / 256文字"
            }
            "Verifying and loading model..." => "モデルを検証して読み込み中...",
            "Remembered model is unavailable. Download or repair it in Manage." => {
                "記憶したモデルがありません。管理タブでダウンロードまたは修復してください。"
            }
            "Download failed. Retry / Repair is available in Manage." => {
                "ダウンロードに失敗しました。管理タブで再試行 / 修復してください。"
            }
            "Start" => "開始",
            "Stop" => "停止",
            "Delete" => "削除",
            "Downloading..." => "ダウンロード中...",
            "Starting..." => "起動中...",
            "Not downloaded" => "未ダウンロード",
            "Downloaded" => "ダウンロード済み",
            "Error" => "エラー",
            "Model deleted" => "モデルを削除しました",
            "Model stopped" => "モデルを停止しました",
            "Download complete" => "ダウンロード完了",
            "Initialization failed" => "初期化に失敗しました",
            "OSC: On" => "OSC: オン",
            "OSC: Off" => "OSC: オフ",
            "Hang on, the model's starting!" => "少々お待ちください。モデルを起動中です！",
            "Running" => "実行中",
            "Language:" => "言語:",
            "English" => "英語",
            "Japanese" => "日本語",
            "Auto-copy to clipboard" => "クリップボードに自動コピー",
            "Append transcriptions" => "文字起こしを追記する",
            "Activation Mode" => "起動モード",
            "Toggle-Button (Manual)" => "トグルボタン（手動）",
            "OSC (VRChat)" => "OSC (VRChat)",
            "Microphone" => "マイク",
            "Microphone input" => "マイク入力",
            "Starting microphone..." => "マイクを起動中...",
            "Transcribing..." => "文字起こし中...",
            "No speech recognized. Listening..." => "音声を認識できませんでした。リスニング中...",
            "Finishing previous transcription..." => "前の文字起こしを完了中...",
            "Select a microphone first" => "マイクを選択してください",
            "Unknown" => "不明",
            "Refresh" => "更新",
            "Devices refreshed" => "デバイスを更新しました",
            "AI Preferences" => "AI設定",
            "High Accuracy Mode (Modified Beam Search)" => "高精度モード (Modified Beam Search)",
            "Search Depth:" => "検索の深さ:",
            "Higher = More accurate but requires more CPU power" => {
                "高くすると精度が上がりますが、CPU負荷が高くなります"
            }
            "CPU Threads:" => "CPUスレッド数:",
            "Custom Dictionary" => "カスタム辞書",
            "Add terms to help the AI recognize them" => "AIが認識しやすいように単語を追加します",
            "Hotword Focus:" => "ホットワードの強調:",
            "Boost multiplier" => "強調倍率",
            "Apply Settings & Reload" => "設定を適用して再読み込み",
            "Danger Zone" => "危険な操作",
            "Reset Config" => "設定をリセット",
            "Config reset" => "設定をリセットしました",
            "Path to .wav file" => ".wavファイルのパス",
            "Run" => "実行",
            "Model not ready" => "モデルの準備ができていません",
            "Your system has " => "システムのRAMは",
            " GB RAM. The model may crash or run very slowly." => {
                "GBです。モデルがクラッシュするか、非常に遅くなる可能性があります。"
            }
            _ => key,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, DeJson, SerJson, Default)]
pub enum ListeningMode {
    AlwaysOn,
    ToggleOsc,
    #[default]
    ToggleButton,
}

impl ListeningMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ListeningMode::AlwaysOn => "Always On",
            ListeningMode::ToggleOsc => "OSC (VRChat)",
            ListeningMode::ToggleButton => "Manual",
        }
    }
}

#[derive(Debug, Clone, DeJson, SerJson)]
pub struct Settings {
    pub language: Language,
    pub listening_mode: ListeningMode,
    pub auto_copy: bool,
    pub append_mode: bool,
    pub num_threads: i32,
    pub hotwords: String,
    #[nserde(default)]
    pub auto_load_model: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            listening_mode: ListeningMode::default(),
            auto_copy: true,
            append_mode: true,
            num_threads: 4,
            hotwords: String::new(),
            auto_load_model: false,
        }
    }
}

#[derive(Debug, Clone, DeJson, SerJson)]
pub struct AppConfig {
    pub settings: Settings,
    pub selected_device: usize,
    #[nserde(default)]
    pub selected_device_id: String,
    #[nserde(default)]
    pub preferred_model: Option<ModelVariant>,
}

impl AppConfig {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("perihelion")
            .join("config.json")
    }

    pub fn load() -> Option<AppConfig> {
        let path = Self::path();
        if path.exists()
            && let Ok(contents) = std::fs::read_to_string(&path)
            && let Ok(mut config) = AppConfig::deserialize_json(&contents)
        {
            config.settings.num_threads = config.settings.num_threads.clamp(1, 16);
            return Some(config);
        }
        None
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }

    fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("json.tmp");
        let result = (|| {
            let mut file = std::fs::File::create(&temporary)?;
            file.write_all(self.serialize_json().as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    }
}

impl Settings {
    pub fn qwen_hotwords(&self) -> Result<String, String> {
        if self
            .hotwords
            .chars()
            .any(|c| c.is_control() && !c.is_whitespace())
        {
            return Err("Dictionary contains unsupported control characters".into());
        }
        let mut terms = Vec::new();
        for entry in self.hotwords.split([',', '\n', '\r']) {
            let term = entry.split_whitespace().collect::<Vec<_>>().join(" ");
            if !term.is_empty() && !terms.contains(&term) {
                terms.push(term);
            }
        }
        let hotwords = terms.join(",");
        if terms.len() > 32 || hotwords.chars().count() > 256 {
            return Err("Use up to 32 dictionary terms and 256 characters total".into());
        }
        Ok(hotwords)
    }
}
