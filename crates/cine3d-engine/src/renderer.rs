use crate::grade::apply_film_grade_rgb24;
use crate::math::{hash32, randomf, Vec3};
use crate::pose::{PoseError, PoseSampler};
use crate::script::CompiledSceneScripts;
use crate::sdf::render_scene_frame;
use cine3d_schema::{
    is_safe_relative_asset_path, AssetKindV2, AssetSpecV2, FilmGrade, RenderProfile, SceneSpec,
    ShotBackendSpec, ShotCut,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// Structured error surfaced by external geometry/render backends without silent fallback.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineStructuredError {
    pub shot_id: String,
    pub feature: String,
    pub message: String,
    pub remediation: String,
}

impl fmt::Display for EngineStructuredError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[shot_id={}] [feature={}] {} Remediation: {}",
            self.shot_id, self.feature, self.message, self.remediation
        )
    }
}

impl std::error::Error for EngineStructuredError {}

/// Per-frame timing, resolution, and deterministic seed context shared by all render backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameContext {
    pub local_frame: u32,
    pub global_frame: u32,
    pub shot_frames: u32,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub seed: u64,
}

impl FrameContext {
    /// Clip-local timestamp in seconds (`local_frame / fps`).
    pub fn clip_time_sec(&self) -> f64 {
        (self.local_frame as f64) / (self.fps.max(1) as f64)
    }

    /// Global timeline/audio timestamp in seconds (`global_frame / fps`).
    pub fn audio_time_sec(&self) -> f64 {
        (self.global_frame as f64) / (self.fps.max(1) as f64)
    }

    /// Global timeline timestamp in `f32` matching legacy SDF `time_sec` precision bit-for-bit.
    pub fn audio_time_sec_f32(&self) -> f32 {
        (self.global_frame as f32) / (self.fps.max(1) as f32)
    }

    /// Normalized `[0, 1]` shot parameter for Rhai expressions (`local_frame / (shot_frames - 1)` when `shot_frames > 1`).
    pub fn rhai_t(&self) -> f32 {
        if self.shot_frames > 1 {
            (self.local_frame as f32) / ((self.shot_frames - 1) as f32)
        } else {
            0.0
        }
    }
}

/// Output pixel buffer produced by a `FrameRenderer` backend.
#[derive(Debug, Clone)]
pub enum RenderedFrame {
    /// Scene-referred linear HDR RGB pixels (routed through Night Shift linear optical grade).
    LinearRgb(Vec<Vec3>),
    /// Already tone-mapped display sRGB 24-bit RGB pixels (never routed through linear `grade.rs` tonemap).
    DisplayRgb24(Vec<u8>),
}

impl RenderedFrame {
    /// Converts the rendered buffer into final 24-bit RGB pixels for PNG encoding.
    pub fn into_rgb24(self, ctx: &FrameContext, shot: &ShotCut, grade: &FilmGrade) -> Vec<u8> {
        match self {
            RenderedFrame::LinearRgb(linear) => apply_film_grade_rgb24(
                &linear,
                ctx.width,
                ctx.height,
                ctx.local_frame,
                ctx.shot_frames,
                shot.grain_start,
                shot.fade_in,
                shot.fade_out,
                grade,
                shot.raw,
            ),
            RenderedFrame::DisplayRgb24(rgb24) => apply_display_grade_rgb24(
                &rgb24,
                ctx.width,
                ctx.height,
                ctx.local_frame,
                ctx.shot_frames,
                shot.grain_start,
                shot.fade_in,
                shot.fade_out,
                grade.grain,
                shot.raw,
            ),
        }
    }
}

/// Unified per-frame rendering interface implemented by SDF and external CPU backends.
pub trait FrameRenderer {
    fn render_frame(&self, ctx: &FrameContext) -> anyhow::Result<RenderedFrame>;
}

/// Built-in Rust raymarched SDF renderer wrapping `sdf::render_scene_frame`.
pub struct SdfRenderer<'a> {
    pub scene: &'a SceneSpec,
    pub scripts: CompiledSceneScripts,
}

impl<'a> SdfRenderer<'a> {
    pub fn compile(scene: &'a SceneSpec) -> anyhow::Result<Self> {
        let scripts = CompiledSceneScripts::compile(scene)?;
        Ok(Self { scene, scripts })
    }
}

impl<'a> FrameRenderer for SdfRenderer<'a> {
    fn render_frame(&self, ctx: &FrameContext) -> anyhow::Result<RenderedFrame> {
        let pixels = render_scene_frame(
            self.scene,
            &self.scripts,
            ctx.width,
            ctx.height,
            ctx.rhai_t(),
            ctx.audio_time_sec_f32(),
        );
        Ok(RenderedFrame::LinearRgb(pixels))
    }
}

