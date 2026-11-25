//! Onboarding screen state, built only from `Event`s (Art. 6.2), plus the folder edit buffer.

use std::path::PathBuf;

use crate::core::events::Event;
use crate::core::onboarding::{OnboardingState, OnboardingStep};
use crate::core::types::Settings;
use crate::ui::components::download_indicator::DownloadProgress;
use crate::ui::view_model::LEVEL_HISTORY;

#[derive(Debug, Clone, Default)]
pub struct OnboardingVm {
    pub state: Option<OnboardingState>,
    pub progress: Option<DownloadProgress>,
    pub levels: Vec<f32>,
    pub root_edit: String,
    seen_root: Option<PathBuf>,
    /// Start was pressed; the main window takes over with these settings.
    pub finished: Option<Settings>,
}

impl OnboardingVm {
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Onboarding(s) => {
                if self.seen_root.as_ref() != Some(&s.root) {
                    self.root_edit = s.root.display().to_string();
                    self.seen_root = Some(s.root.clone());
                }
                if s.step != OnboardingStep::Microphone {
                    self.levels.clear();
                }
                self.state = Some(s);
            }
            Event::DownloadApproved(_) | Event::DownloadProgress { .. } => {
                self.progress = DownloadProgress::from_event(&event).or(self.progress.take());
            }
            Event::AudioLevel(level) => {
                self.levels.push(level);
                let excess = self.levels.len().saturating_sub(LEVEL_HISTORY);
                self.levels.drain(..excess);
            }
            Event::OnboardingFinished(s) => self.finished = Some(s),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::onboarding::{DownloadPhase, ModelsChoice};
    use crate::core::types::FolderReport;

    fn state(root: &str, step: OnboardingStep) -> OnboardingState {
        OnboardingState {
            step,
            language: "en".into(),
            choice: ModelsChoice::Download,
            root: root.into(),
            folder: FolderReport::default(),
            catalog: Vec::new(),
            download: DownloadPhase::NotStarted,
            devices: Vec::new(),
            device: String::new(),
            mic_error: None,
        }
    }

    #[test]
    fn folder_buffer_follows_the_controller_only_when_the_root_changes() {
        let mut vm = OnboardingVm::default();
        vm.apply(Event::Onboarding(state("a", OnboardingStep::Models)));
        assert_eq!(vm.root_edit, "a");
        vm.root_edit = "typing".into();
        vm.apply(Event::Onboarding(state("a", OnboardingStep::Models)));
        assert_eq!(vm.root_edit, "typing");
        vm.apply(Event::Onboarding(state("b", OnboardingStep::Models)));
        assert_eq!(vm.root_edit, "b");
    }

    #[test]
    fn levels_only_on_the_microphone_step() {
        let mut vm = OnboardingVm::default();
        vm.apply(Event::AudioLevel(0.3));
        vm.apply(Event::Onboarding(state("a", OnboardingStep::Microphone)));
        assert_eq!(vm.levels, vec![0.3]);
        vm.apply(Event::Onboarding(state("a", OnboardingStep::Done)));
        assert!(vm.levels.is_empty());
    }
}
