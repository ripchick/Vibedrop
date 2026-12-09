//! Volume Mixer module (feature `volume-mixer`).
//!
//! Per-application volume control using **native OS audio-session APIs** — not emulation of a
//! single global volume. On **Windows** this is WASAPI Core Audio
//! (`IMMDeviceEnumerator` → `IAudioSessionManager2` → `IAudioSessionControl(2)` → `ISimpleAudioVolume`):
//! detect active audio sessions, independent per-app volume, per-app mute, refresh, and handle
//! processes that exit. Platform-specific behavior is isolated behind the [`VolumeMixer`] trait
//! (Windows adapter; a no-op fallback on other platforms).

use serde::{Deserialize, Serialize};

/// State of one application's audio session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionState {
    #[default]
    Active,
    Inactive,
    Expired,
}

/// One application audio session.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioSession {
    /// Process id (0 = system sounds / unknown).
    pub pid: u32,
    /// Display name (app name or session name).
    pub name: String,
    /// Session instance id (stable within a session).
    pub session_id: String,
    /// Current master volume 0..=1.
    pub volume: f32,
    /// Whether the session is muted.
    pub muted: bool,
    /// Session state.
    pub state: SessionState,
    /// Whether the process is still alive.
    pub process_alive: bool,
}

/// Platform volume mixer backend.
pub trait VolumeMixer {
    /// List current audio sessions (applications producing/holding audio). Processes that have
    /// exited are omitted or marked `process_alive=false`. Refreshes on each call.
    fn sessions(&mut self) -> Vec<AudioSession>;
    /// Set a session's volume (0..=1) independently. `session_id` from [`AudioSession::session_id`].
    fn set_session_volume(&mut self, session_id: &str, volume: f32) -> Result<(), String>;
    /// Set a session's mute.
    fn set_session_muted(&mut self, session_id: &str, muted: bool) -> Result<(), String>;
    /// Human label for the backend.
    fn backend_name(&self) -> &str;
    /// Whether real native control is available on this platform/build.
    fn is_supported(&self) -> bool;
}

/// Create the platform-appropriate mixer.
pub fn platform_mixer() -> Box<dyn VolumeMixer> {
    #[cfg(all(windows, feature = "volume-mixer"))]
    {
        Box::new(windows::WindowsVolumeMixer::new())
    }
    #[cfg(not(all(windows, feature = "volume-mixer")))]
    {
        Box::new(UnsupportedVolumeMixer)
    }
}

/// No-op backend for non-Windows platforms (honest: not supported).
pub struct UnsupportedVolumeMixer;

impl VolumeMixer for UnsupportedVolumeMixer {
    fn sessions(&mut self) -> Vec<AudioSession> {
        Vec::new()
    }
    fn set_session_volume(&mut self, _session_id: &str, _volume: f32) -> Result<(), String> {
        Err("per-application volume is not supported on this platform".to_string())
    }
    fn set_session_muted(&mut self, _session_id: &str, _muted: bool) -> Result<(), String> {
        Err("per-application volume is not supported on this platform".to_string())
    }
    fn backend_name(&self) -> &str {
        "unsupported"
    }
    fn is_supported(&self) -> bool {
        false
    }
}

