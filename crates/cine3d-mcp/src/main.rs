use cine3d_engine::{
    export_web_cinema, get_style_recipe, list_style_taxonomy, now_unix_secs, probe_capabilities,
    render_frame_png, render_frame_png_with_options, render_project_final, render_shot_preview,
    render_shot_preview_with_options, scaffold_short_film, search_style_presets_filtered,
    sha256_bytes, sha256_file, validate_project_any, write_job_status_atomic, CapabilitiesReport,
    EngineStructuredError, RenderJobStatus, RenderOptions, StyleFilter,
};
use cine3d_schema::{
    load_film_v2, load_project, load_resolved_project, validate_project, FilmSpecV2,
    RenderProfile, ResolvedProject, ValidationIssue, ValidationReport,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Deserialize)]
struct RpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveRevisionState {
    revision: String,
    revision_seq: u64,
    updated_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PublishedRevisionState {
    revision: String,
    revision_seq: u64,
    job_id: String,
    published_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JobIsolationMeta {
    job_id: String,
    project_slug: String,
    revision: String,
    revision_seq: u64,
    profile: String,
    seed: u64,
    tool_build: String,
    lock_key: String,
    pid: Option<u32>,
    stage: String,
    cancelled: bool,
    completed_segments: Vec<String>,
    verified_frames: u32,
    staging_mp4: String,
    created_at_unix: u64,
    updated_at_unix: u64,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JobLockRecord {
    lock_key: String,
    job_id: String,
    project_slug: String,
    revision: String,
    revision_seq: u64,
    profile: String,
    tool_build: String,
    acquired_at_unix: u64,
}

fn active_children() -> &'static Mutex<HashMap<String, Child>> {
    static CHILDREN: OnceLock<Mutex<HashMap<String, Child>>> = OnceLock::new();
    CHILDREN.get_or_init(|| Mutex::new(HashMap::new()))
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn is_v2_enabled_str(val: Option<&str>) -> bool {
    val.map(|v| {
        let t = v.trim();
        t == "1" || t.eq_ignore_ascii_case("true")
    })
    .unwrap_or(false)
}

fn is_v2_enabled() -> bool {
    is_v2_enabled_str(env_non_empty("CINE3D_ENABLE_V2").as_deref())
}

fn is_project_v2_enabled(dir: &Path, v2_env: bool) -> bool {
    v2_env || dir.join(".cine3d-v2").is_file()
}

fn worker_build_id() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn max_concurrent_jobs_from_env() -> usize {
    env_non_empty("CINE3D_MAX_CONCURRENT_JOBS")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(1)
}

fn resolve_project_dir_with_root(raw: &str, env_root: Option<&str>) -> anyhow::Result<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        anyhow::bail!("project_dir cannot be empty");
    }
    let Some(root_str) = env_root else {
        return Ok(PathBuf::from(trimmed));
    };
    let root = PathBuf::from(root_str);
    let root_norm = root.canonicalize().unwrap_or_else(|_| root.clone());

    // Normalize both Windows and POSIX separators inside sandbox slug
    let cleaned = trimmed.replace('\\', "/");
    let mut rel = PathBuf::new();
    for seg in cleaned.split('/') {
        let s = seg.trim();
        if s.is_empty() || s == "." {
            continue;
        }
        if s == ".." || s.contains(':') {
            anyhow::bail!("Invalid project_dir '{}': path traversal is not allowed", raw);
        }
        rel.push(s);
    }
    for comp in rel.components() {
        if !matches!(comp, Component::Normal(_)) {
            anyhow::bail!("Invalid project_dir '{}': unsafe path component", raw);
        }
    }
    if rel.as_os_str().is_empty() {
        anyhow::bail!("project_dir must specify a project folder name (e.g. 'my-short-film')");
    }

    let candidate = root_norm.join(&rel);
    if candidate.exists() {
        let can = candidate.canonicalize()?;
        if !can.starts_with(&root_norm) {
            anyhow::bail!("project_dir escapes CINE3D_PROJECTS_ROOT");
        }
    }
    Ok(candidate)
}

fn resolve_project_dir(raw: &str) -> anyhow::Result<PathBuf> {
    resolve_project_dir_with_root(raw, env_non_empty("CINE3D_PROJECTS_ROOT").as_deref())
}

fn public_url_for(file_path: &Path) -> Option<String> {
    let root_str = env_non_empty("CINE3D_PROJECTS_ROOT")?;
    let base_url = env_non_empty("CINE3D_PUBLIC_BASE_URL")?;
    let root = PathBuf::from(&root_str);
    let root_norm = root.canonicalize().unwrap_or(root);
    let file_norm = file_path.canonicalize().unwrap_or_else(|_| file_path.to_path_buf());
    let rel = file_norm.strip_prefix(&root_norm).ok()?;
    let rel_posix = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().replace(' ', "%20")),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/");
    if rel_posix.is_empty() {
        return None;
    }
    Some(format!("{}/{}", base_url.trim_end_matches('/'), rel_posix))
}

fn current_mp4_path(dir: &Path) -> Option<PathBuf> {
    let film_path = dir.join("film.json");
    if film_path.is_file() {
        let path = dir.join("cinema/final.mp4");
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() == 0 {
            return None;
        }
        let published_time = meta.modified().ok()?;
        let film_meta = fs::metadata(&film_path).ok()?;
        if film_meta.modified().ok()? > published_time {
            return None;
        }
        if let (Some(active), Some(pub_state)) = (
            read_active_revision_state(dir),
            read_published_revision_state(dir),
        ) {
            if pub_state.revision_seq < active.revision_seq
                || pub_state.revision != active.revision
            {
                return None;
            }
        }
        return Some(path);
    }
    cine3d_engine::web_player::current_mp4(dir)
}

fn current_mp4_url(dir: &Path) -> Option<String> {
    let path = current_mp4_path(dir)?;
    public_url_for(&path)
}

fn web_player_url_for(project_dir: &Path) -> Option<String> {
    let slug = project_dir.file_name()?.to_string_lossy().replace(' ', "%20");
    if let Some(origin) = env_non_empty("CINE3D_WEB_ORIGIN") {
        return Some(format!("{}/cine3d/{}", origin.trim_end_matches('/'), slug));
    }
    let base = env_non_empty("CINE3D_PUBLIC_BASE_URL")?;
    let origin = base
        .trim_end_matches('/')
        .strip_suffix("/api/cine3d-files")
        .unwrap_or_else(|| base.trim_end_matches('/'));
    if origin.starts_with("http://") || origin.starts_with("https://") {
        Some(format!("{}/cine3d/{}", origin.trim_end_matches('/'), slug))
    } else {
        Some(format!("/cine3d/{}", slug))
    }
}

fn resolve_cli_binary() -> PathBuf {
    let cli_name = if cfg!(windows) { "cine3d.exe" } else { "cine3d" };
    if let Some(explicit) = env_non_empty("CINE3D_CLI_BIN") {
        let p = PathBuf::from(explicit);
        if p.exists() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sib = dir.join(cli_name);
            if sib.exists() {
                return sib;
            }
            if dir.file_name().is_some_and(|n| n == "deps") {
                if let Some(parent) = dir.parent() {
                    let sib_parent = parent.join(cli_name);
                    if sib_parent.exists() {
                        return sib_parent;
                    }
                }
            }
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let cand = entry.join(cli_name);
            if cand.is_file() {
                return cand;
            }
        }
    }
    PathBuf::from("cine3d")
}

fn next_job_id(now: u64) -> String {
    // A persistent MCP process can accept multiple render requests in one second.
    // Each must have independent progress, including a rejected overlapping job.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("job_{now}_{}_{seq}", std::process::id())
}

fn sanitize_job_id(raw: &str) -> anyhow::Result<String> {
    let s = raw.trim();
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        anyhow::bail!("Invalid job_id '{}'", raw);
    }
    Ok(s.to_string())
}

fn sanitize_revision(raw: &str) -> anyhow::Result<String> {
    let s = raw.trim();
    if s.is_empty()
        || s == "."
        || s == ".."
        || s.contains("..")
        || !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        anyhow::bail!(
            "Invalid revision '{}': must be non-empty ASCII alphanumeric, '_', '-', or '.' without '..'",
            raw
        );
    }
    Ok(s.to_string())
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let tmp = path.with_file_name(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    let write_res = (|| -> anyhow::Result<()> {
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_res
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
    let payload = serde_json::to_string_pretty(value)? + "\n";
    atomic_write_bytes(path, payload.as_bytes())
}

fn active_revision_file(dir: &Path) -> PathBuf {
    dir.join(".active-revision.json")
}

fn published_revision_file(dir: &Path) -> PathBuf {
    dir.join("cinema").join(".published-revision.json")
}

fn read_active_revision_state(dir: &Path) -> Option<ActiveRevisionState> {
    if let Ok(raw) = fs::read_to_string(active_revision_file(dir)) {
        if let Ok(state) = serde_json::from_str::<ActiveRevisionState>(&raw) {
            return Some(state);
        }
    }
    let film_path = dir.join("film.json");
    if film_path.is_file() {
        if let Ok(film) = load_film_v2(&film_path) {
            if let Some(rev) = film.revision.filter(|r| !r.trim().is_empty()) {
                return Some(ActiveRevisionState {
                    revision: rev,
                    revision_seq: 1,
                    updated_at_unix: 0,
                });
            }
        }
    }
    None
}

fn read_published_revision_state(dir: &Path) -> Option<PublishedRevisionState> {
    let raw = fs::read_to_string(published_revision_file(dir)).ok()?;
    serde_json::from_str::<PublishedRevisionState>(&raw).ok()
}

fn acquire_orchestrator_lock(dir: &Path) -> anyhow::Result<File> {
    let jobs_dir = dir.join("jobs");
    fs::create_dir_all(&jobs_dir)?;
    let lock_path = jobs_dir.join(".orchestrator.lock");
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)?;
    for _ in 0..200 {
        if file.try_lock().is_ok() {
            return Ok(file);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    anyhow::bail!("Timed out acquiring orchestrator lock in {}", jobs_dir.display());
}

fn project_slug_for(dir: &Path) -> String {
    dir.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "default".to_string())
}

fn profile_label(profile: RenderProfile) -> &'static str {
    match profile {
        RenderProfile::Fast => "fast",
        RenderProfile::Pt => "pt",
    }
}

fn parse_render_profile(raw: &str) -> anyhow::Result<RenderProfile> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fast" => Ok(RenderProfile::Fast),
        "pt" => Ok(RenderProfile::Pt),
        other => anyhow::bail!("Invalid profile '{}': expected 'fast' or 'pt'", other),
    }
}

fn parse_render_options(args: &Value) -> anyhow::Result<RenderOptions> {
    let revision = match args.get("revision") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                anyhow::bail!("revision cannot be empty when specified");
            }
            Some(trimmed.to_string())
        }
        Some(_) => anyhow::bail!("revision must be a string"),
    };
    let profile = match args.get("profile") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(parse_render_profile(s)?),
        Some(_) => anyhow::bail!("profile must be a string ('fast' or 'pt')"),
    };
    let seed = match args.get("seed") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .ok_or_else(|| anyhow::anyhow!("seed must be a non-negative integer"))?,
        ),
    };
    Ok(RenderOptions {
        revision,
        profile,
        seed,
    })
}

fn build_render_job_cli_command(
    cli_bin: &Path,
    project_dir: &Path,
    width_opt: Option<u32>,
    job_file: &Path,
    options: &RenderOptions,
) -> Command {
    let mut cmd = Command::new(cli_bin);
    cmd.arg("render-final").arg(project_dir);
    if let Some(w) = width_opt {
        cmd.arg("--width").arg(w.to_string());
    }
    cmd.arg("--job-file").arg(job_file);
    if let Some(ref rev) = options.revision {
        cmd.arg("--revision").arg(rev);
    }
    if let Some(prof) = options.profile {
        cmd.arg("--profile").arg(profile_label(prof));
    }
    if let Some(seed) = options.seed {
        cmd.arg("--seed").arg(seed.to_string());
    }
    cmd
}

