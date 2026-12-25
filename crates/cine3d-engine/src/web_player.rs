use anyhow::Context;
use cine3d_schema::{load_project, validate_project, ProjectSpec, SceneSpec};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebCinemaReport {
    pub ok: bool,
    pub title: String,
    pub shots: usize,
    pub total_frames: u32,
    pub duration_sec: f32,
    pub output_html: String,
    pub file_size_bytes: u64,
}

fn escape_html_text(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_json_for_script_tag(json_str: &str) -> String {
    json_str
        .replace("</", "<\\/")
        .replace("<!--", "\\u003c!--")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Only advertise a completed local render at least as new as its inputs.
/// This is a freshness check for the standard project layout, not an ACL.
pub fn current_mp4(dir: &Path) -> Option<PathBuf> {
    let path = dir.join("cinema/final.mp4");
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let published = meta.modified().ok()?;
    for name in ["cut.json", "scene.json", "score.json"] {
        match fs::metadata(dir.join(name)) {
            Ok(input) if input.is_file() && input.modified().ok()? <= published => (),
            Err(err) if name == "score.json" && err.kind() == std::io::ErrorKind::NotFound => (),
            _ => return None,
        }
    }
    Some(path)
}

/// Self-contained 3D preview with native playback on supported HTTP routes.
/// The scene, graphics context and audio engine are initialized only on demand.
pub fn render_web_cinema_html(project: &ProjectSpec) -> anyhow::Result<String> {
    let total_frames: u32 = project.cut.shots.iter().map(|s| s.frames).sum();
    let fps = project.cut.fps.max(1);
    let duration_sec = (total_frames as f32) / (fps as f32);

    let mut scenes_ordered: Vec<&SceneSpec> = project.scenes.values().collect();
    scenes_ordered.sort_by(|a, b| a.id.cmp(&b.id));

    let payload = serde_json::json!({
        "cut": &project.cut,
        "scenes": scenes_ordered,
        "score": &project.score,
        "meta": {
            "total_frames": total_frames,
            "duration_sec": duration_sec,
            "shots": project.cut.shots.len(),
            "engine": "Cine3D WebGL2 Rasterized PBR Cinema Engine v3"
        }
    });
    let safe_json = escape_json_for_script_tag(&serde_json::to_string(&payload)?);
    let safe_title = escape_html_text(&project.cut.title);

    let seconds = duration_sec.ceil() as u32;
    let duration = format!("{}:{:02} · {fps} fps", seconds / 60, seconds % 60);
    let ready = if current_mp4(&project.root_dir).is_some() {
        "yes"
    } else {
        "no"
    };
    // Never run template substitutions over user-controlled titles or scene data.
    let (head, tail) = HTML_TEMPLATE.split_once("__CINE3D_PAYLOAD__").unwrap();
    let mut html = head
        .replace("__CINE3D_WATCH__", include_str!("watch.html"))
        .replace("__CINE3D_READY__", ready)
        .replace("__CINE3D_DURATION__", &duration)
        .replace("__CINE3D_TITLE__", &safe_title);
    html.push_str(&safe_json);
    html.push_str(tail);

    Ok(html)
}

fn publish_html(dest: &Path, html: &str) -> std::io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let tmp = dest.with_extension(format!(
        "html.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::File::options().write(true).create_new(true).open(&tmp)?;
    let result = file.write_all(html.as_bytes());
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, dest));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// A background CLI render can finish long after the MCP exported the player.
/// Refresh only the managed player, leaving custom --out files alone.
pub(crate) fn refresh_after_render(dir: &Path, project: &ProjectSpec) -> anyhow::Result<()> {
    let dest = dir.join("cinema-player.html");
    // Respect older SDF players, locally customized pages and nonstandard exports.
    if !fs::symlink_metadata(&dest).is_ok_and(|m| m.is_file()) || current_mp4(dir).is_none() {
        return Ok(());
    }
    let mut prefix = vec![0; PLAYER_HEADER.len()];
    let mut file = fs::File::open(&dest)?;
    if file.read_exact(&mut prefix).is_ok() && prefix == PLAYER_HEADER.as_bytes() {
        drop(file);
        publish_html(&dest, &render_web_cinema_html(project)?)?;
    }
    Ok(())
}

pub fn export_web_cinema(
    project_dir: &Path,
    out_path: Option<&Path>,
) -> anyhow::Result<WebCinemaReport> {
    let report = validate_project(project_dir);
    if !report.ok {
        anyhow::bail!("Project validation failed: {:?}", report.issues);
    }
    let project = load_project(project_dir).context("Failed to load project for web cinema")?;
    let html = render_web_cinema_html(&project)?;

    let dest: PathBuf = match out_path {
        Some(p) => p.to_path_buf(),
        None => project_dir.join("cinema-player.html"),
    };
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    publish_html(&dest, &html)?;

    let meta = fs::metadata(&dest)?;
    Ok(WebCinemaReport {
        ok: true,
        title: project.cut.title.clone(),
        shots: project.cut.shots.len(),
        total_frames: report.total_frames,
        duration_sec: report.duration_sec,
        output_html: dest.display().to_string(),
        file_size_bytes: meta.len(),
    })
}

const PLAYER_HEADER: &str = "<!DOCTYPE html>\n<!-- Cine3D on-demand player v1 -->";

const HTML_TEMPLATE: &str = r####"<!DOCTYPE html>
<!-- Cine3D on-demand player v1 -->
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <title>__CINE3D_TITLE__ — Cine3D</title>
  <style>
    :root {
      color-scheme: dark;
      --bg: #07090e;
      --panel: rgba(14, 18, 28, 0.90);
      --border: rgba(148, 163, 184, 0.22);
      --text: #e2e8f0;
      --muted: #94a3b8;
      --accent: #38bdf8;
    }
    * { box-sizing: border-box; }
    html, body {
      margin: 0;
      padding: 0;
      width: 100%;
      height: 100dvh;
      overflow: hidden;
      background: var(--bg);
      color: var(--text);
      font-family: system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif;
      -webkit-font-smoothing: antialiased;
    }
    .cinema-root {
      display: flex;
      flex-direction: column;
      width: 100%;
      height: 100dvh;
      overflow: hidden;
    }
    .stage-wrap {
      position: relative;
      flex: 1;
      min-height: 0;
      display: flex;
      align-items: center;
      justify-content: center;
      background: radial-gradient(circle at 50% 45%, #111827 0%, #05070b 100%);
      overflow: hidden;
    }
    canvas#gl-stage {
      display: block;
      width: 100%;
      height: 100%;
      object-fit: contain;
      background: #000;
      box-shadow: 0 24px 60px rgba(0, 0, 0, 0.72);
    }
    .hud-top {
      position: absolute;
      top: 10px;
      left: 12px;
      right: 12px;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      pointer-events: none;
      z-index: 5;
    }
    .pill {
      pointer-events: auto;
      min-width: 0;
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 6px 11px;
      border-radius: 999px;
      background: rgba(10, 14, 23, 0.76);
      border: 1px solid var(--border);
      backdrop-filter: blur(10px);
      font-size: 12px;
      line-height: 1.2;
      color: var(--text);
    }
    #hud-perf { flex: none; white-space: nowrap; }
    .dot-live {
      flex: none;
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: #10b981;
      box-shadow: 0 0 8px #10b981;
    }
    .badge-shot {
      color: var(--accent);
      font-weight: 600;
      max-width: 48vw;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .diag-box {
      position: absolute;
      inset: 16px;
      display: none;
      align-items: center;
      justify-content: center;
      background: rgba(8, 12, 20, 0.94);
      border: 1px solid rgba(248, 113, 113, 0.45);
      border-radius: 12px;
      padding: 20px;
      z-index: 20;
      font-family: ui-monospace, monospace;
      font-size: 13px;
      white-space: pre-wrap;
      overflow: auto;
      color: #fca5a5;
    }
    .controls {
      flex-shrink: 0;
      max-height: 42dvh;
      overflow-y: auto;
      background: var(--panel);
      border-top: 1px solid var(--border);
      padding: 8px 12px calc(8px + env(safe-area-inset-bottom));
      display: flex;
      flex-direction: column;
      gap: 7px;
      z-index: 6;
    }
    .timeline-row {
      display: flex;
      align-items: center;
      gap: 10px;
    }
    .time-readout {
      font-family: ui-monospace, monospace;
      font-size: 11px;
      color: var(--muted);
      min-width: 96px;
      text-align: right;
    }
    .scrubber-wrap {
      position: relative;
      flex: 1;
      min-width: 0;
      display: flex;
      align-items: center;
      height: 20px;
    }
    input[type="range"].scrubber {
      width: 100%;
      min-width: 0;
      accent-color: var(--accent);
      cursor: pointer;
      margin: 0;
    }
    .shot-ticks {
      position: absolute;
      inset: 0;
      pointer-events: none;
    }
    .shot-tick {
      position: absolute;
      top: 3px;
      bottom: 3px;
      width: 1px;
      background: rgba(248, 250, 252, 0.32);
    }
    .btn-row {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .btn-group {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;
    }
    button, select {
      appearance: none;
      border: 1px solid var(--border);
      background: rgba(30, 41, 59, 0.72);
      color: var(--text);
      border-radius: 8px;
      padding: 6px 10px;
      font-size: 12px;
      font-weight: 500;
      cursor: pointer;
      transition: background 0.15s, border-color 0.15s;
    }
    button:hover, select:hover {
      background: rgba(51, 65, 85, 0.88);
      border-color: rgba(56, 189, 248, 0.55);
    }
    button.primary {
      background: #0284c7;
      border-color: #38bdf8;
      color: #fff;
      font-weight: 600;
    }
    button.active {
      background: rgba(14, 165, 233, 0.24);
      border-color: #38bdf8;
      color: #7dd3fc;
    }
    button.recording {
      background: #dc2626;
      border-color: #f87171;
      color: #fff;
    }
    @media (max-width: 640px), (max-height: 440px) {
      .hide-mobile { display: none; }
      .hud-top { left: 7px; right: 7px; gap: 4px; }
      .pill { gap: 5px; padding: 5px 7px; font-size: 10px; }
      .pill strong { display: none; }
      .controls { padding: 6px 8px calc(6px + env(safe-area-inset-bottom)); }
      .timeline-row { gap: 5px; }
      .controls button, .controls select { padding: 5px 8px; font-size: 11px; }
      .time-readout { min-width: 78px; font-size: 10px; }
    }
    @media (max-width: 480px) {
      .timeline-row { flex-wrap: wrap; }
      .time-readout { margin-left: auto; }
      .scrubber-wrap { order: 1; flex-basis: 100%; }
      .btn-group { width: 100%; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
      .controls button, .controls select { min-height: 34px; min-width: 0; }
    }
  </style>
</head>
<body>
  __CINE3D_WATCH__
  <template id="controls-template">
  <div class="cinema-root" id="cinema-root">
    <div class="stage-wrap" id="stage-wrap">
      <div class="hud-top">
        <div class="pill">
          <span class="dot-live"></span>
          <strong style="max-width:28vw;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">__CINE3D_TITLE__</strong>
          <span class="badge-shot" id="hud-shot">Shot 01</span>
        </div>
        <div class="pill" id="hud-perf">WebGL2 PBR • -- FPS</div>
      </div>
      <canvas id="gl-stage" width="960" height="540" aria-label="Cine3D Real-Time Cinema Canvas"></canvas>
      <div class="diag-box" id="diag-box"></div>
    </div>

    <div class="controls">
      <div class="timeline-row">
        <button id="btn-play" class="primary" type="button">▶ Phát phim</button>
        <button id="btn-restart" type="button" title="Từ đầu">⟲</button>
        <button id="btn-prev" type="button" title="Shot trước">⏮</button>
        <button id="btn-next" type="button" title="Shot kế">⏭</button>
        <div class="scrubber-wrap">
          <div class="shot-ticks" id="shot-ticks"></div>
          <input id="scrubber" class="scrubber" type="range" min="0" max="1000" value="0" aria-label="Tiến độ phim" />
        </div>
        <div class="time-readout" id="time-readout">00.0s / 00.0s</div>
      </div>

      <div class="btn-row">
        <div class="btn-group">
          <button id="btn-audio" type="button" title="Bật/Tắt nhạc nền 48kHz">🔊 Âm thanh: Tắt</button>
          <button id="btn-rain" class="active" type="button">🌧 Mưa</button>
          <button id="btn-bloom" class="active" type="button">✨ Bloom</button>
          <button id="btn-grain" class="active hide-mobile" type="button">🎞 Grain</button>
          <select id="sel-res" aria-label="Độ phân giải GPU">
            <option value="540" selected>540p (Nhanh)</option>
            <option value="720">720p (HD)</option>
            <option value="1080">1080p (Full HD)</option>
            <option value="360">360p (Tiết kiệm)</option>
            <option value="216">216p (Điện thoại)</option>
          </select>
        </div>
        <div class="btn-group">
          <button id="btn-record" type="button">⏺ Ghi Video (GPU)</button>
          <button id="btn-download" type="button">⬇ Tải HTML offline</button>
          <button id="btn-fs" type="button">⛶ Toàn màn hình</button>
          <button id="close3d" type="button">Đóng 3D</button>
        </div>
      </div>
    </div>
  </div>

  </template>
  <script id="cine3d-data" type="application/json">__CINE3D_PAYLOAD__</script>
  <script>
  function startWebGL() {
  (function () {
    'use strict';

    const diagBox = document.getElementById('diag-box');
    function showError(msg) {
      diagBox.style.display = 'flex';
      diagBox.textContent = '[Cine3D WebGL2 Error]\n' + msg;
      console.error(msg);
    }

    const rawText = document.getElementById('cine3d-data')?.textContent || '{}';
    let DATA;
    try {
      DATA = JSON.parse(rawText);
    } catch (e) {
      showError('Cannot parse embedded scene JSON: ' + (e && e.message ? e.message : e));
      return;
    }

    const CUT = DATA.cut || { fps: 24, size: [1280, 720], grade: {}, shots: [] };
    const SCORE = DATA.score || { sample_rate: 48000, master_gain: 0.8, tracks: [] };
    const SCENES = {};
    for (const sc of (DATA.scenes || [])) SCENES[sc.id] = sc;

    const fps = Math.max(1, Number(CUT.fps) || 24);
    const shots = Array.isArray(CUT.shots) ? CUT.shots : [];
    const timeline = [];
    let accFrames = 0;
    for (let i = 0; i < shots.length; i++) {
      const sh = shots[i];
      const frames = Math.max(1, Number(sh.frames) || 24);
      timeline.push({
        index: i,
        id: sh.id || String(i + 1),
        scene_id: sh.scene_id,
        label: sh.label || sh.scene_id || ('Shot ' + (sh.id || i + 1)),
        frames,
        startFrame: accFrames,
        endFrame: accFrames + frames,
        startSec: accFrames / fps,
        endSec: (accFrames + frames) / fps,
        fade_in: Number(sh.fade_in) || 0,
        fade_out: Number(sh.fade_out) || 0,
        grain_start: Number(sh.grain_start) || 0,
        raw: Boolean(sh.raw),
      });
      accFrames += frames;
    }
    const totalFrames = Math.max(1, accFrames);
    const totalDuration = totalFrames / fps;

    const ticksEl = document.getElementById('shot-ticks');
    for (let i = 1; i < timeline.length; i++) {
      const pct = (timeline[i].startSec / Math.max(totalDuration, 0.001)) * 100;
      const tick = document.createElement('div');
      tick.className = 'shot-tick';
      tick.style.left = pct.toFixed(3) + '%';
      ticksEl.appendChild(tick);
    }

    // ---- Surface Inference (Exact parity with Rust sdf.rs) ----
    const SURFACE_ID = {
      wet_asphalt: 0, granite: 1, concrete: 2, brick: 3, wood: 4, water: 5,
      glass: 6, window_grid: 7, brushed_metal: 8, foliage: 9, ceramic: 10,
      plaster: 11, emissive_lens: 12, matte_clay: 13,
    };

    function hasAny(str, keys) {
      for (let i = 0; i < keys.length; i++) if (str.indexOf(keys[i]) !== -1) return true;
      return false;
    }

    function inferSurface(partId, primitive, mat, isWetScene) {
      const explicit = (mat && mat.surface) ? String(mat.surface) : 'auto';
      if (explicit !== 'auto' && Object.prototype.hasOwnProperty.call(SURFACE_ID, explicit)) {
        return SURFACE_ID[explicit];
      }
      const id = String(partId || '').toLowerCase();
      const em = (mat && mat.emissive) || [0, 0, 0];
      const emLum = em[0] * 0.25 + em[1] * 0.65 + em[2] * 0.1;
      if (emLum > 0.28 || hasAny(id, ['led', 'neon', 'beacon', 'bulb', 'glow', 'lamp', 'lantern', 'sign', 'headlight'])) return SURFACE_ID.emissive_lens;
      if (hasAny(id, ['pot', 'terracotta', 'ceramic', 'tile', 'portal', 'planter'])) return SURFACE_ID.ceramic;
      if (hasAny(id, ['brick', 'masonry'])) return SURFACE_ID.brick;
      if (hasAny(id, ['tree', 'bonsai', 'foliage', 'leaf', 'canopy', 'bush', 'hedge', 'shrub', 'palm'])) {
        const col = (mat && mat.color) || [0.5, 0.5, 0.5];
        if ((primitive === 'cylinder' || primitive === 'spline_tube') && col[0] > col[1] * 1.12) return SURFACE_ID.wood;
        return SURFACE_ID.foliage;
      }
      if (hasAny(id, ['water', 'puddle', 'sea', 'ocean', 'river', 'lake', 'pool', 'pond', 'canal'])) return SURFACE_ID.water;
      if (hasAny(id, ['forecourt', 'asphalt', 'road', 'street', 'pavement', 'runway', 'lane'])) return SURFACE_ID.wet_asphalt;
      if (hasAny(id, ['step', 'stair', 'granite', 'stone', 'plaza', 'landing', 'cap', 'curb', 'terrace', 'slab', 'tread', 'coping'])) return SURFACE_ID.granite;
      if (hasAny(id, ['window', 'curtain', 'glazing', 'facade_glass'])) return SURFACE_ID.window_grid;
      if (hasAny(id, ['glass', 'mirror', 'lens', 'acrylic'])) return SURFACE_ID.glass;
      if (hasAny(id, ['wall', 'pier', 'parapet', 'concrete', 'wing', 'pillar', 'column', 'facade', 'arch', 'bridge', 'beam', 'deck'])) return SURFACE_ID.concrete;
      if (hasAny(id, ['robot', 'metal', 'steel', 'chrome', 'rail', 'iron', 'alum', 'frame', 'pole', 'wire', 'drone', 'hull', 'louver', 'chassis', 'body'])) return SURFACE_ID.brushed_metal;
      if (hasAny(id, ['wood', 'trunk', 'timber', 'plank', 'bench', 'door', 'log', 'bark'])) return SURFACE_ID.wood;
      if (hasAny(id, ['petal', 'flower', 'ribbon', 'plaster', 'stucco', 'chalk'])) return SURFACE_ID.plaster;
      if ((Number(mat && mat.metallic) || 0) >= 0.45) return SURFACE_ID.brushed_metal;
      if ((Number(mat && mat.reflectivity) || 0) >= 0.35 && isWetScene) return SURFACE_ID.wet_asphalt;
      if ((Number(mat && mat.roughness) || 0.4) >= 0.82) return SURFACE_ID.matte_clay;
      return SURFACE_ID.concrete;
    }

    function inferSceneWetness(scene) {
      const bg = scene.background || {};
      const zen = bg.sky_zenith || [0.1, 0.2, 0.4];
      const skyLum = zen[0] * 0.22 + zen[1] * 0.70 + zen[2] * 0.08;
      let hasCue = false;
      const objs = scene.objects || [];
      for (let i = 0; i < objs.length; i++) {
        const o = objs[i];
        const m = o.material || {};
        const id = String(o.part_id || '').toLowerCase();
        if ((Number(m.reflectivity) || 0) >= 0.25 || (Number(m.wetness) || -1) > 0.2 || hasAny(id, ['puddle', 'rain', 'wet', 'gutter', 'splash', 'forecourt', 'street'])) {
          hasCue = true;
          break;
        }
      }
      const rainSpec = bg.rain_intensity !== undefined ? Number(bg.rain_intensity) : -1;
      const isWet = rainSpec > 0.05 || (skyLum < 0.28 && hasCue);
      const rain = rainSpec >= 0 ? Math.max(0, Math.min(1, rainSpec)) : (isWet ? 0.55 : 0.0);
      return { isWet, rain };
    }

    // ---- Safe Sandboxed Rhai 80/20 Evaluator ----
    const RHAI_CACHE = new Map();
    const ALLOWED_WORDS = new Set(['let', 'sin', 'cos', 'tan', 'abs', 'sqrt', 'pow', 'min', 'max', 'clamp', 'fract', 'smoothstep', 'floor', 'ceil', 'PI', 'TAU', 't', 'idx', 'x', 'y', 'z', 'px', 'py', 'pz', 'ny']);
    function compileRhaiExpr(expr) {
      if (!expr || typeof expr !== 'string') return null;
      if (RHAI_CACHE.has(expr)) return RHAI_CACHE.get(expr);
      try {
        const words = expr.match(/[A-Za-z_][A-Za-z0-9_]*/g) || [];
        const locals = new Set();
        for (const lm of expr.matchAll(/\blet\s+([A-Za-z_][A-Za-z0-9_]*)\s*=/g)) locals.add(lm[1]);
        for (const w of words) {
          if (!ALLOWED_WORDS.has(w) && !locals.has(w)) {
            RHAI_CACHE.set(expr, null);
            return null;
          }
        }
        const parts = expr.split(';').map(s => s.trim()).filter(Boolean);
        if (parts.length === 0) return null;
        parts[parts.length - 1] = 'return ' + parts[parts.length - 1] + ';';
        const body = `
          const PI = Math.PI, TAU = Math.PI * 2;
          const sin = Math.sin, cos = Math.cos, tan = Math.tan, abs = Math.abs;
          const sqrt = (v) => Math.sqrt(Math.max(0, v)), pow = Math.pow, min = Math.min, max = Math.max;
          const floor = Math.floor, ceil = Math.ceil;
          const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
          const fract = (v) => v - Math.floor(v);
          const smoothstep = (e0, e1, v) => { const k = clamp((v - e0) / Math.max(1e-6, e1 - e0), 0, 1); return k * k * (3 - 2 * k); };
          ${parts.join(';\n')}
        `;
        const fn = new Function('t', 'idx', 'x', 'y', 'z', 'px', 'py', 'pz', 'ny', body);
        RHAI_CACHE.set(expr, fn);
        return fn;
      } catch {
        RHAI_CACHE.set(expr, null);
        return null;
      }
    }

    // ---- 3D Vector & Matrix Math (Column-Major for WebGL2) ----
    function sub3(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]; }
    function add3(a, b) { return [a[0] + b[0], a[1] + b[1], a[2] + b[2]]; }
    function mul3(a, s) { return [a[0] * s, a[1] * s, a[2] * s]; }
    function lerp3(a, b, t) { return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]; }
    function dot3(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
    function cross3(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }
    function norm3(a) {
      const l = Math.hypot(a[0], a[1], a[2]);
      return l > 1e-6 ? [a[0] / l, a[1] / l, a[2] / l] : [0, 1, 0];
    }

    function mat4Mul(a, b) {
      const o = new Float32Array(16);
      for (let c = 0; c < 4; c++) {
        for (let r = 0; r < 4; r++) {
          o[c * 4 + r] =
            a[0 * 4 + r] * b[c * 4 + 0] +
            a[1 * 4 + r] * b[c * 4 + 1] +
            a[2 * 4 + r] * b[c * 4 + 2] +
            a[3 * 4 + r] * b[c * 4 + 3];
        }
      }
      return o;
    }

    function mat4Perspective(fovYRad, aspect, near, far) {
      const f = 1.0 / Math.tan(fovYRad * 0.5);
      const nf = 1.0 / (near - far);
      const m = new Float32Array(16);
      m[0] = f / aspect;
      m[5] = f;
      m[10] = (far + near) * nf;
      m[11] = -1;
      m[14] = 2 * far * near * nf;
      return m;
    }

    function mat4Ortho(l, r, b, t, n, f) {
      const m = new Float32Array(16);
      m[0] = 2 / (r - l);
      m[5] = 2 / (t - b);
      m[10] = -2 / (f - n);
      m[12] = -(r + l) / (r - l);
      m[13] = -(t + b) / (t - b);
      m[14] = -(f + n) / (f - n);
      m[15] = 1;
      return m;
    }

    function mat4LookBasis(pos, right, up, fwd) {
      const m = new Float32Array(16);
      m[0] = right[0]; m[4] = right[1]; m[8]  = right[2];  m[12] = -dot3(right, pos);
      m[1] = up[0];    m[5] = up[1];    m[9]  = up[2];     m[13] = -dot3(up, pos);
      m[2] = -fwd[0];  m[6] = -fwd[1];  m[10] = -fwd[2];   m[14] = dot3(fwd, pos);
      m[15] = 1;
      return m;
    }

    function mat4FromTRS(pos, rotDeg, scale) {
      const rx = (rotDeg[0] || 0) * Math.PI / 180;
      const ry = (rotDeg[1] || 0) * Math.PI / 180;
      const rz = (rotDeg[2] || 0) * Math.PI / 180;
      const cx = Math.cos(rx), sx = Math.sin(rx);
      const cy = Math.cos(ry), sy = Math.sin(ry);
      const cz = Math.cos(rz), sz = Math.sin(rz);

      const r00 = cy * cz + sy * sx * sz;
      const r01 = -cy * sz + sy * sx * cz;
      const r02 = sy * cx;
      const r10 = cx * sz;
      const r11 = cx * cz;
      const r12 = -sx;
      const r20 = -sy * cz + cy * sx * sz;
      const r21 = sy * sz + cy * sx * cz;
      const r22 = cy * cx;

      const m = new Float32Array(16);
      m[0] = r00 * scale[0]; m[1] = r10 * scale[0]; m[2]  = r20 * scale[0];
      m[4] = r01 * scale[1]; m[5] = r11 * scale[1]; m[6]  = r21 * scale[1];
      m[8] = r02 * scale[2]; m[9] = r12 * scale[2]; m[10] = r22 * scale[2];
      m[12] = pos[0]; m[13] = pos[1]; m[14] = pos[2]; m[15] = 1;
      return m;
    }

    function mat3NormalFromModel(m) {
      const a00 = m[0], a01 = m[1], a02 = m[2];
      const a10 = m[4], a11 = m[5], a12 = m[6];
      const a20 = m[8], a21 = m[9], a22 = m[10];
      const b01 = a22 * a11 - a12 * a21;
      const b11 = -a22 * a10 + a12 * a20;
      const b21 = a21 * a10 - a11 * a20;
      let det = a00 * b01 + a01 * b11 + a02 * b21;
      if (Math.abs(det) < 1e-8) return new Float32Array([1,0,0, 0,1,0, 0,0,1]);
      det = 1.0 / det;
      return new Float32Array([
        b01 * det, b11 * det, b21 * det,
        (-a22 * a01 + a02 * a21) * det, (a22 * a00 - a02 * a20) * det, (-a21 * a00 + a01 * a20) * det,
        (a12 * a01 - a02 * a11) * det, (-a12 * a00 + a02 * a10) * det, (a11 * a00 - a01 * a10) * det,
      ]);
    }

    function projectPoint(vp, p) {
      const x = vp[0] * p[0] + vp[4] * p[1] + vp[8]  * p[2] + vp[12];
      const y = vp[1] * p[0] + vp[5] * p[1] + vp[9]  * p[2] + vp[13];
      const w = vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15];
      if (w <= 0.05) return null;
      return [x / w * 0.5 + 0.5, y / w * 0.5 + 0.5, w];
    }

    // ---- WebGL2 Initialization ----
    const canvas = document.getElementById('gl-stage');
    const handheld = matchMedia('(pointer: coarse), (max-width: 768px)').matches;
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: true,
      powerPreference: handheld ? 'low-power' : 'default',
      preserveDrawingBuffer: false,
    });
    if (!gl) {
      showError('Trình duyệt hiện tại không hỗ trợ WebGL2.');
      return;
    }

    const floatExt = gl.getExtension('EXT_color_buffer_half_float') || gl.getExtension('EXT_color_buffer_float');
    gl.getExtension('OES_texture_float_linear');
    gl.getExtension('OES_texture_half_float_linear');

    // ---- Fast-Compiling GLSL 300 es Shaders (< 20ms compile, zero inner object loops) ----
    const FULLSCREEN_VS = `#version 300 es
precision highp float;
out vec2 vUv;
void main() {
  vec2 pos = vec2(float((gl_VertexID & 1) * 4 - 1), float(((gl_VertexID >> 1) & 1) * 4 - 1));
  vUv = pos * 0.5 + 0.5;
  gl_Position = vec4(pos, 0.9999, 1.0);
}`;

    const SKY_FS = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 outColor;
uniform vec3 uCamFwd;
uniform vec3 uCamRight;
uniform vec3 uCamUp;
uniform vec2 uRes;
uniform float uTanHalfFov;
uniform float uTime;
uniform vec3 uSkyZenith;
uniform vec3 uSkyHorizon;
uniform vec3 uSunDir;
uniform vec3 uSunCol;
uniform int uUseHdrEncode;

float hash21(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float noise2(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
             mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm2(vec2 p) {
  float s = 0.0, a = 0.5;
  mat2 m = mat2(0.80, -0.60, 0.60, 0.80);
  for (int i = 0; i < 3; i++) { s += a * noise2(p); p = m * p * 2.03 + vec2(13.7, 7.3); a *= 0.5; }
  return s / 0.875;
}

void main() {
  float aspect = uRes.x / max(uRes.y, 1.0);
  vec2 ndc = vUv * 2.0 - 1.0;
  vec3 rd = normalize(uCamFwd + uCamRight * (ndc.x * aspect * uTanHalfFov) + uCamUp * (ndc.y * uTanHalfFov));
  float h = pow(clamp(rd.y, 0.0, 1.0), 0.55);
  vec3 col = mix(uSkyHorizon, uSkyZenith, h);
  if (rd.y > 0.02) {
    float proj = 3.2 / max(rd.y, 0.08);
    float cl = fbm2(rd.xz * proj + vec2(uTime * 0.05, -uTime * 0.035));
    float mask = smoothstep(0.42, 0.78, cl) * smoothstep(0.02, 0.24, rd.y);
    col = mix(col, mix(uSkyHorizon, uSkyZenith * 1.45, 0.45), mask * 0.38);
  }
  float sa = max(dot(rd, normalize(uSunDir)), 0.0);
  col += uSunCol * (pow(sa, 16.0) * 0.30 + pow(sa, 180.0) * 1.05);
  if (uUseHdrEncode == 1) col = min(col / (col + vec3(1.0)), vec3(0.995));
  outColor = vec4(max(col, vec3(0.0)), 1.0);
}`;

    const SHADOW_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPos;
uniform mat4 uModel;
uniform mat4 uLightVP;
void main() {
  gl_Position = uLightVP * (uModel * vec4(aPos, 1.0));
}`;

    const SHADOW_FS = `#version 300 es
precision highp float;
void main() {}`;

    const PBR_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNorm;
uniform mat4 uModel;
uniform mat3 uNormalMat;
uniform mat4 uViewProj;
uniform mat4 uLightVP;
out vec3 vWorldPos;
out vec3 vWorldNorm;
out vec4 vLightPos;
void main() {
  vec4 wp = uModel * vec4(aPos, 1.0);
  vWorldPos = wp.xyz;
  vWorldNorm = normalize(uNormalMat * aNorm);
  vLightPos = uLightVP * wp;
  gl_Position = uViewProj * wp;
}`;

    const PBR_FS = `#version 300 es
precision highp float;
precision highp int;

in vec3 vWorldPos;
in vec3 vWorldNorm;
in vec4 vLightPos;
out vec4 outColor;

uniform sampler2D uShadowMap;
uniform sampler2D uReflMap;
uniform int uUseReflMap;
uniform int uUseShadows;
uniform int uUseHdrEncode;
uniform vec4 uClipPlane;
uniform vec2 uRes;

uniform vec3 uCamPos;
uniform float uTime;
uniform vec3 uColor;
uniform float uRough;
uniform float uMetal;
uniform vec3 uEmissive;
uniform float uRefl;
uniform float uWet;
uniform float uBump;
uniform int uSurfId;
uniform float uGroundY;

uniform int uLightCount;
uniform vec4 uLightPosKind[8];
uniform vec4 uLightColInt[8];
uniform int uEmCount;
uniform vec4 uEmPos[6];
uniform vec4 uEmCol[6];

uniform vec3 uSkyZenith;
uniform vec3 uSkyHorizon;
uniform vec3 uFogColor;
uniform float uFogDensity;
uniform float uRainStrength;

const float PI = 3.14159265;

float hash21(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}
float noise2(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
             mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm2(vec2 p) {
  float s = 0.0, a = 0.5;
  mat2 m = mat2(0.80, -0.60, 0.60, 0.80);
  for (int i = 0; i < 3; i++) { s += a * noise2(p); p = m * p * 2.03 + vec2(13.7, 7.3); a *= 0.5; }
  return s / 0.875;
}
float triFbm(vec3 p, vec3 n, float sc) {
  vec3 w = n * n;
  w /= max(w.x + w.y + w.z, 0.0001);
  return fbm2(p.zy * sc + vec2(11.3, -4.7)) * w.x
       + fbm2(p.xz * sc + vec2(-3.1, 7.9)) * w.y
       + fbm2(p.xy * sc + vec2(17.5, 2.3)) * w.z;
}

vec2 rainRipplesGrad(vec2 xz, float t) {
  vec2 grad = vec2(0.0);
  vec2 p = xz * 1.55;
  vec2 ip = floor(p);
  for (int dz = -1; dz <= 1; dz++) {
    for (int dx = -1; dx <= 1; dx++) {
      vec2 c = ip + vec2(float(dx), float(dz));
      vec2 rnd = hash22(c);
      vec2 center = c + 0.18 + 0.64 * rnd;
      float phase = fract(t * 0.92 + rnd.x * 3.7 + rnd.y * 2.1);
      float life = (1.0 - phase) * min(phase * 8.0, 1.0);
      if (life <= 0.01) continue;
      vec2 v = p - center;
      float dist = length(v);
      float delta = dist - phase * 0.88;
      if (abs(delta) < 0.22) {
        float env = exp(-delta * delta * 80.0) * life;
        float arg = delta * 32.0;
        float dw = (-sin(arg) * 32.0 - delta * 160.0 * cos(arg)) * env;
        grad += (dist > 0.0001 ? v / dist : vec2(0.0)) * dw * 0.055;
      }
    }
  }
  return grad;
}

float calcShadow(vec4 lp, float ndotl) {
  if (uUseShadows == 0) return 1.0;
  vec3 proj = lp.xyz / max(lp.w, 0.0001) * 0.5 + 0.5;
  if (proj.x < 0.01 || proj.x > 0.99 || proj.y < 0.01 || proj.y > 0.99 || proj.z > 0.999) return 1.0;
  float bias = max(0.0028 * (1.0 - ndotl), 0.0012);
  float sh = 0.0;
  vec2 texel = 1.0 / vec2(textureSize(uShadowMap, 0));
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      float d = texture(uShadowMap, proj.xy + vec2(float(x), float(y)) * texel).r;
      sh += (proj.z - bias <= d) ? 1.0 : 0.14;
    }
  }
  return sh / 9.0;
}

float ggxD(float ndoth, float rough) {
  float a = rough * rough;
  float a2 = a * a;
  float d = ndoth * ndoth * (a2 - 1.0) + 1.0;
  return a2 / max(PI * d * d, 1e-5);
}
float schlickG(float ndotv, float rough) {
  float r = rough + 1.0;
  float k = (r * r) * 0.125;
  return ndotv / max(ndotv * (1.0 - k) + k, 1e-4);
}

void main() {
  if (dot(vWorldPos, uClipPlane.xyz) + uClipPlane.w < 0.0) discard;

  vec3 p = vWorldPos;
  vec3 gn = normalize(vWorldNorm);
  vec3 rd = normalize(p - uCamPos);
  vec3 v = -rd;
  if (dot(gn, v) < 0.0) gn = -gn;

  vec3 albedo = uColor;
  float rough = clamp(uRough, 0.04, 0.98);
  float metal = clamp(uMetal, 0.0, 1.0);
  float refl = clamp(uRefl, 0.0, 0.92);
  vec3 emissive = uEmissive;

  float upFace = smoothstep(0.55, 0.92, gn.y);
  float pudN = fbm2(p.xz * 0.65 + vec2(4.3, -2.9));
  float pudMask = upFace * smoothstep(0.40, 0.66, pudN) * uWet;
  float wet = clamp(uWet * (0.45 + 0.55 * upFace), 0.0, 1.0);

  float hVal = 0.0;
  if (uSurfId == 0) {
    float grit = fbm2(p.xz * 16.0);
    float mp = fbm2(p.xz * 0.85 + vec2(-5.1, 8.3));
    vec2 sm = fract(p.xz / 1.4);
    float j = smoothstep(0.0, 0.015, min(sm.x, 1.0 - sm.x)) * smoothstep(0.0, 0.015, min(sm.y, 1.0 - sm.y));
    albedo = uColor * (0.74 + 0.34 * grit + 0.22 * (mp - 0.5)) * (0.68 + 0.32 * j);
    rough = clamp((0.30 + 0.20 * (1.0 - grit)) * (1.0 - 0.82 * pudMask), 0.045, 0.82);
    refl = mix(max(refl, 0.32), 0.82, pudMask);
    hVal = grit * 0.5 + mp * 0.4;
  } else if (uSurfId == 1) {
    float mt = triFbm(p, gn, 2.2);
    float fl = triFbm(p, gn, 14.0);
    vec2 ts = fract(p.xz / 1.35);
    float seam = mix(1.0, smoothstep(0.0, 0.016, min(ts.x, 1.0 - ts.x)) * smoothstep(0.0, 0.016, min(ts.y, 1.0 - ts.y)), upFace);
    float streak = triFbm(vec3(p.x, p.y * 0.25, p.z), gn, 2.5);
    albedo = uColor * (0.78 + 0.30 * mt + 0.14 * (fl - 0.5)) * (0.72 + 0.28 * seam);
    albedo *= 1.0 - 0.18 * streak * (1.0 - upFace);
    rough = clamp(rough * (0.85 + 0.25 * fl) * (1.0 - 0.78 * wet), 0.055, 0.85);
    refl = mix(max(refl, 0.24 * wet), 0.72, pudMask);
    hVal = mt * 0.5 + fl * 0.3 + seam * 0.2;
  } else if (uSurfId == 2 || uSurfId == 11 || uSurfId == 13) {
    float tr = triFbm(p, gn, 3.6);
    float drip = triFbm(vec3(p.x, p.y * 0.22, p.z), gn, 2.4);
    float weath = smoothstep(0.45, 0.82, drip) * (1.0 - upFace * 0.5);
    albedo = uColor * (0.82 + 0.28 * tr) * (1.0 - 0.22 * weath);
    rough = clamp(rough * (0.88 + 0.22 * tr) * (1.0 - 0.45 * wet), 0.06, 0.94);
    refl = mix(max(refl, 0.12 * wet), 0.48, pudMask);
    hVal = tr * 0.75;
  } else if (uSurfId == 3 || uSurfId == 10) {
    float glz = triFbm(p, gn, 7.5);
    float row = floor(p.y * 4.5);
    float bx = fract((p.x + p.z) * 1.8 + row * 0.5);
    float by = fract(p.y * 4.5);
    float m = smoothstep(0.0, 0.05, min(bx, 1.0 - bx)) * smoothstep(0.0, 0.06, min(by, 1.0 - by));
    albedo = mix(vec3(0.22, 0.20, 0.19), uColor * (0.84 + 0.28 * glz), uSurfId == 3 ? m : (0.45 + 0.55 * m));
    rough = clamp(rough * (0.78 + 0.26 * glz) * (1.0 - 0.55 * wet), 0.06, 0.9);
    refl = max(refl, 0.18 * wet);
    hVal = m * 0.55 + glz * 0.35;
  } else if (uSurfId == 4) {
    float gr = triFbm(vec3(p.x, p.y * 0.25, p.z), gn, 6.0);
    albedo = uColor * (0.68 + 0.52 * gr);
    rough = clamp(rough * (0.8 + 0.30 * (1.0 - gr)) * (1.0 - 0.4 * wet), 0.12, 0.92);
    hVal = gr * 0.7;
  } else if (uSurfId == 9) {
    float can = triFbm(p, gn, 3.8);
    float hi = triFbm(p + vec3(2.1, 7.4, -3.3), gn, 10.5);
    albedo = mix(uColor * vec3(0.32, 0.44, 0.36), uColor * vec3(1.25, 1.35, 0.85), clamp(can * 0.72 + hi * 0.35, 0.0, 1.0));
    rough = clamp(0.58 - 0.25 * wet + 0.22 * (1.0 - hi), 0.24, 0.88);
    refl = 0.08 * wet;
    hVal = hi * 1.1;
  } else if (uSurfId == 8) {
    float br = triFbm(p, gn, 14.0);
    albedo = uColor * (0.90 + 0.16 * br);
    metal = max(metal, 0.70);
    rough = clamp((0.20 + 0.12 * br) * (1.0 - 0.45 * wet), 0.08, 0.65);
    refl = max(refl, 0.42);
    hVal = br * 0.08;
  } else if (uSurfId == 5) {
    albedo = uColor * 0.65;
    rough = 0.04;
    refl = max(refl, 0.82);
  } else if (uSurfId == 6) {
    rough = 0.05;
    refl = max(refl, 0.72);
  } else if (uSurfId == 7) {
    float gx = fract((p.x + p.z) * 0.85);
    float gy = fract(p.y * 0.75);
    float pane = smoothstep(0.08, 0.14, gx) * (1.0 - smoothstep(0.86, 0.92, gx))
               * smoothstep(0.10, 0.16, gy) * (1.0 - smoothstep(0.84, 0.90, gy));
    float cs = noise2(vec2(floor((p.x + p.z) * 0.85), floor(p.y * 0.75)));
    albedo = uColor * (1.0 - 0.45 * pane);
    emissive += vec3(1.0, 0.76, 0.42) * smoothstep(0.45, 0.68, cs) * 1.45 * pane;
    rough = clamp(0.55 * (1.0 - pane) + 0.06 * pane, 0.05, 0.9);
    refl = 0.18 + 0.65 * pane;
  } else if (uSurfId == 12) {
    rough = 0.12;
    emissive *= 1.65 + 0.30 * abs(sin(p.x * 8.0 + uTime * 3.0));
  }

  if (wet > 0.01 && uSurfId != 12 && uSurfId != 8) {
    albedo *= clamp(1.0 - (0.35 * wet * (1.0 - metal) + 0.18 * pudMask), 0.42, 1.0);
  }

  // Screen-space derivative bump mapping
  vec3 n = gn;
  float bScale = uBump * (1.0 - 0.72 * pudMask) * 0.14;
  if (bScale > 0.002 && hVal > 0.0) {
    vec3 dpdx = dFdx(p);
    vec3 dpdy = dFdy(p);
    float dhdx = dFdx(hVal);
    float dhdy = dFdy(hVal);
    vec3 r1 = cross(dpdy, gn);
    vec3 r2 = cross(gn, dpdx);
    float det = dot(dpdx, r1);
    if (abs(det) > 1e-6) {
      vec3 surfGrad = sign(det) * (dhdx * r1 + dhdy * r2) / max(abs(det), 1e-4);
      n = normalize(gn - clamp(surfGrad * bScale, vec3(-0.35), vec3(0.35)));
    }
  }

  // Concentric animated raindrop ripples on wet horizontal surfaces
  vec2 ripGrad = vec2(0.0);
  float ripW = uSurfId == 5 ? 0.95 : max(pudMask, wet * upFace * 0.55) * max(uRainStrength, 0.22);
  if (ripW > 0.03) {
    ripGrad = rainRipplesGrad(p.xz, uTime) * ripW;
    n = normalize(vec3(n.x - ripGrad.x, n.y, n.z - ripGrad.y));
  }

  // Lighting + GGX PBR + PCF Shadow Map
  float ndotv = max(dot(n, v), 0.001);
  float hemi = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
  vec3 amb = mix(uSkyHorizon * 0.44, uSkyZenith * 0.68, hemi) + uSkyHorizon * 0.09;
  float contactAo = mix(0.68, 1.0, smoothstep(0.0, 0.35, abs(p.y - uGroundY) + (1.0 - upFace) * 0.05));
  vec3 col = emissive + albedo * amb * contactAo * (1.0 - 0.55 * metal);
  vec3 f0 = mix(vec3(0.04), albedo, metal);

  for (int i = 0; i < 8; i++) {
    if (i >= uLightCount) break;
    vec4 lpk = uLightPosKind[i];
    vec4 lci = uLightColInt[i];
    vec3 lcol = lci.rgb * lci.w;
    vec3 ldir;
    float atten = 1.0;
    float sh = 1.0;
    if (lpk.w < 0.5) {
      ldir = normalize(lpk.xyz);
      if (i == 0) sh = calcShadow(vLightPos, max(dot(gn, ldir), 0.0));
    } else {
      vec3 dv = lpk.xyz - p;
      float dist = max(length(dv), 0.05);
      ldir = dv / dist;
      atten = 1.0 / (1.0 + 0.07 * dist + 0.022 * dist * dist);
    }
    float ndotl = max(dot(n, ldir), 0.0);
    if (uSurfId == 9 && ndotl <= 0.0) {
      col += albedo * lcol * (atten * max(dot(-n, ldir), 0.0) * 0.25);
      continue;
    }
    if (ndotl <= 0.0) continue;

    vec3 h = normalize(ldir + v);
    float ndoth = max(dot(n, h), 0.0);
    float vdoth = max(dot(v, h), 0.0);
    float dTerm = ggxD(ndoth, rough);
    float gTerm = schlickG(ndotv, rough) * schlickG(ndotl, rough);
    vec3 fTerm = f0 + (vec3(1.0) - f0) * pow(1.0 - vdoth, 5.0);
    vec3 spec = fTerm * ((dTerm * gTerm) / max(4.0 * ndotv * ndotl, 1e-3));

    if (wet > 0.20 && n.y > 0.65) {
      vec3 shVec = normalize(ldir + vec3(v.x, v.y * 0.42, v.z));
      float cc = ggxD(max(dot(n, shVec), 0.0), clamp(0.06 + rough * 0.14, 0.04, 0.26));
      spec += vec3(cc * 0.20 * wet);
    }
    vec3 diff = albedo * (1.0 - metal * 0.88) * (ndotl / PI);
    col += (diff + spec * ndotl) * lcol * (atten * sh);
  }

  for (int i = 0; i < 6; i++) {
    if (i >= uEmCount) break;
    vec3 ev = uEmPos[i].xyz - p;
    float dist = max(length(ev), 0.15);
    if (dist > 9.5) continue;
    vec3 edir = ev / dist;
    float ndotl = max(dot(n, edir), 0.0);
    if (ndotl <= 0.0) continue;
    vec3 ecol = uEmCol[i].rgb * 1.45;
    float atten = 1.0 / (1.0 + 0.50 * dist * dist);
    float sp = pow(max(dot(n, normalize(edir + v)), 0.0), 22.0);
    col += (albedo * (ndotl * 0.38) + vec3(0.85, 0.90, 1.0) * (sp * 0.50 * max(wet, 0.22))) * ecol * atten;
  }

  if (refl > 0.04) {
    vec3 rDir = reflect(rd, n);
    float rh = pow(clamp(rDir.y, 0.0, 1.0), 0.55);
    vec3 envRefl = mix(uSkyHorizon, uSkyZenith, rh);
    if (uUseReflMap == 1 && upFace > 0.72 && abs(p.y - uGroundY) < 0.22) {
      vec2 suv = gl_FragCoord.xy / max(uRes, vec2(1.0));
      vec2 distort = vec2(n.x * 0.045 + ripGrad.x * 0.08, n.z * 0.065 + ripGrad.y * 0.12);
      vec2 ruv = clamp(vec2(suv.x, 1.0 - suv.y) + distort, vec2(0.004), vec2(0.996));
      vec3 mir = texture(uReflMap, ruv).rgb;
      if (uUseHdrEncode == 1) mir = mir / max(vec3(1.0) - mir, vec3(0.005));
      envRefl = mix(envRefl, mir, 0.88);
    }
    float fres = refl * (0.24 + 0.76 * pow(1.0 - ndotv, 3.0));
    col = mix(col, envRefl, clamp(fres, 0.0, 0.85));
  }

  float distCam = length(p - uCamPos);
  float fogF = 1.0 - exp(-uFogDensity * distCam);
  col = mix(col, uFogColor, clamp(fogF, 0.0, 0.90));

  if (uUseHdrEncode == 1) col = min(max(col, vec3(0.0)) / (max(col, vec3(0.0)) + vec3(1.0)), vec3(0.995));
  outColor = vec4(max(col, vec3(0.0)), 1.0);
}`;

    const ATMOS_FS = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 outColor;
uniform vec2 uRes;
uniform float uTime;
uniform float uRainStrength;
uniform float uHazeStrength;
uniform vec3 uSkyHorizon;
uniform int uHaloCount;
uniform vec4 uHaloPosRad[12];
uniform vec4 uHaloCol[12];

float evalRain(vec2 uv, float t, float strength) {
  if (strength <= 0.02) return 0.0;
  float total = 0.0;
  for (int layer = 0; layer < 2; layer++) {
    float sx = layer == 0 ? 185.0 : 310.0;
    float sy = layer == 0 ? 4.8 : 8.2;
    float spd = layer == 0 ? 4.2 : 5.8;
    float tilt = layer == 0 ? 0.14 : 0.17;
    float u = (uv.x + (1.0 - uv.y) * tilt) * sx + float(layer) * 31.7;
    float colIdx = floor(u);
    float fx = abs(fract(u) - 0.5);
    float h = fract(sin(colIdx * 127.1 + float(layer) * 311.7) * 43758.547);
    float v = (1.0 - uv.y) * sy + t * spd + h * 23.0;
    float fv = fract(v);
    float h2 = fract(sin(colIdx * 269.5 + floor(v) * 183.3) * 19642.349);
    if (h2 > 0.91) {
      float line = smoothstep(0.032, 0.0, fx);
      float streak = smoothstep(0.08, 0.45, fv) * (1.0 - smoothstep(0.55, 0.96, fv));
      total += line * streak * (layer == 0 ? 0.11 : 0.065);
    }
  }
  return clamp(total * strength, 0.0, 0.18);
}

void main() {
  float aspect = uRes.x / max(uRes.y, 1.0);
  vec3 addCol = vec3(0.0);
  for (int i = 0; i < 12; i++) {
    if (i >= uHaloCount) break;
    vec2 d = vUv - uHaloPosRad[i].xy;
    d.x *= aspect;
    float rad = max(uHaloPosRad[i].z, 0.02);
    float r2 = dot(d, d) / (rad * rad);
    float glow = (1.0 / (1.0 + r2 * 4.2)) * exp(-sqrt(r2) * 1.15);
    addCol += uHaloCol[i].rgb * glow * uHaloPosRad[i].w * uHazeStrength;
  }
  float rain = evalRain(vUv, uTime, uRainStrength);
  addCol += (uSkyHorizon * 0.55 + vec3(0.45, 0.52, 0.65)) * rain;
  outColor = vec4(addCol, 1.0);
}`;

    const BLUR_FS = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 outColor;
uniform sampler2D uTex;
uniform vec2 uDir;
uniform int uExtractBright;
uniform int uDecodeHdr;

vec3 decode(vec3 c) {
  return uDecodeHdr == 1 ? c / max(vec3(1.0) - c, vec3(0.005)) : c;
}
vec3 brightSample(vec2 uv) {
  vec3 c = decode(texture(uTex, uv).rgb);
  if (uExtractBright == 1) {
    float lum = dot(c, vec3(0.224, 0.693, 0.083));
    float mx = max(c.r, max(c.g, c.b));
    float w = smoothstep(0.58, 1.40, lum * 0.62 + mx * 0.38);
    return min(c * w, vec3(6.0));
  }
  return c;
}
void main() {
  float weights[5] = float[](0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
  vec3 sum = brightSample(vUv) * weights[0];
  for (int i = 1; i < 5; i++) {
    vec2 off = uDir * float(i) * 1.65;
    sum += brightSample(vUv + off) * weights[i];
    sum += brightSample(vUv - off) * weights[i];
  }
  outColor = vec4(sum, 1.0);
}`;

    const GRADE_FS = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 outColor;
uniform sampler2D uSceneTex;
uniform sampler2D uBloomTex;
uniform int uDecodeHdr;
uniform float uEv;
uniform float uContrast;
uniform float uSat;
uniform float uGrain;
uniform float uBloom;
uniform float uFall;
uniform float uTemp;
uniform float uBlack;
uniform float uEnvelope;
uniform float uFrameIdx;

vec3 decode(vec3 c) {
  return uDecodeHdr == 1 ? c / max(vec3(1.0) - c, vec3(0.005)) : c;
}
vec3 acesFilm(vec3 x) {
  vec3 v = max(x, vec3(0.0));
  return clamp((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
  vec2 dUv = vUv - 0.5;
  float chr = 0.0016 * dot(dUv, dUv);
  vec3 sc = vec3(
    decode(texture(uSceneTex, vUv + dUv * chr).rgb).r,
    decode(texture(uSceneTex, vUv).rgb).g,
    decode(texture(uSceneTex, vUv - dUv * chr).rgb).b
  );
  vec3 bl = uBloom > 0.0 ? texture(uBloomTex, vUv).rgb * uBloom * 2.15 * vec3(1.10, 1.01, 0.94) : vec3(0.0);
  float vFall = exp2(uEv) * max(1.0 - uFall * (2.27 * dUv.x * dUv.x + 1.35 * dUv.y * dUv.y) * (0.54 + 0.46 * dot(dUv, dUv)), 0.22);
  vec3 c = acesFilm(sc * vFall + bl);

  float l = dot(c, vec3(0.224, 0.693, 0.083));
  float b = smoothstep(0.0, 1.0, (0.44 - l) * 2.5);
  c = mix(vec3(l), c, uSat);
  float lift = (l - 0.365) * (uContrast - 1.0) + uBlack * b;
  c += vec3(lift) + vec3(0.032, 0.004, -0.036) * (uTemp * (0.12 + l * 0.7));

  float rnd = fract(sin(dot(gl_FragCoord.xy + vec2(uFrameIdx * 17.3, uFrameIdx * 31.7), vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
  c += rnd * (uGrain / 255.0) * (0.49 + 1.83 * l * (1.0 - l));
  c = pow(clamp(c, 0.0, 1.0), vec3(0.90)) * uEnvelope;
  outColor = vec4(c, 1.0);
}`;

    function compileShader(type, src) {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        const log = gl.getShaderInfoLog(s) || 'Shader compile error';
        gl.deleteShader(s);
        throw new Error(log);
      }
      return s;
    }
    function createProgram(vs, fs) {
      const p = gl.createProgram();
      const s1 = compileShader(gl.VERTEX_SHADER, vs);
      const s2 = compileShader(gl.FRAGMENT_SHADER, fs);
      gl.attachShader(p, s1);
      gl.attachShader(p, s2);
      gl.linkProgram(p);
      gl.deleteShader(s1);
      gl.deleteShader(s2);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
        throw new Error(gl.getProgramInfoLog(p) || 'Link error');
      }
      return p;
    }

    let skyProg, shadowProg, pbrProg, atmosProg, blurProg, gradeProg;
    try {
      skyProg = createProgram(FULLSCREEN_VS, SKY_FS);
      shadowProg = createProgram(SHADOW_VS, SHADOW_FS);
      pbrProg = createProgram(PBR_VS, PBR_FS);
      atmosProg = createProgram(FULLSCREEN_VS, ATMOS_FS);
      blurProg = createProgram(FULLSCREEN_VS, BLUR_FS);
      gradeProg = createProgram(FULLSCREEN_VS, GRADE_FS);
    } catch (e) {
      showError(e && e.message ? e.message : String(e));
      return;
    }

    const emptyVao = gl.createVertexArray();

    // ---- Procedural 3D Mesh Generators ----
    function uploadMesh(positions, normals, indices) {
      const vao = gl.createVertexArray();
      gl.bindVertexArray(vao);
      const vbP = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vbP);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(positions), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);

      const vbN = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vbN);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(normals), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);

      const ib = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(indices), gl.STATIC_DRAW);
      gl.bindVertexArray(null);
      return { vao, count: indices.length };
    }

    function jsNoise3(x, y, z) {
      const h = (a, b, c) => {
        const s = Math.sin(a * 127.1 + b * 311.7 + c * 74.7) * 43758.5453;
        return s - Math.floor(s);
      };
      const ix = Math.floor(x), iy = Math.floor(y), iz = Math.floor(z);
      const fx = x - ix, fy = y - iy, fz = z - iz;
      const ux = fx * fx * (3 - 2 * fx), uy = fy * fy * (3 - 2 * fy), uz = fz * fz * (3 - 2 * fz);
      const lerp = (a, b, t) => a + (b - a) * t;
      const x00 = lerp(h(ix, iy, iz), h(ix + 1, iy, iz), ux);
      const x10 = lerp(h(ix, iy + 1, iz), h(ix + 1, iy + 1, iz), ux);
      const x01 = lerp(h(ix, iy, iz + 1), h(ix + 1, iy, iz + 1), ux);
      const x11 = lerp(h(ix, iy + 1, iz + 1), h(ix + 1, iy + 1, iz + 1), ux);
      return lerp(lerp(x00, x10, uy), lerp(x01, x11, uy), uz);
    }

    function createRoundBoxMesh(bevelRatio) {
      const N = 5;
      const r = Math.min(0.32, Math.max(0.015, bevelRatio));
      const h = 0.5 - r;
      const pos = [], norm = [], idx = [];
      const faces = [
        { n: [1, 0, 0], u: [0, 0, -1], v: [0, 1, 0] },
        { n: [-1, 0, 0], u: [0, 0, 1], v: [0, 1, 0] },
        { n: [0, 1, 0], u: [1, 0, 0], v: [0, 0, -1] },
        { n: [0, -1, 0], u: [1, 0, 0], v: [0, 0, 1] },
        { n: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0] },
        { n: [0, 0, -1], u: [-1, 0, 0], v: [0, 1, 0] },
      ];
      let baseV = 0;
      for (const f of faces) {
        for (let iy = 0; iy <= N; iy++) {
          const tv = (iy / N) * 2 - 1;
          for (let ix = 0; ix <= N; ix++) {
            const tu = (ix / N) * 2 - 1;
            const qx = (f.n[0] + f.u[0] * tu + f.v[0] * tv) * 0.5;
            const qy = (f.n[1] + f.u[1] * tu + f.v[1] * tv) * 0.5;
            const qz = (f.n[2] + f.u[2] * tu + f.v[2] * tv) * 0.5;
            const cx = Math.max(-h, Math.min(h, qx));
            const cy = Math.max(-h, Math.min(h, qy));
            const cz = Math.max(-h, Math.min(h, qz));
            const dx = qx - cx, dy = qy - cy, dz = qz - cz;
            const dl = Math.hypot(dx, dy, dz);
            if (dl > 1e-6) {
              const nx = dx / dl, ny = dy / dl, nz = dz / dl;
              pos.push(cx + nx * r, cy + ny * r, cz + nz * r);
              norm.push(nx, ny, nz);
            } else {
              pos.push(qx, qy, qz);
              norm.push(f.n[0], f.n[1], f.n[2]);
            }
          }
        }
        for (let iy = 0; iy < N; iy++) {
          for (let ix = 0; ix < N; ix++) {
            const a = baseV + iy * (N + 1) + ix;
            const b = a + 1;
            const c = a + (N + 1);
            const d = c + 1;
            idx.push(a, b, d, a, d, c);
          }
        }
        baseV += (N + 1) * (N + 1);
      }
      return uploadMesh(pos, norm, idx);
    }

    function createSphereMesh(foliage) {
      const segU = foliage ? 28 : 24, segV = foliage ? 20 : 16;
      const pos = [], norm = [], idx = [];
      for (let iv = 0; iv <= segV; iv++) {
        const theta = (iv / segV) * Math.PI;
        const st = Math.sin(theta), ct = Math.cos(theta);
        for (let iu = 0; iu <= segU; iu++) {
          const phi = (iu / segU) * Math.PI * 2;
          const nx = st * Math.cos(phi), ny = ct, nz = st * Math.sin(phi);
          let rad = 1.0;
          if (foliage) {
            const f1 = jsNoise3(nx * 2.8 + 4.1, ny * 2.8 - 1.3, nz * 2.8 + 7.2);
            const f2 = jsNoise3(nx * 6.4 - 2.2, ny * 6.4 + 5.7, nz * 6.4 - 3.9);
            rad = 0.88 + 0.24 * f1 + 0.11 * f2;
          }
          pos.push(nx * rad, ny * rad, nz * rad);
          norm.push(nx, ny, nz);
        }
      }
      for (let iv = 0; iv < segV; iv++) {
        for (let iu = 0; iu < segU; iu++) {
          const a = iv * (segU + 1) + iu;
          const b = a + 1;
          const c = a + (segU + 1);
          const d = c + 1;
          idx.push(a, c, b, b, c, d);
        }
      }
      if (foliage) {
        norm.fill(0);
        for (let i = 0; i < idx.length; i += 3) {
          const i0 = idx[i] * 3, i1 = idx[i + 1] * 3, i2 = idx[i + 2] * 3;
          const ax = pos[i1] - pos[i0], ay = pos[i1 + 1] - pos[i0 + 1], az = pos[i1 + 2] - pos[i0 + 2];
          const bx = pos[i2] - pos[i0], by = pos[i2 + 1] - pos[i0 + 1], bz = pos[i2 + 2] - pos[i0 + 2];
          const cx = ay * bz - az * by, cy = az * bx - ax * bz, cz = ax * by - ay * bx;
          for (const k of [i0, i1, i2]) { norm[k] += cx; norm[k + 1] += cy; norm[k + 2] += cz; }
        }
        for (let i = 0; i < norm.length; i += 3) {
          const l = Math.hypot(norm[i], norm[i + 1], norm[i + 2]) || 1;
          norm[i] /= l; norm[i + 1] /= l; norm[i + 2] /= l;
        }
      }
      return uploadMesh(pos, norm, idx);
    }

    function createCylinderMesh() {
      const seg = 28;
      const pos = [], norm = [], idx = [];
      for (let i = 0; i <= seg; i++) {
        const a = (i / seg) * Math.PI * 2;
        const c = Math.cos(a), s = Math.sin(a);
        pos.push(c, -0.5, s, c, 0.5, s);
        norm.push(c, 0, s, c, 0, s);
      }
      for (let i = 0; i < seg; i++) {
        const k = i * 2;
        idx.push(k, k + 1, k + 3, k, k + 3, k + 2);
      }
      for (const side of [1, -1]) {
        const centerIdx = pos.length / 3;
        pos.push(0, side * 0.5, 0);
        norm.push(0, side, 0);
        for (let i = 0; i <= seg; i++) {
          const a = (i / seg) * Math.PI * 2;
          pos.push(Math.cos(a), side * 0.5, Math.sin(a));
          norm.push(0, side, 0);
        }
        for (let i = 0; i < seg; i++) {
          if (side > 0) idx.push(centerIdx, centerIdx + 1 + i + 1, centerIdx + 1 + i);
          else idx.push(centerIdx, centerIdx + 1 + i, centerIdx + 1 + i + 1);
        }
      }
      return uploadMesh(pos, norm, idx);
    }

    function createTorusMesh(minorOverMajor) {
      const segU = 32, segV = 16;
      const R = 1.0, r = Math.min(0.6, Math.max(0.05, minorOverMajor));
      const pos = [], norm = [], idx = [];
      for (let iu = 0; iu <= segU; iu++) {
        const u = (iu / segU) * Math.PI * 2;
        const cu = Math.cos(u), su = Math.sin(u);
        for (let iv = 0; iv <= segV; iv++) {
          const v = (iv / segV) * Math.PI * 2;
          const cv = Math.cos(v), sv = Math.sin(v);
          pos.push((R + r * cv) * cu, r * sv, (R + r * cv) * su);
          norm.push(cv * cu, sv, cv * su);
        }
      }
      for (let iu = 0; iu < segU; iu++) {
        for (let iv = 0; iv < segV; iv++) {
          const a = iu * (segV + 1) + iv;
          const b = a + (segV + 1);
          idx.push(a, b, b + 1, a, b + 1, a + 1);
        }
      }
      return uploadMesh(pos, norm, idx);
    }

    function createGroundMesh() {
      const S = 75.0;
      const pos = [-S, 0, -S, S, 0, -S, S, 0, S, -S, 0, S];
      const norm = [0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0];
      const idx = [0, 3, 2, 0, 2, 1];
      return uploadMesh(pos, norm, idx);
    }

    const MESHES = {
      box: createRoundBoxMesh(0.05),
      sphere: createSphereMesh(false),
      foliage: createSphereMesh(true),
      cylinder: createCylinderMesh(),
      torus: createTorusMesh(0.22),
      ground: createGroundMesh(),
    };

    // ---- Framebuffers ----
    const SHADOW_SIZE = handheld ? 512 : 1024;
    const shadowFbo = gl.createFramebuffer();
    const shadowTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, shadowTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT16, SHADOW_SIZE, SHADOW_SIZE, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_SHORT, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shadowTex, 0);
    gl.drawBuffers([gl.NONE]);
    gl.readBuffer(gl.NONE);
    const shadowReady = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);

    let sceneFbo = null, sceneTex = null, sceneDepth = null;
    let reflFbo = null, reflTex = null, reflDepth = null;
    let bloomFboA = null, bloomTexA = null;
    let bloomFboB = null, bloomTexB = null;
    let useHdrEncode = 1;

    function createColorTarget(w, h, useFloat, withDepth) {
      const fbo = gl.createFramebuffer();
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      if (useFloat) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null);
      else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      let depthRb = null;
      if (withDepth) {
        depthRb = gl.createRenderbuffer();
        gl.bindRenderbuffer(gl.RENDERBUFFER, depthRb);
        gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, w, h);
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depthRb);
      }
      const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return { fbo, tex, depthRb, ok };
    }

    function resizeTargets(heightPx) {
      const aspect = (CUT.size && CUT.size[0] && CUT.size[1]) ? (CUT.size[0] / CUT.size[1]) : (16 / 9);
      const w = Math.max(64, Math.round(heightPx * aspect / 2) * 2);
      const h = Math.max(48, Math.round(heightPx / 2) * 2);
      canvas.width = w;
      canvas.height = h;
      const bw = Math.max(32, w >> 1);
      const bh = Math.max(24, h >> 1);

      for (const f of [sceneFbo, reflFbo, bloomFboA, bloomFboB]) if (f) gl.deleteFramebuffer(f);
      for (const t of [sceneTex, reflTex, bloomTexA, bloomTexB]) if (t) gl.deleteTexture(t);
      for (const r of [sceneDepth, reflDepth]) if (r) gl.deleteRenderbuffer(r);

      let useFloat = Boolean(floatExt);
      let sRT = createColorTarget(w, h, useFloat, true);
      if (!sRT.ok && useFloat) {
        gl.deleteFramebuffer(sRT.fbo); gl.deleteTexture(sRT.tex); if (sRT.depthRb) gl.deleteRenderbuffer(sRT.depthRb);
        useFloat = false;
        sRT = createColorTarget(w, h, false, true);
      }
      useHdrEncode = useFloat ? 0 : 1;
      sceneFbo = sRT.fbo; sceneTex = sRT.tex; sceneDepth = sRT.depthRb;

      const rRT = createColorTarget(bw, bh, useFloat, true);
      reflFbo = rRT.fbo; reflTex = rRT.tex; reflDepth = rRT.depthRb;

      const bA = createColorTarget(bw, bh, useFloat, false);
      const bB = createColorTarget(bw, bh, useFloat, false);
      bloomFboA = bA.fbo; bloomTexA = bA.tex;
      bloomFboB = bB.fbo; bloomTexB = bB.tex;
    }

    let targetHeight = handheld ? 216 : 540;
    resizeTargets(targetHeight);

    const U = (prog, names) => {
      const o = {};
      for (const n of names) o[n] = gl.getUniformLocation(prog, n);
      return o;
    };
    const uSky = U(skyProg, ['uCamFwd','uCamRight','uCamUp','uRes','uTanHalfFov','uTime','uSkyZenith','uSkyHorizon','uSunDir','uSunCol','uUseHdrEncode']);
    const uShd = U(shadowProg, ['uModel','uLightVP']);
    const uPbr = U(pbrProg, ['uModel','uNormalMat','uViewProj','uLightVP','uShadowMap','uReflMap','uUseReflMap','uUseShadows','uUseHdrEncode','uClipPlane','uRes','uCamPos','uTime','uColor','uRough','uMetal','uEmissive','uRefl','uWet','uBump','uSurfId','uGroundY','uLightCount','uLightPosKind','uLightColInt','uEmCount','uEmPos','uEmCol','uSkyZenith','uSkyHorizon','uFogColor','uFogDensity','uRainStrength']);
    const uAtm = U(atmosProg, ['uRes','uTime','uRainStrength','uHazeStrength','uSkyHorizon','uHaloCount','uHaloPosRad','uHaloCol']);
    const uBlr = U(blurProg, ['uTex','uDir','uExtractBright','uDecodeHdr']);
    const uGrd = U(gradeProg, ['uSceneTex','uBloomTex','uDecodeHdr','uEv','uContrast','uSat','uGrain','uBloom','uFall','uTemp','uBlack','uEnvelope','uFrameIdx']);

    function easeT(t, kind) {
      const x = Math.min(1, Math.max(0, t));
      if (kind === 'linear') return x;
      if (kind === 'ease_in_out') return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) * 0.5;
      return x * x * (3 - 2 * x);
    }

    function computeCamera(scene, tNorm) {
      const cam = scene.camera || {};
      const from = cam.from || [0, 2.2, 6.5];
      const to = cam.to || from;
      const look = cam.look_at || [0, 1, 0];
      const e = easeT(tNorm, cam.easing || 'smoothstep');
      const mode = cam.mode || 'orbit';
      let pos = from;
      let fov = Number(cam.fov_deg) || 45;

      if (mode === 'track' || mode === 'push_in') pos = lerp3(from, to, e);
      else if (mode === 'dolly_zoom') {
        pos = lerp3(from, to, e);
        const d0 = Math.max(0.5, Math.hypot(...sub3(look, from)));
        const d1 = Math.max(0.5, Math.hypot(...sub3(look, pos)));
        fov = Math.min(82, Math.max(22, (2 * Math.atan(Math.tan(fov * 0.5 * Math.PI / 180) * (d0 / d1)) * 180) / Math.PI));
      } else if (mode === 'orbit') {
        const sOff = sub3(from, look), eOff = sub3(to, look);
        const r0 = Math.hypot(sOff[0], sOff[2]), r1 = Math.hypot(eOff[0], eOff[2]);
        const a0 = Math.atan2(sOff[2], sOff[0]);
        let a1 = Math.atan2(eOff[2], eOff[0]);
        if (a1 - a0 > Math.PI) a1 -= Math.PI * 2;
        else if (a0 - a1 > Math.PI) a1 += Math.PI * 2;
        const r = r0 + (r1 - r0) * e, ang = a0 + (a1 - a0) * e;
        pos = [look[0] + r * Math.cos(ang), from[1] + (to[1] - from[1]) * e, look[2] + r * Math.sin(ang)];
      }
      const fwd = norm3(sub3(look, pos));
      let right = norm3(cross3(fwd, [0, 1, 0]));
      let up = norm3(cross3(right, fwd));
      const roll = (Number(cam.roll_deg) || 0) * Math.PI / 180;
      if (Math.abs(roll) > 1e-4) {
        const sr = Math.sin(roll), cr = Math.cos(roll);
        const r2 = add3(mul3(right, cr), mul3(up, sr));
        const u2 = sub3(mul3(up, cr), mul3(right, sr));
        right = r2; up = u2;
      }
      return { pos, fwd, right, up, look, fovRad: fov * Math.PI / 180, tanHalfFov: Math.tan(fov * 0.5 * Math.PI / 180) };
    }

    function buildDrawList(scene, tNorm) {
      const { isWet, rain } = inferSceneWetness(scene);
      const items = [];
      const emitters = [];
      const objs = scene.objects || [];

      for (let i = 0; i < objs.length; i++) {
        const o = objs[i];
        const basePos = o.position || [0, 0, 0];
        let offset = [0, 0, 0];
        if (o.motion_rhai) {
          const fn = compileRhaiExpr(o.motion_rhai);
          if (fn) {
            try {
              const res = fn(tNorm, i, basePos[0], basePos[1], basePos[2], basePos[0], basePos[1], basePos[2], 1);
              if (Array.isArray(res) && res.length >= 3) offset = [Number(res[0]) || 0, Number(res[1]) || 0, Number(res[2]) || 0];
            } catch {}
          }
        }
        const pos = add3(basePos, offset);
        const rotDeg = o.rotation_deg || [0, 0, 0];
        const s = o.scale || [1, 1, 1];
        const prm = o.params || {};
        const mat = o.material || {};
        const primStr = o.primitive || 'round_box';
        const surfId = inferSurface(o.part_id, primStr, mat, isWet);

        let color = mat.color || [0.78, 0.78, 0.80];
        if (o.material_rhai) {
          const fn = compileRhaiExpr(o.material_rhai);
          if (fn) {
            try {
              const res = fn(tNorm, i, pos[0], pos[1], pos[2], pos[0], pos[1], pos[2], 1);
              if (Array.isArray(res) && res.length >= 3) color = [Number(res[0]) || color[0], Number(res[1]) || color[1], Number(res[2]) || color[2]];
            } catch {}
          }
        }

        const rough = mat.roughness !== undefined ? Number(mat.roughness) : 0.4;
        const metal = mat.metallic !== undefined ? Number(mat.metallic) : 0.0;
        const emissive = mat.emissive || [0, 0, 0];
        const refl = mat.reflectivity !== undefined ? Number(mat.reflectivity) : 0.0;
        const wet = (mat.wetness !== undefined && Number(mat.wetness) >= 0) ? Number(mat.wetness) : (isWet ? (0.45 + 0.45 * refl) : 0.0);
        const bump = mat.bump_strength !== undefined ? Number(mat.bump_strength) : 0.45;

        if (surfId === SURFACE_ID.emissive_lens) emitters.push({ pos, color: emissive });

        if (primStr === 'prism_louvers') {
          const fins = Math.min(20, Math.max(1, Number(prm.fin_count) || 8));
          const tiltDeg = Number(prm.fin_tilt_deg) || 32;
          const spacing = Math.max(0.05, Number(prm.fin_spacing) || 0.28);
          const startY = -0.5 * (fins - 1) * spacing;
          for (let fi = 0; fi < fins; fi++) {
            const fp = [pos[0], pos[1] + startY + fi * spacing, pos[2]];
            const model = mat4FromTRS(fp, [(rotDeg[0] || 0) - tiltDeg, rotDeg[1] || 0, rotDeg[2] || 0], [s[0], 0.044, s[2]]);
            items.push({ mesh: MESHES.box, model, normalMat: mat3NormalFromModel(model), color, rough, metal, emissive, refl, wet, bump, surfId });
          }
        } else if (primStr === 'spline_tube') {
          const pts = prm.points || [[-1, 0, 0], [0, 0.8, 0], [1, 0, 0]];
          const rad = Number(prm.minor_radius) || 0.12;
          for (let pi = 0; pi < pts.length - 1; pi++) {
            const a = add3(pos, pts[pi]), b = add3(pos, pts[pi + 1]);
            const d = sub3(b, a), len = Math.max(0.02, Math.hypot(...d));
            const mid = mul3(add3(a, b), 0.5);
            const yaw = Math.atan2(d[0], d[2]) * 180 / Math.PI;
            const pitch = Math.acos(Math.max(-1, Math.min(1, d[1] / len))) * 180 / Math.PI;
            const model = mat4FromTRS(mid, [pitch, yaw, 0], [rad, len, rad]);
            items.push({ mesh: MESHES.cylinder, model, normalMat: mat3NormalFromModel(model), color, rough, metal, emissive, refl, wet, bump, surfId });
          }
        } else {
          let mesh = MESHES.box;
          let sc = [s[0], s[1], s[2]];
          if (primStr === 'sphere') {
            mesh = surfId === SURFACE_ID.foliage ? MESHES.foliage : MESHES.sphere;
            const rad = (prm.radius !== undefined ? Number(prm.radius) : 1.0) * Math.max(s[0], s[1], s[2]);
            sc = [rad, rad, rad];
          } else if (primStr === 'cylinder') {
            mesh = MESHES.cylinder;
            const rad = (prm.radius !== undefined ? Number(prm.radius) : 0.5) * s[0];
            sc = [rad, s[1], rad];
          } else if (primStr === 'torus') {
            mesh = MESHES.torus;
            const maj = (prm.radius !== undefined ? Number(prm.radius) : 1.0) * s[0];
            sc = [maj, maj, maj];
          } else if (primStr === 'plane') {
            mesh = MESHES.ground;
            sc = [1, 1, 1];
          }
          const model = mat4FromTRS(pos, rotDeg, sc);
          items.push({ mesh, model, normalMat: mat3NormalFromModel(model), color, rough, metal, emissive, refl, wet, bump, surfId });
        }
      }
      return { items, emitters, isWet, rain };
    }

    // ---- Web Audio 48kHz Synthesizer ----
    let audioCtx = null, audioBuf = null, audioSrc = null, audioOn = false, mediaDestNode = null;
    async function buildAudioBuffer(ctx) {
      // Yield between chunks of long scores to keep controls responsive.
      let deadline = performance.now() + 8;
      const yieldControl = () => window.scheduler?.yield?.() || new Promise(resolve => setTimeout(resolve, 0));
      const sr = Number(SCORE.sample_rate) || 48000;
      const pairsPerFrame = Math.max(1, Math.floor(sr / fps));
      const totalSamples = totalFrames * pairsPerFrame;
      const buf = ctx.createBuffer(2, totalSamples, sr);
      const chL = buf.getChannelData(0), chR = buf.getChannelData(1);
      const master = Number(SCORE.master_gain) || 0.8;
      const hashF = (n) => {
        n = Math.imul(n ^ (n >>> 16), 0x7feb352d);
        n = Math.imul(n ^ (n >>> 15), 0x846ca68b);
        return ((n ^ (n >>> 16)) >>> 8) / 16777216.0 - 0.5;
      };
      for (const tr of (SCORE.tracks || [])) {
        const sF = Math.max(0, Number(tr.start_frame) || 0), eF = Math.min(totalFrames, Number(tr.end_frame) || 0);
        if (eF <= sF) continue;
        const sS = sF * pairsPerFrame, eS = eF * pairsPerFrame, trLen = Math.max(1, eS - sS);
        const freq = Number(tr.freq_hz) || 220, gain = Number(tr.gain) || 0.2;
        const pan = Math.min(1, Math.max(-1, Number(tr.pan) || 0));
        const gL = gain * Math.sqrt((1 - pan) * 0.5 + 0.25), gR = gain * Math.sqrt((1 + pan) * 0.5 + 0.25);
        const kind = tr.kind || 'pad';
        let lp = 0;
        for (let i = sS; i < eS; i++) {
          if ((i & 16383) === 0 && performance.now() >= deadline) {
            await yieldControl();
            if (!visible() || !audioOn) return null;
            deadline = performance.now() + 8;
          }
          const ts = i - sS, t = i / sr, prog = ts / trLen;
          const env = Math.min(1, prog * 8) * Math.min(1, (1 - prog) * 8);
          let b = 0;
          if (kind === 'pad') b = 0.5 * Math.sin(2 * Math.PI * freq * t) + 0.3 * Math.sin(2 * Math.PI * freq * 1.5 * t) + 0.2 * Math.sin(2 * Math.PI * freq * 0.5 * t);
          else if (kind === 'drone') b = 0.65 * Math.sin(2 * Math.PI * freq * t) + 0.35 * Math.sin(2 * Math.PI * freq * 1.004 * t);
          else if (kind === 'pulse') b = Math.sin(2 * Math.PI * freq * t) * Math.pow(Math.max(0, Math.sin(2 * Math.PI * 2 * t)), 3);
          else if (kind === 'chime') b = (Math.sin(2 * Math.PI * freq * t) + 0.35 * Math.sin(2 * Math.PI * freq * 2.756 * t)) * Math.exp(-(ts / sr) * 3.2);
          else if (kind === 'rain_noise') {
            const w = hashF(i); lp = lp * 0.86 + w * 0.14;
            const drop = (i & 511) === 0 ? hashF(Math.imul(i, 17)) * 0.65 : 0;
            b = (lp * 2.1 + w * 0.18 + drop) * 0.72;
          } else if (kind === 'ocean_noise') {
            const sw = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(2 * Math.PI * 0.16 * t));
            lp = lp * 0.92 + hashF(i >> 1) * 0.08; b = lp * 2.4 * sw;
          } else if (kind === 'sweep') b = Math.sin(2 * Math.PI * freq * (0.65 + 0.85 * prog) * t);
          const s = b * env * master;
          chL[i] += s * gL; chR[i] += s * gR;
        }
      }
      for (let i = 0; i < totalSamples; i++) {
        if ((i & 16383) === 0 && performance.now() >= deadline) {
          await yieldControl();
          if (!visible() || !audioOn) return null;
          deadline = performance.now() + 8;
        }
        chL[i] = Math.tanh(chL[i]) * 0.98;
        chR[i] = Math.tanh(chR[i]) * 0.98;
      }
      return buf;
    }

    function syncAudio(timeSec, shouldPlay) {
      if (audioSrc) { try { audioSrc.stop(); } catch {} audioSrc.disconnect(); audioSrc = null; }
      if (!shouldPlay || !audioOn || !audioBuf || !visible()) return;
      if (audioCtx.state === 'suspended') audioCtx.resume();
      const src = audioCtx.createBufferSource();
      src.buffer = audioBuf; src.loop = true;
      src.connect(audioCtx.destination);
      if (mediaDestNode) src.connect(mediaDestNode);
      src.start(0, timeSec % totalDuration);
      audioSrc = src;
    }

    // ---- Player Controls ----
    let playing = false, currentTime = 0, rainEnabled = true, bloomEnabled = true, grainEnabled = true;
    let frameCounter = 0, fpsSmoothed = fps, automaticResolution = true, preview = true;
    let recorder = null, recordedChunks = [];

    const btnPlay = document.getElementById('btn-play');
    const btnRestart = document.getElementById('btn-restart');
    const btnPrev = document.getElementById('btn-prev');
    const btnNext = document.getElementById('btn-next');
    const btnAudio = document.getElementById('btn-audio');
    const btnRain = document.getElementById('btn-rain');
    const btnBloom = document.getElementById('btn-bloom');
    const btnGrain = document.getElementById('btn-grain');
    const btnRecord = document.getElementById('btn-record');
    const btnDownload = document.getElementById('btn-download');
    const btnFs = document.getElementById('btn-fs');
    const selRes = document.getElementById('sel-res');
    selRes.value = String(targetHeight);
    const scrubber = document.getElementById('scrubber');
    const hudShot = document.getElementById('hud-shot');
    const hudPerf = document.getElementById('hud-perf');
    const timeReadout = document.getElementById('time-readout');

    function updatePlayBtn() { btnPlay.textContent = playing ? '⏸ Tạm dừng' : '▶ Phát phim'; }
    function findShot(tSec) {
      if (timeline.length === 0) return { index: 0, id: '01', scene_id: Object.keys(SCENES)[0], label: 'Scene 01', frames: 48, startSec: 0, endSec: 2, fade_in: 0, fade_out: 0 };
      for (let i = 0; i < timeline.length; i++) if (tSec < timeline[i].endSec) return timeline[i];
      return timeline[timeline.length - 1];
    }
    // Only enqueue a frame when visible and actively playing or invalidated.
    // Clearing the clock on hide prevents both a catch-up burst and audio drift.
    const periodMs = 1000 / fps;
    let scheduled = null, nextDue = 0, lastDraw = null;
    let away = false, dirty = true, mixing = false, contextLost = false;
    const visible = () => !away && !document.hidden && !contextLost;

    function schedule() {
      if (scheduled === null && visible() && (playing || dirty)) {
        scheduled = requestAnimationFrame(renderTick);
      }
    }
    function redraw() {
      dirty = true;
      schedule();
    }
    function syncPlayback() {
      if (scheduled !== null) cancelAnimationFrame(scheduled);
      scheduled = lastDraw = null;
      nextDue = 0;
      const active = playing && visible();
      if (recorder) {
        if (!active && recorder.state === 'recording') recorder.pause();
        if (active && recorder.state === 'paused') recorder.resume();
      }
      syncAudio(currentTime, active);
      if (visible() && audioOn && !audioBuf) prepareSound();
      schedule();
    }
    document.addEventListener('visibilitychange', syncPlayback);
    window.addEventListener('pagehide', () => { away = true; syncPlayback(); });
    window.addEventListener('pageshow', () => { away = false; syncPlayback(); });
    canvas.addEventListener('webglcontextlost', () => {
      contextLost = true;
      playing = dirty = false;
      syncPlayback();
      if (recorder && recorder.state !== 'inactive') recorder.stop();
      updatePlayBtn();
      showError('Đã mất kết nối WebGL. Hãy tải lại trang hoặc xem bản MP4.');
    });

    function seekTo(sec) {
      preview = false;
      currentTime = Math.max(0, Math.min(sec, totalDuration - 1 / fps));
      dirty = true;
      syncPlayback();
    }
    btnPlay.addEventListener('click', () => {
      preview = false;
      playing = !playing;
      updatePlayBtn();
      syncPlayback();
    });
    btnRestart.addEventListener('click', () => seekTo(0));
    btnPrev.addEventListener('click', () => { const sh = findShot(currentTime); seekTo(timeline[(sh.index - 1 + timeline.length) % timeline.length].startSec); });
    btnNext.addEventListener('click', () => { const sh = findShot(currentTime); seekTo(timeline[(sh.index + 1) % timeline.length].startSec); });
    scrubber.addEventListener('input', () => seekTo((Number(scrubber.value) / 1000) * totalDuration));
    function updateSoundBtn() {
      btnAudio.classList.toggle('active', audioOn);
      btnAudio.textContent = !audioOn ? '🔊 Âm thanh: Tắt' : mixing ? 'Đang tạo âm thanh…' : '🔊 Âm thanh: Bật';
    }
    async function prepareSound() {
      if (mixing) return;
      mixing = true;
      if (!recorder) btnRecord.disabled = true;
      updateSoundBtn();
      try {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!audioCtx) audioCtx = new AC({ sampleRate: Number(SCORE.sample_rate) || 48000 });
        if (audioCtx.state === 'suspended') audioCtx.resume();
        if (!audioBuf) audioBuf = await buildAudioBuffer(audioCtx);
        syncAudio(currentTime, playing);
      } catch (err) {
        audioOn = false;
        alert('Không thể tạo âm thanh. ' + err.message);
      } finally {
        mixing = false;
        btnRecord.disabled = false;
        updateSoundBtn();
      }
    }
    btnAudio.addEventListener('click', () => {
      audioOn = !audioOn;
      if (audioOn) prepareSound();
      else { syncAudio(currentTime, false); updateSoundBtn(); }
    });
    btnRain.addEventListener('click', () => {
      rainEnabled = !rainEnabled;
      btnRain.classList.toggle('active', rainEnabled);
      redraw();
    });
    btnBloom.addEventListener('click', () => {
      bloomEnabled = !bloomEnabled;
      btnBloom.classList.toggle('active', bloomEnabled);
      redraw();
    });
    btnGrain.addEventListener('click', () => {
      grainEnabled = !grainEnabled;
      btnGrain.classList.toggle('active', grainEnabled);
      redraw();
    });
    selRes.addEventListener('change', () => {
      automaticResolution = false;
      targetHeight = Number(selRes.value) || 540;
      resizeTargets(targetHeight);
      redraw();
    });
    btnFs.addEventListener('click', () => {
      const root = document.getElementById('cinema-root');
      if (!document.fullscreenElement) root.requestFullscreen?.(); else document.exitFullscreen?.();
    });
    btnDownload.addEventListener('click', downloadCinemaHtml);
    btnRecord.addEventListener('click', () => {
      if (recorder) {
        if (recorder.state !== 'inactive') recorder.stop();
        return;
      }
      if (!canvas.captureStream || typeof MediaRecorder === 'undefined') {
        alert('Trình duyệt hiện tại không hỗ trợ ghi video từ Canvas.');
        return;
      }
      let stream;
      function release() {
        if (mediaDestNode && audioSrc) { try { audioSrc.disconnect(mediaDestNode); } catch {} }
        if (stream) stream.getTracks().forEach(track => track.stop());
        mediaDestNode = recorder = null;
        recordedChunks = [];
        selRes.disabled = false;
        btnRecord.disabled = mixing;
        btnRecord.classList.remove('recording');
        btnRecord.textContent = '⏺ Ghi Video (GPU)';
      }
      try {
        stream = canvas.captureStream(fps);
        if (audioOn && audioCtx) {
          mediaDestNode = audioCtx.createMediaStreamDestination();
          for (const track of mediaDestNode.stream.getAudioTracks()) stream.addTrack(track);
        }
        const mime = ['video/mp4', 'video/webm;codecs=vp9,opus', 'video/webm']
          .find(t => MediaRecorder.isTypeSupported(t));
        if (!mime) throw Error('Không có codec ghi hình tương thích');
        recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 6000000 });
        recorder.ondataavailable = e => { if (e.data?.size) recordedChunks.push(e.data); };
        recorder.onstop = () => {
          const blob = new Blob(recordedChunks, { type: mime });
          release();
          if (!blob.size) return;
          const a = document.createElement('a');
          a.href = URL.createObjectURL(blob);
          a.download = 'cine3d-gpu-render.' + (mime.includes('mp4') ? 'mp4' : 'webm');
          a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 15000);
        };
        recorder.start();
        playing = true;
        seekTo(0);
        updatePlayBtn();
        selRes.disabled = true;
        btnRecord.classList.add('recording');
        btnRecord.textContent = '⏹ Đang ghi... Bấm dừng';
      } catch (err) {
        release();
        alert('Không khởi động được ghi hình. ' + err.message);
      }
    });
    window.addEventListener('keydown', (ev) => {
      if (ev.target && (ev.target.tagName === 'INPUT' || ev.target.tagName === 'SELECT')) return;
      if (ev.code === 'Space') { ev.preventDefault(); btnPlay.click(); }
      else if (ev.code === 'ArrowLeft') { ev.preventDefault(); btnPrev.click(); }
      else if (ev.code === 'ArrowRight') { ev.preventDefault(); btnNext.click(); }
      else if (ev.code === 'KeyF') { ev.preventDefault(); btnFs.click(); }
    });

    // ---- Main Real-Time PBR Render Loop ----
    function drawScenePass(targetFbo, w, h, cam, vp, lightVP, scene, drawData, clipPlane, useReflMap, drawGround) {
      const bg = scene.background || {};
      const skyZen = bg.sky_zenith || [0.07, 0.12, 0.22];
      const skyHor = bg.sky_horizon || [0.22, 0.30, 0.42];
      const fogCol = bg.fog_color || [0.16, 0.21, 0.30];
      const lights = (scene.lights || []).slice(0, 8);
      const sunL = lights.find(l => l.kind !== 'point') || { position: [-0.5, 0.75, 0.5], color: [0.8, 0.9, 1.0] };

      gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo);
      gl.viewport(0, 0, w, h);
      gl.clearColor(0, 0, 0, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.useProgram(skyProg);
      gl.bindVertexArray(emptyVao);
      gl.uniform3fv(uSky.uCamFwd, cam.fwd);
      gl.uniform3fv(uSky.uCamRight, cam.right);
      gl.uniform3fv(uSky.uCamUp, cam.up);
      gl.uniform2f(uSky.uRes, w, h);
      gl.uniform1f(uSky.uTanHalfFov, cam.tanHalfFov);
      gl.uniform1f(uSky.uTime, currentTime);
      gl.uniform3fv(uSky.uSkyZenith, skyZen);
      gl.uniform3fv(uSky.uSkyHorizon, skyHor);
      gl.uniform3fv(uSky.uSunDir, sunL.position || [-0.5, 0.75, 0.5]);
      gl.uniform3fv(uSky.uSunCol, sunL.color || [0.8, 0.9, 1.0]);
      gl.uniform1i(uSky.uUseHdrEncode, useHdrEncode);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.enable(gl.DEPTH_TEST);
      gl.depthMask(true);
      gl.depthFunc(gl.LEQUAL);
      gl.useProgram(pbrProg);

      const lpk = new Float32Array(32), lci = new Float32Array(32);
      for (let i = 0; i < lights.length; i++) {
        const L = lights[i];
        const lp = L.position || [0, 2, 0], lc = L.color || [1, 1, 1];
        lpk[i * 4] = lp[0]; lpk[i * 4 + 1] = lp[1]; lpk[i * 4 + 2] = lp[2]; lpk[i * 4 + 3] = L.kind === 'point' ? 1.0 : 0.0;
        lci[i * 4] = lc[0]; lci[i * 4 + 1] = lc[1]; lci[i * 4 + 2] = lc[2]; lci[i * 4 + 3] = Number(L.intensity) || 1.0;
      }
      const emPos = new Float32Array(24), emCol = new Float32Array(24);
      const emN = Math.min(6, drawData.emitters.length);
      for (let i = 0; i < emN; i++) {
        const E = drawData.emitters[i];
        emPos[i * 4] = E.pos[0]; emPos[i * 4 + 1] = E.pos[1]; emPos[i * 4 + 2] = E.pos[2];
        emCol[i * 4] = E.color[0]; emCol[i * 4 + 1] = E.color[1]; emCol[i * 4 + 2] = E.color[2];
      }

      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, shadowTex);
      gl.uniform1i(uPbr.uShadowMap, 0);
      gl.activeTexture(gl.TEXTURE1);
      // A texture cannot be both a sampler and the active color attachment.
      gl.bindTexture(gl.TEXTURE_2D, useReflMap ? reflTex : null);
      gl.uniform1i(uPbr.uReflMap, 1);

      gl.uniformMatrix4fv(uPbr.uViewProj, false, vp);
      gl.uniformMatrix4fv(uPbr.uLightVP, false, lightVP);
      gl.uniform1i(uPbr.uUseReflMap, useReflMap ? 1 : 0);
      gl.uniform1i(uPbr.uUseShadows, shadowReady ? 1 : 0);
      gl.uniform1i(uPbr.uUseHdrEncode, useHdrEncode);
      gl.uniform4fv(uPbr.uClipPlane, clipPlane);
      gl.uniform2f(uPbr.uRes, w, h);
      gl.uniform3fv(uPbr.uCamPos, cam.pos);
      gl.uniform1f(uPbr.uTime, currentTime);
      gl.uniform1f(uPbr.uGroundY, bg.ground_y !== null && bg.ground_y !== undefined ? Number(bg.ground_y) : 0.0);
      gl.uniform1i(uPbr.uLightCount, lights.length);
      gl.uniform4fv(uPbr.uLightPosKind, lpk);
      gl.uniform4fv(uPbr.uLightColInt, lci);
      gl.uniform1i(uPbr.uEmCount, emN);
      gl.uniform4fv(uPbr.uEmPos, emPos);
      gl.uniform4fv(uPbr.uEmCol, emCol);
      gl.uniform3fv(uPbr.uSkyZenith, skyZen);
      gl.uniform3fv(uPbr.uSkyHorizon, skyHor);
      gl.uniform3fv(uPbr.uFogColor, fogCol);
      gl.uniform1f(uPbr.uFogDensity, Number(bg.fog_density) || 0.015);
      gl.uniform1f(uPbr.uRainStrength, rainEnabled ? drawData.rain : 0.0);

      for (const it of drawData.items) {
        gl.uniformMatrix4fv(uPbr.uModel, false, it.model);
        gl.uniformMatrix3fv(uPbr.uNormalMat, false, it.normalMat);
        gl.uniform3fv(uPbr.uColor, it.color);
        gl.uniform1f(uPbr.uRough, it.rough);
        gl.uniform1f(uPbr.uMetal, it.metal);
        gl.uniform3fv(uPbr.uEmissive, it.emissive);
        gl.uniform1f(uPbr.uRefl, it.refl);
        gl.uniform1f(uPbr.uWet, it.wet);
        gl.uniform1f(uPbr.uBump, it.bump);
        gl.uniform1i(uPbr.uSurfId, it.surfId);
        gl.bindVertexArray(it.mesh.vao);
        gl.drawElements(gl.TRIANGLES, it.mesh.count, gl.UNSIGNED_SHORT, 0);
      }

      if (drawGround && bg.ground_y !== null && bg.ground_y !== undefined) {
        const gy = Number(bg.ground_y);
        const gModel = mat4FromTRS([0, gy, 0], [0, 0, 0], [1, 1, 1]);
        const gSurfName = bg.ground_surface && bg.ground_surface !== 'auto' ? bg.ground_surface : (drawData.isWet ? 'wet_asphalt' : 'granite');
        const gSurfId = SURFACE_ID[gSurfName] !== undefined ? SURFACE_ID[gSurfName] : 0;
        gl.uniformMatrix4fv(uPbr.uModel, false, gModel);
        gl.uniformMatrix3fv(uPbr.uNormalMat, false, new Float32Array([1,0,0, 0,1,0, 0,0,1]));
        gl.uniform3fv(uPbr.uColor, [0.095, 0.105, 0.125]);
        gl.uniform1f(uPbr.uRough, 0.24);
        gl.uniform1f(uPbr.uMetal, 0.04);
        gl.uniform3fv(uPbr.uEmissive, [0, 0, 0]);
        gl.uniform1f(uPbr.uRefl, drawData.isWet ? 0.62 : 0.18);
        gl.uniform1f(uPbr.uWet, drawData.isWet ? 0.88 : 0.10);
        gl.uniform1f(uPbr.uBump, 0.55);
        gl.uniform1i(uPbr.uSurfId, gSurfId);
        gl.bindVertexArray(MESHES.ground.vao);
        gl.drawElements(gl.TRIANGLES, MESHES.ground.count, gl.UNSIGNED_SHORT, 0);
      }
    }

    function renderTick(now) {
      scheduled = null;
      if (!visible() || (!playing && !dirty)) return;
      if (!dirty && now + 0.01 < nextDue) {
        schedule();
        return;
      }
      const tStart = performance.now();
      const dt = lastDraw === null ? 0 : Math.max(0, (now - lastDraw) / 1000);
      lastDraw = now;
      // Retain fractional deadlines on fast displays, drop missed ones on slow devices.
      nextDue = (dirty || !nextDue || now >= nextDue + periodMs)
        ? now + periodMs : nextDue + periodMs;
      dirty = false;
      if (playing) {
        currentTime += dt;
        if (currentTime >= totalDuration) {
          if (recorder && recorder.state === 'recording') {
            recorder.stop();
            currentTime = Math.max(0, totalDuration - 1 / fps);
            playing = false;
            updatePlayBtn();
            syncAudio(currentTime, false);
          } else currentTime %= totalDuration;
        }
      }
      if (dt > 0) fpsSmoothed = fpsSmoothed * 0.90 + (1 / dt) * 0.10;
      if (!playing || (frameCounter & 7) === 0) {
        hudPerf.textContent = `WebGL2 PBR • ${canvas.width}×${canvas.height} • ${Math.round(fpsSmoothed)} FPS`;
      }

      const shot = findShot(currentTime);
      const scene = SCENES[shot.scene_id] || Object.values(SCENES)[0];
      if (!scene) {
        playing = false;
        syncPlayback();
        updatePlayBtn();
        showError('Thiếu dữ liệu cảnh.');
        return;
      }

      const shotDur = Math.max(1 / fps, shot.endSec - shot.startSec);
      const tNorm = Math.min(1, Math.max(0, (currentTime - shot.startSec) / shotDur));
      const frameInShot = tNorm * Math.max(0, shot.frames - 1);
      const envIn = shot.fade_in > 0 ? Math.min(1, (frameInShot + 1) / (shot.fade_in + 1)) : 1;
      const envOut = shot.fade_out > 0 ? Math.min(1, Math.max(0, shot.frames - 1 - frameInShot) / shot.fade_out) : 1;
      const envelope = (envIn * envIn * (3 - 2 * envIn)) * (envOut * envOut * (3 - 2 * envOut));

      hudShot.textContent = `Shot ${shot.id} (${shot.index + 1}/${timeline.length}) · ${shot.label}`;
      timeReadout.textContent = `${currentTime.toFixed(1)}s / ${totalDuration.toFixed(1)}s`;
      scrubber.value = String(Math.round((currentTime / Math.max(totalDuration, 0.001)) * 1000));

      const drawData = buildDrawList(scene, tNorm);
      const cam = computeCamera(scene, tNorm);
      const aspect = canvas.width / Math.max(1, canvas.height);
      const proj = mat4Perspective(cam.fovRad, aspect, 0.1, 140.0);
      const view = mat4LookBasis(cam.pos, cam.right, cam.up, cam.fwd);
      const vp = mat4Mul(proj, view);

      const lights = scene.lights || [];
      const keyL = lights.find(l => l.kind !== 'point') || { position: [-0.5, 0.75, 0.5] };
      const lDir = norm3(keyL.position || [-0.5, 0.75, 0.5]);
      const lTarget = cam.look || [0, 1, 0];
      const lPos = add3(lTarget, mul3(lDir, 18.0));
      const lFwd = norm3(sub3(lTarget, lPos));
      const lUpRef = Math.abs(lFwd[1]) > 0.95 ? [1, 0, 0] : [0, 1, 0];
      const lRight = norm3(cross3(lFwd, lUpRef));
      const lUp = norm3(cross3(lRight, lFwd));
      const lightVP = mat4Mul(mat4Ortho(-14, 14, -14, 14, 1.0, 48.0), mat4LookBasis(lPos, lRight, lUp, lFwd));

      // Pass 1: Shadow Map
      if (shadowReady) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
        gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.clear(gl.DEPTH_BUFFER_BIT);
        gl.useProgram(shadowProg);
        gl.uniformMatrix4fv(uShd.uLightVP, false, lightVP);
        for (const it of drawData.items) {
          gl.uniformMatrix4fv(uShd.uModel, false, it.model);
          gl.bindVertexArray(it.mesh.vao);
          gl.drawElements(gl.TRIANGLES, it.mesh.count, gl.UNSIGNED_SHORT, 0);
        }
      }

      const bg = scene.background || {};
      const hasGround = bg.ground_y !== null && bg.ground_y !== undefined;
      const gy = hasGround ? Number(bg.ground_y) : 0.0;

      // Pass 2: Planar Wet Reflection FBO (half-res mirrored across y = gy)
      const rw = Math.max(32, canvas.width >> 1), rh = Math.max(24, canvas.height >> 1);
      if (hasGround && drawData.isWet) {
        const mirPos = [cam.pos[0], 2 * gy - cam.pos[1], cam.pos[2]];
        const mirFwd = norm3([cam.fwd[0], -cam.fwd[1], cam.fwd[2]]);
        const mirRight = norm3(cross3(mirFwd, [0, 1, 0]));
        const mirUp = norm3(cross3(mirRight, mirFwd));
        const mirCam = { pos: mirPos, fwd: mirFwd, right: mirRight, up: mirUp, tanHalfFov: cam.tanHalfFov };
        const mirVP = mat4Mul(proj, mat4LookBasis(mirPos, mirRight, mirUp, mirFwd));
        drawScenePass(reflFbo, rw, rh, mirCam, mirVP, lightVP, scene, drawData, [0, 1, 0, -(gy - 0.01)], false, false);
      }

      // Pass 3: Main Scene HDR Pass
      drawScenePass(sceneFbo, canvas.width, canvas.height, cam, vp, lightVP, scene, drawData, [0, 1, 0, 1000.0], hasGround && drawData.isWet, true);

      // Pass 3b: Additive Volumetric Light Halos + Delicate Falling Rain Overlay
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE);
      gl.useProgram(atmosProg);
      gl.bindVertexArray(emptyVao);
      const hPos = new Float32Array(48), hCol = new Float32Array(48);
      let hCount = 0;
      for (const L of lights) {
        if (L.kind !== 'point' || hCount >= 12) continue;
        const p2 = projectPoint(vp, L.position || [0, 2, 0]);
        if (!p2) continue;
        hPos[hCount * 4] = p2[0]; hPos[hCount * 4 + 1] = p2[1]; hPos[hCount * 4 + 2] = Math.min(0.45, 1.35 / p2[2]); hPos[hCount * 4 + 3] = 0.22;
        const lc = L.color || [1, 0.8, 0.5]; const inten = Number(L.intensity) || 1;
        hCol[hCount * 4] = lc[0] * inten; hCol[hCount * 4 + 1] = lc[1] * inten; hCol[hCount * 4 + 2] = lc[2] * inten;
        hCount++;
      }
      for (const E of drawData.emitters) {
        if (hCount >= 12) break;
        const p2 = projectPoint(vp, E.pos);
        if (!p2) continue;
        hPos[hCount * 4] = p2[0]; hPos[hCount * 4 + 1] = p2[1]; hPos[hCount * 4 + 2] = Math.min(0.32, 0.72 / p2[2]); hPos[hCount * 4 + 3] = 0.24;
        hCol[hCount * 4] = E.color[0]; hCol[hCount * 4 + 1] = E.color[1]; hCol[hCount * 4 + 2] = E.color[2];
        hCount++;
      }
      gl.uniform2f(uAtm.uRes, canvas.width, canvas.height);
      gl.uniform1f(uAtm.uTime, currentTime);
      gl.uniform1f(uAtm.uRainStrength, rainEnabled ? drawData.rain : 0.0);
      gl.uniform1f(uAtm.uHazeStrength, bg.haze_strength !== undefined ? Number(bg.haze_strength) : 0.35);
      gl.uniform3fv(uAtm.uSkyHorizon, bg.sky_horizon || [0.22, 0.30, 0.42]);
      gl.uniform1i(uAtm.uHaloCount, hCount);
      gl.uniform4fv(uAtm.uHaloPosRad, hPos);
      gl.uniform4fv(uAtm.uHaloCol, hCol);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.disable(gl.BLEND);

      // Pass 4 & 5: Half-Res Separable Bloom
      const gr = CUT.grade || {};
      const bloom = bloomEnabled ? (gr.bloom !== undefined ? Number(gr.bloom) : 0.045) : 0.0;
      if (bloom > 0) {
        gl.useProgram(blurProg);
        gl.viewport(0, 0, rw, rh);
        gl.bindFramebuffer(gl.FRAMEBUFFER, bloomFboA);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, sceneTex);
        gl.uniform1i(uBlr.uTex, 0);
        gl.uniform2f(uBlr.uDir, 1.0 / rw, 0.0);
        gl.uniform1i(uBlr.uExtractBright, 1);
        gl.uniform1i(uBlr.uDecodeHdr, useHdrEncode);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        gl.bindFramebuffer(gl.FRAMEBUFFER, bloomFboB);
        gl.bindTexture(gl.TEXTURE_2D, bloomTexA);
        gl.uniform2f(uBlr.uDir, 0.0, 1.0 / rh);
        gl.uniform1i(uBlr.uExtractBright, 0);
        gl.uniform1i(uBlr.uDecodeHdr, 0);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      // Pass 6: ACES Filmic Grade + Night Shift Grain -> Screen
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.useProgram(gradeProg);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, sceneTex);
      gl.uniform1i(uGrd.uSceneTex, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, bloomTexB);
      gl.uniform1i(uGrd.uBloomTex, 1);
      gl.uniform1i(uGrd.uDecodeHdr, useHdrEncode);
      gl.uniform1f(uGrd.uEv, Number(gr.ev) || 0.0);
      gl.uniform1f(uGrd.uContrast, gr.contrast !== undefined ? Number(gr.contrast) : 1.0);
      gl.uniform1f(uGrd.uSat, gr.sat !== undefined ? Number(gr.sat) : 1.0);
      gl.uniform1f(uGrd.uGrain, grainEnabled ? (Number(gr.grain) || 2.0) : 0.0);
      gl.uniform1f(uGrd.uBloom, bloom);
      gl.uniform1f(uGrd.uFall, gr.fall !== undefined ? Number(gr.fall) : 0.052);
      gl.uniform1f(uGrd.uTemp, Number(gr.temp) || 0.0);
      gl.uniform1f(uGrd.uBlack, Number(gr.black) || 0.0012);
      // Keep the first idle preview legible even on a fade from black.
      gl.uniform1f(uGrd.uEnvelope, (shot.raw || preview) ? 1.0 : envelope);
      gl.uniform1f(uGrd.uFrameIdx, (frameCounter++) % 1024);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      if (playing && automaticResolution && !recorder && frameCounter === 3 &&
          performance.now() - tStart > 95 && targetHeight > 360) {
        targetHeight = 360;
        selRes.value = '360';
        resizeTargets(360);
        dirty = true;
      }
      schedule();
    }

    updatePlayBtn();
    schedule();
  })();
  }
  </script>
