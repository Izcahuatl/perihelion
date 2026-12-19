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
    Chinese,
}

impl Language {
    pub fn display_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Japanese => "日本語",
            Language::Chinese => "简体中文",
        }
    }

    pub fn tr<'a>(&self, key: &'a str) -> &'a str {
        match self {
            Language::English => key,
            Language::Japanese => tr_ja(key).unwrap_or(key),
            Language::Chinese => tr_zh(key).unwrap_or(key),
        }
    }
}

fn tr_ja(key: &str) -> Option<&'static str> {
    Some(match key {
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
            "1行に1語句 / 最大32語句 / 最大256文字"
        }
        "Verifying and loading model..." => "モデルを検証して読み込み中...",
        "Remembered model is unavailable. Download or repair it in Manage." => {
            "記憶したモデルが見つかりません。管理タブでダウンロードまたは修復してください。"
        }
        "Download failed. Retry / Repair is available in Manage." => {
            "ダウンロードに失敗しました。管理タブで再試行 / 修復してください。"
        }
        "Stop the model and wait for transcription to finish before repairing it." => {
            "修復する前にモデルを停止し、文字起こしの完了を待ってください。"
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
        "Chinese" => "簡体字中国語",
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
        "Microphone capture stopped unexpectedly. Try starting again." => {
            "マイク入力が予期せず停止しました。もう一度開始してください。"
        }
        "Audio processing is behind; dropped an utterance." => {
            "音声処理が追いつかず、1件の発話をスキップしました。"
        }
        "Microphone buffer overflowed; some audio was dropped." => {
            "マイクのバッファがあふれ、一部の音声が欠落しました。"
        }
        "OSC listener disconnected" => "OSCリスナーの接続が切断されました",
        "Error: debug transcription stopped" => "エラー: デバッグ文字起こしが停止しました",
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
        "Cancel" => "キャンセル",
        "Cancelling download..." => "ダウンロードをキャンセル中...",
        "Download cancelled" => "ダウンロードをキャンセルしました",
        "Confirm Delete?" => "削除しますか？",
        "Confirm Reset?" => "リセットしますか？",
        "Copy All" => "すべてコピー",
        "Running..." => "実行中...",
        "Voice Detection" => "音声検出 (VAD)",
        "Sensitivity Threshold:" => "感度しきい値:",
        "Pause Duration (ms):" => "無音区切り (ms):",
        "VRChat OSC" => "VRChat OSC",
        "Send to VRChat Chatbox" => "VRChatチャットボックスに送信",
        "Play Chatbox SFX" => "チャットボックス効果音を再生",
        "Send Port:" => "送信ポート:",
        "Receive Port:" => "受信ポート:",
        "Parameter Path:" => "パラメータパス:",
        "Close" => "閉じる",
        "Minimize" => "最小化",
        "Always on Top" => "常に最前面",
        "Pin" => "固定",
        "Capture" => "録音",
        "Quick Toggles" => "クイック切替",
        "Config" => "設定",
        "Auto-Copy" => "自動コピー",
        "Append" => "追記",
        "WAV Test" => "WAVテスト",
        "Active Model" => "使用モデル",
        "No model" => "モデルなし",
        _ => return None,
    })
}