#[inline]
fn ease_ramp(x: f32) -> f32 {
    let s = x.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// Applies display-space fade envelope and optional film grain to an already tone-mapped sRGB24 frame.
/// Never applies linear exposure, vignette, bloom, ACES filmic tonemapping, contrast, or gamma curves.
pub fn apply_display_grade_rgb24(
    display_rgb24: &[u8],
    w: u32,
    h: u32,
    frame_in_shot: u32,
    total_shot_frames: u32,
    grain_start: u32,
    fade_in: u32,
    fade_out: u32,
    grain_amount: f32,
    raw: bool,
) -> Vec<u8> {
    let expected_len = (w as usize) * (h as usize) * 3;
    let clamped_len = display_rgb24.len().min(expected_len);
    if raw {
        return display_rgb24[..clamped_len].to_vec();
    }

    let env_in = if fade_in > 0 {
        ease_ramp(((frame_in_shot + 1) as f32) / ((fade_in + 1) as f32))
    } else {
        1.0
    };
    let env_out = if fade_out > 0 && total_shot_frames > 0 {
        let rem = total_shot_frames.saturating_sub(1).saturating_sub(frame_in_shot);
        ease_ramp((rem as f32) / (fade_out as f32))
    } else {
        1.0
    };
    let envelope = env_in * env_out;
    let grain = grain_amount.max(0.0);

    if (envelope - 1.0).abs() <= f32::EPSILON && grain == 0.0 {
        return display_rgb24[..clamped_len].to_vec();
    }

    let abs_frame = grain_start.wrapping_add(frame_in_shot);
    let phase = hash32(abs_frame.wrapping_mul(0x652c7343).wrapping_add(grain_start));
    let pixel_count = clamped_len / 3;
    let mut out = Vec::with_capacity(pixel_count * 3);

    for i in 0..pixel_count {
        let r = display_rgb24[i * 3] as f32;
        let g = display_rgb24[i * 3 + 1] as f32;
        let b = display_rgb24[i * 3 + 2] as f32;
        let noise = if grain > 0.0 {
            let l = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
            let iu = i as u32;
            (randomf(phase ^ iu.wrapping_mul(0x41b642e5))
                + randomf(phase.wrapping_add(iu.wrapping_mul(0xaddb6b71))))
                * (grain * (0.49 + 1.83 * l * (1.0 - l)))
        } else {
            0.0
        };
        out.push(((r + noise) * envelope).round().clamp(0.0, 255.0) as u8);
        out.push(((g + noise) * envelope).round().clamp(0.0, 255.0) as u8);
        out.push(((b + noise) * envelope).round().clamp(0.0, 255.0) as u8);
    }

    out
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

struct Sha256State {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Sha256State {
    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, input: &[u8]) {
        self.total_bytes = self.total_bytes.wrapping_add(input.len() as u64);
        self.update_raw_no_len(input);
    }

    fn update_raw_no_len(&mut self, mut input: &[u8]) {
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = input.len().min(need);
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&input[..take]);
            self.buf_len += take;
            input = &input[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }
        while input.len() >= 64 {
            let block: &[u8; 64] = input[..64].try_into().expect("64-byte slice");
            Self::compress(&mut self.state, block);
            input = &input[64..];
        }
        if !input.is_empty() {
            self.buf[..input.len()].copy_from_slice(input);
            self.buf_len = input.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.update_raw_no_len(&[0x80]);
        if self.buf_len > 56 {
            let pad = [0u8; 64];
            let rem = 64 - self.buf_len;
            self.update_raw_no_len(&pad[..rem]);
        }
        if self.buf_len < 56 {
            let pad = [0u8; 56];
            let rem = 56 - self.buf_len;
            self.update_raw_no_len(&pad[..rem]);
        }
        self.update_raw_no_len(&bit_len.to_be_bytes());
        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

/// Pure-Rust FIPS 180-4 SHA-256 hex digest of an in-memory byte slice.
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256State::new();
    hasher.update(data);
    hasher.finalize_hex()
}

/// Pure-Rust FIPS 180-4 SHA-256 hex digest of a file streamed in 64 KiB chunks.
pub fn sha256_file(path: &Path) -> anyhow::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256State::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize_hex())
}

/// Pure-Rust RFC 4648 base64 decoder for inline GLB payloads.
pub fn decode_base64(input: &str) -> anyhow::Result<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if cleaned.len() % 4 != 0 {
        anyhow::bail!("Invalid base64 length {}", cleaned.len());
    }
    let val = |b: u8| -> anyhow::Result<u8> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => anyhow::bail!("Invalid base64 byte '{}'", b as char),
        }
    };
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks_exact(4) {
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if pad2 && !pad3 {
            anyhow::bail!("Invalid base64 padding");
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if pad2 { 0 } else { val(chunk[2])? };
        let d = if pad3 { 0 } else { val(chunk[3])? };
        out.push((a << 2) | (b >> 4));
        if !pad2 {
            out.push((b << 4) | (c >> 2));
        }
        if !pad3 {
            out.push((c << 6) | d);
        }
    }
    Ok(out)
}

fn canonicalize_nearest_ancestor(path: &Path) -> anyhow::Result<PathBuf> {
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path.to_path_buf();
    while !cur.exists() {
        let Some(name) = cur.file_name() else {
            break;
        };
        suffix.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            break;
        };
        cur = parent.to_path_buf();
    }
    let mut base = if cur.exists() {
        fs::canonicalize(&cur)?
    } else {
        cur
    };
    for part in suffix.into_iter().rev() {
        base.push(part);
    }
    Ok(base)
}

/// Strictly resolves `relative_path` inside `sandbox_root`, blocking `..`, absolute paths,
/// Windows drive prefixes, and symlink escapes outside `sandbox_root`.
pub fn resolve_contained_path(sandbox_root: &Path, relative_path: &str) -> anyhow::Result<PathBuf> {
    if !is_safe_relative_asset_path(relative_path) {
        anyhow::bail!(
            "Unsafe path '{}' is not allowed outside sandbox '{}'",
            relative_path,
            sandbox_root.display()
        );
    }
    let mut rel = PathBuf::new();
    for seg in relative_path.trim().split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains(':') {
            anyhow::bail!("Path traversal rejected for '{}'", relative_path);
        }
        rel.push(seg);
    }
    if rel.as_os_str().is_empty()
        || !rel
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        anyhow::bail!("Invalid relative sandbox path '{}'", relative_path);
    }

    let root_norm = canonicalize_nearest_ancestor(sandbox_root)?;
    let candidate = sandbox_root.join(&rel);
    let cand_norm = canonicalize_nearest_ancestor(&candidate)?;
    if !cand_norm.starts_with(&root_norm) {
        anyhow::bail!(
            "Resolved path '{}' escapes sandbox '{}'",
            cand_norm.display(),
            root_norm.display()
        );
    }
    Ok(candidate)
}

