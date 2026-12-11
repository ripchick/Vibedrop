//! Discord Rich Presence over the local IPC endpoint (named pipe / Unix socket).
//!
//! Shows what VibeDrop is doing: the playing sound or track, its position and remaining time,
//! the edition and a short hint. Updates are pushed from the UI thread; the worker keeps the
//! activity fresh and reconnects automatically if Discord restarts.
//!
//! No driver, no network access and no Discord login are involved — this is only the local
//! IPC socket that Discord opens for Rich Presence clients.

use crossbeam_channel::{Receiver, Sender};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const CLIENT_ID: &str = "1569429358538526820";
const ACTIVITY_NAME: &str = "VibeDrop";
const RECONNECT_DELAY: Duration = Duration::from_secs(5);
const REFRESH_INTERVAL: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscordStatus {
    Unavailable,
    Connecting,
    Connected,
}

/// What kind of activity is being shown. Drives the RPC `type` field and the small badge text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    Sound,
    Music,
    Idle,
}

impl ActivityKind {
    fn rpc_type(self) -> u8 {
        match self {
            Self::Sound | Self::Music => 2, // "Listening"
            Self::Idle => 0,                // "Playing" (a quiet idle card)
        }
    }

    fn badge(self) -> &'static str {
        match self {
            Self::Sound => "Soundboard",
            Self::Music => "Music",
            Self::Idle => "Idle",
        }
    }
}

/// A single presence update. `started`/`ends_at` are Unix seconds; Discord draws a progress bar
/// when both are present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activity {
    pub kind: ActivityKind,
    pub details: Option<String>,
    pub state: Option<String>,
    pub started: Option<i64>,
    pub ends_at: Option<i64>,
    /// Edition/app version shown on the large icon.
    pub context: Option<String>,
}

impl Activity {
    pub fn idle(context: impl Into<String>) -> Self {
        Self {
            kind: ActivityKind::Idle,
            details: None,
            state: None,
            started: None,
            ends_at: None,
            context: Some(context.into()),
        }
    }

    pub fn playing(
        kind: ActivityKind,
        title: impl Into<String>,
        state: Option<String>,
        started: Option<i64>,
        ends_at: Option<i64>,
        context: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            details: Some(title.into()),
            state,
            started,
            ends_at,
            context: Some(context.into()),
        }
    }
}

pub struct DiscordPresence {
    tx: Sender<Activity>,
    status: Arc<Mutex<DiscordStatus>>,
}

impl DiscordPresence {
    /// Start the background worker. If Discord is not running it retries quietly.
    pub fn start() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded::<Activity>();
        let status = Arc::new(Mutex::new(DiscordStatus::Connecting));
        let worker_status = Arc::clone(&status);
        std::thread::Builder::new()
            .name("vibedrop-discord".to_string())
            .spawn(move || worker(rx, worker_status))
            .ok();
        Self { tx, status }
    }

    pub fn status(&self) -> DiscordStatus {
        *self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Non-blocking: the newest state always wins, the worker coalesces rapid updates.
    pub fn set(&self, activity: Activity) {
        let _ = self.tx.try_send(activity);
    }

    /// Show a quiet idle card instead of the last played sound.
    pub fn clear(&self, context: impl Into<String>) {
        self.set(Activity::idle(context));
    }
}

impl Drop for DiscordPresence {
    fn drop(&mut self) {
        // Best effort: the worker may already be between connections, but the socket closes
        // with the process anyway.
        self.clear("VibeDrop");
    }
}

enum Transport {
    #[cfg(windows)]
    Windows(std::fs::File),
    #[cfg(not(windows))]
    Unix(std::os::unix::net::UnixStream),
}

impl Read for Transport {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(windows)]
            Transport::Windows(f) => f.read(buf),
            #[cfg(not(windows))]
            Transport::Unix(s) => s.read(buf),
        }
    }
}

impl Write for Transport {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(windows)]
            Transport::Windows(f) => f.write(buf),
            #[cfg(not(windows))]
            Transport::Unix(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            #[cfg(windows)]
            Transport::Windows(f) => f.flush(),
            #[cfg(not(windows))]
            Transport::Unix(s) => s.flush(),
        }
    }
}

fn set_status(status: &Mutex<DiscordStatus>, value: DiscordStatus) {
    *status.lock().unwrap_or_else(|e| e.into_inner()) = value;
}

fn worker(rx: Receiver<Activity>, status: Arc<Mutex<DiscordStatus>>) {
    let pid = std::process::id();
    let mut last: Option<Activity> = None;
    loop {
        let mut stream = match connect() {
            Some(s) => s,
            None => {
                set_status(&status, DiscordStatus::Unavailable);
                std::thread::sleep(RECONNECT_DELAY);
                continue;
            }
        };
        set_status(&status, DiscordStatus::Connecting);
        if handshake(&mut stream).is_err() {
            tracing::debug!("discord: handshake failed, retrying");
            std::thread::sleep(RECONNECT_DELAY);
            continue;
        }
        set_status(&status, DiscordStatus::Connected);
        let mut last_sent = std::time::Instant::now() - REFRESH_INTERVAL;
        let mut last_sent_activity: Option<Activity> = None;
        loop {
            // Waking on updates avoids a busy loop while still refreshing the elapsed readout.
            if let Ok(activity) = rx.recv_timeout(Duration::from_millis(200)) {
                last = Some(activity);
            }
            let now = std::time::Instant::now();
            let changed = match (&last, &last_sent_activity) {
                (Some(a), Some(b)) => a != b,
                (Some(_), None) => true,
                (None, Some(_)) => true,
                (None, None) => false,
            };
            if changed || now.duration_since(last_sent) >= REFRESH_INTERVAL {
                let payload = last.as_ref().map(activity_json);
                if send_activity(&mut stream, pid, payload.as_deref()).is_err() {
                    tracing::debug!("discord: connection lost, reconnecting");
                    set_status(&status, DiscordStatus::Unavailable);
                    break;
                }
                last_sent = now;
                last_sent_activity = last.clone();
            }
        }
    }
}

