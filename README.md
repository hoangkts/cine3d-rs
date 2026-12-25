# `cine3d-rs` — Standalone Pure-Rust 3D Cinema Engine & MCP Server

[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![MCP](https://img.shields.io/badge/MCP-13%20Tools-blue)](docs/MCP-GUIDE.md)
[![FFmpeg](https://img.shields.io/badge/Export-H.264%20MP4%20%2B%2048kHz%20WAV-green)](https://ffmpeg.org/)
[![Styles](https://img.shields.io/badge/Catalog-630%2B%20Optical%20Styles-purple)](CATALOG-630-STYLES.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

**`cine3d-rs`** is a standalone, pure-Rust **3D Cinema & Optical Grade Engine** paired with a **13-tool MCP Server (`cine3d-mcp`)**. It lets AI agents (Claude, Cursor, Codex) browse 630+ optical/cinematic styles, author 3-layer JSON film specs (`cut.json` / `scene.json` / `score.json`), script procedural motion inside a **Rhai sandbox**, preview frames with PBR + ACES Filmic grading, and render native **MP4 + 48 kHz stereo WAV** films via FFmpeg—with **zero Node.js or browser dependency**.

> **Demo Clip / GIF:** *Embed a 10–15 second rendered MP4/GIF sample showcasing optical film grading and procedural camera movement.*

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

# Run test suite
cargo test --workspace

# Run MCP server (stdio)
./target/release/cine3d-mcp
```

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