</body>
</html>
"####;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::scaffold_short_film;

    #[test]
    fn native_playback_requires_current_output_and_only_refreshes_managed_html() {
        let dir = std::env::temp_dir().join(format!("cine3d-movie-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        scaffold_short_film(&dir, "503", Some("Tàu & __CINE3D_PAYLOAD__"), 1, 24).unwrap();
        let spec = load_project(&dir).unwrap();
        let html = dir.join("cinema-player.html");
        let read = || fs::read_to_string(&html).unwrap();
        assert!(read().starts_with(PLAYER_HEADER));
        assert!(read().contains("Tàu &amp; __CINE3D_PAYLOAD__"));
        assert!(read().contains("data-ready=\"no\""));
        fs::create_dir_all(dir.join("cinema")).unwrap();
        let video = dir.join("cinema/final.mp4");
        let mut file = fs::File::create(&video).unwrap();
        assert!(current_mp4(&dir).is_none());
        file.write_all(b"fixture").unwrap();
        file.set_modified(std::time::UNIX_EPOCH).unwrap();
        assert!(current_mp4(&dir).is_none());
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        drop(file);
        refresh_after_render(&dir, &spec).unwrap();
        assert!(read().contains("data-ready=\"yes\""));
        fs::write(&html, "<p>Custom player</p>").unwrap();
        refresh_after_render(&dir, &spec).unwrap();
        assert_eq!(read(), "<p>Custom player</p>");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn generates_self_contained_webgl2_cinema_html() {
        let tmp = std::env::temp_dir().join(format!("cine3d-webplayer-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        scaffold_short_film(&tmp, "503", Some("Night & </script> Check"), 2, 24).unwrap();
        let rep = export_web_cinema(&tmp, None).unwrap();
        assert!(rep.ok);
        assert_eq!(rep.shots, 2);
        assert!(rep.file_size_bytes > 15_000);
        let html = fs::read_to_string(&rep.output_html).unwrap();
        assert!(html.contains("#version 300 es"));
        assert!(html.contains("acesFilm"));
        assert!(html.contains("createRoundBoxMesh"));
        assert!(!html.contains("</script> Check"));
        assert!(html.contains("<\\/script> Check"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