fn tr_zh(key: &str) -> Option<&'static str> {
    Some(match key {
        "Main" => "主页",
        "Manual" => "手动",
        "Listening" => "正在监听",
        "Start listening" => "开始监听",
        "Stop listening" => "停止监听",
        "Finishing..." => "正在完成...",
        "Input error" => "输入错误",
        "Transcript" => "转写文本",
        "No transcript yet" => "暂无转写内容",
        "Manage" => "管理",
        "Settings" => "设置",
        "Debug" => "调试",
        "Mode:" => "模式:",
        "Model:" => "模型:",
        "ready" => "就绪",
        "initializing" => "初始化中",
        "error" => "错误",
        "none" => "无",
        "On" => "开",
        "Off" => "关",
        "Output" => "输出",
        "Copy" => "复制",
        "Clear" => "清空",
        "Copied" => "已复制",
        "Cleared" => "已清空",
        "Listening..." => "正在监听...",
        "Ready" => "就绪",
        "No model loaded" => "未加载模型",
        "Engine not ready" => "引擎未就绪",
        "Always On" => "始终开启",
        "Manage Models" => "管理模型",
        "Download" => "下载",
        "Verify / Repair" => "校验 / 修复",
        "Retry / Repair" => "重试 / 修复",
        "Load remembered model at startup" => "启动时自动加载上次使用的模型",
        "Remembered model:" => "记住的模型:",
        "One term per line / 32 terms / 256 characters max" => {
            "每行一个词条 / 最多 32 个词条 / 最多 256 个字符"
        }
        "Verifying and loading model..." => "正在校验并加载模型...",
        "Remembered model is unavailable. Download or repair it in Manage." => {
            "未找到上次使用的模型，请在“管理”页面下载或修复。"
        }
        "Download failed. Retry / Repair is available in Manage." => {
            "下载失败，可在“管理”页面点击“重试 / 修复”。"
        }
        "Stop the model and wait for transcription to finish before repairing it." => {
            "请先停止模型并等待当前转写完成后再进行修复。"
        }
        "Start" => "启动",
        "Stop" => "停止",
        "Delete" => "删除",
        "Downloading..." => "下载中...",
        "Starting..." => "启动中...",
        "Not downloaded" => "未下载",
        "Downloaded" => "已下载",
        "Error" => "错误",
        "Model deleted" => "模型已删除",
        "Model stopped" => "模型已停止",
        "Download complete" => "下载完成",
        "Initialization failed" => "初始化失败",
        "OSC: On" => "OSC: 开",
        "OSC: Off" => "OSC: 关",
        "Hang on, the model's starting!" => "请稍候，模型正在启动！",
        "Running" => "运行中",
        "Language:" => "语言:",
        "English" => "英语",
        "Japanese" => "日语",
        "Chinese" => "简体中文",
        "Auto-copy to clipboard" => "自动复制到剪贴板",
        "Append transcriptions" => "追加转写文本",
        "Activation Mode" => "触发模式",
        "Toggle-Button (Manual)" => "切换按钮（手动）",
        "OSC (VRChat)" => "OSC (VRChat)",
        "Microphone" => "麦克风",
        "Microphone input" => "麦克风输入",
        "Starting microphone..." => "正在启动麦克风...",
        "Transcribing..." => "正在转写...",
        "No speech recognized. Listening..." => "未识别到语音，继续监听中...",
        "Finishing previous transcription..." => "正在完成上一条转写...",
        "Select a microphone first" => "请先选择麦克风",
        "Microphone capture stopped unexpectedly. Try starting again." => {
            "麦克风采集意外停止，请重试启动。"
        }
        "Audio processing is behind; dropped an utterance." => "音频处理过慢，已丢弃一条语音片段。",
        "Microphone buffer overflowed; some audio was dropped." => {
            "麦克风缓冲区溢出，部分音频已丢失。"
        }
        "OSC listener disconnected" => "OSC 监听器已断开连接",
        "Error: debug transcription stopped" => "错误: 调试转写已停止",
        "Unknown" => "未知",
        "Refresh" => "刷新",
        "Devices refreshed" => "设备列表已刷新",
        "AI Preferences" => "AI 偏好设置",
        "High Accuracy Mode (Modified Beam Search)" => "高精度模式 (Modified Beam Search)",
        "Search Depth:" => "搜索深度:",
        "Higher = More accurate but requires more CPU power" => {
            "数值越高越准确，但会占用更多 CPU 资源"
        }
        "CPU Threads:" => "CPU 线程数:",
        "Custom Dictionary" => "自定义词典",
        "Add terms to help the AI recognize them" => "添加自定义词汇以提高 AI 识别准确率",
        "Hotword Focus:" => "热词权重:",
        "Boost multiplier" => "增强倍率",
        "Apply Settings & Reload" => "应用设置并重新加载",
        "Danger Zone" => "危险操作",
        "Reset Config" => "重置配置",
        "Config reset" => "配置已重置",
        "Path to .wav file" => ".wav 文件路径",
        "Run" => "运行",
        "Model not ready" => "模型未就绪",
        "Your system has " => "当前系统内存为 ",
        " GB RAM. The model may crash or run very slowly." => {
            " GB，运行该模型可能会导致崩溃或非常缓慢。"
        }
        "Cancel" => "取消",
        "Cancelling download..." => "正在取消下载...",
        "Download cancelled" => "下载已取消",
        "Confirm Delete?" => "确认删除？",
        "Confirm Reset?" => "确认重置？",
        "Copy All" => "复制全部",
        "Running..." => "运行中...",
        "Voice Detection" => "语音检测 (VAD)",
        "Sensitivity Threshold:" => "灵敏度阈值:",
        "Pause Duration (ms):" => "停顿时长 (ms):",
        "VRChat OSC" => "VRChat OSC",
        "Send to VRChat Chatbox" => "发送到 VRChat 聊天框",
        "Play Chatbox SFX" => "播放聊天框音效",
        "Send Port:" => "发送端口:",
        "Receive Port:" => "接收端口:",
        "Parameter Path:" => "参数路径:",
        "Close" => "关闭",
        "Minimize" => "最小化",
        "Always on Top" => "始终置顶",
        "Pin" => "置顶",
        "Capture" => "录音",
        "Quick Toggles" => "快捷开关",
        "Config" => "配置",
        "Auto-Copy" => "自动复制",
        "Append" => "追加",
        "WAV Test" => "WAV 测试",
        "Active Model" => "当前模型",
        "No model" => "无模型",
        _ => return None,
    })
}

pub const DEFAULT_VAD_THRESHOLD: f32 = 0.005;
pub const MIN_VAD_THRESHOLD: f32 = 0.0005;
pub const MAX_VAD_THRESHOLD: f32 = 0.2;
pub const DEFAULT_VAD_SILENCE_MS: u32 = 600;
pub const MIN_VAD_SILENCE_MS: u32 = 200;
pub const MAX_VAD_SILENCE_MS: u32 = 3000;
pub const DEFAULT_OSC_SEND_PORT: u16 = 9000;
pub const DEFAULT_OSC_RECEIVE_PORT: u16 = 9001;
pub const DEFAULT_OSC_PARAM_PATH: &str = "/avatar/parameters/perihelion";

