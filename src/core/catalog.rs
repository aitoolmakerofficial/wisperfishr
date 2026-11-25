//! Built-in model catalog and the fixed layout of the models folder.

use std::path::{Path, PathBuf};

/// Languages the user assigns a model to; the other offered languages always use Parakeet.
pub const ASSIGNABLE_LANGUAGES: [&str; 4] = ["ru", "en", "de", "el"];

pub const DEFAULT_MODEL: &str = "parakeet";

/// Official release archive of a model; downloaded only after consent (Art. 8.2) and accepted
/// only when its SHA-256 matches.
#[derive(Debug, PartialEq, Eq)]
pub struct Archive {
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
}

/// Facts for the model card: origin, distribution, licenses and sources.
#[derive(Debug, PartialEq, Eq)]
pub struct Card {
    pub developer: &'static str,
    pub distribution: &'static str,
    pub parameters: &'static str,
    pub quantization: &'static str,
    pub runtime: &'static str,
    pub languages_total: u32,
    pub license: &'static str,
    pub license_url: &'static str,
    pub original_url: &'static str,
    pub release_url: &'static str,
    /// Attribution required by the model license, shown as is.
    pub attribution: &'static str,
}

pub const ENGINE_NAME: &str = "sherpa-onnx";
pub const ENGINE_LICENSE: &str = "Apache License 2.0";
pub const ENGINE_REPO_URL: &str = "https://github.com/k2-fsa/sherpa-onnx";
pub const ENGINE_LICENSE_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/blob/master/LICENSE";
pub const RUNTIME_NAME: &str = "ONNX Runtime";
pub const RUNTIME_LICENSE: &str = "MIT License";
pub const RUNTIME_REPO_URL: &str = "https://github.com/microsoft/onnxruntime";
pub const RUNTIME_LICENSE_URL: &str = "https://github.com/microsoft/onnxruntime/blob/main/LICENSE";

#[derive(Debug, PartialEq, Eq)]
pub struct CatalogModel {
    pub id: &'static str,
    pub name: &'static str,
    pub engine: &'static str,
    pub languages: &'static [&'static str],
    /// Location inside the models folder.
    pub rel_dir: &'static str,
    pub files: &'static [&'static str],
    /// `None` = the user places the files.
    pub archive: Option<Archive>,
    /// SHA-256 of the files as shipped in `archive`; checks files the app did not install itself.
    pub file_sha256: &'static [(&'static str, &'static str)],
    /// Approximate size of the installed files, MB.
    pub installed_mb: Option<u32>,
    pub card: Option<Card>,
}

pub const MODELS: [CatalogModel; 2] = [
    CatalogModel {
        id: "parakeet",
        name: "NVIDIA Parakeet TDT 0.6B v3 INT8",
        engine: "sherpa-onnx · TDT",
        languages: &["ru", "en", "de", "el", "es", "hu", "sk"],
        rel_dir: "stt/parakeet/parakeet-tdt-0.6b-v3/sherpa-onnx-int8",
        files: &["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"],
        archive: Some(Archive {
            url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2",
            sha256: "1495e91b59d7fc53ddca91f3431758ec99f8fa253fdb0e1e851be0f72b14b0f9",
            bytes: 487_211_443,
        }),
        file_sha256: &[
            ("encoder.int8.onnx", "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479"),
            ("decoder.int8.onnx", "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5"),
            ("joiner.int8.onnx", "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98"),
            ("tokens.txt", "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d"),
        ],
        installed_mb: Some(671),
        card: Some(Card {
            developer: "NVIDIA",
            distribution: "k2-fsa / sherpa-onnx",
            parameters: "600M",
            quantization: "INT8",
            runtime: RUNTIME_NAME,
            languages_total: 25,
            license: "CC BY 4.0",
            license_url: "https://creativecommons.org/licenses/by/4.0/",
            original_url: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
            release_url: "https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models",
            attribution: "NVIDIA Parakeet TDT 0.6B v3 — original model by NVIDIA, licensed under CC BY 4.0. Exported to ONNX and quantized to INT8 by the sherpa-onnx project.",
        }),
    },
    CatalogModel {
        id: "qwen3",
        name: "Qwen3-ASR 0.6B",
        engine: "sherpa-onnx · Qwen3",
        languages: &["ru", "en", "de", "el"],
        rel_dir: "stt/qwen3-asr/qwen3-asr-0.6b/sherpa-onnx-int8",
        files: &[
            "conv_frontend.onnx",
            "encoder.int8.onnx",
            "decoder.int8.onnx",
            "tokenizer/vocab.json",
            "tokenizer/merges.txt",
            "tokenizer/tokenizer_config.json",
        ],
        archive: None,
        file_sha256: &[],
        installed_mb: None,
        card: None,
    },
];

pub const VAD_ID: &str = "silero-vad";
pub const VAD_NAME: &str = "Silero VAD";
pub const VAD_REL_PATH: &str = "vad/silero/silero-vad/onnx/silero_vad.onnx";
pub const VAD_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx";
pub const VAD_SHA256: &str = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6";
pub const VAD_BYTES: u64 = 643_854;
pub const VAD_LICENSE: &str = "MIT License";
pub const VAD_LICENSE_URL: &str = "https://github.com/snakers4/silero-vad/blob/master/LICENSE";
pub const VAD_REPO_URL: &str = "https://github.com/snakers4/silero-vad";

pub fn model(id: &str) -> Option<&'static CatalogModel> {
    MODELS.iter().find(|m| m.id == id)
}

pub fn default_model() -> &'static CatalogModel {
    &MODELS[0]
}

pub fn vad_path(root: &Path) -> PathBuf {
    root.join(VAD_REL_PATH)
}

impl CatalogModel {
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(self.rel_dir)
    }

    pub fn recognizes(&self, language: &str) -> bool {
        self.languages.contains(&language)
    }

    pub fn downloadable(&self) -> bool {
        self.archive.is_some()
    }

    /// Pinned SHA-256 of one of `files`.
    pub fn file_sha256(&self, name: &str) -> Option<&'static str> {
        self.file_sha256.iter().find(|(n, _)| *n == name).map(|(_, h)| *h)
    }
}

/// The models folder of an older config that pointed at the Parakeet directory directly.
pub fn root_from_parakeet_dir(dir: &Path) -> Option<PathBuf> {
    let rel = Path::new(default_model().rel_dir);
    let n = rel.components().count();
    let parts: Vec<_> = dir.components().collect();
    if parts.len() < n {
        return None;
    }
    let tail: PathBuf = parts[parts.len() - n..].iter().collect();
    let same = tail
        .components()
        .zip(rel.components())
        .all(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()));
    same.then(|| parts[..parts.len() - n].iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_parakeet_covers_assignable_languages() {
        assert_eq!(model("qwen3").map(|m| m.id), Some("qwen3"));
        assert!(model("nope").is_none());
        for lang in ASSIGNABLE_LANGUAGES {
            assert!(default_model().recognizes(lang), "{lang}");
        }
    }

    #[test]
    fn root_is_derived_from_old_parakeet_dir() {
        let root = PathBuf::from("base").join("models");
        let old = root.join(default_model().rel_dir);
        assert_eq!(root_from_parakeet_dir(&old), Some(root));
        assert!(root_from_parakeet_dir(Path::new("models/parakeet")).is_none());
    }
}
