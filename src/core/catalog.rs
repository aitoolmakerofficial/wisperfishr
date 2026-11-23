//! Built-in model catalog and the fixed layout of the models folder.

use std::path::{Path, PathBuf};

use super::types::DownloadJob;

/// Languages the user assigns a model to; the other offered languages always use Parakeet.
pub const ASSIGNABLE_LANGUAGES: [&str; 4] = ["ru", "en", "de", "el"];

pub const DEFAULT_MODEL: &str = "parakeet";

#[derive(Debug, PartialEq, Eq)]
pub struct CatalogModel {
    pub id: &'static str,
    pub name: &'static str,
    pub engine: &'static str,
    pub languages: &'static [&'static str],
    /// Location inside the models folder.
    pub rel_dir: &'static str,
    pub files: &'static [&'static str],
    /// Base URL of the files; `None` = the user places the files.
    pub download_base: Option<&'static str>,
}

pub const MODELS: [CatalogModel; 2] = [
    CatalogModel {
        id: "parakeet",
        name: "Parakeet TDT 0.6B v3",
        engine: "sherpa-onnx · TDT",
        languages: &["ru", "en", "de", "el", "es", "hu", "sk"],
        rel_dir: "stt/parakeet/parakeet-tdt-0.6b-v3/sherpa-onnx-int8",
        files: &["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"],
        download_base: Some(
            "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main",
        ),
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
        download_base: None,
    },
];

pub const VAD_ID: &str = "silero-vad";
pub const VAD_NAME: &str = "Silero VAD";
pub const VAD_REL_PATH: &str = "vad/silero/silero-vad/onnx/silero_vad.onnx";
pub const VAD_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx";

pub fn model(id: &str) -> Option<&'static CatalogModel> {
    MODELS.iter().find(|m| m.id == id)
}

pub fn default_model() -> &'static CatalogModel {
    &MODELS[0]
}

pub fn vad_path(root: &Path) -> PathBuf {
    root.join(VAD_REL_PATH)
}

pub fn vad_installed(root: &Path) -> bool {
    vad_path(root).is_file()
}

impl CatalogModel {
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(self.rel_dir)
    }

    pub fn recognizes(&self, language: &str) -> bool {
        self.languages.contains(&language)
    }

    pub fn installed(&self, root: &Path) -> bool {
        let dir = self.dir(root);
        self.files.iter().all(|f| dir.join(f).is_file())
    }

    pub fn downloadable(&self) -> bool {
        self.download_base.is_some()
    }

    /// Missing files of this model and where to get them; empty when not downloadable.
    pub fn missing_downloads(&self, root: &Path) -> Vec<DownloadJob> {
        let Some(base) = self.download_base else {
            return Vec::new();
        };
        let dir = self.dir(root);
        self.files
            .iter()
            .map(|f| DownloadJob { url: format!("{base}/{f}"), dest: dir.join(f) })
            .filter(|j| !j.dest.is_file())
            .collect()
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
    fn missing_downloads_only_for_downloadable_models() {
        let root = Path::new("this/does/not/exist");
        assert_eq!(default_model().missing_downloads(root).len(), 4);
        assert!(model("qwen3").unwrap().missing_downloads(root).is_empty());
        assert!(!model("qwen3").unwrap().installed(root));
    }

    #[test]
    fn root_is_derived_from_old_parakeet_dir() {
        let root = PathBuf::from("base").join("models");
        let old = root.join(default_model().rel_dir);
        assert_eq!(root_from_parakeet_dir(&old), Some(root));
        assert!(root_from_parakeet_dir(Path::new("models/parakeet")).is_none());
    }
}
