# `cine3d-mcp` Integration Guide

This guide shows how to build `cine3d-rs` locally and connect the **`cine3d-mcp`** stdio MCP server to AI coding/creative agents such as Claude Desktop, Claude Code, Cursor, or OpenAI Codex.

## 1. Prerequisites

- **Rust 1.89+** (`cargo`)
- **FFmpeg** (with `libx264` and `AAC`) and **`ffprobe`** on your `PATH`

## 2. Build Release Binaries

```bash
cargo build --release
```

This produces two standalone native binaries (no Node.js or browser required):
- `target/release/cine3d` (or `cine3d.exe` on Windows) — CLI director & renderer
- `target/release/cine3d-mcp` (or `cine3d-mcp.exe` on Windows) — stdio MCP server exposing 13 tools

## 3. MCP Client Configuration

### Claude Desktop / Cursor (`mcp_config.json`)

```json
{
  "mcpServers": {
    "cine3d": {
      "command": "/path/to/cine3d-rs/target/release/cine3d-mcp"
    }
  }
}
```

### Claude Code

```bash
claude mcp add cine3d -- /path/to/cine3d-rs/target/release/cine3d-mcp
```

### Remote HTTP Gateway (Optional)

If you wrap `cine3d-mcp` behind a remote Streamable HTTP MCP gateway (e.g., `https://mcp.example.com/api/mcp/cine3d`), authenticate requests with a Bearer token and pass short project names for `project_dir`.

## 4. Available MCP Tools (13 Tools)

| Tool | Purpose |
| :--- | :--- |
| Catalog / taxonomy lookup | Browse style families, moods, lighting, camera, movement, and scale tags |
| `search_style_presets` | Filter the 630+ cinematic style catalog by keyword, number (`#1..#630`), or tag |
| `get_style_recipe` | Return full `FilmGrade`, Rhai 80/20 suggestions, and director prompt template for a preset |
| `scaffold_short_film` | Generate `cut.json`, multi-shot `scene.json`, 48 kHz `score.json`, and `cinema-player.html` |
| `read_project_files` | Inspect JSON layers, player link, and rendered PNG/WAV/MP4 artifacts |
| `write_project_files` | Update `cut.json`, `scene.json`, or `score.json` with immediate validation |
| `validate_project` | Validate 3-layer JSON schemas, `aac_preroll`, and Rhai sandbox compilation (10,000-op cap) |
| `export_web_cinema` | Export a standalone WebGL2 cinema player HTML package |
| `render_frame` | Render a single PBR + ACES Filmic preview PNG for visual inspection |
| `render_shot_preview` | Render a shot's PNG sequence + 48 kHz WAV (+ `preview.mp4`) |
| `start_render_job` | Launch an asynchronous background MP4 render job and return a `job_id` |
| `get_render_job_status` | Poll `frames_done/total_frames`, progress %, and final `mp4_url` |
| `render_final` | Synchronous end-to-end render for short clips (`< 48` frames) |

## 5. Material Surface Presets (`scene.json`)

Set `material.surface` to `"auto"` or explicitly choose: `"wet_asphalt"`, `"granite"`, `"concrete"`, `"brick"`, `"wood"`, `"water"`, `"glass"`, `"window_grid"`, `"brushed_metal"`, `"foliage"`, `"ceramic"`, `"plaster"`, `"emissive_lens"`, or `"matte_clay"`.

Additional controls: `material.wetness` (`0..1`), `material.bump_strength` (`0..1.5`), `material.blend_k`, `background.rain_intensity` (`0..1`), `background.ground_surface`, and `background.haze_strength`.