fn nonce() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn write_frame(stream: &mut impl Write, opcode: u32, payload: &str) -> std::io::Result<()> {
    stream.write_all(&opcode.to_le_bytes())?;
    stream.write_all(&(payload.len() as u32).to_le_bytes())?;
    stream.write_all(payload.as_bytes())?;
    stream.flush()
}

/// Discord's local RPC handshake: `{"v":1,"client_id":"..."}` as opcode 0.
fn handshake(stream: &mut Transport) -> std::io::Result<()> {
    let payload = format!("{{\"v\":1,\"client_id\":\"{CLIENT_ID}\"}}");
    write_frame(stream, 0, &payload)
}

/// Build the activity JSON. All user-controlled text goes through `json_str`.
fn activity_json(activity: &Activity) -> String {
    let large_text = activity
        .context
        .clone()
        .unwrap_or_else(|| format!("VibeDrop · {}", activity.kind.badge()));
    let small_text = activity.kind.badge();
    let mut json = format!(
        "{{\"name\":{},\"type\":{},\"application_id\":{},\
         \"assets\":{{\"large_image\":\"logo\",\"large_text\":{},\
         \"small_image\":\"logo\",\"small_text\":{}}},\"instance\":true",
        json_str(ACTIVITY_NAME),
        activity.kind.rpc_type(),
        json_str(CLIENT_ID),
        json_str(&large_text),
        json_str(small_text),
    );
    if let Some(title) = &activity.details {
        json.push_str(&format!(",\"details\":{}", json_str(title)));
    }
    if let Some(state) = &activity.state {
        json.push_str(&format!(",\"state\":{}", json_str(state)));
    }
    match (activity.started, activity.ends_at) {
        (Some(started), Some(end)) if end > started => {
            json.push_str(&format!(",\"timestamps\":{{\"start\":{started},\"end\":{end}}}"));
        }
        (Some(started), _) => {
            json.push_str(&format!(",\"timestamps\":{{\"start\":{started}}}"));
        }
        _ => {}
    }
    json.push('}');
    json
}

fn send_activity(stream: &mut Transport, pid: u32, activity: Option<&str>) -> std::io::Result<()> {
    let activity = match activity {
        Some(json) => json.to_string(),
        None => "null".to_string(),
    };
    let payload = format!(
        "{{\"cmd\":\"SET_ACTIVITY\",\"nonce\":\"{}\",\"args\":{{\"pid\":{pid},\"activity\":{activity}}}}}",
        nonce()
    );
    write_frame(stream, 1, &payload)
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

#[cfg(windows)]
fn connect() -> Option<Transport> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use winapi::um::fileapi::{CreateFileW, OPEN_EXISTING};
    use winapi::um::handleapi::INVALID_HANDLE_VALUE;
    use winapi::um::winnt::{FILE_SHARE_READ, FILE_SHARE_WRITE, GENERIC_READ, GENERIC_WRITE};
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        let wide: Vec<u16> = OsString::from(path).encode_wide().chain(std::iter::once(0)).collect();
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            // SAFETY: the handle was just created successfully; we take ownership.
            let file = unsafe { std::fs::File::from_raw_handle(handle as _) };
            return Some(Transport::Windows(file));
        }
    }
    None
}

#[cfg(not(windows))]
fn connect() -> Option<Transport> {
    use std::os::unix::net::UnixStream;
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            candidates.push(std::path::PathBuf::from(dir));
        }
    }
    candidates.push(std::path::PathBuf::from("/tmp"));
    for dir in candidates {
        for i in 0..10 {
            if let Ok(stream) = UnixStream::connect(dir.join(format!("discord-ipc-{i}"))) {
                let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                return Some(Transport::Unix(stream));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_json_escapes_user_text() {
        let a = Activity::playing(
            ActivityKind::Sound,
            "a \"quote\" & <tag>",
            Some("C:\\music".to_string()),
            Some(100),
            Some(145),
            "VibeDrop 0.30.0",
        );
        let json = activity_json(&a);
        assert!(json.contains("\\\"quote\\\""));
        assert!(json.contains("C:\\\\music"));
        assert!(json.contains("\"start\":100,\"end\":145"));
        assert!(json.contains("Soundboard"));
    }

    #[test]
    fn idle_activity_has_no_timestamps() {
        let json = activity_json(&Activity::idle("VibeDrop"));
        assert!(!json.contains("timestamps"));
        assert!(json.contains("\"type\":0"));
    }
}