/// Searches `PATH` (or checks direct path if it includes a path separator) for an executable file.
pub fn find_executable_in_path(bin: &str) -> Option<PathBuf> {
    let trimmed = bin.trim();
    if trimmed.is_empty() {
        return None;
    }
    let direct = Path::new(trimmed);
    if trimmed.contains('/') || trimmed.contains('\\') {
        return direct.is_file().then(|| direct.to_path_buf());
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        #[cfg(windows)]
        {
            if direct.extension().is_none() {
                for ext in ["exe", "cmd", "bat"] {
                    let cand = dir.join(format!("{trimmed}.{ext}"));
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
        let cand = dir.join(trimmed);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDigestStatus {
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
    pub sha256: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilitiesReport {
    pub engine_version: String,
    pub schema_version: u32,
    pub supported_schema_versions: Vec<u32>,
    pub backends: Vec<String>,
    pub profiles: Vec<String>,
    pub tools: BTreeMap<String, ToolDigestStatus>,
}

fn probe_single_tool(name: &str, version_arg: &str) -> ToolDigestStatus {
    let resolved = find_executable_in_path(name);
    let Some(path) = resolved else {
        return ToolDigestStatus {
            name: name.to_string(),
            available: false,
            path: None,
            sha256: None,
            version: None,
        };
    };
    let sha256 = sha256_file(&path).ok();
    let out = Command::new(&path).arg(version_arg).output().ok();
    let available = out.as_ref().is_some_and(|o| o.status.success());
    let version = out.and_then(|o| {
        if !o.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&o.stdout);
        let first = text
            .lines()
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        first.or_else(|| {
            String::from_utf8_lossy(&o.stderr)
                .lines()
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
        })
    });
    ToolDigestStatus {
        name: name.to_string(),
        available,
        path: Some(path.display().to_string()),
        sha256,
        version,
    }
}

/// Probes engine version, supported schema versions, backends, profiles, and tool SHA-256 digests.
pub fn probe_capabilities() -> CapabilitiesReport {
    let mut tools = BTreeMap::new();
    let sculta_bin = std::env::var("CINE3D_SCULTA_BIN").unwrap_or_else(|_| "sculta".to_string());
    let jolteon_bin = std::env::var("CINE3D_JOLTEON_BIN").unwrap_or_else(|_| "jolteon".to_string());
    tools.insert("ffmpeg".to_string(), probe_single_tool("ffmpeg", "-version"));
    tools.insert("ffprobe".to_string(), probe_single_tool("ffprobe", "-version"));
    tools.insert("sculta".to_string(), probe_single_tool(&sculta_bin, "--version"));
    tools.insert("jolteon".to_string(), probe_single_tool(&jolteon_bin, "--help"));

    CapabilitiesReport {
        engine_version: env!("CARGO_PKG_VERSION").to_string(),
        schema_version: 2,
        supported_schema_versions: vec![1, 2],
        backends: vec!["sdf".to_string(), "jolteon_cpu".to_string()],
        profiles: vec!["fast".to_string(), "pt".to_string()],
        tools,
    }
}

/// Deterministic content-addressed GLB builder for `ScultaSource`, `GlbInline`, `GlbPath`, and `RigClip`.
#[derive(Debug, Clone)]
pub struct GeometryBuilder {
    pub project_root: PathBuf,
    pub cache_dir: PathBuf,
    pub sculta_bin: String,
}

impl GeometryBuilder {
    pub fn new(project_root: impl Into<PathBuf>, cache_dir: impl Into<PathBuf>) -> Self {
        let sculta_bin = std::env::var("CINE3D_SCULTA_BIN").unwrap_or_else(|_| "sculta".to_string());
        Self {
            project_root: project_root.into(),
            cache_dir: cache_dir.into(),
            sculta_bin,
        }
    }

    /// Constructs the arg-by-arg `sculta` invocation without any shell interpolation.
    pub fn build_sculta_command(
        sculta_bin: &str,
        input_sculta: &Path,
        output_glb: &Path,
    ) -> Command {
        let mut cmd = Command::new(sculta_bin);
        cmd.args(["eval", "--strict", "--scene", "--out"])
            .arg(output_glb)
            .arg(input_sculta);
        cmd
    }

    /// Deterministic cache key `sha256(source + tool_binary_sha256)`.
    pub fn cache_key_for_sculta(source_bytes: &[u8], tool_binary_sha256: &str) -> String {
        let mut buf = Vec::with_capacity(source_bytes.len() + tool_binary_sha256.len());
        buf.extend_from_slice(source_bytes);
        buf.extend_from_slice(tool_binary_sha256.as_bytes());
        sha256_bytes(&buf)
    }

    fn verify_optional_sha256(
        shot_id: &str,
        asset_id: &str,
        expected: Option<&str>,
        actual: &str,
    ) -> anyhow::Result<()> {
        if let Some(exp) = expected {
            if !exp.eq_ignore_ascii_case(actual) {
                return Err(EngineStructuredError {
                    shot_id: shot_id.to_string(),
                    feature: "asset_sha256".to_string(),
                    message: format!(
                        "Asset '{}' SHA-256 mismatch: expected {}, got {}",
                        asset_id, exp, actual
                    ),
                    remediation: "Update asset.sha256 or restore the matching asset file."
                        .to_string(),
                }
                .into());
            }
        }
        Ok(())
    }

    /// Resolves or compiles a GLB file path strictly contained inside `project_root` or `cache_dir`.
    pub fn build_glb(
        &self,
        shot_id: &str,
        asset_id: &str,
        asset: &AssetSpecV2,
    ) -> anyhow::Result<PathBuf> {
        fs::create_dir_all(&self.cache_dir)?;

        match asset.kind {
            AssetKindV2::ScultaSource => {
                let source_bytes = if let Some(src) = &asset.source {
                    src.as_bytes().to_vec()
                } else if let Some(rel) = &asset.path {
                    let src_path = resolve_contained_path(&self.project_root, rel)?;
                    fs::read(&src_path).map_err(|e| EngineStructuredError {
                        shot_id: shot_id.to_string(),
                        feature: "sculta_source".to_string(),
                        message: format!(
                            "Failed to read Sculta source '{}' for asset '{}': {}",
                            src_path.display(),
                            asset_id,
                            e
                        ),
                        remediation: "Verify the relative Sculta source path exists inside the project directory.".to_string(),
                    })?
                } else {
                    return Err(EngineStructuredError {
                        shot_id: shot_id.to_string(),
                        feature: "sculta_source".to_string(),
                        message: format!(
                            "ScultaSource asset '{}' has neither inline 'source' nor 'path'",
                            asset_id
                        ),
                        remediation: "Provide Sculta DSL text in 'source' or a relative '.sculta' file in 'path'.".to_string(),
                    }
                    .into());
                };

                let source_sha = sha256_bytes(&source_bytes);
                Self::verify_optional_sha256(
                    shot_id,
                    asset_id,
                    asset.sha256.as_deref(),
                    &source_sha,
                )?;

                let sculta_exe = find_executable_in_path(&self.sculta_bin).ok_or_else(|| {
                    EngineStructuredError {
                        shot_id: shot_id.to_string(),
                        feature: "sculta".to_string(),
                        message: format!(
                            "Missing required binary '{}' while building Sculta asset '{}' for shot '{}'",
                            self.sculta_bin, asset_id, shot_id
                        ),
                        remediation: "Install Sculta 0.4.7+ on PATH (or set CINE3D_SCULTA_BIN) and re-run."
                            .to_string(),
                    }
                })?;

                let tool_sha = sha256_file(&sculta_exe)?;
                let cache_key = Self::cache_key_for_sculta(&source_bytes, &tool_sha);
                let cached_glb = resolve_contained_path(&self.cache_dir, &format!("{cache_key}.glb"))?;
                if cached_glb.is_file() && fs::metadata(&cached_glb)?.len() > 0 {
                    return Ok(cached_glb);
                }

                let input_sculta =
                    resolve_contained_path(&self.cache_dir, &format!("{cache_key}.sculta"))?;
                fs::write(&input_sculta, &source_bytes)?;

                let tmp_glb = resolve_contained_path(
                    &self.cache_dir,
                    &format!("{cache_key}.{}.tmp.glb", std::process::id()),
                )?;
                let mut cmd = Self::build_sculta_command(
                    &sculta_exe.to_string_lossy(),
                    &input_sculta,
                    &tmp_glb,
                );
                let out = cmd.output().map_err(|e| EngineStructuredError {
                    shot_id: shot_id.to_string(),
                    feature: "sculta".to_string(),
                    message: format!("Failed to execute '{}': {}", sculta_exe.display(), e),
                    remediation: "Verify Sculta binary permissions and executable format."
                        .to_string(),
                })?;
                if !out.status.success() || !tmp_glb.is_file() {
                    let _ = fs::remove_file(&tmp_glb);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    return Err(EngineStructuredError {
                        shot_id: shot_id.to_string(),
                        feature: "sculta_eval".to_string(),
                        message: format!(
                            "Sculta eval failed for asset '{}' ({}): {}{}",
                            asset_id,
                            out.status,
                            stderr.trim(),
                            if stderr.trim().is_empty() {
                                stdout.trim()
                            } else {
                                ""
                            }
                        ),
                        remediation: "Fix Sculta DSL syntax or --strict validation errors."
                            .to_string(),
                    }
                    .into());
                }
                fs::rename(&tmp_glb, &cached_glb)?;
                Ok(cached_glb)
            }
            AssetKindV2::GlbInline => {
                let raw = asset.source.as_deref().ok_or_else(|| EngineStructuredError {
                    shot_id: shot_id.to_string(),
                    feature: "glb_inline".to_string(),
                    message: format!("GlbInline asset '{}' missing 'source' payload", asset_id),
                    remediation: "Provide base64 GLB bytes in asset.source.".to_string(),
                })?;
                let bytes = decode_base64(raw)?;
                let digest = sha256_bytes(&bytes);
                Self::verify_optional_sha256(shot_id, asset_id, asset.sha256.as_deref(), &digest)?;
                let cached_glb =
                    resolve_contained_path(&self.cache_dir, &format!("{digest}.glb"))?;
                if !cached_glb.is_file() || fs::metadata(&cached_glb)?.len() == 0 {
                    let tmp = resolve_contained_path(
                        &self.cache_dir,
                        &format!("{digest}.{}.glb.tmp", std::process::id()),
                    )?;
                    fs::write(&tmp, &bytes)?;
                    fs::rename(&tmp, &cached_glb)?;
                }
                Ok(cached_glb)
            }
            AssetKindV2::GlbPath => {
                let rel = asset.path.as_deref().ok_or_else(|| EngineStructuredError {
                    shot_id: shot_id.to_string(),
                    feature: "glb_path".to_string(),
                    message: format!("GlbPath asset '{}' missing 'path'", asset_id),
                    remediation: "Provide a relative GLB path in asset.path.".to_string(),
                })?;
                let resolved = resolve_contained_path(&self.project_root, rel)?;
                if !resolved.is_file() {
                    return Err(EngineStructuredError {
                        shot_id: shot_id.to_string(),
                        feature: "glb_path".to_string(),
                        message: format!(
                            "GLB asset '{}' not found at '{}'",
                            asset_id,
                            resolved.display()
                        ),
                        remediation: "Ensure the relative GLB file exists in the project directory."
                            .to_string(),
                    }
                    .into());
                }
                if let Some(expected) = asset.sha256.as_deref() {
                    let actual = sha256_file(&resolved)?;
                    Self::verify_optional_sha256(shot_id, asset_id, Some(expected), &actual)?;
                }
                Ok(resolved)
            }
            AssetKindV2::RigClip => {
                if let Some(rel) = asset.path.as_deref() {
                    let resolved = resolve_contained_path(&self.project_root, rel)?;
                    if !resolved.is_file() {
                        return Err(EngineStructuredError {
                            shot_id: shot_id.to_string(),
                            feature: "rig_clip".to_string(),
                            message: format!(
                                "RigClip GLB asset '{}' not found at '{}'",
                                asset_id,
                                resolved.display()
                            ),
                            remediation: "Ensure the rigged base GLB exists inside the project directory."
                                .to_string(),
                        }
                        .into());
                    }
                    if let Some(expected) = asset.sha256.as_deref() {
                        let actual = sha256_file(&resolved)?;
                        Self::verify_optional_sha256(shot_id, asset_id, Some(expected), &actual)?;
                    }
                    Ok(resolved)
                } else if let Some(raw) = asset.source.as_deref() {
                    let bytes = decode_base64(raw)?;
                    let digest = sha256_bytes(&bytes);
                    Self::verify_optional_sha256(
                        shot_id,
                        asset_id,
                        asset.sha256.as_deref(),
                        &digest,
                    )?;
                    let cached_glb =
                        resolve_contained_path(&self.cache_dir, &format!("{digest}.glb"))?;
                    if !cached_glb.is_file() || fs::metadata(&cached_glb)?.len() == 0 {
                        let tmp = resolve_contained_path(
                            &self.cache_dir,
                            &format!("{digest}.{}.glb.tmp", std::process::id()),
                        )?;
                        fs::write(&tmp, &bytes)?;
                        fs::rename(&tmp, &cached_glb)?;
                    }
                    Ok(cached_glb)
                } else {
                    Err(EngineStructuredError {
                        shot_id: shot_id.to_string(),
                        feature: "rig_clip".to_string(),
                        message: format!(
                            "RigClip asset '{}' requires base GLB 'path' or base64 'source'",
                            asset_id
                        ),
                        remediation: "Attach a relative GLB 'path' or base64 GLB 'source' to the RigClip asset."
                            .to_string(),
                    }
                    .into())
                }
            }
        }
    }
}

/// CPU-only Jolteon mesh renderer invoking `jolteon render ... --strict --backend cpu`.
#[derive(Debug, Clone)]
pub struct JolteonCpuRenderer {
    pub shot_id: String,
    pub asset_id: String,
    pub asset: AssetSpecV2,
    pub backend_spec: ShotBackendSpec,
    pub profile: RenderProfile,
    pub env: Option<String>,
    pub fill: Option<f32>,
    pub geometry_builder: GeometryBuilder,
    pub work_dir: PathBuf,
    pub jolteon_bin: String,
}

impl JolteonCpuRenderer {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shot_id: impl Into<String>,
        asset_id: impl Into<String>,
        asset: AssetSpecV2,
        backend_spec: ShotBackendSpec,
        profile: RenderProfile,
        env: Option<String>,
        fill: Option<f32>,
        geometry_builder: GeometryBuilder,
        work_dir: impl Into<PathBuf>,
    ) -> Self {
        let jolteon_bin =
            std::env::var("CINE3D_JOLTEON_BIN").unwrap_or_else(|_| "jolteon".to_string());
        Self {
            shot_id: shot_id.into(),
            asset_id: asset_id.into(),
            asset,
            backend_spec,
            profile,
            env,
            fill,
            geometry_builder,
            work_dir: work_dir.into(),
            jolteon_bin,
        }
    }

    pub fn mode_str(profile: RenderProfile) -> &'static str {
        match profile {
            RenderProfile::Fast => "fast",
            RenderProfile::Pt => "pt",
        }
    }

    /// Constructs the arg-by-arg `jolteon render` command without any shell interpolation.
    #[allow(clippy::too_many_arguments)]
    pub fn build_jolteon_command(
        jolteon_bin: &str,
        glb_path: &Path,
        profile: RenderProfile,
        ctx: &FrameContext,
        backend_spec: &ShotBackendSpec,
        env: Option<&str>,
        fill: Option<f32>,
        out_png: &Path,
    ) -> Command {
        let mode = Self::mode_str(profile);
        let mut cmd = Command::new(jolteon_bin);
        cmd.arg("render")
            .arg(glb_path)
            .args([
                "--strict",
                "--backend",
                "cpu",
                "--mode",
                mode,
                "--res",
            ])
            .arg(format!("{}x{}", ctx.width, ctx.height));

        let t = ctx.rhai_t();
        if let Some(cam) = &backend_spec.camera_override {
            if let Some(az0) = cam.azimuth_deg {
                let az = match cam.azimuth_end_deg {
                    Some(az1) => az0 + (az1 - az0) * t,
                    None => az0,
                };
                cmd.args(["--az", &format!("{az:.4}")]);
            }
            if let Some(el0) = cam.elevation_deg {
                let el = match cam.elevation_end_deg {
                    Some(el1) => el0 + (el1 - el0) * t,
                    None => el0,
                };
                cmd.args(["--el", &format!("{el:.4}")]);
            }
        }
        if let Some(f) = fill {
            cmd.args(["--fill", &format!("{f:.4}")]);
        }
        if let Some(e) = env {
            cmd.args(["--env", e]);
        }
        cmd.arg("--out").arg(out_png);
        cmd
    }

    /// Validates that Jolteon emitted both `cpu:<mode>` and `strict=PASS`.
    pub fn verify_jolteon_log(
        shot_id: &str,
        profile: RenderProfile,
        combined_log: &str,
    ) -> anyhow::Result<()> {
        let expected_mode = format!("cpu:{}", Self::mode_str(profile));
        if !combined_log.contains(&expected_mode) || !combined_log.contains("strict=PASS") {
            return Err(EngineStructuredError {
                shot_id: shot_id.to_string(),
                feature: "jolteon_cpu".to_string(),
                message: format!(
                    "Jolteon render did not confirm '{}' and 'strict=PASS'. Output: {}",
                    expected_mode,
                    combined_log.trim()
                ),
                remediation: "Ensure Jolteon supports CPU strict rendering for this GLB asset."
                    .to_string(),
            }
            .into());
        }
        Ok(())
    }

    /// Decodes a rendered PNG from Jolteon into display-space RGB24 bytes.
    pub fn decode_png_rgb24(
        png_path: &Path,
        expected_w: u32,
        expected_h: u32,
    ) -> anyhow::Result<Vec<u8>> {
        let file = File::open(png_path)?;
        let decoder = png::Decoder::new(file);
        let mut reader = decoder.read_info()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        if info.width != expected_w || info.height != expected_h {
            anyhow::bail!(
                "Jolteon PNG dimension mismatch: expected {}x{}, got {}x{}",
                expected_w,
                expected_h,
                info.width,
                info.height
            );
        }
        let raw = &buf[..info.buffer_size()];
        let rgb24 = match info.color_type {
            png::ColorType::Rgb => raw.to_vec(),
            png::ColorType::Rgba => {
                let mut out = Vec::with_capacity((info.width * info.height * 3) as usize);
                for px in raw.chunks_exact(4) {
                    out.extend_from_slice(&px[..3]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity((info.width * info.height * 3) as usize);
                for &v in raw {
                    out.extend_from_slice(&[v, v, v]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity((info.width * info.height * 3) as usize);
                for px in raw.chunks_exact(2) {
                    out.extend_from_slice(&[px[0], px[0], px[0]]);
                }
                out
            }
            other => {
                anyhow::bail!("Unsupported Jolteon PNG color type: {:?}", other);
            }
        };
        Ok(rgb24)
    }
}

impl FrameRenderer for JolteonCpuRenderer {
    fn render_frame(&self, ctx: &FrameContext) -> anyhow::Result<RenderedFrame> {
        let jolteon_exe = find_executable_in_path(&self.jolteon_bin).ok_or_else(|| {
            EngineStructuredError {
                shot_id: self.shot_id.clone(),
                feature: "jolteon".to_string(),
                message: format!(
                    "Missing required binary '{}' for Jolteon CPU shot '{}'",
                    self.jolteon_bin, self.shot_id
                ),
                remediation: "Install Jolteon on PATH (or set CINE3D_JOLTEON_BIN) with --backend cpu support. SDF fallback is disabled for jolteon_cpu shots."
                    .to_string(),
            }
        })?;

        let base_glb_path =
            self.geometry_builder
                .build_glb(&self.shot_id, &self.asset_id, &self.asset)?;

        fs::create_dir_all(&self.work_dir)?;

        let clip_opt = match self.backend_spec.clip_id.as_deref() {
            Some(clip_id) => {
                let clip = self.asset.clips.get(clip_id).ok_or_else(|| {
                    EngineStructuredError {
                        shot_id: self.shot_id.clone(),
                        feature: "missing_clip".to_string(),
                        message: format!(
                            "Shot '{}' references missing clip '{}' on asset '{}'",
                            self.shot_id, clip_id, self.asset_id
                        ),
                        remediation: format!(
                            "Define clip '{}' in assets.{}.clips.",
                            clip_id, self.asset_id
                        ),
                    }
                })?;
                Some(clip)
            }
            None => None,
        };

        let needs_pose = clip_opt.is_some()
            || !self.backend_spec.poses.is_empty()
            || self.asset.rig.is_some();
        let mut temp_posed_glb: Option<PathBuf> = None;
        let render_glb_path = if needs_pose {
            let raw_glb = fs::read(&base_glb_path)?;
            let posed_bytes = PoseSampler::sample_posed_glb_bytes(
                &raw_glb,
                self.asset.rig.as_ref(),
                clip_opt,
                &self.backend_spec.poses,
                ctx.local_frame,
                ctx.fps,
            )
            .map_err(|err| match err {
                PoseError::UnsupportedRigFeature {
                    feature,
                    detail,
                    remediation,
                } => EngineStructuredError {
                    shot_id: self.shot_id.clone(),
                    feature,
                    message: detail,
                    remediation,
                },
                other => EngineStructuredError {
                    shot_id: self.shot_id.clone(),
                    feature: "pose_sampler".to_string(),
                    message: other.to_string(),
                    remediation: "Ensure GLB geometry, rig, clip, and pose keyframes are valid.".to_string(),
                },
            })?;
            let posed_rel = format!("posed-{}-f{:06}.glb", self.shot_id, ctx.global_frame);
            let posed_path = resolve_contained_path(&self.work_dir, &posed_rel)?;
            fs::write(&posed_path, posed_bytes)?;
            temp_posed_glb = Some(posed_path.clone());
            posed_path
        } else {
            base_glb_path
        };

        let out_rel = format!("jolteon-{}-f{:06}.png", self.shot_id, ctx.global_frame);
        let out_png = resolve_contained_path(&self.work_dir, &out_rel)?;

        let mut cmd = Self::build_jolteon_command(
            &jolteon_exe.to_string_lossy(),
            &render_glb_path,
            self.profile,
            ctx,
            &self.backend_spec,
            self.env.as_deref(),
            self.fill,
            &out_png,
        );
        let output = cmd.output().map_err(|e| EngineStructuredError {
            shot_id: self.shot_id.clone(),
            feature: "jolteon".to_string(),
            message: format!("Failed to launch '{}': {}", jolteon_exe.display(), e),
            remediation: "Check Jolteon binary permissions and runtime dependencies.".to_string(),
        })?;

        if let Some(ref posed) = temp_posed_glb {
            let _ = fs::remove_file(posed);
        }

        let combined_log = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if !output.status.success() {
            let _ = fs::remove_file(&out_png);
            return Err(EngineStructuredError {
                shot_id: self.shot_id.clone(),
                feature: "jolteon_cpu".to_string(),
                message: format!(
                    "Jolteon exited with {} on shot '{}': {}",
                    output.status,
                    self.shot_id,
                    combined_log.trim()
                ),
                remediation: "Inspect the GLB asset and Jolteon CLI flags.".to_string(),
            }
            .into());
        }
        Self::verify_jolteon_log(&self.shot_id, self.profile, &combined_log)?;

        let rgb24 = Self::decode_png_rgb24(&out_png, ctx.width, ctx.height)?;
        let _ = fs::remove_file(&out_png);
        Ok(RenderedFrame::DisplayRgb24(rgb24))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cine3d_schema::JolteonCameraSpec;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("cine3d-{name}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn frame_context_timing_formulas() {
        let ctx_multi = FrameContext {
            local_frame: 12,
            global_frame: 60,
            shot_frames: 48,
            fps: 24,
            width: 320,
            height: 180,
            seed: 42,
        };
        assert!((ctx_multi.clip_time_sec() - 0.5).abs() < 1e-12);
        assert!((ctx_multi.audio_time_sec() - 2.5).abs() < 1e-12);
        assert!((ctx_multi.rhai_t() - (12.0 / 47.0)).abs() < 1e-6);

        let ctx_single = FrameContext {
            local_frame: 0,
            global_frame: 0,
            shot_frames: 1,
            fps: 24,
            width: 320,
            height: 180,
            seed: 0,
        };
        assert_eq!(ctx_single.rhai_t(), 0.0);
    }

    #[test]
    fn display_rgb24_preserves_brightness_without_tonemap() {
        let src = vec![128u8, 64, 220, 255, 0, 17];
        let out = apply_display_grade_rgb24(&src, 2, 1, 5, 24, 0, 0, 0, 0.0, false);
        assert_eq!(out, src);

        let ctx = FrameContext {
            local_frame: 5,
            global_frame: 5,
            shot_frames: 24,
            fps: 24,
            width: 2,
            height: 1,
            seed: 1,
        };
        let shot = ShotCut {
            fade_in: 0,
            fade_out: 0,
            raw: false,
            ..Default::default()
        };
        let aggressive_grade = FilmGrade {
            ev: 3.0,
            contrast: 2.0,
            sat: 0.2,
            grain: 0.0,
            bloom: 0.8,
            fall: 0.5,
            temp: 1.0,
            black: 0.2,
            soft: 0.3,
        };
        let finished =
            RenderedFrame::DisplayRgb24(src.clone()).into_rgb24(&ctx, &shot, &aggressive_grade);
        assert_eq!(finished, src);
    }

    #[test]
    fn display_rgb24_applies_fade_in_and_fade_out() {
        let src = vec![200u8; 4 * 4 * 3];
        let f0 = apply_display_grade_rgb24(&src, 4, 4, 0, 24, 0, 8, 8, 0.0, false);
        let f12 = apply_display_grade_rgb24(&src, 4, 4, 12, 24, 0, 8, 8, 0.0, false);
        let f23 = apply_display_grade_rgb24(&src, 4, 4, 23, 24, 0, 8, 8, 0.0, false);
        assert!(
            f0[0] < f12[0],
            "fade-in frame 0 ({}) should be darker than mid ({})",
            f0[0],
            f12[0]
        );
        assert_eq!(f12[0], 200);
        assert_eq!(f23[0], 0);
    }

    #[test]
    fn display_rgb24_applies_optional_grain_preserving_mean_brightness() {
        let w = 64u32;
        let h = 48u32;
        let src = vec![128u8; (w * h * 3) as usize];
        let grained = apply_display_grade_rgb24(&src, w, h, 3, 48, 10, 0, 0, 2.5, false);
        assert_ne!(grained, src);
        let mean: f64 = grained.iter().map(|&v| v as f64).sum::<f64>() / (grained.len() as f64);
        assert!(
            (mean - 128.0).abs() < 1.0,
            "display-space grain must preserve mean brightness, got {mean}"
        );

        let raw_out = apply_display_grade_rgb24(&src, w, h, 3, 48, 10, 8, 8, 2.5, true);
        assert_eq!(raw_out, src);
    }

    #[test]
    fn sha256_matches_nist_fips_180_4_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn base64_decodes_rfc4648_vectors() {
        assert_eq!(decode_base64("").unwrap(), b"");
        assert_eq!(decode_base64("Zg==").unwrap(), b"f");
        assert_eq!(decode_base64("Zm8=").unwrap(), b"fo");
        assert_eq!(decode_base64("Zm9v").unwrap(), b"foo");
        assert_eq!(decode_base64("Zm9vYg==").unwrap(), b"foob");
        assert_eq!(decode_base64("Zm9vYmE=").unwrap(), b"fooba");
        assert_eq!(decode_base64("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(decode_base64("Z2xURg==").unwrap(), b"glTF");
    }

    #[test]
    fn sandbox_containment_blocks_traversal_and_external_escapes() {
        let root = temp_dir("sandbox");
        fs::create_dir_all(root.join("assets")).unwrap();
        assert!(resolve_contained_path(&root, "assets/stage.glb").is_ok());
        assert!(resolve_contained_path(&root, "../secret.glb").is_err());
        assert!(resolve_contained_path(&root, "assets/../../secret.glb").is_err());
        assert!(resolve_contained_path(&root, "/etc/passwd").is_err());
        assert!(resolve_contained_path(&root, "\\\\server\\share\\file.glb").is_err());
        assert!(resolve_contained_path(&root, "C:\\Windows\\System32\\cmd.exe").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn command_construction_uses_explicit_args_no_shell() {
        let sculta_cmd = GeometryBuilder::build_sculta_command(
            "sculta",
            Path::new("cache/model.sculta"),
            Path::new("cache/model.glb"),
        );
        assert_eq!(sculta_cmd.get_program().to_string_lossy(), "sculta");
        let sculta_args: Vec<String> = sculta_cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            sculta_args,
            vec![
                "eval",
                "--strict",
                "--scene",
                "--out",
                "cache/model.glb",
                "cache/model.sculta"
            ]
        );

        let ctx = FrameContext {
            local_frame: 1,
            global_frame: 1,
            shot_frames: 2,
            fps: 24,
            width: 480,
            height: 270,
            seed: 7,
        };
        let backend = ShotBackendSpec {
            camera_override: Some(JolteonCameraSpec {
                azimuth_deg: Some(17.0),
                azimuth_end_deg: Some(40.0),
                elevation_deg: Some(22.0),
                ..Default::default()
            }),
            ..Default::default()
        };
        let jolteon_cmd = JolteonCpuRenderer::build_jolteon_command(
            "jolteon",
            Path::new("cache/stage.glb"),
            RenderProfile::Fast,
            &ctx,
            &backend,
            Some("studio_soft"),
            Some(0.95),
            Path::new("work/f000001.png"),
        );
        assert_eq!(jolteon_cmd.get_program().to_string_lossy(), "jolteon");
        let j_args: Vec<String> = jolteon_cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            j_args,
            vec![
                "render",
                "cache/stage.glb",
                "--strict",
                "--backend",
                "cpu",
                "--mode",
                "fast",
                "--res",
                "480x270",
                "--az",
                "40.0000",
                "--el",
                "22.0000",
                "--fill",
                "0.9500",
                "--env",
                "studio_soft",
                "--out",
                "work/f000001.png",
            ]
        );
    }

    #[test]
    fn missing_sculta_and_jolteon_return_structured_error_without_fallback() {
        let root = temp_dir("missing-tools");
        let cache = root.join("cache");
        let work = root.join("work");
        fs::create_dir_all(&root).unwrap();

        let mut builder = GeometryBuilder::new(&root, &cache);
        builder.sculta_bin = "definitely_missing_sculta_binary_xyz".to_string();
        let sculta_asset = AssetSpecV2 {
            kind: AssetKindV2::ScultaSource,
            source: Some("units(\"mm\")\nbox(10,10,10)".to_string()),
            ..Default::default()
        };
        let err = builder
            .build_glb("shot-07", "stage", &sculta_asset)
            .unwrap_err();
        let structured = err
            .downcast_ref::<EngineStructuredError>()
            .expect("must return EngineStructuredError");
        assert_eq!(structured.shot_id, "shot-07");
        assert_eq!(structured.feature, "sculta");
        assert!(!structured.remediation.is_empty());

        let mut renderer = JolteonCpuRenderer::new(
            "shot-08",
            "stage",
            AssetSpecV2 {
                kind: AssetKindV2::GlbInline,
                source: Some("Z2xURg==".to_string()),
                ..Default::default()
            },
            ShotBackendSpec::default(),
            RenderProfile::Pt,
            None,
            None,
            builder,
            &work,
        );
        renderer.jolteon_bin = "definitely_missing_jolteon_binary_xyz".to_string();
        let ctx = FrameContext {
            local_frame: 0,
            global_frame: 0,
            shot_frames: 24,
            fps: 24,
            width: 320,
            height: 180,
            seed: 0,
        };
        let j_err = renderer.render_frame(&ctx).unwrap_err();
        let j_structured = j_err
            .downcast_ref::<EngineStructuredError>()
            .expect("must return EngineStructuredError without SDF fallback");
        assert_eq!(j_structured.shot_id, "shot-08");
        assert_eq!(j_structured.feature, "jolteon");
        assert!(!j_structured.remediation.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn jolteon_log_verification_requires_cpu_mode_and_strict_pass() {
        assert!(JolteonCpuRenderer::verify_jolteon_log(
            "01",
            RenderProfile::Fast,
            "backend=cpu:fast strict=PASS 105.3ms"
        )
        .is_ok());
        assert!(JolteonCpuRenderer::verify_jolteon_log(
            "01",
            RenderProfile::Pt,
            "backend=cpu:fast strict=PASS"
        )
        .is_err());
        assert!(JolteonCpuRenderer::verify_jolteon_log(
            "01",
            RenderProfile::Fast,
            "backend=cpu:fast strict=FAIL"
        )
        .is_err());
    }

    #[test]
    fn geometry_builder_caches_deterministically_and_verifies_sha256() {
        let k1 = GeometryBuilder::cache_key_for_sculta(b"box(1,2,3)", "tool_hash_a");
        let k2 = GeometryBuilder::cache_key_for_sculta(b"box(1,2,3)", "tool_hash_a");
        let k3 = GeometryBuilder::cache_key_for_sculta(b"box(1,2,3)", "tool_hash_b");
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);

        let root = temp_dir("geom-cache");
        let cache = root.join("cache");
        fs::create_dir_all(&root).unwrap();
        let builder = GeometryBuilder::new(&root, &cache);

        let inline_asset = AssetSpecV2 {
            kind: AssetKindV2::GlbInline,
            source: Some("Z2xURg==".to_string()),
            sha256: Some(sha256_bytes(b"glTF")),
            ..Default::default()
        };
        let p1 = builder.build_glb("01", "inline_glb", &inline_asset).unwrap();
        let p2 = builder.build_glb("01", "inline_glb", &inline_asset).unwrap();
        assert_eq!(p1, p2);
        assert!(p1.starts_with(&cache));
        assert_eq!(fs::read(&p1).unwrap(), b"glTF");

        let bad_hash = AssetSpecV2 {
            kind: AssetKindV2::GlbInline,
            source: Some("Z2xURg==".to_string()),
            sha256: Some("0".repeat(64)),
            ..Default::default()
        };
        let err = builder.build_glb("01", "inline_glb", &bad_hash).unwrap_err();
        let structured = err.downcast_ref::<EngineStructuredError>().unwrap();
        assert_eq!(structured.feature, "asset_sha256");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn jolteon_png_decoder_roundtrips_rgb_and_rgba() {
        let dir = temp_dir("png-decode");
        fs::create_dir_all(&dir).unwrap();
        let png_path = dir.join("sample.png");
        let expected = vec![10u8, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        {
            let file = File::create(&png_path).unwrap();
            let mut enc = png::Encoder::new(file, 2, 2);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&expected).unwrap();
        }
        let decoded = JolteonCpuRenderer::decode_png_rgb24(&png_path, 2, 2).unwrap();
        assert_eq!(decoded, expected);
        let _ = fs::remove_dir_all(&dir);
    }
}
