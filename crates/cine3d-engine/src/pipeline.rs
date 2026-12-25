use crate::audio::{synthesize_score_stereo, write_wav_stereo};
use crate::renderer::{
    FrameContext, FrameRenderer, GeometryBuilder, JolteonCpuRenderer, SdfRenderer,
};
use anyhow::Context;
use cine3d_schema::{
    load_film_v2, load_resolved_project, validate_film_v2, validate_project, RenderBackendKind,
    RenderProfile, ResolvedProject, ShotCut, ValidationIssue, ValidationReport,
};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolAvailability {
    pub ffmpeg: bool,
    pub ffprobe: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenderOptions {
    pub revision: Option<String>,
    pub profile: Option<RenderProfile>,
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameRenderReport {
    pub ok: bool,
    pub shot_id: String,
    pub scene_id: String,
    pub frame: u32,
    pub width: u32,
    pub height: u32,
    pub output_png: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotPreviewReport {
    pub ok: bool,
    pub shot_id: String,
    pub frames_rendered: u32,
    pub width: u32,
    pub height: u32,
    pub frames_dir: String,
    pub audio_wav: String,
    pub preview_mp4: Option<String>,
    pub ffmpeg_available: bool,
    pub encode_command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinalRenderReport {
    pub ok: bool,
    pub total_frames: u32,
    pub duration_sec: f32,
    pub width: u32,
    pub height: u32,
    pub frames_dir: String,
    pub audio_wav: String,
    pub final_mp4: Option<String>,
    pub ffprobe_ok: bool,
    pub ffmpeg_available: bool,
    pub encode_command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderJobStatus {
    pub job_id: String,
    pub status: String,
    pub frames_done: u32,
    pub total_frames: u32,
    pub percent: f32,
    pub width: u32,
    pub height: u32,
    pub audio_wav: Option<String>,
    pub final_mp4: Option<String>,
    pub ffprobe_ok: bool,
    pub error: Option<String>,
    pub started_at_unix: u64,
    pub updated_at_unix: u64,
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn write_job_status_atomic(path: &Path, status: &RenderJobStatus) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(status)? + "\n")?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn probe_tools() -> ToolAvailability {
    let has = |bin: &str| {
        Command::new(bin)
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    };
    ToolAvailability {
        ffmpeg: has("ffmpeg"),
        ffprobe: has("ffprobe"),
    }
}

/// Validates either a v2 `film.json` file, a directory containing `film.json`, or a v1 project directory.
pub fn validate_project_any(project_path: &Path) -> ValidationReport {
    let film_file = if project_path.is_file() {
        Some(project_path.to_path_buf())
    } else {
        let candidate = project_path.join("film.json");
        candidate.is_file().then_some(candidate)
    };

    if let Some(fp) = film_file {
        match load_film_v2(&fp) {
            Ok(film) => validate_film_v2(&film),
            Err(e) => ValidationReport {
                ok: false,
                project_dir: project_path.display().to_string(),
                total_frames: 0,
                duration_sec: 0.0,
                recommended_aac_preroll: 0,
                issues: vec![ValidationIssue {
                    severity: "error".to_string(),
                    field: "film.json".to_string(),
                    message: e.to_string(),
                    shot_id: None,
                    feature: Some("film_v2_parse".to_string()),
                    remediation: None,
                }],
                schema_version: Some(2),
                revision: None,
            },
        }
    } else {
        validate_project(project_path)
    }
}

fn load_and_validate_resolved(
    project_path: &Path,
    options: &RenderOptions,
) -> anyhow::Result<(ResolvedProject, PathBuf)> {
    let report = validate_project_any(project_path);
    if !report.ok {
        anyhow::bail!("Project validation failed: {:?}", report.issues);
    }
    let (resolved, root_dir) = if project_path.is_file() {
        let root = project_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let film = load_film_v2(project_path)?;
        (film.into_resolved_with_root(&root), root)
    } else {
        let resolved = load_resolved_project(project_path)?;
        (resolved, project_path.to_path_buf())
    };

    if let Some(expected_rev) = options.revision.as_deref() {
        if resolved.revision.as_deref() != Some(expected_rev) {
            anyhow::bail!(
                "Revision mismatch: expected '{}', found {:?}",
                expected_rev,
                resolved.revision
            );
        }
    }
    Ok((resolved, root_dir))
}

fn backend_label(kind: RenderBackendKind) -> &'static str {
    match kind {
        RenderBackendKind::Sdf => "sdf",
        RenderBackendKind::JolteonCpu => "jolteon_cpu",
    }
}

fn resolve_shot_seed(resolved: &ResolvedProject, shot_id: &str, options: &RenderOptions) -> u64 {
    options
        .seed
        .or_else(|| resolved.shot_backends.get(shot_id).and_then(|sb| sb.seed))
        .or_else(|| resolved.render_defaults.as_ref().and_then(|d| d.seed))
        .unwrap_or(0)
}

fn resolve_shot_profile(
    resolved: &ResolvedProject,
    shot_id: &str,
    options: &RenderOptions,
) -> RenderProfile {
    options
        .profile
        .or_else(|| resolved.shot_backends.get(shot_id).and_then(|sb| sb.profile))
        .or_else(|| resolved.render_defaults.as_ref().and_then(|d| d.profile))
        .unwrap_or(RenderProfile::Fast)
}

fn build_shot_renderer<'a>(
    resolved: &'a ResolvedProject,
    shot: &ShotCut,
    options: &RenderOptions,
    cache_dir: &Path,
    work_dir: &Path,
) -> anyhow::Result<(Box<dyn FrameRenderer + 'a>, RenderBackendKind, RenderProfile, u64)> {
    let backend = resolved.backend_for_shot(&shot.id);
    let profile = resolve_shot_profile(resolved, &shot.id, options);
    let seed = resolve_shot_seed(resolved, &shot.id, options);

    match backend {
        RenderBackendKind::Sdf => {
            let scene = resolved
                .scenes
                .get(&shot.scene_id)
                .with_context(|| format!("Scene '{}' not found", shot.scene_id))?;
            let renderer = SdfRenderer::compile(scene)?;
            Ok((Box::new(renderer), backend, profile, seed))
        }
        RenderBackendKind::JolteonCpu => {
            let sb = resolved
                .shot_backends
                .get(&shot.id)
                .cloned()
                .unwrap_or_default();
            let asset_id = sb
                .asset_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .with_context(|| {
                    format!(
                        "[shot_id={}] [feature=missing_asset] Jolteon CPU shot '{}' requires shot_backends.{}.asset_id",
                        shot.id, shot.id, shot.id
                    )
                })?
                .to_string();
            let asset = resolved
                .assets
                .get(&asset_id)
                .with_context(|| {
                    format!(
                        "[shot_id={}] [feature=missing_asset] Asset '{}' not found in film.assets",
                        shot.id, asset_id
                    )
                })?
                .clone();
            let env = sb
                .env
                .clone()
                .or_else(|| resolved.render_defaults.as_ref().and_then(|d| d.env.clone()));
            let fill = sb
                .fill
                .or_else(|| resolved.render_defaults.as_ref().and_then(|d| d.fill));
            let builder = GeometryBuilder::new(&resolved.root_dir, cache_dir);
            let renderer = JolteonCpuRenderer::new(
                shot.id.clone(),
                asset_id,
                asset,
                sb,
                profile,
                env,
                fill,
                builder,
                work_dir,
            );
            Ok((Box::new(renderer), backend, profile, seed))
        }
    }
}

fn write_rgb24_png(path: &Path, width: u32, height: u32, rgb24: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgb24)?;
    Ok(())
}

fn resolve_dimensions(resolved: &ResolvedProject, requested_width: Option<u32>) -> (u32, u32) {
    let base_w = resolved.cut.size[0].max(64);
    let base_h = resolved.cut.size[1].max(48);
    let w = requested_width.unwrap_or(base_w).max(64);
    let mut h = ((w as f64) * (base_h as f64) / (base_w as f64)).round() as u32;
    if h % 2 == 1 {
        h += 1;
    }
    let w_even = if w % 2 == 1 { w + 1 } else { w };
    (w_even.max(64), h.max(48))
}

pub fn render_frame_png(
    project_dir: &Path,
    shot_id: &str,
    frame: u32,
    width_opt: Option<u32>,
    out_path: Option<&Path>,
) -> anyhow::Result<FrameRenderReport> {
    render_frame_png_with_options(
        project_dir,
        shot_id,
        frame,
        width_opt,
        out_path,
        &RenderOptions::default(),
    )
}

pub fn render_frame_png_with_options(
    project_path: &Path,
    shot_id: &str,
    frame: u32,
    width_opt: Option<u32>,
    out_path: Option<&Path>,
    options: &RenderOptions,
) -> anyhow::Result<FrameRenderReport> {
    let (resolved, project_dir) = load_and_validate_resolved(project_path, options)?;
    let shot_idx = resolved
        .cut
        .shots
        .iter()
        .position(|s| s.id == shot_id)
        .with_context(|| format!("Shot '{}' not found in cut.json", shot_id))?;
    let shot = &resolved.cut.shots[shot_idx];

    let shot_start_frame: u32 = resolved.cut.shots[..shot_idx].iter().map(|s| s.frames).sum();
    let frame_clamped = frame.min(shot.frames.saturating_sub(1));
    let (width, height) = resolve_dimensions(&resolved, width_opt);
    let cache_dir = project_dir.join("work").join("cache");
    let work_dir = project_dir.join("work").join(width.to_string());
    let (renderer, backend, profile, seed) =
        build_shot_renderer(&resolved, shot, options, &cache_dir, &work_dir)?;

    let ctx = FrameContext {
        local_frame: frame_clamped,
        global_frame: shot_start_frame + frame_clamped,
        shot_frames: shot.frames,
        fps: resolved.cut.fps,
        width,
        height,
        seed,
    };
    let rgb24 = renderer
        .render_frame(&ctx)?
        .into_rgb24(&ctx, shot, &resolved.cut.grade);

    let dest: PathBuf = match out_path {
        Some(p) => p.to_path_buf(),
        None => project_dir
            .join("work")
            .join(width.to_string())
            .join(format!("shot-{}-f{:03}.png", shot.id, frame_clamped)),
    };
    write_rgb24_png(&dest, width, height, &rgb24)?;

    let is_v2 = resolved.schema_version == 2;
    Ok(FrameRenderReport {
        ok: true,
        shot_id: shot.id.clone(),
        scene_id: shot.scene_id.clone(),
        frame: frame_clamped,
        width,
        height,
        output_png: dest.display().to_string(),
        schema_version: is_v2.then_some(resolved.schema_version),
        revision: resolved.revision.clone(),
        backend: is_v2.then(|| backend_label(backend).to_string()),
        profile: is_v2.then(|| JolteonCpuRenderer::mode_str(profile).to_string()),
        seed: (is_v2 || options.seed.is_some()).then_some(seed),
    })
}

// Preview and final renders reuse their own frame paths. Keep the lock file in
// place so all writers contend on the same inode, even after a worker exits.
fn lock_render_dir(dir: &Path) -> anyhow::Result<File> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(".render.lock"))?;
    lock.try_lock()
        .with_context(|| format!("Cannot acquire render lock in {}", dir.display()))?;
    Ok(lock)
}

