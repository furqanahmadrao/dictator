# Contributing to Dictator

Thanks for your interest in contributing to Dictator!

## Local Development

1. Install the latest stable Rust toolchain via [rustup](https://rustup.rs/).
2. On Linux (Ubuntu/Debian), install the required system headers:
   ```bash
   sudo apt-get install -y \
     libasound2-dev libssl-dev libxkbcommon-dev \
     libwayland-dev libx11-dev libxcb1-dev pkg-config
   ```
3. Verify formatting, lints, and tests before opening a pull request:
   ```bash
   cargo fmt --all --check
   cargo clippy --bin dictator -- -D warnings
   cargo test --bin dictator remote_speech::tests
   ```

## Conventions

- Keep pull requests focused and small.
- Follow standard Rust formatting (`cargo fmt`) and keep `clippy -- -D warnings` clean.
- Use clear, imperative commit messages (e.g., `feat: ...`, `fix: ...`, `chore: ...`).
- Never commit API keys, tokens, or local build artifacts (`target/`, `dist/`).