fn cached_cli_sha256(cli_bin: &Path) -> Option<String> {
    static CACHE: OnceLock<Mutex<Option<(PathBuf, u64, u128, String)>>> = OnceLock::new();
    let meta = fs::metadata(cli_bin).ok()?;
    if !meta.is_file() {
        return None;
    }
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some((ref p, l, m, ref digest)) = *guard {
            if p == cli_bin && l == len && m == mtime {
                return Some(digest.clone());
            }
        }
    }
    let digest = sha256_file(cli_bin).ok()?;
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((cli_bin.to_path_buf(), len, mtime, digest.clone()));
    }
    Some(digest)
}

fn current_tool_build_id() -> String {
    let cli_bin = resolve_cli_binary();
    let cli_sig = if cli_bin.is_file() {
        cached_cli_sha256(&cli_bin)
            .map(|h| h.chars().take(12).collect::<String>())
            .unwrap_or_else(|| "present".to_string())
    } else {
        "absent".to_string()
    };
    format!("mcp:{};cli:{}", worker_build_id(), cli_sig)
}

fn compute_lock_key(project_slug: &str, revision: &str, profile: &str, tool_build: &str) -> String {
    sha256_bytes(format!("{project_slug}|{revision}|{profile}|{tool_build}").as_bytes())
}

fn job_dir_for(dir: &Path, job_id: &str) -> PathBuf {
    dir.join("jobs").join(job_id)
}

fn job_meta_path(dir: &Path, job_id: &str) -> PathBuf {
    job_dir_for(dir, job_id).join("meta.json")
}

fn job_locks_dir(dir: &Path) -> PathBuf {
    dir.join("jobs").join("locks")
}

fn read_job_meta(dir: &Path, job_id: &str) -> Option<JobIsolationMeta> {
    let raw = fs::read_to_string(job_meta_path(dir, job_id)).ok()?;
    serde_json::from_str::<JobIsolationMeta>(&raw).ok()
}

fn is_job_status_terminal(status: &str) -> bool {
    matches!(
        status,
        "completed" | "failed" | "cancelled" | "blocked_stale" | "published"
    )
}

fn collect_active_job_locks(dir: &Path) -> Vec<JobLockRecord> {
    let locks_dir = job_locks_dir(dir);
    let Ok(entries) = fs::read_dir(&locks_dir) else {
        return Vec::new();
    };
    let mut active = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&p) else {
            let _ = fs::remove_file(&p);
            continue;
        };
        let Ok(lock) = serde_json::from_str::<JobLockRecord>(&raw) else {
            let _ = fs::remove_file(&p);
            continue;
        };
        let status_file = dir.join("jobs").join(format!("{}.json", lock.job_id));
        let status_terminal = fs::read_to_string(&status_file)
            .ok()
            .and_then(|s| serde_json::from_str::<RenderJobStatus>(&s).ok())
            .is_some_and(|st| is_job_status_terminal(&st.status));
        let meta_terminal = read_job_meta(dir, &lock.job_id)
            .is_some_and(|m| m.cancelled || is_job_status_terminal(&m.stage));
        if status_terminal || meta_terminal {
            let _ = fs::remove_file(&p);
        } else {
            active.push(lock);
        }
    }
    active
}

fn release_job_lock(dir: &Path, lock_key: &str, job_id: &str) {
    let lock_path = job_locks_dir(dir).join(format!("{lock_key}.json"));
    if let Ok(raw) = fs::read_to_string(&lock_path) {
        if let Ok(rec) = serde_json::from_str::<JobLockRecord>(&raw) {
            if rec.job_id == job_id {
                let _ = fs::remove_file(&lock_path);
            }
        }
    }
}

fn format_validation_issues(issues: &[ValidationIssue]) -> String {
    let parts: Vec<String> = issues
        .iter()
        .map(|issue| {
            let mut seg = format!("[{}:{}] {}", issue.severity, issue.field, issue.message);
            if let Some(ref sid) = issue.shot_id {
                seg.push_str(&format!(" (shot_id={sid})"));
            }
            if let Some(ref feat) = issue.feature {
                seg.push_str(&format!(" (feature={feat})"));
            }
            if let Some(ref rem) = issue.remediation {
                seg.push_str(&format!(" Remediation: {rem}"));
            }
            seg
        })
        .collect();
    parts.join("; ")
}

fn collect_media_files(dir: &Path, project_dir: &Path, out: &mut Vec<Value>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_media_files(&p, project_dir, out);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            let ext_l = ext.to_lowercase();
            if matches!(ext_l.as_str(), "png" | "wav" | "mp4" | "webm" | "html") {
                let rel = p
                    .strip_prefix(project_dir)
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                out.push(json!({
                    "relative_path": rel,
                    "public_url": public_url_for(&p),
                }));
            }
        }
    }
}

fn parse_json_payload(val: &Value, label: &str) -> anyhow::Result<Value> {
    match val {
        Value::String(s) => serde_json::from_str::<Value>(s)
            .map_err(|e| anyhow::anyhow!("Invalid JSON string in {label}: {e}")),
        Value::Object(_) | Value::Array(_) => Ok(val.clone()),
        _ => anyhow::bail!("{label} must be a JSON object or JSON string"),
    }
}

fn tool_definitions_with_v2(v2_enabled: bool) -> Value {
    let write_props = if v2_enabled {
        json!({
            "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" },
            "cut_json": { "description": "Nội dung cut.json (object hoặc JSON string)" },
            "scene_json": { "description": "Nội dung scene.json (object hoặc JSON string)" },
            "score_json": { "description": "Nội dung score.json (object hoặc JSON string)" },
            "film_json": { "description": "Nội dung film.json v2 tự chứa (không dùng chung với cut_json/scene_json/score_json)" },
            "expected_revision": { "type": "string", "description": "Kiểm tra CAS revision hiện tại trước khi ghi đè (truyền \"\" cho revision đầu tiên)" }
        })
    } else {
        json!({
            "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" },
            "cut_json": { "description": "Nội dung cut.json (object hoặc JSON string)" },
            "scene_json": { "description": "Nội dung scene.json (object hoặc JSON string)" },
            "score_json": { "description": "Nội dung score.json (object hoặc JSON string)" }
        })
    };

    let read_props = if v2_enabled {
        json!({
            "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" },
            "revision": { "type": "string", "description": "Tùy chọn: đọc snapshot film.json của một revision bất biến cụ thể dưới revisions/<rev>/" }
        })
    } else {
        json!({
            "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" }
        })
    };

    let validate_props = if v2_enabled {
        json!({
            "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" },
            "revision": { "type": "string", "description": "Tùy chọn: kiểm tra film.json khớp với revision mong muốn" }
        })
    } else {
        json!({
            "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" }
        })
    };

    let render_frame_props = if v2_enabled {
        json!({
            "project_dir": { "type": "string" },
            "shot_id": { "type": "string" },
            "frame": { "type": "integer", "minimum": 0 },
            "width": { "type": "integer", "minimum": 64 },
            "revision": { "type": "string" },
            "profile": { "type": "string", "enum": ["fast", "pt"] },
            "seed": { "type": "integer", "minimum": 0 }
        })
    } else {
        json!({
            "project_dir": { "type": "string" },
            "shot_id": { "type": "string" },
            "frame": { "type": "integer", "minimum": 0 },
            "width": { "type": "integer", "minimum": 64 }
        })
    };

    let render_shot_props = if v2_enabled {
        json!({
            "project_dir": { "type": "string" },
            "shot_id": { "type": "string" },
            "width": { "type": "integer", "minimum": 64 },
            "max_frames": { "type": "integer", "minimum": 1 },
            "revision": { "type": "string" },
            "profile": { "type": "string", "enum": ["fast", "pt"] },
            "seed": { "type": "integer", "minimum": 0 }
        })
    } else {
        json!({
            "project_dir": { "type": "string" },
            "shot_id": { "type": "string" },
            "width": { "type": "integer", "minimum": 64 },
            "max_frames": { "type": "integer", "minimum": 1 }
        })
    };

    let start_job_props = if v2_enabled {
        json!({
            "project_dir": { "type": "string" },
            "width": { "type": "integer", "minimum": 64 },
            "revision": { "type": "string" },
            "profile": { "type": "string", "enum": ["fast", "pt"] },
            "seed": { "type": "integer", "minimum": 0 }
        })
    } else {
        json!({
            "project_dir": { "type": "string" },
            "width": { "type": "integer", "minimum": 64 }
        })
    };

    let mut tools = vec![
        json!({
            "name": "list_style_taxonomy",
            "description": "Liệt kê bảng phân loại toàn bộ 635 hiệu ứng video 3D (630 phong cách cpp-3d-styles + 5 preset DAU) theo 15 họ Family, Mood, Ánh sáng, Camera, Chuyển động và Tỷ lệ.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }),
        json!({
            "name": "search_style_presets",
            "description": "Tìm kiếm và lọc trong 635 hiệu ứng video 3D theo từ khóa (hoặc số #1..#630), họ Family, tâm trạng Mood, ánh sáng Light, camera hoặc chuyển động Movement.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Từ khóa mô tả, số #1..#630 hoặc ID phong cách" },
                    "family": { "type": "string", "description": "Họ phong cách (Optics, Cinematography, Architecture, Graphics, Painting, ...)" },
                    "mood": { "type": "string", "description": "Tâm trạng (Playful, Dreamlike, Tense, Elegant, Awe, Kinetic, ...)" },
                    "light": { "type": "string", "description": "Ánh sáng (Night, Sunset, Studio, Daylight, Chiaroscuro, Underwater, ...)" },
                    "camera": { "type": "string", "description": "Chuyển động camera (Track, PushIn, Orbit, DollyZoom, Static)" },
                    "movement": { "type": "string", "description": "Kiểu chuyển động (Reveal, Release, Flow, Turn, Growth, ...)" },
                    "scale": { "type": "string", "description": "Tỷ lệ không gian (Intimate, Room, Macro, Street, Landscape, Monumental, ...)" },
                    "classic_only": { "type": "boolean", "description": "Chỉ lọc 100 phong cách Classic tiêu biểu" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 30 }
                }
            }
        }),
        json!({
            "name": "get_style_recipe",
            "description": "Lấy công thức đầy đủ của 1 hiệu ứng theo số (vd: '503', '#503'), mã upstream ('126c'), tên ('Wet streets at night') hoặc preset ID ('danang-golden-hour'), kèm FilmGrade, gợi ý Rhai 80/20 và mẫu Prompt đạo diễn.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "key": { "type": "string", "description": "Số thứ tự (1..630), mã ID hoặc tên phong cách" }
                },
                "required": ["key"]
            }
        }),
        json!({
            "name": "scaffold_short_film",
            "description": "Khởi tạo nhanh bộ dự án phim ngắn 3D (cut.json + scene.json nhiều cảnh + score.json 48kHz + script Rhai 80/20) dựa trên bất kỳ phong cách nào trong 635 hiệu ứng để AI đạo diễn tiếp hoặc render ngay.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string", "description": "Tên thư mục dự án (vd: 'night-ferry') hoặc đường dẫn cục bộ" },
                    "style_key": { "type": "string", "description": "Số hiệu ứng (#1..#630), mã ID hoặc tên phong cách (mặc định: 503)" },
                    "title": { "type": "string", "description": "Tiêu đề bộ phim ngắn" },
                    "shots": { "type": "integer", "minimum": 1, "maximum": 12, "description": "Số cú máy/phân cảnh (mặc định 3)" },
                    "fps": { "type": "integer", "minimum": 12, "maximum": 60, "description": "Khung hình/giây (mặc định 24)" }
                },
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "read_project_files",
            "description": "Đọc nội dung cut.json, scene.json, score.json và danh sách các ảnh/WAV/MP4 đã render của dự án trên máy chủ hoặc cục bộ.",
            "inputSchema": {
                "type": "object",
                "properties": read_props,
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "write_project_files",
            "description": "Ghi hoặc cập nhật cut.json, scene.json, score.json từ xa qua MCP (chấp nhận JSON object hoặc JSON string) và tự động chạy validate_project kiểm định ngay.",
            "inputSchema": {
                "type": "object",
                "properties": write_props,
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "validate_project",
            "description": "Kiểm tra hợp lệ 3 tệp JSON (cut.json, scene.json, score.json) và biên dịch thử biểu thức Rhai 80/20.",
            "inputSchema": {
                "type": "object",
                "properties": validate_props,
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "render_frame",
            "description": "Render nhanh 1 khung hình PNG (mặc định width 640) kèm hậu kỳ quang học Night Shift; trả kèm public_url tải ảnh qua HTTPS khi chạy trên VPS.",
            "inputSchema": {
                "type": "object",
                "properties": render_frame_props,
                "required": ["project_dir", "shot_id"]
            }
        }),
        json!({
            "name": "render_shot_preview",
            "description": "Render chuỗi frame PNG + âm thanh 48kHz stereo WAV (và preview.mp4 nếu có ffmpeg) cho 1 shot; trả kèm URL tải qua HTTPS khi chạy trên VPS.",
            "inputSchema": {
                "type": "object",
                "properties": render_shot_props,
                "required": ["project_dir", "shot_id"]
            }
        }),
        json!({
            "name": "render_final",
            "description": "Render đồng bộ phim ngắn với âm thanh và MP4 nếu có FFmpeg. Với phim dài, dùng start_render_job và get_render_job_status. Ưu tiên mp4_url để xem trên điện thoại.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string" },
                    "width": { "type": "integer", "minimum": 64 }
                },
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "export_web_cinema",
            "description": "Xuất cinema-player.html và player_url. Trả thêm mp4_url khi đã có phim phù hợp với dữ liệu dự án. Ưu tiên mp4_url cho điện thoại. HTML chỉ bật WebGL khi chọn 3D, dùng được ngoại tuyến. Để tạo MP4 trên máy chủ, dùng start_render_job.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string", "description": "Tên thư mục hoặc đường dẫn dự án Cine3D" }
                },
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "start_render_job",
            "description": "Khởi chạy render nền trên máy chủ. Trả job_id để theo dõi bằng get_render_job_status và lấy mp4_url khi hoàn tất.",
            "inputSchema": {
                "type": "object",
                "properties": start_job_props,
                "required": ["project_dir"]
            }
        }),
        json!({
            "name": "get_render_job_status",
            "description": "Kiểm tra trạng thái và tiến độ % của job render MP4 chạy nền đã khởi tạo bằng start_render_job.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string" },
                    "job_id": { "type": "string" }
                },
                "required": ["project_dir", "job_id"]
            }
        }),
    ];

    if v2_enabled {
        tools.push(json!({
            "name": "get_engine_capabilities",
            "description": "Kiểm tra phiên bản MCP + CLI cine3d, trạng thái & mã băm SHA-256 của các binary (ffmpeg, ffprobe, sculta, jolteon), cùng các backend/profile/tính năng được hỗ trợ.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }));
        tools.push(json!({
            "name": "cancel_render_job",
            "description": "Hủy an toàn job render đang chạy nền (dừng tiến trình con và staging trước khi công bố), giữ nguyên final.mp4 đã xuất bản trước đó và hỗ trợ gọi lặp lại an toàn.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string" },
                    "job_id": { "type": "string" }
                },
                "required": ["project_dir", "job_id"]
            }
        }));
    }

    json!({ "tools": tools })
}

