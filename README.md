<p align="center">
  <img src="resources/linux/dictator.png" width="96" height="96" alt="Dictator" />
</p>

<h1 align="center">Dictator</h1>

<p align="center">
  Fast, lightweight, cross-platform voice dictation powered by remote Speech-to-Text APIs.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black" alt="MIT License" /></a>
</p>

---

Hold a hotkey, speak, release — Dictator transcribes your voice through any OpenAI-compatible Speech-to-Text endpoint and pastes the result straight into whatever app you're typing in.

No multi-gigabyte local model downloads. No bloated background services. Just a fast native Rust desktop app with a minimal monochrome interface and a live GPU Dot-scope HUD capsule.

## Why Dictator

- **Remote-only by design** — Connects directly to **Groq**, **OpenAI**, or any **Custom OpenAI-compatible** endpoint (including keyless local or LAN servers). Dynamic `/models` discovery with static fallback, manual model IDs, and built-in connection testing.
- **Native & lightweight** — Pure Rust desktop UI with low memory footprint across **Windows**, **macOS**, and **Linux**.
- **Stays out of your way** — Global hotkeys (Hold, Toggle, double-tap, Paste Last), live top-of-screen Dot-scope HUD capsule, subtle recording sound cues, microphone selector, audio ducking, clipboard-safe auto-paste, and Launch at Login.
- **Searchable History** — Review, search, and copy past dictations anytime.

## Supported Providers

| Provider | Default Endpoint | Default Model | API Key |
| --- | --- | --- | --- |
| **Groq** | `https://api.groq.com/openai/v1` | `whisper-large-v3` | Required (`GROQ_API_KEY` or in-app) |
| **OpenAI** | `https://api.openai.com/v1` | `gpt-4o-mini-transcribe` | Required (`OPENAI_API_KEY` or in-app) |
| **Custom** | User-defined OpenAI-compatible `/v1` URL | `whisper-1` or any model ID | Optional for `localhost` / private LAN |

## Installation

Download the latest installer or package for your OS from the **Releases** page:

- **Windows (x64)**: `dictator-setup-windows-x64.exe` (installer) or `dictator-windows-x64.zip` (portable)
- **macOS (Apple Silicon & Intel)**: `Dictator-macos-arm64.dmg` / `Dictator-macos-x64.dmg`
- **Linux (x64)**: `dictator-linux-amd64.deb` or `dictator-linux-x64.tar.gz`

All release assets are published with `SHA256SUMS.txt`.

> **First launch (unsigned builds):** Release binaries are not yet notarized or Authenticode-signed.
> - **macOS:** After dragging `Dictator.app` to `/Applications`, clear the quarantine flag once:
>   ```bash
>   xattr -dr com.apple.quarantine /Applications/Dictator.app
>   ```
> - **Windows:** If SmartScreen appears, click **More info** → **Run anyway**.

## Building from Source

Requires the [Rust toolchain](https://rustup.rs/) **1.85+** (edition 2024).

### Linux system libraries (Ubuntu / Debian)

```bash
sudo apt-get install -y \
  libasound2-dev libssl-dev libxkbcommon-dev \
  libwayland-dev libx11-dev libxcb1-dev pkg-config
```

### Build

```bash
cargo build --release --bin dictator
```

On Windows, also build the console shim (`dictator.com`):

```bash
cargo build --release -p dictator-console
```

### Run tests

```bash
cargo test --bin dictator remote_speech::tests
```

## License

MIT — see [LICENSE](LICENSE).
