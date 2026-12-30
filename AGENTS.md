# AGENTS.md

## Project overview

`halfguru` is a Rust CLI that fetches GitHub stats and renders a neofetch-style SVG profile card. It reads `config/profile.toml` and `config/ascii.txt`, queries the GitHub GraphQL API, and writes a dark and a light SVG to the repo root for embedding in `README.md`.

## Commands

- Build: `cargo build --release`
- Run (needs token): `ACCESS_TOKEN=... cargo run --release`
  - PowerShell: `$env:ACCESS_TOKEN = "..."; cargo run --release`
- Common flags: `--config <path>`, `--out-dir <dir>`, `--theme <name>`, `--mode dark|light|both`, `--ascii <path>`, `--check`, `--list-themes`
- Offline run from a stats fixture (no token): `cargo run -- --stats preview/stats.json --out-dir preview`
- Test all: `cargo test`
- Test one pattern: `cargo test <pattern>`
- Format: `cargo fmt`
- Lint (must be clean): `cargo clippy --all-targets --all-features --locked -- -D warnings`
- Pre-commit hook: `git config core.hooksPath .githooks` (runs `cargo fmt --check`)

`cargo test` does not need `ACCESS_TOKEN` or network access. The generator writes `dark_mode.svg` and `light_mode.svg` to the current directory.

## Repo map

| Path | Purpose |
|------|---------|
| `src/main.rs` | Entry point: load config, fetch stats, write both SVGs |
| `src/github.rs` | GraphQL client, retry logic, `Stats` and `LocStats` |
| `src/svg.rs` | Layout, ASCII coloring, text escaping, SVG rendering |
| `src/config.rs` | TOML config schema and tests |
| `src/theme.rs` | Color palettes (`matrix`, `gruvbox`, `nord`, `dracula`, `monokai`, `catppuccin`, `synthwave`, `ayu`, `github`) |
| `config/profile.toml` | Profile content (published verbatim in the SVG) |
| `config/ascii.txt` | jp2a-generated ASCII art |
| `.github/workflows/build.yaml` | CI: tests/fmt/clippy; regenerates and commits SVGs on push/schedule |

## Rules

- Always run `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` before finishing a change.
- Add or update tests for changed behavior. Keep tests off the network; mock the HTTP layer rather than calling GitHub.
- `dark_mode.svg` and `light_mode.svg` are generated artifacts. Do not hand-edit them; regenerate with the CLI or let CI update them.
- Keep generated SVG text XML-escaped. Config values can contain arbitrary text.
- Use `anyhow` for fallible application paths; avoid silent fallbacks for missing files or invalid config.
- Prefer small, focused modules; no new dependency unless it clearly earns its place.

## Boundaries

- Never read, print, or commit `ACCESS_TOKEN` or other secrets. The token comes from the environment only.
- `config/profile.toml` and its contact fields are public output. Do not put secrets there.
- Ask before changing CI secrets, workflow push/permission behavior, the committed SVG filenames, or the `config/profile.toml` schema (breaking existing configs).
- Do not weaken existing CI gates (`cargo test`, `cargo fmt --check`, `cargo clippy -D warnings`) to make a change pass.

## Pull requests

- One logical change per PR; imperative commit/PR titles.
- CI must pass: `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`.
- State what changed and how it was verified in the PR description.