fn check_engine_capabilities() -> Value {
    let mcp_version = env!("CARGO_PKG_VERSION").to_string();
    let engine_caps = probe_capabilities();
    let cli_bin = resolve_cli_binary();
    let cli_path_str = cli_bin.is_file().then(|| cli_bin.display().to_string());
    let cli_sha256 = cached_cli_sha256(&cli_bin);

    let mut warnings = Vec::new();
    let mut cli_available = false;
    let mut cli_version: Option<String> = None;
    let mut cli_caps_opt: Option<CapabilitiesReport> = None;

    if let Ok(out) = Command::new(&cli_bin)
        .arg("capabilities")
        .stdin(Stdio::null())
        .output()
    {
        if out.status.success() {
            if let Ok(parsed) = serde_json::from_slice::<CapabilitiesReport>(&out.stdout) {
                cli_available = true;
                cli_version = Some(parsed.engine_version.clone());
                cli_caps_opt = Some(parsed);
            } else {
                warnings.push(format!(
                    "CLI '{}' capabilities returned invalid JSON",
                    cli_bin.display()
                ));
            }
        } else {
            warnings.push(format!(
                "CLI '{}' exited with {} on capabilities check",
                cli_bin.display(),
                out.status
            ));
        }
    } else {
        warnings.push(format!(
            "CLI binary '{}' not found or not executable; relying on embedded cine3d-engine capabilities",
            cli_bin.display()
        ));
    }

    let versions_aligned = match cli_version.as_deref() {
        Some(v) => v == mcp_version,
        None => true,
    };
    if !versions_aligned {
        warnings.push(format!(
            "Version mismatch between cine3d-mcp ({}) and cine3d CLI ({:?})",
            mcp_version, cli_version
        ));
    }

    let effective_caps = cli_caps_opt.as_ref().unwrap_or(&engine_caps);
    for (tool_name, status) in &effective_caps.tools {
        if !status.available {
            warnings.push(format!("External tool '{}' is not available on PATH", tool_name));
        }
    }

    let mut features = vec![
        "sdf",
        "jolteon_cpu",
        "sculta_eval",
        "pose_sampler",
        "film_v2",
        "job_isolation",
        "atomic_publish",
        "cancel_render_job",
    ];
    if cli_available && versions_aligned {
        features.push("cli_capabilities_verified");
    }

    json!({
        "ok": true,
        "mcp_version": mcp_version,
        "cli_version": cli_version,
        "cli_available": cli_available,
        "cli_path": cli_path_str,
        "cli_sha256": cli_sha256,
        "versions_aligned": versions_aligned,
        "cli_verified": cli_available && versions_aligned,
        "engine_version": effective_caps.engine_version,
        "schema_version": effective_caps.schema_version,
        "supported_schema_versions": effective_caps.supported_schema_versions,
        "backends": effective_caps.backends,
        "profiles": effective_caps.profiles,
        "tools": effective_caps.tools,
        "features": features,
        "warnings": warnings,
    })
}

fn check_expected_revision(
    dir: &Path,
    expected_revision: Option<&str>,
) -> anyhow::Result<Option<ActiveRevisionState>> {
    let active = read_active_revision_state(dir);
    if let Some(expected) = expected_revision {
        let exp_trimmed = expected.trim();
        match active.as_ref() {
            Some(cur) => {
                if cur.revision != exp_trimmed {
                    anyhow::bail!(
                        "Revision conflict: expected_revision '{}' does not match current active revision '{}'",
                        exp_trimmed,
                        cur.revision
                    );
                }
            }
            None => {
                if !exp_trimmed.is_empty() {
                    anyhow::bail!(
                        "Revision conflict: expected_revision '{}' specified, but project has no active revision",
                        exp_trimmed
                    );
                }
            }
        }
    }
    Ok(active)
}

fn write_project_files_v2_film(
    dir: &Path,
    film_val: &Value,
    expected_revision: Option<&str>,
) -> anyhow::Result<Value> {
    let parsed_json = parse_json_payload(film_val, "film_json")?;
    let mut film: FilmSpecV2 = serde_json::from_value(parsed_json)
        .map_err(|e| anyhow::anyhow!("Invalid film_json structure: {e}"))?;

    let prev_state = check_expected_revision(dir, expected_revision)?;

    let raw_rev = film
        .revision
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let rev = match raw_rev {
        Some(r) => sanitize_revision(&r)?,
        None => {
            let bytes = serde_json::to_vec(&film)?;
            let short_hash: String = sha256_bytes(&bytes).chars().take(12).collect();
            let generated = format!("rev-{}-{short_hash}", now_unix_secs());
            film.revision = Some(generated.clone());
            generated
        }
    };

    let formatted = serde_json::to_string_pretty(&film)? + "\n";
    let rev_dir = dir.join("revisions").join(&rev);
    let rev_film_path = rev_dir.join("film.json");
    if rev_film_path.is_file() {
        let existing = fs::read_to_string(&rev_film_path)?;
        if existing != formatted {
            anyhow::bail!(
                "Revision conflict: immutable revision '{}' already exists under revisions/{}/film.json with different content",
                rev,
                rev
            );
        }
    } else {
        fs::create_dir_all(&rev_dir)?;
        atomic_write_bytes(&rev_film_path, formatted.as_bytes())?;
    }

    let active_film_path = dir.join("film.json");
    atomic_write_bytes(&active_film_path, formatted.as_bytes())?;

    let next_seq = prev_state.map(|s| s.revision_seq + 1).unwrap_or(1);
    let active_state = ActiveRevisionState {
        revision: rev.clone(),
        revision_seq: next_seq,
        updated_at_unix: now_unix_secs(),
    };
    atomic_write_json(&active_revision_file(dir), &active_state)?;

    let validation = validate_project_any(dir);
    let mut standalone_url = None;
    if validation.ok {
        if let Ok(web_rep) = export_web_cinema(dir, None) {
            standalone_url = public_url_for(Path::new(&web_rep.output_html));
        }
    }

    Ok(json!({
        "ok": validation.ok,
        "project_dir": dir.display().to_string(),
        "written_files": ["film.json", format!("revisions/{rev}/film.json")],
        "validation": validation,
        "player_url": web_player_url_for(dir),
        "standalone_html_url": standalone_url,
        "schema_version": 2,
        "revision": rev,
        "revision_seq": next_seq,
    }))
}

