<div align="center">

<img src="assets/icon.png" alt="VibeDrop" width="110">

# VibeDrop 2.0

**A free, open-source soundboard & music hub for voice chats.**

Your headphones hear the sound — the voice chat hears it through a second microphone route.
Build a sound library, import music from Spotify, and find new tracks online.

[![CI](https://github.com/ripchick/Vibedrop/actions/workflows/ci.yml/badge.svg)](https://github.com/ripchick/Vibedrop/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.80+](https://img.shields.io/badge/Rust-1.80%2B-orange.svg)](https://www.rust-lang.org/)
[![Windows · Linux · macOS](https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20%C2%B7%20macOS-lightgrey.svg)](#quick-start)

[English](README.md) · [Русский](README.ru.md)

</div>

---

## ✨ What you get

| | |
|:---|:---|
| **🎛 Soundboard** | WAV / MP3 / MP4 / M4A library, favourites, search, duplicate detection, per-sound hotkeys and instant stop. |
| **🎧 Dual output** | Preview in your headphones and send the same audio to Discord through a virtual microphone route. |
| **🎵 Music** | Spotify track & album imports, album queues, repeat modes and per-track download status. |
| **🔎 Online search** | Find tracks by title *or a remembered lyric* on YouTube and SoundCloud, then add them to your library. |
| **🎚 Audio tools** | Software mixer with limiter and soft clipper, volume mixer, visualizer and lyrics. |
| **⌨️ Global hotkeys** | Trigger sounds and playback from anywhere; conflicts and unavailable hotkeys are reported, never silently ignored. |
| **🎨 Make it yours** | Three themes, arbitrary accent colour, corner radius, font size and per-panel visibility — applied instantly. |
| **🔐 Your data stays yours** | Library, settings and history live in your user profile; export/import a backup at any time. |
| **💬 Discord Rich Presence** | Shows what you are listening to while a sound plays. |

## 📦 Choose your edition

VibeDrop 2.0 is **one shared Rust core, three standalone apps**. They use compatible data formats
and a common data root, keep separate settings, and can run at the same time.

| Edition | Executable | Best for |
|:---|:---|:---|
| **VibeDrop Experimental** | `vibedrop-experimental.exe` | The full audio hub: soundboard, music, online search, visualizer, lyrics, volume mixer, mini player, history and playlists |
| **VibeDrop Music** | `vibedrop-music.exe` | A standalone music player — no soundboard extras |
| **VibeDrop Tab** | `vibedrop-tab.exe` | A lightweight soundboard with a volume mixer — no music modules |

> All three are in the release archive. On Windows, per-user data lives in
> `%LOCALAPPDATA%\VibeDrop\VibeDrop\data`; on macOS it is `~/Library/Application Support/`.

## 🔎 New: online music search

The **Music → Search** page has two modes: **In your library** (filter your tracks by title) and
**YouTube + SoundCloud** (public search).

1. Open **Music → Search** and switch to **YouTube + SoundCloud**.
2. Type a song title — or a fragment of a lyric you remember — and press **Search online** (or Enter).
3. Results show title, artist, source and duration. Click **Add to library** on the one you want.
4. Play it right away; the same download pipeline converts it to MP3 into your music cache.

Search runs in the background and returns up to five results per source. No Spotify account is
needed for search itself — Spotify links remain an optional way to import accurate metadata.
Just like music downloads, search needs **yt-dlp** (path can be set in Music settings) and **ffmpeg**
for conversion. More details in [`docs/MUSIC.md`](docs/MUSIC.md).

## 📸 Screenshots

| Library | Favourites |
|:---:|:---:|
| <img src="docs/screenshots/library.png" alt="Library" width="430"> | <img src="docs/screenshots/favorites.png" alt="Favourites" width="430"> |

| History | Settings |
|:---:|:---:|
| <img src="docs/screenshots/history.png" alt="History" width="430"> | <img src="docs/screenshots/settings.png" alt="Settings" width="430"> |

## 🚀 Quick start

**Windows** — unpack the release zip and run the edition you want (`vibedrop-experimental.exe`
for the full experience). No driver or installer is bundled. For voice-chat routing, install the
free [VB-CABLE](https://vb-audio.com/Cable/) yourself and select `CABLE Input` as the microphone
route, then run the built-in route test. See the [audio routing guide](docs/AUDIO_ROUTING.md).

**Linux** — build from source (see below); PipeWire / PulseAudio virtual sources can be created
without installing a driver. **macOS** — unpack the release tarball; the binary is unsigned, so
right-click → **Open** or run `xattr -d com.apple.quarantine vibedrop` before the first launch.

<details>
<summary><b>How the audio routing works</b></summary>

- **Local playback** always works out of the box. Sounds are decoded once and mixed in software
  (limiter + soft clipper, independent volume per sound and route, instant stop).
- **Voice chats** use your OS's own facilities: a virtual cable on Windows
  ([VB-CABLE](https://vb-audio.com/Cable/)), PipeWire/PulseAudio sources on Linux. VibeDrop
  detects installed cables, shows the recording side to use and runs a route test — it never
  downloads or runs installers for you.
- **Your microphone** can optionally be mixed into the microphone route. The physical mic is
  only opened on request, never as an output, and the route's own recording side is rejected as
  a voice source to prevent feedback loops.
- VibeDrop ships **no audio driver and never modifies system audio components**.

Read the full guide in [`docs/AUDIO_ROUTING.md`](docs/AUDIO_ROUTING.md).

</details>

<details>
<summary><b>Installing &amp; building from source</b></summary>

Requirements: Rust 1.80+ (stable, edition 2021). On Linux you also need ALSA and GUI libraries:
`libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-dev libwayland-dev` on Ubuntu.

```sh
rustup component add rustfmt clippy   # once
cargo fmt --all
cargo test --all-targets
cargo build --release
```

Binaries appear in `target/release/`: `vibedrop-experimental`, `vibedrop-music`, `vibedrop-tab`.

CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, `cargo test` and `cargo clippy -D warnings`
on Windows and Ubuntu; no real audio device is needed for the tests.

Distro packages are prepared but not published yet: [Arch](packaging/arch/PKGBUILD),
[Debian](packaging/debian), [RPM](packaging/rpm/vibedrop.spec) — see [`packaging/README.md`](packaging/README.md).
Android is experimental: the code compiles for `aarch64-linux-android`, but the APK still needs a
custom entry point — see [`android/README.md`](android/README.md).

</details>

<details>
<summary><b>Known limitations</b></summary>

- Program audio cannot reach a microphone without a virtual device; without one VibeDrop says so
  plainly and local playback still works.
- Linux GUI/runtime behaviour has not been verified on the target OS yet (development happens on
  Windows) — reproducible reports and PRs are very welcome.
- Global hotkeys on Linux depend on the desktop environment; some Wayland compositors disallow them.
- `soundpad://` compatibility covers the link subset validated by tests; exotic third-party links
  are not guaranteed, and unsupported actions are rejected.
- The microphone-route test tone is audible in your voice chat — that is how the route is verified.
- Global hotkeys and `soundpad://` registration are not available on Android.

</details>

## 📚 Documentation

- [Music section &amp; download tools](docs/MUSIC.md)
- [Audio routing](docs/AUDIO_ROUTING.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Progress](PROGRESS.md) · [Changelog](CHANGELOG.md)

Found a bug? Open an issue with your OS, audio setup, the exact message and reproduction steps —
[templates are here](.github/ISSUE_TEMPLATE).

## 🙏 Acknowledgements

VibeDrop is an independent open-source project (Apache-2.0) and is **not** the original Soundpad
program. Soundpad is a trademark of its respective owner; this project is not affiliated with or
endorsed by that owner. VB-CABLE is a freeware product of VB-Audio, is not included here, and
VB-Audio is not affiliated with this project. All other trademarks belong to their respective owners.

Thanks to everyone who helps — see [`.github/CONTRIBUTORS.md`](.github/CONTRIBUTORS.md) and
[@kolokolbobo-ship-it](https://github.com/kolokolbobo-ship-it).