pub fn default_num_threads() -> i32 {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    (cores / 2).clamp(1, 8) as i32
}

fn default_vad_threshold() -> f32 {
    DEFAULT_VAD_THRESHOLD
}

fn default_vad_silence_ms() -> u32 {
    DEFAULT_VAD_SILENCE_MS
}

fn default_osc_send_port() -> u16 {
    DEFAULT_OSC_SEND_PORT
}

fn default_osc_receive_port() -> u16 {
    DEFAULT_OSC_RECEIVE_PORT
}

fn default_osc_param_path() -> String {
    DEFAULT_OSC_PARAM_PATH.to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, DeJson, SerJson, Default)]
pub enum ListeningMode {
    AlwaysOn,
    ToggleOsc,
    #[default]
    ToggleButton,
}

#[derive(Debug, Clone, DeJson, SerJson)]
pub struct Settings {
    pub language: Language,
    pub listening_mode: ListeningMode,
    pub auto_copy: bool,
    pub append_mode: bool,
    #[nserde(default_with = "default_num_threads")]
    pub num_threads: i32,
    pub hotwords: String,
    #[nserde(default)]
    pub auto_load_model: bool,
    #[nserde(default_with = "default_vad_threshold")]
    pub vad_threshold: f32,
    #[nserde(default_with = "default_vad_silence_ms")]
    pub vad_silence_ms: u32,
    #[nserde(default_with = "default_osc_send_port")]
    pub osc_send_port: u16,
    #[nserde(default_with = "default_osc_receive_port")]
    pub osc_receive_port: u16,
    #[nserde(default_with = "default_osc_param_path")]
    pub osc_param_path: String,
    #[nserde(default_with = "default_true")]
    pub osc_chatbox_enabled: bool,
    #[nserde(default_with = "default_true")]
    pub osc_chatbox_sfx: bool,
    #[nserde(default)]
    pub always_on_top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            listening_mode: ListeningMode::default(),
            auto_copy: true,
            append_mode: true,
            num_threads: default_num_threads(),
            hotwords: String::new(),
            auto_load_model: false,
            vad_threshold: DEFAULT_VAD_THRESHOLD,
            vad_silence_ms: DEFAULT_VAD_SILENCE_MS,
            osc_send_port: DEFAULT_OSC_SEND_PORT,
            osc_receive_port: DEFAULT_OSC_RECEIVE_PORT,
            osc_param_path: default_osc_param_path(),
            osc_chatbox_enabled: true,
            osc_chatbox_sfx: true,
            always_on_top: false,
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
        Self::load_from(&Self::path())
    }

    fn load_from(path: &std::path::Path) -> Option<AppConfig> {
        if !path.exists() {
            return None;
        }
        let contents = match std::fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(err) => {
                eprintln!("Failed to read config at {}: {err}", path.display());
                return None;
            }
        };
        match AppConfig::deserialize_json(&contents) {
            Ok(mut config) => {
                config.settings.sanitize();
                Some(config)
            }
            Err(err) => {
                match backup_corrupt_config(path) {
                    Ok(backup) => eprintln!(
                        "Failed to parse config at {} ({err}); backed up to {}",
                        path.display(),
                        backup.display()
                    ),
                    Err(backup_err) => eprintln!(
                        "Failed to parse config at {} ({err}); backup failed: {backup_err}",
                        path.display()
                    ),
                }
                None
            }
        }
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

fn backup_corrupt_config(path: &std::path::Path) -> std::io::Result<PathBuf> {
    let file_name = path
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("config.json"))
        .to_string_lossy();
    let mut backup = path.with_file_name(format!("{file_name}.bak"));
    if backup.exists() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        backup = path.with_file_name(format!("{file_name}.{stamp}.bak"));
    }
    std::fs::rename(path, &backup)?;
    Ok(backup)
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.num_threads = self.num_threads.clamp(1, 16);
        if !self.vad_threshold.is_finite() {
            self.vad_threshold = DEFAULT_VAD_THRESHOLD;
        } else {
            self.vad_threshold = self
                .vad_threshold
                .clamp(MIN_VAD_THRESHOLD, MAX_VAD_THRESHOLD);
        }
        self.vad_silence_ms = self
            .vad_silence_ms
            .clamp(MIN_VAD_SILENCE_MS, MAX_VAD_SILENCE_MS);
        if self.osc_send_port == 0 {
            self.osc_send_port = DEFAULT_OSC_SEND_PORT;
        }
        if self.osc_receive_port == 0 {
            self.osc_receive_port = DEFAULT_OSC_RECEIVE_PORT;
        }
        let trimmed = self.osc_param_path.trim();
        if trimmed.is_empty() {
            self.osc_param_path = default_osc_param_path();
        } else if trimmed.starts_with('/') {
            self.osc_param_path = trimmed.to_string();
        } else {
            self.osc_param_path = format!("/{trimmed}");
        }
    }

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