fn prepare_v2_render_job(
    dir: &Path,
    width_opt: Option<u32>,
    options: &RenderOptions,
    max_concurrent: usize,
) -> anyhow::Result<(
    String,
    PathBuf,
    ValidationReport,
    ResolvedProject,
    JobIsolationMeta,
    PathBuf,
)> {
    let validation = validate_project_any(dir);
    if !validation.ok {
        anyhow::bail!(
            "Project validation failed: {}",
            format_validation_issues(&validation.issues)
        );
    }

    let resolved = load_resolved_project(dir)?;
    let active_state = read_active_revision_state(dir);
    let active_rev_str = active_state
        .as_ref()
        .map(|s| s.revision.clone())
        .or_else(|| resolved.revision.clone())
        .unwrap_or_else(|| "v1".to_string());
    let active_seq = active_state.as_ref().map(|s| s.revision_seq).unwrap_or(1);

    if let Some(ref expected_rev) = options.revision {
        let matched = resolved.revision.as_deref() == Some(expected_rev.as_str())
            || active_rev_str == *expected_rev;
        if !matched {
            anyhow::bail!(
                "Revision mismatch: requested '{}', active project revision is '{}'",
                expected_rev,
                active_rev_str
            );
        }
    }

    let effective_profile = options
        .profile
        .or_else(|| resolved.render_defaults.as_ref().and_then(|d| d.profile))
        .unwrap_or(RenderProfile::Fast);
    let effective_profile_str = profile_label(effective_profile).to_string();
    let effective_seed = options
        .seed
        .or_else(|| resolved.render_defaults.as_ref().and_then(|d| d.seed))
        .unwrap_or(0);
    let project_slug = project_slug_for(dir);
    let tool_build = current_tool_build_id();
    let lock_key = compute_lock_key(
        &project_slug,
        &active_rev_str,
        &effective_profile_str,
        &tool_build,
    );

    let _guard = acquire_orchestrator_lock(dir)?;
    let active_locks = collect_active_job_locks(dir);
    if let Some(dup) = active_locks.iter().find(|l| l.lock_key == lock_key) {
        anyhow::bail!(
            "Duplicate concurrent render job '{}' already active for lock_key '{}' (project='{}', revision='{}', profile='{}')",
            dup.job_id,
            lock_key,
            project_slug,
            active_rev_str,
            effective_profile_str
        );
    }
    if active_locks.len() >= max_concurrent {
        let active_ids: Vec<&str> = active_locks.iter().map(|l| l.job_id.as_str()).collect();
        anyhow::bail!(
            "Concurrency limit ({}) reached for project '{}': active jobs [{}]",
            max_concurrent,
            project_slug,
            active_ids.join(", ")
        );
    }

    let now = now_unix_secs();
    let job_id = next_job_id(now);
    let job_dir = job_dir_for(dir, &job_id);
    fs::create_dir_all(&job_dir)?;
    let staging_mp4 = job_dir.join("staging.mp4");
    let job_file = dir.join("jobs").join(format!("{job_id}.json"));
    let w_val = width_opt.unwrap_or(resolved.cut.size[0]);

    let initial_status = RenderJobStatus {
        job_id: job_id.clone(),
        status: "queued".to_string(),
        frames_done: 0,
        total_frames: validation.total_frames,
        percent: 0.0,
        width: w_val,
        height: resolved.cut.size[1],
        audio_wav: None,
        final_mp4: None,
        ffprobe_ok: false,
        error: None,
        started_at_unix: now,
        updated_at_unix: now,
    };
    write_job_status_atomic(&job_file, &initial_status)?;

    let meta = JobIsolationMeta {
        job_id: job_id.clone(),
        project_slug: project_slug.clone(),
        revision: active_rev_str.clone(),
        revision_seq: active_seq,
        profile: effective_profile_str.clone(),
        seed: effective_seed,
        tool_build: tool_build.clone(),
        lock_key: lock_key.clone(),
        pid: None,
        stage: "queued".to_string(),
        cancelled: false,
        completed_segments: Vec::new(),
        verified_frames: 0,
        staging_mp4: staging_mp4.display().to_string(),
        created_at_unix: now,
        updated_at_unix: now,
        error: None,
    };
    atomic_write_json(&job_meta_path(dir, &job_id), &meta)?;

    let locks_dir = job_locks_dir(dir);
    fs::create_dir_all(&locks_dir)?;
    let lock_record = JobLockRecord {
        lock_key: lock_key.clone(),
        job_id: job_id.clone(),
        project_slug,
        revision: active_rev_str,
        revision_seq: active_seq,
        profile: effective_profile_str,
        tool_build,
        acquired_at_unix: now,
    };
    atomic_write_json(&locks_dir.join(format!("{lock_key}.json")), &lock_record)?;

    Ok((job_id, job_file, validation, resolved, meta, staging_mp4))
}

#[cfg(test)]
fn record_job_checkpoint(
    dir: &Path,
    job_id: &str,
    segment_id: &str,
    verified_frames: u32,
) -> anyhow::Result<()> {
    let _guard = acquire_orchestrator_lock(dir)?;
    let meta_path = job_meta_path(dir, job_id);
    let raw = fs::read_to_string(&meta_path)
        .map_err(|e| anyhow::anyhow!("Missing job metadata for '{}': {e}", job_id))?;
    let mut meta: JobIsolationMeta = serde_json::from_str(&raw)?;
    if meta.cancelled {
        anyhow::bail!("Cannot checkpoint cancelled job '{}'", job_id);
    }
    if !meta.completed_segments.iter().any(|s| s == segment_id) {
        meta.completed_segments.push(segment_id.to_string());
    }
    meta.verified_frames = meta.verified_frames.max(verified_frames);
    meta.stage = "staging".to_string();
    meta.updated_at_unix = now_unix_secs();
    atomic_write_json(&meta_path, &meta)?;
    Ok(())
}

fn mark_job_blocked_or_failed(
    dir: &Path,
    job_id: &str,
    stage: &str,
    err_msg: &str,
    lock_key: &str,
) {
    let now = now_unix_secs();
    let meta_path = job_meta_path(dir, job_id);
    if let Ok(raw) = fs::read_to_string(&meta_path) {
        if let Ok(mut meta) = serde_json::from_str::<JobIsolationMeta>(&raw) {
            meta.stage = stage.to_string();
            meta.error = Some(err_msg.to_string());
            meta.updated_at_unix = now;
            let _ = atomic_write_json(&meta_path, &meta);
        }
    }
    let job_file = dir.join("jobs").join(format!("{job_id}.json"));
    if let Ok(raw) = fs::read_to_string(&job_file) {
        if let Ok(mut st) = serde_json::from_str::<RenderJobStatus>(&raw) {
            if st.status != "cancelled" {
                st.status = "failed".to_string();
            }
            st.error = Some(err_msg.to_string());
            st.updated_at_unix = now;
            let _ = write_job_status_atomic(&job_file, &st);
        }
    }
    release_job_lock(dir, lock_key, job_id);
}

#[cfg(test)]
fn publish_job_staging_atomic(dir: &Path, job_id: &str) -> anyhow::Result<PathBuf> {
    let job_id = sanitize_job_id(job_id)?;
    let _guard = acquire_orchestrator_lock(dir)?;

    let meta_path = job_meta_path(dir, &job_id);
    let raw_meta = fs::read_to_string(&meta_path)
        .map_err(|e| anyhow::anyhow!("Render job '{}' isolation metadata missing: {e}", job_id))?;
    let mut meta: JobIsolationMeta = serde_json::from_str(&raw_meta)?;

    let job_file = dir.join("jobs").join(format!("{job_id}.json"));
    let raw_status = fs::read_to_string(&job_file)
        .map_err(|e| anyhow::anyhow!("Render job '{}' status missing: {e}", job_id))?;
    let mut status: RenderJobStatus = serde_json::from_str(&raw_status)?;

    // 1. Pre-publish cancellation guard
    if meta.cancelled || status.status == "cancelled" {
        let _ = fs::remove_file(&meta.staging_mp4);
        release_job_lock(dir, &meta.lock_key, &job_id);
        anyhow::bail!("Publish aborted: render job '{}' was cancelled", job_id);
    }

    // 2. Re-verify lock ownership
    let lock_path = job_locks_dir(dir).join(format!("{}.json", meta.lock_key));
    let lock_owned = fs::read_to_string(&lock_path)
        .ok()
        .and_then(|s| serde_json::from_str::<JobLockRecord>(&s).ok())
        .is_some_and(|rec| rec.job_id == job_id);
    if !lock_owned {
        let msg = format!(
            "Publish aborted: job '{}' no longer owns lock '{}'",
            job_id, meta.lock_key
        );
        let _ = fs::remove_file(&meta.staging_mp4);
        mark_job_blocked_or_failed(dir, &job_id, "failed", &msg, &meta.lock_key);
        anyhow::bail!(msg);
    }

    // 3. Stale revision guard against current active project revision
    if let Some(active) = read_active_revision_state(dir) {
        if active.revision != meta.revision || active.revision_seq > meta.revision_seq {
            let msg = format!(
                "Stale revision publish blocked: job '{}' rendered revision '{}' (seq {}), but active project revision is '{}' (seq {})",
                job_id, meta.revision, meta.revision_seq, active.revision, active.revision_seq
            );
            let _ = fs::remove_file(&meta.staging_mp4);
            mark_job_blocked_or_failed(dir, &job_id, "blocked_stale", &msg, &meta.lock_key);
            anyhow::bail!(msg);
        }
    }

    // 4. Out-of-order completion guard against already published revision
    if let Some(published) = read_published_revision_state(dir) {
        if published.revision_seq > meta.revision_seq
            || (published.revision_seq == meta.revision_seq && published.revision != meta.revision)
        {
            let msg = format!(
                "Out-of-order publish blocked: job '{}' revision '{}' (seq {}) cannot overwrite newer published revision '{}' (seq {})",
                job_id,
                meta.revision,
                meta.revision_seq,
                published.revision,
                published.revision_seq
            );
            let _ = fs::remove_file(&meta.staging_mp4);
            mark_job_blocked_or_failed(dir, &job_id, "blocked_stale", &msg, &meta.lock_key);
            anyhow::bail!(msg);
        }
    }

    // 5. Verify staged MP4 exists and is non-empty
    let staging_path = PathBuf::from(&meta.staging_mp4);
    let staging_len = fs::metadata(&staging_path)
        .map_err(|e| anyhow::anyhow!("Staging MP4 missing for job '{}': {e}", job_id))?
        .len();
    if staging_len == 0 {
        anyhow::bail!("Staging MP4 for job '{}' is empty", job_id);
    }

    // 6. Atomic publish on same filesystem (<project>/jobs/<job_id>/staging.mp4 -> <project>/cinema/final.mp4)
    let cinema_dir = dir.join("cinema");
    fs::create_dir_all(&cinema_dir)?;
    let final_mp4 = cinema_dir.join("final.mp4");
    fs::rename(&staging_path, &final_mp4)?;

    let now = now_unix_secs();
    let pub_state = PublishedRevisionState {
        revision: meta.revision.clone(),
        revision_seq: meta.revision_seq,
        job_id: job_id.clone(),
        published_at_unix: now,
    };
    atomic_write_json(&published_revision_file(dir), &pub_state)?;

    meta.stage = "published".to_string();
    meta.updated_at_unix = now;
    atomic_write_json(&meta_path, &meta)?;

    status.status = "completed".to_string();
    status.percent = 100.0;
    status.final_mp4 = Some(final_mp4.display().to_string());
    status.updated_at_unix = now;
    write_job_status_atomic(&job_file, &status)?;

    release_job_lock(dir, &meta.lock_key, &job_id);
    Ok(final_mp4)
}

fn cancel_render_job_impl(dir: &Path, job_id_raw: &str) -> anyhow::Result<Value> {
    let job_id = sanitize_job_id(job_id_raw)?;
    let _guard = acquire_orchestrator_lock(dir)?;

    let job_file = dir.join("jobs").join(format!("{job_id}.json"));
    let raw_status = fs::read_to_string(&job_file)
        .map_err(|e| anyhow::anyhow!("Render job '{}' not found: {e}", job_id))?;
    let mut status: RenderJobStatus = serde_json::from_str(&raw_status)?;

    let meta_path = job_meta_path(dir, &job_id);
    let mut meta_opt = fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str::<JobIsolationMeta>(&s).ok());

    let final_mp4_preserved = dir.join("cinema").join("final.mp4").is_file();

    if status.status == "cancelled"
        || meta_opt.as_ref().is_some_and(|m| m.cancelled)
    {
        if let Some(ref m) = meta_opt {
            release_job_lock(dir, &m.lock_key, &job_id);
        }
        return Ok(json!({
            "ok": true,
            "job_id": job_id,
            "status": "cancelled",
            "cancelled": true,
            "already_cancelled": true,
            "process_killed": false,
            "final_mp4_preserved": final_mp4_preserved,
            "worker_build": worker_build_id(),
            "stage": "cancelled",
            "warnings": Vec::<String>::new(),
        }));
    }

    if status.status == "completed" {
        if let Some(ref m) = meta_opt {
            release_job_lock(dir, &m.lock_key, &job_id);
        }
        return Ok(json!({
            "ok": true,
            "job_id": job_id,
            "status": "completed",
            "cancelled": false,
            "already_cancelled": false,
            "process_killed": false,
            "final_mp4_preserved": final_mp4_preserved,
            "worker_build": worker_build_id(),
            "stage": meta_opt.as_ref().map(|m| m.stage.as_str()).unwrap_or("completed"),
            "warnings": ["Job already completed; published output preserved"],
        }));
    }

    let mut process_killed = false;
    if let Ok(mut children) = active_children().lock() {
        if let Some(mut child) = children.remove(&job_id) {
            if child.kill().is_ok() {
                process_killed = true;
            }
            let _ = child.wait();
        }
    }

    let now = now_unix_secs();
    status.status = "cancelled".to_string();
    status.error = Some("Cancelled by cancel_render_job".to_string());
    status.updated_at_unix = now;
    write_job_status_atomic(&job_file, &status)?;

    if let Some(ref mut meta) = meta_opt {
        meta.cancelled = true;
        meta.stage = "cancelled".to_string();
        meta.error = Some("Cancelled by cancel_render_job".to_string());
        meta.updated_at_unix = now;
        let _ = fs::remove_file(&meta.staging_mp4);
        atomic_write_json(&meta_path, meta)?;
        release_job_lock(dir, &meta.lock_key, &job_id);
    }

    Ok(json!({
        "ok": true,
        "job_id": job_id,
        "status": "cancelled",
        "cancelled": true,
        "already_cancelled": false,
        "process_killed": process_killed,
        "final_mp4_preserved": final_mp4_preserved,
        "worker_build": worker_build_id(),
        "stage": "cancelled",
        "warnings": Vec::<String>::new(),
    }))
}