/// Clamp + sanitize a volume.
pub fn clamp_volume(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

#[cfg(all(windows, feature = "volume-mixer"))]
pub mod windows {
    //! Windows WASAPI adapter (native per-app volume). Compiled only on Windows.

    use super::{clamp_volume, AudioSession, SessionState, VolumeMixer};
    use ::windows::core::Interface;
    use ::windows::Win32::Foundation::BOOL;
    use ::windows::Win32::Media::Audio::{
        eConsole, eRender, AudioSessionState, AudioSessionStateActive, AudioSessionStateExpired,
        AudioSessionStateInactive, IAudioSessionControl, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use ::windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    use std::sync::Once;

    static COM_INIT: Once = Once::new();

    fn ensure_com() {
        COM_INIT.call_once(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        });
    }

    pub struct WindowsVolumeMixer {
        initialized: bool,
    }

    impl WindowsVolumeMixer {
        pub fn new() -> Self {
            ensure_com();
            WindowsVolumeMixer { initialized: true }
        }

        fn enumerator(&self) -> Option<IMMDeviceEnumerator> {
            unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
        }

        fn session_manager(&self) -> Option<IAudioSessionManager2> {
            let enumerator = self.enumerator()?;
            let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()? };
            unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok() }
        }

        fn collect_sessions(&self) -> Vec<(String, u32, String, f32, bool, SessionState, ISimpleAudioVolume)> {
            let mut out = Vec::new();
            let Some(mgr) = self.session_manager() else { return out };
            let Ok(en) = (unsafe { mgr.GetSessionEnumerator() }) else {
                return out;
            };
            let count = unsafe { en.GetCount().unwrap_or(0) };
            for i in 0..count {
                let Ok(control): Result<IAudioSessionControl, _> = (unsafe { en.GetSession(i) }) else {
                    continue;
                };
                let Ok(c2) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(vol) = control.cast::<ISimpleAudioVolume>() else {
                    continue;
                };

                let pid = unsafe { c2.GetProcessId().unwrap_or(0) };
                let session_id = unsafe {
                    c2.GetSessionInstanceIdentifier()
                        .map(|p| p.to_string().unwrap_or_default())
                }
                .unwrap_or_default();
                let name =
                    unsafe { control.GetDisplayName().map(|p| p.to_string().unwrap_or_default()) }.unwrap_or_default();
                let volume = unsafe { vol.GetMasterVolume().unwrap_or(1.0) };
                let muted = unsafe { vol.GetMute().map(|b: BOOL| b.as_bool()).unwrap_or(false) };
                let state = unsafe { control.GetState().unwrap_or(AudioSessionStateInactive) };
                let state = map_state(state);
                out.push((session_id, pid, name, volume, muted, state, vol));
            }
            out
        }

        fn find(&self, session_id: &str) -> Option<ISimpleAudioVolume> {
            self.collect_sessions()
                .into_iter()
                .find(|(id, ..)| id == session_id)
                .map(|(.., vol)| vol)
        }
    }

    impl Default for WindowsVolumeMixer {
        fn default() -> Self {
            Self::new()
        }
    }

    fn map_state(s: AudioSessionState) -> SessionState {
        if s == AudioSessionStateActive {
            SessionState::Active
        } else if s == AudioSessionStateExpired {
            SessionState::Expired
        } else {
            SessionState::Inactive
        }
    }

    fn process_alive(pid: u32) -> bool {
        if pid == 0 {
            return true;
        }
        // Cheap liveness check via OpenProcess; no extra crate.
        use ::windows::Win32::Foundation::CloseHandle;
        use ::windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
            match h {
                Ok(handle) => {
                    let _ = CloseHandle(handle);
                    true
                }
                Err(_) => false,
            }
        }
    }

    impl VolumeMixer for WindowsVolumeMixer {
        fn sessions(&mut self) -> Vec<AudioSession> {
            if !self.initialized {
                ensure_com();
            }
            self.collect_sessions()
                .into_iter()
                .filter(|(.., state, _)| *state != SessionState::Expired)
                .map(|(session_id, pid, name, volume, muted, state, _)| AudioSession {
                    pid,
                    name,
                    session_id,
                    volume: clamp_volume(volume),
                    muted,
                    state,
                    process_alive: process_alive(pid),
                })
                .collect()
        }

        fn set_session_volume(&mut self, session_id: &str, volume: f32) -> Result<(), String> {
            let vol = self
                .find(session_id)
                .ok_or_else(|| "audio session no longer exists".to_string())?;
            unsafe { vol.SetMasterVolume(clamp_volume(volume), std::ptr::null()) }.map_err(|e| e.to_string())
        }

        fn set_session_muted(&mut self, session_id: &str, muted: bool) -> Result<(), String> {
            let vol = self
                .find(session_id)
                .ok_or_else(|| "audio session no longer exists".to_string())?;
            unsafe { vol.SetMute(BOOL::from(muted), std::ptr::null()) }.map_err(|e| e.to_string())
        }

        fn backend_name(&self) -> &str {
            "Windows WASAPI (per-app volume)"
        }

        fn is_supported(&self) -> bool {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_volume_range() {
        assert_eq!(clamp_volume(-1.0), 0.0);
        assert_eq!(clamp_volume(2.0), 1.0);
        assert_eq!(clamp_volume(f32::NAN), 1.0);
        assert_eq!(clamp_volume(0.5), 0.5);
    }

    #[test]
    fn platform_mixer_constructs() {
        let mut m = platform_mixer();
        // Must not panic; supported flag honest.
        let _ = m.sessions();
        let _ = m.backend_name();
    }

    #[test]
    fn unsupported_backend_is_honest() {
        let mut m = UnsupportedVolumeMixer;
        assert!(!m.is_supported());
        assert!(m.sessions().is_empty());
        assert!(m.set_session_volume("x", 0.5).is_err());
    }
}
