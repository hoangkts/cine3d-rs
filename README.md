# `cine3d-rs` — Standalone Pure-Rust 3D Cinema Engine & MCP Server

[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![MCP](https://img.shields.io/badge/MCP-13%20Tools-blue)](docs/MCP-GUIDE.md)
[![FFmpeg](https://img.shields.io/badge/Export-H.264%20MP4%20%2B%2048kHz%20WAV-green)](https://ffmpeg.org/)
[![Styles](https://img.shields.io/badge/Catalog-630%2B%20Optical%20Styles-purple)](CATALOG-630-STYLES.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

**`cine3d-rs`** is a standalone, pure-Rust **3D Cinema & Optical Grade Engine** paired with a **13-tool MCP Server (`cine3d-mcp`)**. It lets AI agents (Claude, Cursor, Codex) browse 630+ optical/cinematic styles, author 3-layer JSON film specs (`cut.json` / `scene.json` / `score.json`), script procedural motion inside a **Rhai sandbox**, preview frames with PBR + ACES Filmic grading, and render native **MP4 + 48 kHz stereo WAV** films via FFmpeg—with **zero Node.js or browser dependency**.

## Rendered Optical 3D Demo

Rendered natively with `./target/release/cine3d render-final` using **Style `#503 · Wet streets at night`** (1280×720, 24 fps, 12.0s / 288 frames, multi-threaded SDF PBR + ACES Filmic optical grade + Rhai procedural motion + 48 kHz stereo WAV synth + FFmpeg H.264/AAC export):

![cine3d-rs 12s Optical 3D Demo GIF](docs/media/cine3d-demo.gif)

### Native 1280×720 Rendered Keyframe

![cine3d-rs Native 1280x720 Optical Keyframe](docs/media/cine3d-frame.png)

---

## Architecture

```mermaid
flowchart LR
    Agent["AI Agent<br/>(Claude / Cursor / Codex)"] <-->|"MCP (13 tools)"| MCP["cine3d-mcp<br/>(Rust MCP Server)"]
    MCP --> Schema["cine3d-schema<br/>(cut / scene / score JSON)"]
    Schema --> Engine["cine3d-engine<br/>(SDF PBR + Optical Grade + Rhai + Rayon)"]
    Engine --> Audio["48 kHz Stereo WAV Synth"]
    Engine --> Web["Standalone WebGL2<br/>cinema-player.html"]
    Engine --> FF["FFmpeg (libx264 + AAC)<br/>final.mp4"]
```

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `crates/cine3d-schema` | Typed schemas & validation for `cut.json`, `scene.json`, and `score.json` |
| `crates/cine3d-engine` | Multi-threaded (`rayon`) SDF PBR renderer, ACES Filmic optical grade, Rhai 80/20 sandbox (10k-op limit), 48 kHz stereo WAV synthesizer |
| `crates/cine3d-cli` | Standalone CLI (`cine3d`) for style lookup, film scaffolding, WebGL2 export, and rendering |
| `crates/cine3d-mcp` | MCP server (`cine3d-mcp`) exposing 13 tools for AI-directed filmmaking and async render jobs |

## Quickstart

**Requirements:** Rust 1.89+, FFmpeg (with `libx264` & AAC), and `ffprobe`.

```bash
# Build standalone release binaries
cargo build --release

# Run test suite (45 passed, 0 failed; 1 FFmpeg integration test ignored by default)
cargo test --workspace

# Run FFmpeg integration test (requires ffmpeg/ffprobe on PATH — 1 passed)
cargo test --workspace -- --ignored

# Run MCP server (stdio)
./target/release/cine3d-mcp
```

### Verified Workspace Test Results

| Crate | Command | Result |
| :--- | :--- | :--- |
| `cine3d-schema` | `cargo test --workspace` | **8 passed**, 0 failed |
| `cine3d-engine` | `cargo test --workspace` | **26 passed**, 0 failed *(+1 FFmpeg integration test verified via `-- --ignored`)* |
| `cine3d-mcp` | `cargo test --workspace` | **10 passed**, 0 failed |
| `cine3d-cli` | `cargo test --workspace` | **1 passed**, 0 failed |
| **Workspace Total** | `cargo test --workspace` (+ `-- --ignored`) | **45 passed** default / **46 passed** including FFmpeg E2E, **0 failed** |

See **[`docs/MCP-GUIDE.md`](docs/MCP-GUIDE.md)** for full Claude Desktop / Cursor / Claude Code setup and the complete 13-tool reference.  
Browse the full optical style library in **[`CATALOG-630-STYLES.md`](CATALOG-630-STYLES.md)**.

## Credits & Attribution

The 630-style catalog and optical grading inspiration are adapted from [`petergpt/cpp-3d-styles`](https://github.com/petergpt/cpp-3d-styles) (MIT License — preserved in [`data/CPP-3D-STYLES-MIT-LICENSE.txt`](data/CPP-3D-STYLES-MIT-LICENSE.txt)).

## License

Released under the [MIT License](LICENSE).

---

### Want a Custom AI Media Pipeline or MCP Server?

I build high-performance **Rust/TypeScript/Python MCP servers** and automated media/3D rendering tools for creative teams and startups.  
Reach out via [GitHub (`@hoangkts`)](https://github.com/hoangkts).