fn spawn_job_process_and_supervisor(
    dir: &Path,
    job_id: &str,
    job_file: &Path,
    meta: &mut JobIsolationMeta,
    width_opt: Option<u32>,
    options: &RenderOptions,
) -> anyhow::Result<()> {
    let cli_bin = resolve_cli_binary();
    let mut cmd = build_render_job_cli_command(&cli_bin, dir, width_opt, job_file, options);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!(
                "Failed to spawn background render CLI '{}': {e}",
                cli_bin.display()
            );
            mark_job_blocked_or_failed(dir, job_id, "failed", &msg, &meta.lock_key);
            anyhow::bail!(msg);
        }
    };

    let pid = child.id();
    meta.pid = Some(pid);
    meta.stage = "running".to_string();
    meta.updated_at_unix = now_unix_secs();
    atomic_write_json(&job_meta_path(dir, job_id), meta)?;

    if let Ok(mut children) = active_children().lock() {
        children.insert(job_id.to_string(), child);
    }

    let dir_bg = dir.to_path_buf();
    let job_id_bg = job_id.to_string();
    let lock_key_bg = meta.lock_key.clone();
    std::thread::spawn(move || {
        loop {
            let done_status = {
                let Ok(mut guard) = active_children().lock() else {
                    break;
                };
                match guard.get_mut(&job_id_bg) {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => {
                            guard.remove(&job_id_bg);
                            Some(Ok(status))
                        }
                        Ok(None) => None,
                        Err(e) => {
                            guard.remove(&job_id_bg);
                            Some(Err(e))
                        }
                    },
                    None => break,
                }
            };
            if let Some(exit_res) = done_status {
                if let Ok(_lock) = acquire_orchestrator_lock(&dir_bg) {
                    let meta_p = job_meta_path(&dir_bg, &job_id_bg);
                    if let Ok(raw) = fs::read_to_string(&meta_p) {
                        if let Ok(mut m) = serde_json::from_str::<JobIsolationMeta>(&raw) {
                            if !m.cancelled {
                                match exit_res {
                                    Ok(st) if st.success() => {
                                        m.stage = "completed".to_string();
                                    }
                                    Ok(st) => {
                                        m.stage = "failed".to_string();
                                        m.error = Some(format!("CLI exited with {st}"));
                                    }
                                    Err(e) => {
                                        m.stage = "failed".to_string();
                                        m.error = Some(format!("CLI wait error: {e}"));
                                    }
                                }
                                m.updated_at_unix = now_unix_secs();
                                let _ = atomic_write_json(&meta_p, &m);
                            }
                        }
                    }
                    release_job_lock(&dir_bg, &lock_key_bg, &job_id_bg);
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });

    Ok(())
}

fn call_tool_with_v2(name: &str, args: &Value, v2_env: bool) -> anyhow::Result<Value> {
    let opt_str = |k: &str| args.get(k).and_then(|v| v.as_str()).map(|s| s.to_string());
    match name {
        "list_style_taxonomy" => {
            let tax = list_style_taxonomy();
            Ok(serde_json::to_value(tax)?)
        }
        "search_style_presets" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(8) as usize;
            let filter = StyleFilter {
                query: opt_str("query"),
                family: opt_str("family"),
                mood: opt_str("mood"),
                light: opt_str("light"),
                camera: opt_str("camera"),
                movement: opt_str("movement"),
                scale: opt_str("scale"),
                collection: opt_str("collection"),
                classic_only: args.get("classic_only").and_then(|v| v.as_bool()).unwrap_or(false),
                limit,
            };
            let presets = search_style_presets_filtered(&filter);
            Ok(serde_json::to_value(presets)?)
        }
        "get_style_recipe" => {
            let key = args
                .get("key")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing key"))?;
            let recipe = get_style_recipe(key)
                .ok_or_else(|| anyhow::anyhow!("Style recipe not found for '{}'", key))?;
            Ok(serde_json::to_value(recipe)?)
        }
        "scaffold_short_film" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let style_key = args
                .get("style_key")
                .and_then(|v| v.as_str())
                .unwrap_or("503");
            let title = args.get("title").and_then(|v| v.as_str());
            let shots = args.get("shots").and_then(|v| v.as_u64()).unwrap_or(3) as u32;
            let fps = args.get("fps").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let rep = scaffold_short_film(&dir, style_key, title, shots, fps)?;
            let mut val = serde_json::to_value(&rep)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("player_url".into(), json!(web_player_url_for(&dir)));
                obj.insert(
                    "standalone_html_url".into(),
                    json!(public_url_for(&dir.join("cinema-player.html"))),
                );
            }
            Ok(val)
        }
        "read_project_files" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            let read_opt = |path: PathBuf| -> Value {
                match fs::read_to_string(path) {
                    Ok(s) => serde_json::from_str(&s).unwrap_or(Value::String(s)),
                    Err(_) => Value::Null,
                }
            };
            let mut media = Vec::new();
            let html_p = dir.join("cinema-player.html");
            if html_p.is_file() {
                media.push(json!({
                    "relative_path": "cinema-player.html",
                    "public_url": public_url_for(&html_p),
                }));
            }
            collect_media_files(&dir.join("cinema"), &dir, &mut media);
            collect_media_files(&dir.join("work"), &dir, &mut media);
            collect_media_files(&dir.join("final"), &dir, &mut media);

            let mut out = json!({
                "project_dir": dir.display().to_string(),
                "player_url": web_player_url_for(&dir),
                "mp4_url": current_mp4_url(&dir),
                "cut_json": read_opt(dir.join("cut.json")),
                "scene_json": read_opt(dir.join("scene.json")),
                "score_json": read_opt(dir.join("score.json")),
                "media_files": media,
            });
            if v2_active {
                let req_rev = args.get("revision").and_then(|v| v.as_str());
                let film_path = if let Some(r) = req_rev {
                    let rev = sanitize_revision(r)?;
                    let p = dir.join("revisions").join(&rev).join("film.json");
                    if !p.is_file() {
                        anyhow::bail!("Revision '{}' not found in revisions/{}/film.json", rev, rev);
                    }
                    p
                } else {
                    dir.join("film.json")
                };
                let film_val = read_opt(film_path);
                let is_v2_proj = !film_val.is_null() || dir.join("film.json").is_file();
                let active_rev = req_rev
                    .map(|s| s.trim().to_string())
                    .or_else(|| read_active_revision_state(&dir).map(|s| s.revision));
                if let Some(obj) = out.as_object_mut() {
                    obj.insert("film_json".into(), film_val);
                    obj.insert("schema_version".into(), json!(if is_v2_proj { 2 } else { 1 }));
                    obj.insert("revision".into(), json!(active_rev));
                }
            }
            Ok(out)
        }
        "write_project_files" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            let has_film = args.get("film_json").is_some_and(|v| !v.is_null());
            let has_expected_rev = args
                .get("expected_revision")
                .is_some_and(|v| !v.is_null());
            let has_v1_part = ["cut_json", "scene_json", "score_json"]
                .iter()
                .any(|k| args.get(*k).is_some_and(|v| !v.is_null()));

            if !v2_active && (has_film || has_expected_rev) {
                anyhow::bail!(
                    "film_json and expected_revision require v2 mode (set CINE3D_ENABLE_V2=1 or create .cine3d-v2 in project_dir)"
                );
            }
            if has_film && has_v1_part {
                anyhow::bail!(
                    "Cannot combine film_json with cut_json, scene_json, or score_json in the same write_project_files request"
                );
            }

            let expected_rev = match args.get("expected_revision") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => Some(s.as_str()),
                Some(_) => anyhow::bail!("expected_revision must be a string"),
            };

            fs::create_dir_all(&dir)?;
            if has_film {
                let film_val = args
                    .get("film_json")
                    .ok_or_else(|| anyhow::anyhow!("Missing film_json"))?;
                return write_project_files_v2_film(&dir, film_val, expected_rev);
            }

            if v2_active {
                check_expected_revision(&dir, expected_rev)?;
            }

            let mut written = Vec::new();
            for (arg_key, file_name) in [
                ("cut_json", "cut.json"),
                ("scene_json", "scene.json"),
                ("score_json", "score.json"),
            ] {
                if let Some(val) = args.get(arg_key) {
                    if !val.is_null() {
                        let parsed = parse_json_payload(val, arg_key)?;
                        let target = dir.join(file_name);
                        fs::write(&target, serde_json::to_string_pretty(&parsed)? + "\n")?;
                        written.push(file_name.to_string());
                    }
                }
            }
            if written.is_empty() {
                if v2_active {
                    anyhow::bail!("Provide film_json or at least one of cut_json, scene_json, score_json");
                } else {
                    anyhow::bail!("Provide at least one of cut_json, scene_json, score_json");
                }
            }
            let validation = validate_project(&dir);
            let mut standalone_url = None;
            if validation.ok {
                if let Ok(web_rep) = export_web_cinema(&dir, None) {
                    standalone_url = public_url_for(Path::new(&web_rep.output_html));
                }
            }
            let mut out = json!({
                "ok": validation.ok,
                "project_dir": dir.display().to_string(),
                "written_files": written,
                "validation": validation,
                "player_url": web_player_url_for(&dir),
                "standalone_html_url": standalone_url,
            });
            if v2_active {
                if let Some(obj) = out.as_object_mut() {
                    obj.insert("schema_version".into(), json!(1));
                    obj.insert(
                        "revision".into(),
                        json!(read_active_revision_state(&dir).map(|s| s.revision)),
                    );
                }
            }
            Ok(out)
        }
        "validate_project" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            if !v2_active {
                let report = validate_project(&dir);
                return Ok(serde_json::to_value(report)?);
            }

            let mut report = validate_project_any(&dir);
            if report.schema_version.is_none() {
                report.schema_version = Some(1);
            }
            if report.revision.is_none() {
                report.revision = read_active_revision_state(&dir).map(|s| s.revision);
            }
            if let Some(expected_rev) = args.get("revision").and_then(|v| v.as_str()) {
                let exp = expected_rev.trim();
                if report.revision.as_deref() != Some(exp) {
                    report.ok = false;
                    report.issues.push(ValidationIssue {
                        severity: "error".to_string(),
                        field: "revision".to_string(),
                        message: format!(
                            "Expected revision '{}', found {:?}",
                            exp, report.revision
                        ),
                        shot_id: None,
                        feature: Some("revision_check".to_string()),
                        remediation: Some(
                            "Write or select the matching revision before rendering.".to_string(),
                        ),
                    });
                }
            }
            let mut val = serde_json::to_value(&report)?;
            if let Some(obj) = val.as_object_mut() {
                if !obj.contains_key("revision") {
                    obj.insert("revision".into(), json!(report.revision));
                }
            }
            Ok(val)
        }
        "render_frame" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            let shot_id = args
                .get("shot_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing shot_id"))?;
            let frame = args.get("frame").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let width = args
                .get("width")
                .and_then(|v| v.as_u64())
                .map(|w| w as u32)
                .or(Some(640));

            if !v2_active {
                let res = render_frame_png(&dir, shot_id, frame, width, None)?;
                let mut val = serde_json::to_value(&res)?;
                if let Some(obj) = val.as_object_mut() {
                    obj.insert(
                        "public_url".into(),
                        json!(public_url_for(Path::new(&res.output_png))),
                    );
                }
                return Ok(val);
            }

            let opts = parse_render_options(args)?;
            let res = render_frame_png_with_options(&dir, shot_id, frame, width, None, &opts)?;
            let rev = res
                .revision
                .clone()
                .or_else(|| read_active_revision_state(&dir).map(|s| s.revision));
            let mut val = serde_json::to_value(&res)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "public_url".into(),
                    json!(public_url_for(Path::new(&res.output_png))),
                );
                obj.insert("revision".into(), json!(rev));
                obj.insert("worker_build".into(), json!(worker_build_id()));
                obj.insert("stage".into(), json!("rendered"));
                obj.insert("warnings".into(), json!(Vec::<String>::new()));
            }
            Ok(val)
        }
        "render_shot_preview" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            let shot_id = args
                .get("shot_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing shot_id"))?;
            let width = args.get("width").and_then(|v| v.as_u64()).map(|w| w as u32);
            let max_frames = args
                .get("max_frames")
                .and_then(|v| v.as_u64())
                .map(|f| f as u32);

            if !v2_active {
                let res = render_shot_preview(&dir, shot_id, width, max_frames)?;
                let mut val = serde_json::to_value(&res)?;
                if let Some(obj) = val.as_object_mut() {
                    obj.insert(
                        "audio_url".into(),
                        json!(public_url_for(Path::new(&res.audio_wav))),
                    );
                    obj.insert(
                        "mp4_url".into(),
                        json!(res
                            .preview_mp4
                            .as_deref()
                            .and_then(|p| public_url_for(Path::new(p)))),
                    );
                }
                return Ok(val);
            }

            let opts = parse_render_options(args)?;
            let res = render_shot_preview_with_options(&dir, shot_id, width, max_frames, &opts)?;
            let rev = res
                .revision
                .clone()
                .or_else(|| read_active_revision_state(&dir).map(|s| s.revision));
            let mut warnings = Vec::new();
            if !res.ffmpeg_available {
                warnings.push("ffmpeg not available; preview_mp4 was not encoded".to_string());
            }
            let mut val = serde_json::to_value(&res)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "audio_url".into(),
                    json!(public_url_for(Path::new(&res.audio_wav))),
                );
                obj.insert(
                    "mp4_url".into(),
                    json!(res
                        .preview_mp4
                        .as_deref()
                        .and_then(|p| public_url_for(Path::new(p)))),
                );
                obj.insert("revision".into(), json!(rev));
                obj.insert("worker_build".into(), json!(worker_build_id()));
                obj.insert("stage".into(), json!("rendered"));
                obj.insert("warnings".into(), json!(warnings));
            }
            Ok(val)
        }
        "render_final" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let width = args.get("width").and_then(|v| v.as_u64()).map(|w| w as u32);
            let res = render_project_final(&dir, width)?;
            let mut val = serde_json::to_value(&res)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "audio_url".into(),
                    json!(public_url_for(Path::new(&res.audio_wav))),
                );
                obj.insert(
                    "mp4_url".into(),
                    json!(res
                        .final_mp4
                        .as_deref()
                        .and_then(|p| public_url_for(Path::new(p)))),
                );
                obj.insert("player_url".into(), json!(web_player_url_for(&dir)));
            }
            Ok(val)
        }
        "export_web_cinema" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let res = export_web_cinema(&dir, None)?;
            let mut val = serde_json::to_value(&res)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("player_url".into(), json!(web_player_url_for(&dir)));
                obj.insert("mp4_url".into(), json!(current_mp4_url(&dir)));
                obj.insert(
                    "standalone_html_url".into(),
                    json!(public_url_for(Path::new(&res.output_html))),
                );
            }
            Ok(val)
        }
        "start_render_job" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            let width_opt = args.get("width").and_then(|v| v.as_u64()).map(|w| w as u32);

            if !v2_active {
                let validation = validate_project(&dir);
                if !validation.ok {
                    anyhow::bail!("Project validation failed: {:?}", validation.issues);
                }
                let project = load_project(&dir)?;
                let now = now_unix_secs();
                let job_id = next_job_id(now);
                let jobs_dir = dir.join("jobs");
                fs::create_dir_all(&jobs_dir)?;
                let job_file = jobs_dir.join(format!("{job_id}.json"));
                let w_val = width_opt.unwrap_or(project.cut.size[0]);
                let initial = RenderJobStatus {
                    job_id: job_id.clone(),
                    status: "queued".to_string(),
                    frames_done: 0,
                    total_frames: validation.total_frames,
                    percent: 0.0,
                    width: w_val,
                    height: project.cut.size[1],
                    audio_wav: None,
                    final_mp4: None,
                    ffprobe_ok: false,
                    error: None,
                    started_at_unix: now,
                    updated_at_unix: now,
                };
                write_job_status_atomic(&job_file, &initial)?;

                let cli_bin = resolve_cli_binary();
                let mut cmd = build_render_job_cli_command(
                    &cli_bin,
                    &dir,
                    width_opt,
                    &job_file,
                    &RenderOptions::default(),
                );
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                cmd.spawn().map_err(|e| {
                    anyhow::anyhow!(
                        "Failed to spawn background render CLI '{}': {e}",
                        cli_bin.display()
                    )
                })?;

                return Ok(json!({
                    "ok": true,
                    "job_id": job_id,
                    "status": "queued",
                    "total_frames": validation.total_frames,
                    "duration_sec": validation.duration_sec,
                    "job_url": public_url_for(&job_file),
                    "player_url": web_player_url_for(&dir),
                }));
            }

            let opts = parse_render_options(args)?;
            let max_concurrent = max_concurrent_jobs_from_env();
            let (job_id, job_file, validation, _resolved, mut meta, staging_mp4) =
                prepare_v2_render_job(&dir, width_opt, &opts, max_concurrent)?;

            spawn_job_process_and_supervisor(
                &dir,
                &job_id,
                &job_file,
                &mut meta,
                width_opt,
                &opts,
            )?;

            Ok(json!({
                "ok": true,
                "job_id": job_id,
                "status": "queued",
                "total_frames": validation.total_frames,
                "duration_sec": validation.duration_sec,
                "job_url": public_url_for(&job_file),
                "player_url": web_player_url_for(&dir),
                "revision": meta.revision,
                "worker_build": worker_build_id(),
                "stage": meta.stage,
                "warnings": Vec::<String>::new(),
                "lock_key": meta.lock_key,
                "job_dir": job_dir_for(&dir, &job_id).display().to_string(),
                "staging_mp4": staging_mp4.display().to_string(),
                "profile": meta.profile,
                "seed": meta.seed,
            }))
        }
        "get_render_job_status" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            let v2_active = is_project_v2_enabled(&dir, v2_env);
            let job_id_raw = args
                .get("job_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing job_id"))?;
            let job_id = sanitize_job_id(job_id_raw)?;
            let job_file = dir.join("jobs").join(format!("{job_id}.json"));
            let raw = fs::read_to_string(&job_file)
                .map_err(|e| anyhow::anyhow!("Render job '{}' not found: {e}", job_id))?;
            let parsed: RenderJobStatus = serde_json::from_str(&raw)?;
            let mut val = serde_json::to_value(&parsed)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "audio_url".into(),
                    json!(parsed
                        .audio_wav
                        .as_deref()
                        .and_then(|p| public_url_for(Path::new(p)))),
                );
                obj.insert(
                    "mp4_url".into(),
                    json!(parsed.final_mp4.as_ref().and_then(|_| current_mp4_url(&dir))),
                );
                obj.insert("player_url".into(), json!(web_player_url_for(&dir)));
                if v2_active {
                    if let Some(meta) = read_job_meta(&dir, &job_id) {
                        obj.insert("revision".into(), json!(meta.revision));
                        obj.insert("worker_build".into(), json!(worker_build_id()));
                        obj.insert("stage".into(), json!(meta.stage));
                        obj.insert("completed_segments".into(), json!(meta.completed_segments));
                        obj.insert("verified_frames".into(), json!(meta.verified_frames));
                        obj.insert("cancelled".into(), json!(meta.cancelled));
                        obj.insert("lock_key".into(), json!(meta.lock_key));
                    }
                }
            }
            Ok(val)
        }
        "get_engine_capabilities" => {
            if !v2_env {
                anyhow::bail!("Unknown MCP tool 'get_engine_capabilities'");
            }
            Ok(check_engine_capabilities())
        }
        "cancel_render_job" => {
            let raw_dir = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing project_dir"))?;
            let dir = resolve_project_dir(raw_dir)?;
            if !is_project_v2_enabled(&dir, v2_env) {
                anyhow::bail!("Unknown MCP tool 'cancel_render_job'");
            }
            let job_id_raw = args
                .get("job_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing job_id"))?;
            cancel_render_job_impl(&dir, job_id_raw)
        }
        other => Err(anyhow::anyhow!("Unknown MCP tool '{}'", other)),
    }
}

