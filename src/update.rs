//! Update notifications.
//!
//! Checks the GitHub Releases endpoint in the background and exposes a persistent banner
//! state to the UI. Unlike a toast, the banner stays until the user downloads, snoozes for
//! the session, or skips that version permanently.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_URL: &str = "https://api.github.com/repos/ripchick/Vibedrop/releases/latest";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const RECHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// Tag without the leading `v`, e.g. `0.30.0`.
    pub version: String,
    pub url: String,
    pub notes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Checking,
    Available,
    UpToDate,
    Failed,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SavedState {
    skipped: Option<String>,
    last_checked: Option<u64>,
}

pub struct UpdateChecker {
    status: Arc<Mutex<UpdateStatus>>,
    release: Arc<Mutex<Option<Release>>>,
    saved: Arc<Mutex<SavedState>>,
    hidden: Arc<Mutex<bool>>,
    state_path: PathBuf,
}

impl UpdateChecker {
    /// Load the saved state and start a background check. `state_path` is usually
    /// `<user data>/update-state.json`.
    pub fn start(state_path: PathBuf) -> Self {
        let (saved, _) = crate::fsutil::load_json::<SavedState>(&state_path)
            .unwrap_or_else(|_| (SavedState::default(), crate::fsutil::LoadStatus::Missing));
        let checker = Self {
            status: Arc::new(Mutex::new(UpdateStatus::Checking)),
            release: Arc::new(Mutex::new(None)),
            saved: Arc::new(Mutex::new(saved)),
            hidden: Arc::new(Mutex::new(false)),
            state_path,
        };
        checker.spawn_check();
        checker
    }

    pub fn status(&self) -> UpdateStatus {
        *self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn release(&self) -> Option<Release> {
        self.release.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Hidden for this session after "Remind me later".
    pub fn is_hidden(&self) -> bool {
        *self.hidden.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snooze(&self) {
        *self.hidden.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    /// Bring the banner back after a snooze.
    pub fn show(&self) {
        *self.hidden.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }

    /// Never show this version again.
    pub fn skip(&self) {
        let version = self.release().map(|r| r.version);
        if let Some(version) = version {
            if let Ok(mut saved) = self.saved.lock() {
                saved.skipped = Some(version);
                let _ = crate::fsutil::save_json(&self.state_path, &*saved);
            }
        }
        *self.hidden.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    /// Force a new check (used by the Settings button).
    pub fn check_now(&self) {
        *self.hidden.lock().unwrap_or_else(|e| e.into_inner()) = false;
        if self.status() != UpdateStatus::Checking {
            self.spawn_check();
        }
    }

    fn spawn_check(&self) {
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = UpdateStatus::Checking;
        let status = Arc::clone(&self.status);
        let release_slot = Arc::clone(&self.release);
        let saved = Arc::clone(&self.saved);
        let state_path = self.state_path.clone();
        std::thread::Builder::new()
            .name("vibedrop-update-check".to_string())
            .spawn(move || loop {
                check_once(&status, &release_slot, &saved, &state_path);
                std::thread::sleep(RECHECK_INTERVAL);
            })
            .ok();
    }
}

fn check_once(
    status: &Mutex<UpdateStatus>,
    release_slot: &Mutex<Option<Release>>,
    saved: &Mutex<SavedState>,
    state_path: &Path,
) {
    match fetch_latest() {
        Ok(release) => {
            let skipped = saved.lock().unwrap_or_else(|e| e.into_inner()).skipped.clone();
            if skipped.as_deref() == Some(release.version.as_str()) {
                set(status, UpdateStatus::UpToDate);
                *release_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
            } else if version_newer(&release.version, CURRENT_VERSION) {
                *release_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(release);
                set(status, UpdateStatus::Available);
            } else {
                *release_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                set(status, UpdateStatus::UpToDate);
            }
        }
        Err(err) => {
            tracing::debug!("update check failed: {err}");
            set(status, UpdateStatus::Failed);
        }
    }
    if let Ok(mut state) = saved.lock() {
        state.last_checked = Some(crate::fsutil::unix_now());
        let _ = crate::fsutil::save_json(state_path, &*state);
    }
}

fn set(status: &Mutex<UpdateStatus>, value: UpdateStatus) {
    *status.lock().unwrap_or_else(|e| e.into_inner()) = value;
}

fn fetch_latest() -> Result<Release, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .user_agent(format!("VibeDrop/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| format!("cannot build HTTP client: {e}"))?;
    let response = client
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("GitHub returned {}", response.status()));
    }
    let json: serde_json::Value = response.json().map_err(|e| format!("bad JSON: {e}"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "release has no tag_name".to_string())?;
    let version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() {
        return Err("empty version tag".to_string());
    }
    let url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/ripchick/Vibedrop/releases")
        .to_string();
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .chars()
        .take(600)
        .collect();
    Ok(Release { version, url, notes })
}

/// Compare dotted numeric versions; non-numeric suffixes (e.g. `-beta`) are ignored.
fn version_newer(remote: &str, current: &str) -> bool {
    let remote = remote.trim().trim_start_matches(['v', 'V']);
    let current = current.trim().trim_start_matches(['v', 'V']);
    fn parts(s: &str) -> Vec<u64> {
        s.split(['.', '-', '+'])
            .map(|piece| piece.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    }
    let remote = parts(remote);
    let current = parts(current);
    for i in 0..remote.len().max(current.len()) {
        let a = remote.get(i).copied().unwrap_or(0);
        let b = current.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(version_newer("v0.30.0", "0.12.0"));
        assert!(version_newer("0.30.1", "0.30.0"));
        assert!(!version_newer("v0.30.0", "0.30.0"));
        assert!(!version_newer("0.29.9", "0.30.0"));
        assert!(version_newer("1.0.0", "0.99.9"));
    }
}