fn ensure_project_current(resolved: &ResolvedProject) -> anyhow::Result<()> {
    let current = load_resolved_project(&resolved.root_dir)?;
    let snapshot = |p: &ResolvedProject| {
        serde_json::to_value((
            p.schema_version,
            &p.revision,
            &p.cut,
            &p.scenes,
            &p.score,
            &p.shot_backends,
            &p.assets.assets,
        ))
    };
    anyhow::ensure!(
        snapshot(resolved)? == snapshot(&current)?,
        "Project changed during rendering. Re-render the current revision."
    );
    Ok(())
}

// The caller holds the render lock through encoding and publication.
fn encode_mp4(
    resolved: &ResolvedProject,
    frame_count: u32,
    frames: &Path,
    audio: &Path,
    dest: &Path,
    tools: &ToolAvailability,
) -> anyhow::Result<(Option<String>, String)> {
    // Limit the PNG input only. A shorter re-render may leave old PNGs behind,
    // and a global frame cap can stop the audio encoder before the WAV ends.
    let duration_us = u64::from(frame_count) * 1_000_000 / u64::from(resolved.cut.fps);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-nostdin", "-v", "error", "-xerror", "-framerate"])
        .arg(resolved.cut.fps.to_string())
        .arg("-t")
        .arg(format!("{duration_us}us"))
        .arg("-i")
        .arg(frames)
        .arg("-i")
        .arg(audio)
        .args(["-c:v", "libx264", "-crf"])
        .arg(resolved.cut.crf.to_string())
        .args([
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-shortest",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ]);
    // Report the reproducible command using the public filename, not the scratch file.
    let mut encode_cmd = String::from("ffmpeg");
    for arg in cmd.get_args().chain(std::iter::once(dest.as_os_str())) {
        let arg = arg.to_string_lossy();
        encode_cmd.push(' ');
        if arg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-+._:".contains(&b))
        {
            encode_cmd.push_str(&arg);
        } else {
            encode_cmd.push_str(&format!("'{}'", arg.replace('\'', "'\\''")));
        }
    }
    if !tools.ffmpeg {
        return Ok((None, encode_cmd));
    }

    // Write on the same filesystem as the destination. A reader opening
    // final.mp4 during the faststart second pass still sees the previous film.
    let tmp = dest.with_extension(format!(
        "mp4.{}.{}.part",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    File::create_new(&tmp)?;
    let result = (|| -> anyhow::Result<()> {
        let out = cmd.arg(&tmp).output().context("Failed to launch FFmpeg")?;
        anyhow::ensure!(
            out.status.success(),
            "FFmpeg failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
        if tools.ffprobe {
            let probe = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=nb_frames",
                    "-of",
                    "csv=p=0",
                ])
                .arg(&tmp)
                .output()
                .context("Failed to launch ffprobe")?;
            anyhow::ensure!(
                probe.status.success()
                    && String::from_utf8_lossy(&probe.stdout).trim() == frame_count.to_string(),
                "ffprobe could not confirm {frame_count} video frames"
            );
        }
        ensure_project_current(resolved)?;
        std::fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result?;
    Ok((Some(dest.display().to_string()), encode_cmd))
}

pub fn render_shot_preview(
    project_dir: &Path,
    shot_id: &str,
    width_opt: Option<u32>,
    max_frames_opt: Option<u32>,
) -> anyhow::Result<ShotPreviewReport> {
    render_shot_preview_with_options(
        project_dir,
        shot_id,
        width_opt,
        max_frames_opt,
        &RenderOptions::default(),
    )
}

pub fn render_shot_preview_with_options(
    project_path: &Path,
    shot_id: &str,
    width_opt: Option<u32>,
    max_frames_opt: Option<u32>,
    options: &RenderOptions,
) -> anyhow::Result<ShotPreviewReport> {
    let (resolved, project_dir) = load_and_validate_resolved(project_path, options)?;
    let shot_idx = resolved
        .cut
        .shots
        .iter()
        .position(|s| s.id == shot_id)
        .with_context(|| format!("Shot '{}' not found", shot_id))?;
    let shot = &resolved.cut.shots[shot_idx];

    let (width, height) = resolve_dimensions(&resolved, width_opt.or(Some(640)));
    let frames_to_render = shot
        .frames
        .min(max_frames_opt.unwrap_or(shot.frames))
        .max(1);

    let frames_dir = project_dir
        .join("work")
        .join(width.to_string())
        .join(format!("shot-{}", shot.id));
    std::fs::create_dir_all(&frames_dir)?;
    let _render_lock = lock_render_dir(&frames_dir)?;
    let cache_dir = project_dir.join("work").join("cache");
    let (renderer, backend, profile, seed) =
        build_shot_renderer(&resolved, shot, options, &cache_dir, &frames_dir)?;

    let shot_start_frame: u32 = resolved.cut.shots[..shot_idx].iter().map(|s| s.frames).sum();
    for f in 0..frames_to_render {
        let ctx = FrameContext {
            local_frame: f,
            global_frame: shot_start_frame + f,
            shot_frames: shot.frames,
            fps: resolved.cut.fps,
            width,
            height,
            seed,
        };
        let rgb24 = renderer
            .render_frame(&ctx)?
            .into_rgb24(&ctx, shot, &resolved.cut.grade);
        let frame_path = frames_dir.join(format!("{:04}.png", f));
        write_rgb24_png(&frame_path, width, height, &rgb24)?;
    }

    let pcm = synthesize_score_stereo(
        &resolved.score,
        resolved.cut.fps,
        shot_start_frame,
        frames_to_render,
    );
    let audio_wav = frames_dir.join("score.wav");
    write_wav_stereo(&audio_wav, resolved.score.sample_rate, &pcm)?;

    let tools = probe_tools();
    let (preview_mp4, encode_cmd) = encode_mp4(
        &resolved,
        frames_to_render,
        &frames_dir.join("%04d.png"),
        &audio_wav,
        &frames_dir.join("preview.mp4"),
        &tools,
    )?;

    let is_v2 = resolved.schema_version == 2;
    Ok(ShotPreviewReport {
        ok: true,
        shot_id: shot.id.clone(),
        frames_rendered: frames_to_render,
        width,
        height,
        frames_dir: frames_dir.display().to_string(),
        audio_wav: audio_wav.display().to_string(),
        preview_mp4,
        ffmpeg_available: tools.ffmpeg,
        encode_command: encode_cmd,
        schema_version: is_v2.then_some(resolved.schema_version),
        revision: resolved.revision.clone(),
        backend: is_v2.then(|| backend_label(backend).to_string()),
        profile: is_v2.then(|| JolteonCpuRenderer::mode_str(profile).to_string()),
        seed: (is_v2 || options.seed.is_some()).then_some(seed),
    })
}

pub fn render_project_final(
    project_dir: &Path,
    width_opt: Option<u32>,
) -> anyhow::Result<FinalRenderReport> {
    render_project_final_with_job(project_dir, width_opt, None)
}

pub fn render_project_final_with_job(
    project_dir: &Path,
    width_opt: Option<u32>,
    job_file: Option<&Path>,
) -> anyhow::Result<FinalRenderReport> {
    render_project_final_with_options(project_dir, width_opt, job_file, &RenderOptions::default())
}

pub fn render_project_final_with_options(
    project_path: &Path,
    width_opt: Option<u32>,
    job_file: Option<&Path>,
    options: &RenderOptions,
) -> anyhow::Result<FinalRenderReport> {
    let started = now_unix_secs();
    let job_id = job_file
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "direct".to_string());

    let mut job_state = RenderJobStatus {
        job_id,
        status: "running".to_string(),
        frames_done: 0,
        total_frames: 0,
        percent: 0.0,
        width: width_opt.unwrap_or(1280),
        height: 720,
        audio_wav: None,
        final_mp4: None,
        ffprobe_ok: false,
        error: None,
        started_at_unix: started,
        updated_at_unix: started,
    };

    let (resolved, project_dir) = match load_and_validate_resolved(project_path, options) {
        Ok(pair) => pair,
        Err(err) => {
            let msg = err.to_string();
            if let Some(jf) = job_file {
                job_state.status = "failed".to_string();
                job_state.error = Some(msg.clone());
                job_state.updated_at_unix = now_unix_secs();
                let _ = write_job_status_atomic(jf, &job_state);
            }
            anyhow::bail!(msg);
        }
    };

    let res = (|| -> anyhow::Result<FinalRenderReport> {
        let (width, height) = resolve_dimensions(&resolved, width_opt);
        let total_frames: u32 = resolved.cut.shots.iter().map(|s| s.frames).sum();
        job_state.total_frames = total_frames;
        job_state.width = width;
        job_state.height = height;
        if let Some(jf) = job_file {
            job_state.updated_at_unix = now_unix_secs();
            let _ = write_job_status_atomic(jf, &job_state);
        }

        let cinema_dir = project_dir.join("cinema");
        let frames_dir = cinema_dir.join("frames");
        std::fs::create_dir_all(&frames_dir)?;
        let _render_lock = lock_render_dir(&cinema_dir)?;
        let cache_dir = project_dir.join("work").join("cache");

        let mut global_frame: u32 = 0;
        let fps = resolved.cut.fps.max(1) as f32;
        for shot in &resolved.cut.shots {
            let (renderer, _, _, seed) =
                build_shot_renderer(&resolved, shot, options, &cache_dir, &frames_dir)?;
            for f in 0..shot.frames {
                let ctx = FrameContext {
                    local_frame: f,
                    global_frame,
                    shot_frames: shot.frames,
                    fps: resolved.cut.fps,
                    width,
                    height,
                    seed,
                };
                let rgb24 = renderer
                    .render_frame(&ctx)?
                    .into_rgb24(&ctx, shot, &resolved.cut.grade);
                let fp = frames_dir.join(format!("{:06}.png", global_frame));
                write_rgb24_png(&fp, width, height, &rgb24)?;
                global_frame += 1;

                if let Some(jf) = job_file {
                    if global_frame % 2 == 0 || global_frame == total_frames {
                        job_state.frames_done = global_frame;
                        job_state.percent = if total_frames > 0 {
                            (global_frame as f32 / total_frames as f32 * 92.0).min(92.0)
                        } else {
                            92.0
                        };
                        job_state.updated_at_unix = now_unix_secs();
                        let _ = write_job_status_atomic(jf, &job_state);
                    }
                }
            }
        }

        if let Some(jf) = job_file {
            job_state.status = "encoding".to_string();
            job_state.frames_done = global_frame;
            job_state.percent = 94.0;
            job_state.updated_at_unix = now_unix_secs();
            let _ = write_job_status_atomic(jf, &job_state);
        }

        let pcm = synthesize_score_stereo(&resolved.score, resolved.cut.fps, 0, global_frame);
        let audio_wav = cinema_dir.join("score.wav");
        write_wav_stereo(&audio_wav, resolved.score.sample_rate, &pcm)?;

        let tools = probe_tools();
        let (final_mp4, encode_cmd) = encode_mp4(
            &resolved,
            global_frame,
            &frames_dir.join("%06d.png"),
            &audio_wav,
            &cinema_dir.join("final.mp4"),
            &tools,
        )?;
        let ffprobe_ok = final_mp4.is_some() && tools.ffprobe;
        if final_mp4.is_some() {
            crate::web_player::refresh_after_render(&project_dir, &resolved.to_project_spec())?;
        }

        if let Some(jf) = job_file {
            job_state.status = "completed".to_string();
            job_state.frames_done = global_frame;
            job_state.percent = 100.0;
            job_state.audio_wav = Some(audio_wav.display().to_string());
            job_state.final_mp4 = final_mp4.clone();
            job_state.ffprobe_ok = ffprobe_ok;
            job_state.updated_at_unix = now_unix_secs();
            let _ = write_job_status_atomic(jf, &job_state);
        }

        let is_v2 = resolved.schema_version == 2;
        Ok(FinalRenderReport {
            ok: true,
            total_frames: global_frame,
            duration_sec: (global_frame as f32) / fps,
            width,
            height,
            frames_dir: frames_dir.display().to_string(),
            audio_wav: audio_wav.display().to_string(),
            final_mp4,
            ffprobe_ok,
            ffmpeg_available: tools.ffmpeg,
            encode_command: encode_cmd,
            schema_version: is_v2.then_some(resolved.schema_version),
            revision: resolved.revision.clone(),
        })
    })();

    if let Err(ref e) = res {
        if let Some(jf) = job_file {
            job_state.status = "failed".to_string();
            job_state.error = Some(e.to_string());
            job_state.updated_at_unix = now_unix_secs();
            let _ = write_job_status_atomic(jf, &job_state);
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use cine3d_schema::{load_project, ScoreSpec, ScoreTrack, ScoreTrackKind};
    use std::fs;

    fn test_project(name: &str) -> anyhow::Result<ResolvedProject> {
        let dir = std::env::temp_dir().join(format!(
            "cine3d-{name}-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        fs::create_dir(&dir)?;
        fs::write(dir.join("cut.json"), "{}")?;
        fs::write(dir.join("scene.json"), "{}")?;
        Ok(load_project(&dir)?.into_resolved())
    }

    #[test]
    fn lock_and_revision_protect_publication() -> anyhow::Result<()> {
        let project = test_project("render-lock")?;
        let dir = &project.root_dir;
        let lock = lock_render_dir(dir)?;
        assert!(lock_render_dir(dir).is_err());
        drop(lock);
        drop(lock_render_dir(dir)?);
        ensure_project_current(&project)?;
        fs::write(dir.join("score.json"), r#"{"sample_rate":44100}"#)?;
        assert!(ensure_project_current(&project).is_err());

        let tools = ToolAvailability {
            ffmpeg: false,
            ffprobe: false,
        };
        let (path, cmd) = encode_mp4(
            &project,
            24,
            &dir.join("%04d.png"),
            &dir.join("score.wav"),
            &dir.join("preview.mp4"),
            &tools,
        )?;
        assert!(path.is_none());
        assert!(cmd.contains("-movflags +faststart"));
        assert!(cmd.contains("-t 1000000us"));
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn audio_117s_at_24fps_48khz_produces_exact_5616000_samples_per_channel() {
        let score = ScoreSpec {
            sample_rate: 48_000,
            channels: 2,
            master_gain: 0.75,
            tracks: vec![ScoreTrack {
                id: Some("bed".into()),
                kind: ScoreTrackKind::Pad,
                start_frame: 0,
                end_frame: 2_808,
                freq_hz: 220.0,
                gain: 0.25,
                pan: 0.0,
            }],
        };
        // 117s * 24fps = 2,808 frames; 48,000 / 24 = 2,000 samples/frame/channel => 5,616,000 samples/channel
        let pcm = synthesize_score_stereo(&score, 24, 0, 2_808);
        assert_eq!(pcm.len(), 5_616_000 * 2);
    }

    #[test]
    fn v2_film_json_renders_sdf_and_enforces_revision_guard() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "cine3d-v2-film-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        fs::create_dir_all(&dir)?;
        let film_json = dir.join("film.json");
        let film = serde_json::json!({
            "version": 2,
            "revision": "rev-007",
            "project_id": "v2-test",
            "cut": {
                "title": "V2 Test",
                "size": [64, 48],
                "fps": 24,
                "shots": [{ "id": "01", "scene_id": "s1", "frames": 4 }]
            },
            "scenes": {
                "s1": { "id": "s1", "name": "S1", "objects": [] }
            },
            "score": { "sample_rate": 48000, "channels": 2, "tracks": [] }
        });
        fs::write(&film_json, serde_json::to_string_pretty(&film)?)?;

        let stale = RenderOptions {
            revision: Some("rev-stale".to_string()),
            profile: Some(RenderProfile::Pt),
            seed: Some(42),
        };
        assert!(render_frame_png_with_options(&film_json, "01", 0, None, None, &stale).is_err());

        let valid = RenderOptions {
            revision: Some("rev-007".to_string()),
            profile: Some(RenderProfile::Fast),
            seed: Some(42),
        };
        let report = render_frame_png_with_options(&film_json, "01", 0, None, None, &valid)?;
        assert!(report.ok);
        assert_eq!(report.schema_version, Some(2));
        assert_eq!(report.revision.as_deref(), Some("rev-007"));
        assert_eq!(report.seed, Some(42));
        assert!(Path::new(&report.output_png).is_file());

        fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    #[ignore = "requires FFmpeg with libx264, AAC and ffprobe"]
    fn faststart_keeps_previous_mp4_on_failure() -> anyhow::Result<()> {
        let project = test_project("faststart")?;
        let dir = &project.root_dir;
        let input = dir.join("%06d.png");
        let wav = dir.join("score.wav");
        let dest = dir.join("final.mp4");
        let tools = probe_tools();
        assert!(tools.ffmpeg && tools.ffprobe);
        // Include an extra stale PNG and more audio than the requested frame.
        for name in ["000000.png", "000001.png"] {
            write_rgb24_png(&dir.join(name), 64, 48, &[42; 64 * 48 * 3])?;
        }
        write_wav_stereo(&wav, 48_000, &[0.0; 8_000])?;
        let encode = || encode_mp4(&project, 1, &input, &wav, &dest, &tools);
        encode()?;
        let data = fs::read(&dest)?;
        let atom = |tag: &[u8]| data.windows(4).position(|x| x == tag).unwrap();
        assert!(atom(b"moov") < atom(b"mdat"));
        fs::remove_file(&wav)?;
        assert!(encode().is_err());
        assert_eq!(fs::read(&dest)?, data);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