fn format_tool_error(err: &anyhow::Error) -> String {
    if let Some(se) = err
        .chain()
        .find_map(|cause| cause.downcast_ref::<EngineStructuredError>())
    {
        return serde_json::to_string_pretty(&json!({
            "error": se.message,
            "shot_id": se.shot_id,
            "feature": se.feature,
            "remediation": se.remediation,
        }))
        .unwrap_or_else(|_| se.to_string());
    }
    err.to_string()
}

fn handle_line_with_v2(line: &str, v2_env: bool) -> Option<RpcResponse> {
    let req: RpcRequest = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            return Some(RpcResponse {
                jsonrpc: "2.0",
                id: Value::Null,
                result: None,
                error: Some(json!({ "code": -32700, "message": format!("Parse error: {e}") })),
            });
        }
    };

    // Notifications without id receive no response
    let id = req.id?;

    match req.method.as_str() {
        "initialize" => {
            let client_ver = req
                .params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("2024-11-05");
            let proto = if client_ver == "2025-03-26" || client_ver == "2025-06-18" {
                client_ver
            } else {
                "2024-11-05"
            };
            Some(RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "protocolVersion": proto,
                    "serverInfo": {
                        "name": "cine3d-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "capabilities": {
                        "tools": {}
                    }
                })),
                error: None,
            })
        }
        "ping" => Some(RpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(json!({})),
            error: None,
        }),
        "tools/list" => Some(RpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(tool_definitions_with_v2(v2_env)),
            error: None,
        }),
        "tools/call" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call_tool_with_v2(name, &args, v2_env) {
                Ok(val) => Some(RpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "content": [
                            { "type": "text", "text": serde_json::to_string_pretty(&val).unwrap_or_default() }
                        ]
                    })),
                    error: None,
                }),
                Err(err) => Some(RpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "isError": true,
                        "content": [
                            { "type": "text", "text": format_tool_error(&err) }
                        ]
                    })),
                    error: None,
                }),
            }
        }
        other => Some(RpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(json!({ "code": -32601, "message": format!("Method not found: {other}") })),
        }),
    }
}

fn handle_line(line: &str) -> Option<RpcResponse> {
    handle_line_with_v2(line, is_v2_enabled())
}

