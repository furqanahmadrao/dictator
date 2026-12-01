# AGENTS.md — Dictator Repository Guidelines

## Product Scope & Architecture
- **Dictator** is a cross-platform (**Windows**, **macOS**, **Linux**) native Rust desktop app for **remote-only** voice dictation via OpenAI-compatible Speech-to-Text APIs (Groq, OpenAI, Custom).
- **UI**: Minimal monochrome Rune UI with **General** and **History** sidebar panes only (`Pane::shown` in `src/rune_ui/sidebar.rs`), top-of-screen GPU Dot-scope HUD capsule, and bundled audio feedback cues. Do not re-enable hidden upstream panes or local C++/model downloads.
- **No external auto-updater**: Releases are distributed exclusively via GitHub Releases (`furqanahmadrao/dictator`). Keep `Updater::start()` permanently disabled and never add outbound requests to third-party manifest servers.
- **Canonical App / Bundle ID**: `io.github.dictator.desktop` across all platforms (macOS `Info.plist` & fallbacks, Linux XDG portal/desktop/icons/autostart, Windows single-instance event). Keep all platforms aligned.

## Commit Conventions
- Follow **Conventional Commits**: `<type>: <short imperative summary>` (≤ 50 chars, no trailing period).
  - Allowed types: `feat`, `fix`, `refactor`, `perf`, `docs`, `ci`, `build`, `test`, `chore`.
  - Example: `feat: add Deepgram OpenAI-compatible preset`
  - Example: `fix: prevent double paste on Wayland`
- Keep commits focused and atomic. Never commit `target/`, `dist/`, or secrets.

## Versioning & Release Strategy
- **SemVer 2.0.0**: `MAJOR.MINOR.PATCH` (`0.1.x` patches, `0.x.0` minor features, `1.0.0` stable).
- **Git tags & GitHub Release titles**: `v<version>` only (e.g., `v0.1.0`) — do **not** include the app name in the release title.
- **Release asset filenames**: Always **versionless** so `.../releases/latest/download/<asset>` links remain permanent:
  - Windows: `dictator-setup-windows-x64.exe`, `dictator-windows-x64.zip`
  - macOS: `Dictator-macos-arm64.dmg`, `Dictator-macos-x64.dmg`
  - Linux: `dictator-linux-amd64.deb`, `dictator-linux-x64.tar.gz`
  - Checksums: `SHA256SUMS.txt`
- **Binary & package version metadata**: Bump `version` in `Cargo.toml` on release; `.github/workflows/release.yml` injects `HEX_VERSION` from the tag into all builds, `Info.plist`, Inno Setup, and `.deb` control metadata.

## Cross-Platform & CI Guardrails
- CI runs on `ubuntu-24.04`, `windows-latest`, and `macos-26` (required by `apple-metal` / Xcode 26 SDK).
- Always keep `#[cfg(target_os = "...")]` imports and helpers cleanly gated so `cargo clippy --bin dictator -- -D warnings` passes with **zero warnings** on all 3 OSes.
- Keep LF line endings (enforced by `.gitattributes`) and executable (`100755`) permissions on `packaging/linux/build-deb.sh` and `packaging/linux/refresh-desktop.sh`.
- Before pushing, verify locally:
  ```bash
  cargo fmt --all --check
  cargo clippy --bin dictator -- -D warnings
  cargo clippy -p scrawl-router -p transcribe-cpp -- -D warnings
  cargo test --bin dictator remote_speech::tests
  cargo test -p transcribe-cpp -p dictator-console
  ```
- When changing any user-facing text in `src/desktop/i18n/`, update both the translation tables and call sites, then verify with `cargo test --bin dictator desktop::i18n`.