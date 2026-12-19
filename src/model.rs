use nanoserde::{DeJson, SerJson};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, DeJson, SerJson)]
pub enum ModelVariant {
    Small,
    Large,
}

impl ModelVariant {
    pub fn repo(&self) -> &'static str {
        match self {
            ModelVariant::Small => "ilmina/qwen3-asr-0.6b-sherpa-onnx",
            ModelVariant::Large => "ilmina/qwen3-asr-1.7b-sherpa-onnx",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ModelVariant::Small => "Qwen3-ASR 0.6B",
            ModelVariant::Large => "Qwen3-ASR 1.7B",
        }
    }

    pub fn dir_name(&self) -> &'static str {
        match self {
            ModelVariant::Small => "qwen3-asr-0.6b",
            ModelVariant::Large => "qwen3-asr-1.7b",
        }
    }

    pub fn model_dir(&self) -> PathBuf {
        let base = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("perihelion")
            .join("models");
        let canonical = base.join(self.dir_name());
        let legacy = base.join("qwen3-asr-0.6b-int8");
        if *self == Self::Small
            && !self.files_have_expected_sizes(&canonical)
            && self.files_have_expected_sizes(&legacy)
        {
            legacy
        } else {
            canonical
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModelFile {
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

impl ModelVariant {
    pub fn revision(self) -> &'static str {
        match self {
            Self::Small => "555f1dfd872eb5b7ac98806e03a29f0f565ac7f1",
            Self::Large => "66fb5ea2d4d1682ff8a663bf7e788913604996a0",
        }
    }

    pub fn files(self) -> &'static [ModelFile] {
        match self {
            Self::Small => &SMALL_FILES,
            Self::Large => &LARGE_FILES,
        }
    }

    pub fn files_have_expected_sizes(self, directory: &std::path::Path) -> bool {
        self.files().iter().all(|file| {
            std::fs::metadata(directory.join(file.path))
                .is_ok_and(|meta| meta.is_file() && meta.len() == file.size)
        })
    }

    pub fn file_url(self, file: &ModelFile) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo(),
            self.revision(),
            file.path
        )
    }
}

const TOKENIZER_FILES: [ModelFile; 3] = [
    ModelFile {
        path: "tokenizer/merges.txt",
        size: 1671853,
        sha256: "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5",
    },
    ModelFile {
        path: "tokenizer/tokenizer_config.json",
        size: 12487,
        sha256: "4942d005604266809309cabc9f4e9cb89ce855d59b14681fdc0e1cc62ea26c4c",
    },
    ModelFile {
        path: "tokenizer/vocab.json",
        size: 2776833,
        sha256: "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910",
    },
];
const SMALL_FILES: [ModelFile; 6] = [
    ModelFile {
        path: "conv_frontend.onnx",
        size: 44148281,
        sha256: "d22dc4423e0940e49884e903d2ea2f7e5567c14fc1aed97e4e26d6b8f208ef9e",
    },
    ModelFile {
        path: "encoder.int8.onnx",
        size: 182491662,
        sha256: "60748d3e6744a57c9c91e1b17424a6c2990567e8adceb0783940c03ed98fa9d9",
    },
    ModelFile {
        path: "decoder.int8.onnx",
        size: 756563239,
        sha256: "61e5f8249f9e7c82d5e01e1938c79fb3f5b3135f91664928033029e42451bd18",
    },
    TOKENIZER_FILES[0],
    TOKENIZER_FILES[1],
    TOKENIZER_FILES[2],
];
const LARGE_FILES: [ModelFile; 6] = [
    ModelFile {
        path: "conv_frontend.onnx",
        size: 48080441,
        sha256: "fa894a4ba53da6a4238f2a6ca0b09362e505d39cecbd646051b033e2e8d7e2fb",
    },
    ModelFile {
        path: "encoder.int8.onnx",
        size: 314222162,
        sha256: "436fbd910a0c8914851e5ac1354e807be9f283d08a5da728adaa609731c41469",
    },
    ModelFile {
        path: "decoder.int8.onnx",
        size: 2037458645,
        sha256: "c43c853fa6e97d08365cb8a5502b360b595cd43c00dc60e4d8ca7cc18cad460b",
    },
    TOKENIZER_FILES[0],
    TOKENIZER_FILES[1],
    TOKENIZER_FILES[2],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifests_pin_revisions_and_complete_file_digests() {
        for variant in [ModelVariant::Small, ModelVariant::Large] {
            assert_eq!(variant.revision().len(), 40);
            assert_eq!(variant.files().len(), 6);
            for file in variant.files() {
                assert!(file.size > 0);
                assert_eq!(file.sha256.len(), 64);
                assert!(file.sha256.bytes().all(|c| c.is_ascii_hexdigit()));
                assert!(variant.file_url(file).contains(variant.revision()));
                assert!(!variant.file_url(file).contains("/main/"));
            }
        }
    }

    #[test]
    #[ignore = "requires both models already installed; validates before testing repair so no downloads occur"]
    fn installed_models_are_reused_by_verified_repair() {
        for variant in [ModelVariant::Small, ModelVariant::Large] {
            let directory = variant.model_dir();
            crate::download::verify_model(&directory, variant).unwrap();
            let before = variant
                .files()
                .iter()
                .map(|f| {
                    std::fs::metadata(directory.join(f.path))
                        .unwrap()
                        .modified()
                        .unwrap()
                })
                .collect::<Vec<_>>();
            let (tx, rx) = std::sync::mpsc::channel();
            let cancel = std::sync::atomic::AtomicBool::new(false);
            crate::download::install_model(&directory, variant, &tx, &cancel, || {}).unwrap();
            drop(tx);
            let events = rx.into_iter().collect::<Vec<_>>();
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, crate::events::DownloadEvent::FileDone(_)))
                    .count(),
                6
            );
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, crate::events::DownloadEvent::Progress { .. }))
            );
            let after = variant
                .files()
                .iter()
                .map(|f| {
                    std::fs::metadata(directory.join(f.path))
                        .unwrap()
                        .modified()
                        .unwrap()
                })
                .collect::<Vec<_>>();
            assert_eq!(before, after);
            println!(
                "{}: six hashes verified; repair reused all files",
                variant.label()
            );
        }
    }
}