fn main() -> anyhow::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_line(trimmed) {
            let out = serde_json::to_string(&resp)?;
            writeln!(stdout, "{out}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        ENV_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap()
    }

    struct EnvRestore {
        key: &'static str,
        prev: Option<String>,
    }

    impl EnvRestore {
        fn set(key: &'static str, val: Option<&str>) -> Self {
            let prev = std::env::var(key).ok();
            match val {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
            Self { key, prev }
        }
    }

    impl Drop for EnvRestore {
        fn drop(&mut self) {
            match &self.prev {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }

    fn temp_project_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "cine3d-mcp-{label}-{}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_v2_film(revision: &str, shots_count: usize) -> Value {
        let shots: Vec<Value> = (1..=shots_count)
            .map(|i| {
                json!({
                    "id": format!("{i:02}"),
                    "scene_id": "s1",
                    "frames": 24
                })
            })
            .collect();
        json!({
            "version": 2,
            "revision": revision,
            "project_id": "batch-d-test",
            "cut": {
                "title": "Batch D V2 Film",
                "size": [64, 48],
                "fps": 24,
                "shots": shots
            },
            "scenes": {
                "s1": { "id": "s1", "name": "S1", "objects": [] }
            },
            "score": { "sample_rate": 48000, "channels": 2, "tracks": [] }
        })
    }

    fn call_rpc_tool(name: &str, args: Value, v2_env: bool) -> (bool, Value) {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 99,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": args
            }
        });
        let resp = handle_line_with_v2(&req.to_string(), v2_env).unwrap();
        let result = resp.result.unwrap();
        let is_err = result
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let text = result["content"][0]["text"].as_str().unwrap_or("");
        let parsed = serde_json::from_str::<Value>(text).unwrap_or_else(|_| Value::String(text.to_string()));
        (is_err, parsed)
    }

    fn spawn_test_sleep_child() -> Child {
        if cfg!(windows) {
            Command::new("ping")
                .args(["-n", "20", "127.0.0.1"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        } else {
            Command::new("sleep")
                .arg("20")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        }
    }

    #[test]
    fn same_second_jobs_have_distinct_status_paths() {
        let first = next_job_id(17);
        let second = next_job_id(17);
        assert_ne!(first, second);
        assert_eq!(sanitize_job_id(&first).unwrap(), first);
        assert_eq!(sanitize_job_id("job_17_42").unwrap(), "job_17_42");
    }

    #[test]
    fn lists_all_13_core_mcp_tools() {
        let _guard = env_lock();
        let _restore = EnvRestore::set("CINE3D_ENABLE_V2", None);
        let resp = handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
        let tools = resp.result.unwrap()["tools"].as_array().unwrap().clone();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec![
                "list_style_taxonomy",
                "search_style_presets",
                "get_style_recipe",
                "scaffold_short_film",
                "read_project_files",
                "write_project_files",
                "validate_project",
                "render_frame",
                "render_shot_preview",
                "render_final",
                "export_web_cinema",
                "start_render_job",
                "get_render_job_status"
            ]
        );
        // Ensure v1 write_project_files schema does not expose v2-only keys when flag is OFF
        let write_tool = tools
            .iter()
            .find(|t| t["name"] == "write_project_files")
            .unwrap();
        assert!(write_tool["inputSchema"]["properties"].get("film_json").is_none());
    }

    #[test]
    fn lists_all_15_tools_and_extended_schemas_when_v2_enabled() {
        let _guard = env_lock();
        let _restore = EnvRestore::set("CINE3D_ENABLE_V2", Some("true"));
        assert!(is_v2_enabled());
        let resp = handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
        let tools = resp.result.unwrap()["tools"].as_array().unwrap().clone();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 15);
        assert_eq!(
            names,
            vec![
                "list_style_taxonomy",
                "search_style_presets",
                "get_style_recipe",
                "scaffold_short_film",
                "read_project_files",
                "write_project_files",
                "validate_project",
                "render_frame",
                "render_shot_preview",
                "render_final",
                "export_web_cinema",
                "start_render_job",
                "get_render_job_status",
                "get_engine_capabilities",
                "cancel_render_job",
            ]
        );

        let props_of = |tool_name: &str| -> serde_json::Map<String, Value> {
            tools
                .iter()
                .find(|t| t["name"] == tool_name)
                .unwrap()["inputSchema"]["properties"]
                .as_object()
                .unwrap()
                .clone()
        };
        assert!(props_of("write_project_files").contains_key("film_json"));
        assert!(props_of("write_project_files").contains_key("expected_revision"));
        assert!(props_of("read_project_files").contains_key("revision"));
        assert!(props_of("validate_project").contains_key("revision"));
        for rtool in ["render_frame", "render_shot_preview", "start_render_job"] {
            let p = props_of(rtool);
            assert!(p.contains_key("revision"), "{rtool} missing revision");
            assert!(p.contains_key("profile"), "{rtool} missing profile");
            assert!(p.contains_key("seed"), "{rtool} missing seed");
        }
    }

    #[test]
    fn enforces_sandbox_project_dir_and_roundtrips_json_files() {
        assert!(resolve_project_dir_with_root("../escape", Some("/app/data/cine3d")).is_err());
        assert!(resolve_project_dir_with_root(".", Some("/app/data/cine3d")).is_err());
        let ok = resolve_project_dir_with_root("demo-film", Some("/app/data/cine3d")).unwrap();
        assert!(ok.ends_with("demo-film"));

        let tmp = temp_project_dir("rw");
        let dir_str = tmp.display().to_string();

        let (is_err, rep) = call_rpc_tool(
            "scaffold_short_film",
            json!({ "project_dir": dir_str, "style_key": "503", "shots": 1 }),
            false,
        );
        assert!(!is_err);
        assert_eq!(rep["ok"], json!(true));

        let (is_err, read_val) =
            call_rpc_tool("read_project_files", json!({ "project_dir": dir_str }), false);
        assert!(!is_err);
        assert!(read_val.get("cut_json").is_some());
        assert!(read_val.get("scene_json").is_some());
        assert!(read_val.get("schema_version").is_none());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn searches_and_looks_up_635_styles_via_json_rpc() {
        let resp = handle_line_with_v2(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search_style_presets","arguments":{"query":"lam chan nang"}}}"#,
            false,
        )
        .unwrap();
        let text = resp.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(text.contains("danang-golden-hour"));

        let rec = handle_line_with_v2(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_style_recipe","arguments":{"key":"503"}}}"#,
            false,
        )
        .unwrap();
        let rec_txt = rec.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(rec_txt.contains("Wet streets at night"));

        let tax = handle_line_with_v2(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"list_style_taxonomy","arguments":{}}}"#,
            false,
        )
        .unwrap();
        let tax_txt = tax.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(tax_txt.contains("635"));
    }

    #[test]
    fn v2_write_film_json_cas_mutual_exclusion_and_24_shot_validation() {
        let dir = temp_project_dir("v2-write");
        let dir_str = dir.display().to_string();
        // Pre-existing v1 file should remain untouched when film_json is written
        fs::write(dir.join("cut.json"), "{\"title\":\"legacy\"}\n").unwrap();

        // When v2 flag is OFF and no .cine3d-v2 marker, film_json must be rejected
        let (is_err, err_val) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 24)
            }),
            false,
        );
        assert!(is_err);
        assert!(err_val.as_str().unwrap().contains("v2"));

        // Enable per-project marker .cine3d-v2 (works even when env flag is OFF)
        fs::write(dir.join(".cine3d-v2"), "1\n").unwrap();

        // Mutual exclusion: film_json + cut_json in same request must be rejected
        let (is_err, err_val) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 24),
                "cut_json": { "title": "conflict" }
            }),
            false,
        );
        assert!(is_err);
        assert!(err_val.as_str().unwrap().contains("Cannot combine film_json"));

        // Wrong expected_revision before initial revision must fail
        let (is_err, err_val) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 24),
                "expected_revision": "rev-nonexistent"
            }),
            false,
        );
        assert!(is_err);
        assert!(err_val.as_str().unwrap().contains("Revision conflict"));

        // Valid initial 24-shot v2 film ingest (expected_revision = "")
        let (is_err, write_ok) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 24),
                "expected_revision": ""
            }),
            false,
        );
        assert!(!is_err, "unexpected error: {:?}", write_ok);
        assert_eq!(write_ok["ok"], json!(true));
        assert_eq!(write_ok["schema_version"], json!(2));
        assert_eq!(write_ok["revision"], json!("rev-001"));
        assert!(dir.join("revisions/rev-001/film.json").is_file());
        assert!(dir.join("film.json").is_file());
        assert_eq!(
            fs::read_to_string(dir.join("cut.json")).unwrap(),
            "{\"title\":\"legacy\"}\n"
        );

        // validate_project reports schema_version=2, revision="rev-001", and 24 shots * 24 frames = 576
        let (is_err, val_rep) =
            call_rpc_tool("validate_project", json!({ "project_dir": dir_str }), false);
        assert!(!is_err);
        assert_eq!(val_rep["ok"], json!(true));
        assert_eq!(val_rep["schema_version"], json!(2));
        assert_eq!(val_rep["revision"], json!("rev-001"));
        assert_eq!(val_rep["total_frames"], json!(576));

        // read_project_files reports schema_version=2, revision="rev-001", and 24-shot film_json
        let (is_err, read_rep) =
            call_rpc_tool("read_project_files", json!({ "project_dir": dir_str }), false);
        assert!(!is_err);
        assert_eq!(read_rep["schema_version"], json!(2));
        assert_eq!(read_rep["revision"], json!("rev-001"));
        assert_eq!(
            read_rep["film_json"]["cut"]["shots"].as_array().unwrap().len(),
            24
        );

        // CAS mismatch on rev-002 with stale expected_revision="rev-000" must reject
        let (is_err, cas_err) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-002", 24),
                "expected_revision": "rev-000"
            }),
            false,
        );
        assert!(is_err);
        assert!(cas_err.as_str().unwrap().contains("Revision conflict"));

        // CAS match updates active film.json to rev-002 while keeping immutable rev-001
        let (is_err, write_v2) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-002", 24),
                "expected_revision": "rev-001"
            }),
            false,
        );
        assert!(!is_err);
        assert_eq!(write_v2["revision"], json!("rev-002"));
        assert!(dir.join("revisions/rev-001/film.json").is_file());
        assert!(dir.join("revisions/rev-002/film.json").is_file());

        // read_project_files can inspect immutable rev-001 snapshot
        let (is_err, snap) = call_rpc_tool(
            "read_project_files",
            json!({ "project_dir": dir_str, "revision": "rev-001" }),
            false,
        );
        assert!(!is_err);
        assert_eq!(snap["film_json"]["revision"], json!("rev-001"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v2_capabilities_render_options_and_structured_missing_engine_error() {
        // 1. Capabilities check
        let (is_err, caps_off) = call_rpc_tool("get_engine_capabilities", json!({}), false);
        assert!(is_err);
        assert!(caps_off.as_str().unwrap().contains("Unknown MCP tool"));

        let (is_err, caps) = call_rpc_tool("get_engine_capabilities", json!({}), true);
        assert!(!is_err);
        assert_eq!(caps["ok"], json!(true));
        assert_eq!(caps["mcp_version"], json!(env!("CARGO_PKG_VERSION")));
        assert!(caps["tools"].get("ffmpeg").is_some());
        assert!(caps["tools"].get("ffprobe").is_some());
        assert!(caps["tools"].get("sculta").is_some());
        assert!(caps["tools"].get("jolteon").is_some());

        // 2. Render frame + shot preview in v2 mode returning revision/worker_build/stage/warnings
        let dir = temp_project_dir("v2-render");
        let dir_str = dir.display().to_string();
        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-render-1", 1)
            }),
            true,
        );
        assert!(!is_err);

        let (is_err, frame_rep) = call_rpc_tool(
            "render_frame",
            json!({
                "project_dir": dir_str,
                "shot_id": "01",
                "frame": 0,
                "width": 64,
                "revision": "rev-render-1",
                "profile": "fast",
                "seed": 7
            }),
            true,
        );
        assert!(!is_err, "render_frame error: {:?}", frame_rep);
        assert_eq!(frame_rep["revision"], json!("rev-render-1"));
        assert_eq!(frame_rep["worker_build"], json!(env!("CARGO_PKG_VERSION")));
        assert_eq!(frame_rep["stage"], json!("rendered"));
        assert!(frame_rep["warnings"].is_array());

        let (is_err, shot_rep) = call_rpc_tool(
            "render_shot_preview",
            json!({
                "project_dir": dir_str,
                "shot_id": "01",
                "width": 64,
                "max_frames": 2,
                "revision": "rev-render-1",
                "profile": "pt",
                "seed": 11
            }),
            true,
        );
        assert!(!is_err, "render_shot_preview error: {:?}", shot_rep);
        assert_eq!(shot_rep["revision"], json!("rev-render-1"));
        assert_eq!(shot_rep["worker_build"], json!(env!("CARGO_PKG_VERSION")));
        assert_eq!(shot_rep["stage"], json!("rendered"));
        assert!(shot_rep["warnings"].is_array());

        // 3. CLI command builder preserves --revision, --profile, --seed
        let cmd = build_render_job_cli_command(
            Path::new("cine3d"),
            &dir,
            Some(480),
            &dir.join("jobs/j1.json"),
            &RenderOptions {
                revision: Some("rev-render-1".to_string()),
                profile: Some(RenderProfile::Pt),
                seed: Some(99),
            },
        );
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert!(args.windows(2).any(|w| w == ["--revision", "rev-render-1"]));
        assert!(args.windows(2).any(|w| w == ["--profile", "pt"]));
        assert!(args.windows(2).any(|w| w == ["--seed", "99"]));

        // 4. Missing engine structured error surfaces shot_id, feature, remediation
        let _guard = env_lock();
        let _jolt_restore =
            EnvRestore::set("CINE3D_JOLTEON_BIN", Some("nonexistent_jolteon_binary_xyz"));
        let jolteon_film = json!({
            "version": 2,
            "revision": "rev-jolt-1",
            "cut": {
                "title": "Jolteon Missing",
                "size": [64, 48],
                "fps": 24,
                "shots": [{ "id": "shot_j1", "scene_id": "s1", "frames": 2 }]
            },
            "scenes": {},
            "assets": {
                "stage": {
                    "kind": "glb_inline",
                    "source": "Z2xURgIAAAA="
                }
            },
            "shot_backends": {
                "shot_j1": {
                    "backend": "jolteon_cpu",
                    "asset_id": "stage"
                }
            },
            "score": { "sample_rate": 48000, "channels": 2, "tracks": [] }
        });
        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": jolteon_film,
                "expected_revision": "rev-render-1"
            }),
            true,
        );
        assert!(!is_err);
        let (is_err, jolt_err) = call_rpc_tool(
            "render_frame",
            json!({
                "project_dir": dir_str,
                "shot_id": "shot_j1",
                "frame": 0
            }),
            true,
        );
        assert!(is_err);
        assert_eq!(jolt_err["shot_id"], json!("shot_j1"));
        assert_eq!(jolt_err["feature"], json!("jolteon"));
        assert!(jolt_err["remediation"]
            .as_str()
            .unwrap()
            .contains("Jolteon"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mid_render_cancellation_is_idempotent_preserves_final_mp4_and_allows_restart() {
        let dir = temp_project_dir("cancel-restart");
        let dir_str = dir.display().to_string();
        fs::write(dir.join(".cine3d-v2"), "1\n").unwrap();
        let cinema_dir = dir.join("cinema");
        fs::create_dir_all(&cinema_dir).unwrap();
        let final_mp4 = cinema_dir.join("final.mp4");
        fs::write(&final_mp4, b"approved-final-mp4-v1").unwrap();

        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 2)
            }),
            true,
        );
        assert!(!is_err);

        let opts = RenderOptions {
            revision: Some("rev-001".to_string()),
            profile: Some(RenderProfile::Fast),
            seed: Some(42),
        };
        let (job1, _job1_file, _, _, mut meta1, staging1) =
            prepare_v2_render_job(&dir, Some(64), &opts, 1).unwrap();
        fs::write(&staging1, b"partial-staging-mp4").unwrap();
        record_job_checkpoint(&dir, &job1, "shot-01", 24).unwrap();

        // Register a live child process to verify mid-render kill
        let child = spawn_test_sleep_child();
        meta1.pid = Some(child.id());
        meta1.stage = "running".to_string();
        atomic_write_json(&job_meta_path(&dir, &job1), &meta1).unwrap();
        {
            let mut children = active_children().lock().unwrap();
            children.insert(job1.clone(), child);
        }

        // Duplicate job with same lock key or exceeding concurrency=1 must be rejected while job1 is active
        assert!(prepare_v2_render_job(&dir, Some(64), &opts, 1).is_err());

        // First cancel kills child, cleans staging, preserves cinema/final.mp4
        let (is_err, cancel1) = call_rpc_tool(
            "cancel_render_job",
            json!({ "project_dir": dir_str, "job_id": job1 }),
            true,
        );
        assert!(!is_err, "cancel1 failed: {:?}", cancel1);
        assert_eq!(cancel1["cancelled"], json!(true));
        assert_eq!(cancel1["already_cancelled"], json!(false));
        assert_eq!(cancel1["process_killed"], json!(true));
        assert_eq!(cancel1["final_mp4_preserved"], json!(true));
        assert!(!staging1.exists());
        assert_eq!(fs::read(&final_mp4).unwrap(), b"approved-final-mp4-v1");

        // Second cancel is idempotent and still preserves final.mp4
        let (is_err, cancel2) = call_rpc_tool(
            "cancel_render_job",
            json!({ "project_dir": dir_str, "job_id": job1 }),
            true,
        );
        assert!(!is_err);
        assert_eq!(cancel2["cancelled"], json!(true));
        assert_eq!(cancel2["already_cancelled"], json!(true));
        assert_eq!(cancel2["final_mp4_preserved"], json!(true));
        assert_eq!(fs::read(&final_mp4).unwrap(), b"approved-final-mp4-v1");

        // Cancelled job cannot publish even if someone attempts publish
        assert!(publish_job_staging_atomic(&dir, &job1).is_err());

        // Restarting a new job for the same revision works cleanly
        let (job2, _, _, _, _, staging2) =
            prepare_v2_render_job(&dir, Some(64), &opts, 1).unwrap();
        assert_ne!(job1, job2);
        record_job_checkpoint(&dir, &job2, "shot-01", 24).unwrap();
        record_job_checkpoint(&dir, &job2, "shot-02", 48).unwrap();
        fs::write(&staging2, b"restarted-final-mp4-v1").unwrap();
        publish_job_staging_atomic(&dir, &job2).unwrap();
        assert_eq!(fs::read(&final_mp4).unwrap(), b"restarted-final-mp4-v1");

        let (is_err, st2) = call_rpc_tool(
            "get_render_job_status",
            json!({ "project_dir": dir_str, "job_id": job2 }),
            true,
        );
        assert!(!is_err);
        assert_eq!(st2["status"], json!("completed"));
        assert_eq!(st2["stage"], json!("published"));
        assert_eq!(st2["verified_frames"], json!(48));
        assert_eq!(
            st2["completed_segments"],
            json!(["shot-01", "shot-02"])
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_revision_publish_guard_blocks_older_job_from_overwriting_final_mp4() {
        let dir = temp_project_dir("stale-guard");
        let dir_str = dir.display().to_string();
        let cinema_dir = dir.join("cinema");
        fs::create_dir_all(&cinema_dir).unwrap();
        let final_mp4 = cinema_dir.join("final.mp4");
        fs::write(&final_mp4, b"existing-good-mp4").unwrap();

        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 1)
            }),
            true,
        );
        assert!(!is_err);

        let opts_r1 = RenderOptions {
            revision: Some("rev-001".to_string()),
            profile: Some(RenderProfile::Fast),
            seed: Some(1),
        };
        let (job1, _, _, _, _, staging1) =
            prepare_v2_render_job(&dir, Some(64), &opts_r1, 1).unwrap();
        fs::write(&staging1, b"stale-rev1-output").unwrap();

        // Advance project to rev-002 while job1 is still rendering rev-001
        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-002", 1),
                "expected_revision": "rev-001"
            }),
            true,
        );
        assert!(!is_err);

        // Stale publish from job1 MUST fail and leave final.mp4 untouched
        let pub_err = publish_job_staging_atomic(&dir, &job1).unwrap_err();
        assert!(pub_err.to_string().contains("Stale revision publish blocked"));
        assert_eq!(fs::read(&final_mp4).unwrap(), b"existing-good-mp4");
        assert!(!staging1.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn out_of_order_completion_guard_blocks_older_revision_overwriting_newer_output() {
        let dir = temp_project_dir("ooo-guard");
        let dir_str = dir.display().to_string();

        // Start rev-001 and enqueue job_old
        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-001", 1)
            }),
            true,
        );
        assert!(!is_err);
        let opts_r1 = RenderOptions {
            revision: Some("rev-001".to_string()),
            profile: Some(RenderProfile::Fast),
            seed: Some(1),
        };
        let (job_old, _, _, _, _, staging_old) =
            prepare_v2_render_job(&dir, Some(64), &opts_r1, 2).unwrap();

        // Advance to rev-002 and enqueue job_new
        let (is_err, _) = call_rpc_tool(
            "write_project_files",
            json!({
                "project_dir": dir_str,
                "film_json": sample_v2_film("rev-002", 1),
                "expected_revision": "rev-001"
            }),
            true,
        );
        assert!(!is_err);
        let opts_r2 = RenderOptions {
            revision: Some("rev-002".to_string()),
            profile: Some(RenderProfile::Fast),
            seed: Some(2),
        };
        let (job_new, _, _, _, _, staging_new) =
            prepare_v2_render_job(&dir, Some(64), &opts_r2, 2).unwrap();

        // job_new finishes FIRST and publishes rev-002
        fs::write(&staging_new, b"newer-rev2-mp4").unwrap();
        let published_path = publish_job_staging_atomic(&dir, &job_new).unwrap();
        assert_eq!(fs::read(&published_path).unwrap(), b"newer-rev2-mp4");

        // job_old finishes SECOND and tries to publish rev-001 -> MUST be blocked
        fs::write(&staging_old, b"older-rev1-mp4").unwrap();
        let err = publish_job_staging_atomic(&dir, &job_old).unwrap_err();
        assert!(
            err.to_string().contains("Stale revision publish blocked")
                || err.to_string().contains("Out-of-order publish blocked")
        );
        assert_eq!(fs::read(&published_path).unwrap(), b"newer-rev2-mp4");

        // Even if active revision metadata is rolled back to rev-001, published seq guard still blocks rev-001
        let rolled_back_state = ActiveRevisionState {
            revision: "rev-001".to_string(),
            revision_seq: 1,
            updated_at_unix: now_unix_secs(),
        };
        atomic_write_json(&active_revision_file(&dir), &rolled_back_state).unwrap();
        let (job_old2, _, _, _, _, staging_old2) =
            prepare_v2_render_job(&dir, Some(64), &opts_r1, 2).unwrap();
        fs::write(&staging_old2, b"rolled-back-rev1-mp4").unwrap();
        let err2 = publish_job_staging_atomic(&dir, &job_old2).unwrap_err();
        assert!(err2.to_string().contains("Out-of-order publish blocked"));
        assert_eq!(fs::read(&published_path).unwrap(), b"newer-rev2-mp4");

        let _ = fs::remove_dir_all(&dir);
    }
}
