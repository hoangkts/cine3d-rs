use crate::{
    compute_aac_preroll, read_json_file, validate_scenes_rhai_and_parts, validate_score_tracks,
    CutSpec, ProjectSpec, SceneSpec, SchemaError, ScoreSpec, ValidationIssue, ValidationReport,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Maximum serialized payload size accepted for a self-contained v2 film spec (32 MiB).
pub const MAX_FILM_V2_PAYLOAD_BYTES: usize = 32 * 1024 * 1024;
/// Maximum single inline asset payload size (16 MiB).
pub const MAX_ASSET_INLINE_BYTES: usize = 16 * 1024 * 1024;
/// Maximum number of shots in a v2 film spec (supports 24+ shots).
pub const MAX_FILM_V2_SHOTS: usize = 256;
/// Maximum total frames in a v2 film spec (e.g. 5 min @ 24fps = 7200 frames).
pub const MAX_FILM_V2_FRAMES: u32 = 7_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenderBackendKind {
    Sdf,
    JolteonCpu,
}

impl Default for RenderBackendKind {
    fn default() -> Self {
        Self::Sdf
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenderProfile {
    Fast,
    Pt,
}

impl Default for RenderProfile {
    fn default() -> Self {
        Self::Fast
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetKindV2 {
    ScultaSource,
    GlbInline,
    GlbPath,
    RigClip,
}

impl Default for AssetKindV2 {
    fn default() -> Self {
        Self::ScultaSource
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClipInterpolation {
    Linear,
    Step,
}

impl Default for ClipInterpolation {
    fn default() -> Self {
        Self::Linear
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct RigJointSpec {
    pub name: String,
    pub parent: Option<usize>,
    pub rest_translation: [f32; 3],
    pub rest_rotation_quat: [f32; 4],
    pub rest_scale: [f32; 3],
    pub inverse_bind_matrix: Option<[f32; 16]>,
}

impl Default for RigJointSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            parent: None,
            rest_translation: [0.0, 0.0, 0.0],
            rest_rotation_quat: [0.0, 0.0, 0.0, 1.0],
            rest_scale: [1.0, 1.0, 1.0],
            inverse_bind_matrix: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct RigSpecV2 {
    pub joints: Vec<RigJointSpec>,
    pub morph_targets: Vec<String>,
    pub max_influences: u8,
    pub unsupported_features: Vec<String>,
}

impl Default for RigSpecV2 {
    fn default() -> Self {
        Self {
            joints: Vec::new(),
            morph_targets: Vec::new(),
            max_influences: 4,
            unsupported_features: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct JointKeyframeSpec {
    pub time_sec: f64,
    pub translation: Option<[f32; 3]>,
    pub rotation_quat: Option<[f32; 4]>,
    pub rotation_deg: Option<[f32; 3]>,
    pub scale: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct JointTrackSpec {
    pub joint_name: String,
    pub interpolation: ClipInterpolation,
    pub keyframes: Vec<JointKeyframeSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct MorphKeyframeSpec {
    pub time_sec: f64,
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct MorphTrackSpec {
    pub target_name: String,
    pub interpolation: ClipInterpolation,
    pub keyframes: Vec<MorphKeyframeSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct AnimationClipSpec {
    pub name: String,
    pub source_fps: f64,
    pub duration_sec: f64,
    pub looping: bool,
    pub joint_tracks: Vec<JointTrackSpec>,
    pub morph_tracks: Vec<MorphTrackSpec>,
    pub unsupported_channels: Vec<String>,
}

impl Default for AnimationClipSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            source_fps: 30.0,
            duration_sec: 0.0,
            looping: false,
            joint_tracks: Vec::new(),
            morph_tracks: Vec::new(),
            unsupported_channels: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct RigidPoseKeyframe {
    pub time_sec: Option<f64>,
    pub frame: Option<u32>,
    pub node: Option<String>,
    pub translation: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub rotation_quat: Option<[f32; 4]>,
    pub scale: [f32; 3],
}

impl Default for RigidPoseKeyframe {
    fn default() -> Self {
        Self {
            time_sec: None,
            frame: None,
            node: None,
            translation: [0.0, 0.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            rotation_quat: None,
            scale: [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct JolteonCameraSpec {
    pub azimuth_deg: Option<f32>,
    pub elevation_deg: Option<f32>,
    pub azimuth_end_deg: Option<f32>,
    pub elevation_end_deg: Option<f32>,
    pub distance: Option<f32>,
    pub target: Option<[f32; 3]>,
    pub fov_deg: Option<f32>,
    pub from: Option<[f32; 3]>,
    pub look_at: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct AssetSpecV2 {
    pub kind: AssetKindV2,
    pub source: Option<String>,
    pub path: Option<String>,
    pub units: Option<String>,
    pub rig: Option<RigSpecV2>,
    pub clips: BTreeMap<String, AnimationClipSpec>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct ShotBackendSpec {
    pub backend: RenderBackendKind,
    pub profile: Option<RenderProfile>,
    pub seed: Option<u64>,
    pub asset_id: Option<String>,
    pub clip_id: Option<String>,
    pub env: Option<String>,
    pub fill: Option<f32>,
    pub poses: Vec<RigidPoseKeyframe>,
    pub camera_override: Option<JolteonCameraSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct RenderDefaultsV2 {
    pub backend: Option<RenderBackendKind>,
    pub profile: Option<RenderProfile>,
    pub seed: Option<u64>,
    pub env: Option<String>,
    pub fill: Option<f32>,
    pub audio_sync: Option<bool>,
}

/// Self-contained FilmSpecV2 (`film.json`) bundling cut, scenes, score, assets, and per-shot backends.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct FilmSpecV2 {
    /// Must be `2`. Field-level default is `0` so missing `"version"` in JSON fails validation.
    #[serde(default)]
    pub version: u32,
    pub revision: Option<String>,
    pub project_id: Option<String>,
    pub cut: CutSpec,
    pub scenes: BTreeMap<String, SceneSpec>,
    pub scene: Option<SceneSpec>,
    pub score: ScoreSpec,
    pub assets: BTreeMap<String, AssetSpecV2>,
    pub shot_backends: BTreeMap<String, ShotBackendSpec>,
    pub render_defaults: Option<RenderDefaultsV2>,
}

impl Default for FilmSpecV2 {
    fn default() -> Self {
        Self {
            version: 2,
            revision: None,
            project_id: None,
            cut: CutSpec::default(),
            scenes: BTreeMap::new(),
            scene: None,
            score: ScoreSpec::default(),
            assets: BTreeMap::new(),
            shot_backends: BTreeMap::new(),
            render_defaults: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssetTable {
    pub assets: BTreeMap<String, AssetSpecV2>,
}

impl AssetTable {
    pub fn get(&self, id: &str) -> Option<&AssetSpecV2> {
        self.assets.get(id)
    }

    pub fn contains_key(&self, id: &str) -> bool {
        self.assets.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.assets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }
}

/// Unified resolved project view produced from either v1 `ProjectSpec` or v2 `FilmSpecV2`.
#[derive(Debug, Clone)]
pub struct ResolvedProject {
    pub schema_version: u32,
    pub revision: Option<String>,
    pub project_id: Option<String>,
    pub root_dir: PathBuf,
    pub cut: CutSpec,
    pub scenes: HashMap<String, SceneSpec>,
    pub score: ScoreSpec,
    pub assets: AssetTable,
    pub shot_backends: BTreeMap<String, ShotBackendSpec>,
    pub render_defaults: Option<RenderDefaultsV2>,
}

impl ResolvedProject {
    /// Convert back to a v1 `ProjectSpec` view for legacy consumers.
    pub fn to_project_spec(&self) -> ProjectSpec {
        ProjectSpec {
            root_dir: self.root_dir.clone(),
            cut: self.cut.clone(),
            scenes: self.scenes.clone(),
            score: self.score.clone(),
        }
    }

    /// Resolve effective backend for a given shot ID.
    pub fn backend_for_shot(&self, shot_id: &str) -> RenderBackendKind {
        if let Some(sb) = self.shot_backends.get(shot_id) {
            sb.backend
        } else if let Some(defaults) = &self.render_defaults {
            defaults.backend.unwrap_or(RenderBackendKind::Sdf)
        } else {
            RenderBackendKind::Sdf
        }
    }
}

impl ProjectSpec {
    /// Convert a v1 `ProjectSpec` into a unified `ResolvedProject` (`schema_version = 1`).
    pub fn into_resolved(self) -> ResolvedProject {
        ResolvedProject {
            schema_version: 1,
            revision: None,
            project_id: None,
            root_dir: self.root_dir,
            cut: self.cut,
            scenes: self.scenes,
            score: self.score,
            assets: AssetTable::default(),
            shot_backends: BTreeMap::new(),
            render_defaults: None,
        }
    }
}

impl FilmSpecV2 {
    /// Collect all scenes from `scenes` map and optional `scene` shorthand.
    pub fn merged_scenes(&self) -> HashMap<String, SceneSpec> {
        let mut map: HashMap<String, SceneSpec> = self
            .scenes
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if let Some(single) = &self.scene {
            map.entry(single.id.clone())
                .or_insert_with(|| single.clone());
        }
        map
    }

    /// Convert a `FilmSpecV2` into a unified `ResolvedProject`.
    pub fn into_resolved(self) -> ResolvedProject {
        self.into_resolved_with_root(PathBuf::new())
    }

    /// Convert a `FilmSpecV2` into a unified `ResolvedProject` bound to `root_dir`.
    pub fn into_resolved_with_root(self, root_dir: impl Into<PathBuf>) -> ResolvedProject {
        let scenes = self.merged_scenes();
        ResolvedProject {
            schema_version: self.version,
            revision: self.revision,
            project_id: self.project_id,
            root_dir: root_dir.into(),
            cut: self.cut,
            scenes,
            score: self.score,
            assets: AssetTable {
                assets: self.assets,
            },
            shot_backends: self.shot_backends,
            render_defaults: self.render_defaults,
        }
    }
}

/// Load a `FilmSpecV2` from a `film.json` path.
pub fn load_film_v2(path: &Path) -> Result<FilmSpecV2, SchemaError> {
    read_json_file(path)
}

/// Load either `film.json` (v2) if present in `dir`, or legacy v1 files (`cut.json`/`scene.json`/`score.json`).
pub fn load_resolved_project(dir: &Path) -> Result<ResolvedProject, SchemaError> {
    let film_path = dir.join("film.json");
    if film_path.exists() {
        let film = load_film_v2(&film_path)?;
        Ok(film.into_resolved_with_root(dir))
    } else {
        let v1 = crate::load_project(dir)?;
        Ok(v1.into_resolved())
    }
}

/// Validate that an asset path is strictly relative without traversal, leading slashes, or drive prefixes.
pub fn is_safe_relative_asset_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return false;
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return false;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    if Path::new(trimmed).is_absolute() {
        return false;
    }
    for comp in trimmed.split(['/', '\\']) {
        if comp == ".." {
            return false;
        }
    }
    true
}

fn push_issue(
    issues: &mut Vec<ValidationIssue>,
    severity: &str,
    field: impl Into<String>,
    message: impl Into<String>,
    shot_id: Option<String>,
    feature: Option<&str>,
    remediation: Option<String>,
) {
    issues.push(ValidationIssue {
        severity: severity.to_string(),
        field: field.into(),
        message: message.into(),
        shot_id,
        feature: feature.map(|f| f.to_string()),
        remediation,
    });
}

/// Validate a `FilmSpecV2` document with strict v2 schema, security, backend, and audio-sync rules.
pub fn validate_film_v2(film: &FilmSpecV2) -> ValidationReport {
    let mut issues: Vec<ValidationIssue> = Vec::new();

    if film.version != 2 {
        push_issue(
            &mut issues,
            "error",
            "version",
            format!("Unsupported FilmSpecV2 version {}; expected 2", film.version),
            None,
            Some("schema_version"),
            Some("Set \"version\": 2 on the root film.json object.".to_string()),
        );
    }

    if let Ok(serialized_len) = serde_json::to_vec(film).map(|v| v.len()) {
        if serialized_len > MAX_FILM_V2_PAYLOAD_BYTES {
            push_issue(
                &mut issues,
                "error",
                "film",
                format!(
                    "FilmSpecV2 payload size {} bytes exceeds limit {} bytes",
                    serialized_len, MAX_FILM_V2_PAYLOAD_BYTES
                ),
                None,
                Some("payload_limit"),
                Some("Move large binary GLBs to relative glb_path assets or reduce inline asset count.".to_string()),
            );
        }
    }

    if film.cut.size[0] < 64 || film.cut.size[1] < 48 {
        push_issue(
            &mut issues,
            "error",
            "cut.size",
            "Resolution must be at least 64x48",
            None,
            None,
            None,
        );
    }
    if film.cut.fps == 0 || film.cut.fps > 120 {
        push_issue(
            &mut issues,
            "error",
            "cut.fps",
            "FPS must be between 1 and 120",
            None,
            None,
            None,
        );
    }
    if film.cut.shots.is_empty() {
        push_issue(
            &mut issues,
            "error",
            "cut.shots",
            "At least one shot is required in cut.shots",
            None,
            None,
            None,
        );
    }
    if film.cut.shots.len() > MAX_FILM_V2_SHOTS {
        push_issue(
            &mut issues,
            "error",
            "cut.shots",
            format!(
                "Shot count {} exceeds v2 limit {}",
                film.cut.shots.len(),
                MAX_FILM_V2_SHOTS
            ),
            None,
            Some("shot_limit"),
            Some(format!("Keep total shots <= {}.", MAX_FILM_V2_SHOTS)),
        );
    }

    // Validate assets (path traversal, inline sizes, sha256 format, kind-specific requirements)
    for (asset_id, asset) in &film.assets {
        if asset_id.trim().is_empty() {
            push_issue(
                &mut issues,
                "error",
                "assets",
                "Asset ID must not be empty",
                None,
                Some("invalid_asset_id"),
                None,
            );
        }
        if let Some(src) = &asset.source {
            if src.len() > MAX_ASSET_INLINE_BYTES {
                push_issue(
                    &mut issues,
                    "error",
                    format!("assets.{asset_id}.source"),
                    format!(
                        "Inline asset '{asset_id}' size {} bytes exceeds {} bytes",
                        src.len(),
                        MAX_ASSET_INLINE_BYTES
                    ),
                    None,
                    Some("payload_limit"),
                    Some("Externalize oversized inline assets via relative glb_path.".to_string()),
                );
            }
        }
        if let Some(path) = &asset.path {
            if !is_safe_relative_asset_path(path) {
                push_issue(
                    &mut issues,
                    "error",
                    format!("assets.{asset_id}.path"),
                    format!("Unsafe asset path '{path}' in asset '{asset_id}'"),
                    None,
                    Some("path_traversal"),
                    Some("Use a relative path without '..', leading '/' or '\\', or Windows drive prefixes.".to_string()),
                );
            }
        }
        if let Some(hash) = &asset.sha256 {
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                push_issue(
                    &mut issues,
                    "error",
                    format!("assets.{asset_id}.sha256"),
                    format!("Invalid SHA-256 hex digest in asset '{asset_id}'"),
                    None,
                    Some("invalid_sha256"),
                    Some("Provide a 64-character hexadecimal SHA-256 digest.".to_string()),
                );
            }
        }
        match asset.kind {
            AssetKindV2::ScultaSource => {
                let has_source = asset
                    .source
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                let has_path = asset.path.as_deref().is_some_and(|p| !p.trim().is_empty());
                if !has_source && !has_path {
                    push_issue(
                        &mut issues,
                        "error",
                        format!("assets.{asset_id}"),
                        format!("ScultaSource asset '{asset_id}' requires 'source' or relative 'path'"),
                        None,
                        Some("invalid_asset"),
                        Some("Provide Sculta DSL text in 'source' or a relative '.sculta' file in 'path'.".to_string()),
                    );
                }
            }
            AssetKindV2::GlbInline => {
                if !asset
                    .source
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
                {
                    push_issue(
                        &mut issues,
                        "error",
                        format!("assets.{asset_id}.source"),
                        format!("GlbInline asset '{asset_id}' requires base64 GLB payload in 'source'"),
                        None,
                        Some("invalid_asset"),
                        None,
                    );
                }
            }
            AssetKindV2::GlbPath => {
                if !asset.path.as_deref().is_some_and(|p| !p.trim().is_empty()) {
                    push_issue(
                        &mut issues,
                        "error",
                        format!("assets.{asset_id}.path"),
                        format!("GlbPath asset '{asset_id}' requires a relative 'path'"),
                        None,
                        Some("invalid_asset"),
                        None,
                    );
                }
            }
            AssetKindV2::RigClip => {
                if asset.rig.is_none() && asset.clips.is_empty() {
                    push_issue(
                        &mut issues,
                        "error",
                        format!("assets.{asset_id}"),
                        format!("RigClip asset '{asset_id}' requires 'rig' and/or 'clips'"),
                        None,
                        Some("invalid_asset"),
                        None,
                    );
                }
            }
        }
    }

    let scenes = film.merged_scenes();
    let default_backend = film
        .render_defaults
        .as_ref()
        .and_then(|d| d.backend)
        .unwrap_or(RenderBackendKind::Sdf);

    let mut seen_shots = HashSet::new();
    let mut shot_ids_in_cut = HashSet::new();
    let mut total_frames: u32 = 0;

    for (idx, shot) in film.cut.shots.iter().enumerate() {
        shot_ids_in_cut.insert(shot.id.clone());
        if !seen_shots.insert(shot.id.clone()) {
            push_issue(
                &mut issues,
                "error",
                format!("cut.shots[{idx}].id"),
                format!("Duplicate shot id '{}'", shot.id),
                Some(shot.id.clone()),
                None,
                None,
            );
        }
        if shot.frames == 0 {
            push_issue(
                &mut issues,
                "error",
                format!("cut.shots[{idx}].frames"),
                format!("Shot '{}' must have frames > 0", shot.id),
                Some(shot.id.clone()),
                None,
                None,
            );
        }
        total_frames = total_frames.saturating_add(shot.frames);

        let sb_opt = film.shot_backends.get(&shot.id);
        let backend = sb_opt.map(|s| s.backend).unwrap_or(default_backend);
        let linked_scene = scenes.get(&shot.scene_id);

        match backend {
            RenderBackendKind::Sdf => {
                if linked_scene.is_none() {
                    push_issue(
                        &mut issues,
                        "error",
                        format!("cut.shots[{idx}].scene_id"),
                        format!("Missing scene_id '{}' for SDF shot '{}'", shot.scene_id, shot.id),
                        Some(shot.id.clone()),
                        Some("missing_scene"),
                        Some(format!("Add scene '{}' to film.scenes or switch shot_backends.{} to jolteon_cpu.", shot.scene_id, shot.id)),
                    );
                }
                if let Some(sb) = sb_opt {
                    if sb.asset_id.is_some() || sb.clip_id.is_some() || !sb.poses.is_empty() {
                        push_issue(
                            &mut issues,
                            "error",
                            format!("shot_backends.{}", shot.id),
                            format!(
                                "Shot '{}' mixes SDF backend with mesh/rig asset bindings",
                                shot.id
                            ),
                            Some(shot.id.clone()),
                            Some("mixed_sdf_and_mesh"),
                            Some("Split SDF objects and mesh/Sculta assets into separate shots, or set backend to jolteon_cpu with an empty SDF scene.".to_string()),
                        );
                    }
                }
            }
            RenderBackendKind::JolteonCpu => {
                if let Some(scene) = linked_scene {
                    if !scene.objects.is_empty() {
                        push_issue(
                            &mut issues,
                            "error",
                            format!("shot_backends.{}", shot.id),
                            format!(
                                "Shot '{}' mixes Jolteon CPU mesh backend with {} SDF objects in scene '{}'",
                                shot.id,
                                scene.objects.len(),
                                scene.id
                            ),
                            Some(shot.id.clone()),
                            Some("mixed_sdf_and_mesh"),
                            Some("Remove SDF objects from the shot's scene or split SDF and mesh elements into separate shots.".to_string()),
                        );
                    }
                }
                match sb_opt.and_then(|s| s.asset_id.as_deref()) {
                    Some(asset_id) if !asset_id.trim().is_empty() => {
                        if !film.assets.contains_key(asset_id) {
                            push_issue(
                                &mut issues,
                                "error",
                                format!("shot_backends.{}.asset_id", shot.id),
                                format!(
                                    "Shot '{}' references missing asset_id '{}'",
                                    shot.id, asset_id
                                ),
                                Some(shot.id.clone()),
                                Some("missing_asset"),
                                Some(format!("Define '{asset_id}' in film.assets.")),
                            );
                        } else if let Some(clip_id) = sb_opt.and_then(|s| s.clip_id.as_deref()) {
                            let asset = &film.assets[asset_id];
                            if !asset.clips.contains_key(clip_id) {
                                push_issue(
                                    &mut issues,
                                    "error",
                                    format!("shot_backends.{}.clip_id", shot.id),
                                    format!(
                                        "Shot '{}' references missing clip_id '{}' on asset '{}'",
                                        shot.id, clip_id, asset_id
                                    ),
                                    Some(shot.id.clone()),
                                    Some("missing_clip"),
                                    Some(format!("Add clip '{clip_id}' to asset '{asset_id}.clips'.")),
                                );
                            }
                        }
                    }
                    _ => {
                        push_issue(
                            &mut issues,
                            "error",
                            format!("shot_backends.{}.asset_id", shot.id),
                            format!("Jolteon CPU shot '{}' requires a non-empty asset_id", shot.id),
                            Some(shot.id.clone()),
                            Some("missing_asset"),
                            Some(format!("Set shot_backends.{}.asset_id to an entry in film.assets.", shot.id)),
                        );
                    }
                }
                if let Some(fill) = sb_opt.and_then(|s| s.fill) {
                    if !fill.is_finite() || !(0.0..=10.0).contains(&fill) {
                        push_issue(
                            &mut issues,
                            "error",
                            format!("shot_backends.{}.fill", shot.id),
                            format!("Invalid fill light value {fill} in shot '{}'", shot.id),
                            Some(shot.id.clone()),
                            Some("invalid_fill"),
                            Some("Set fill between 0.0 and 10.0.".to_string()),
                        );
                    }
                }
            }
        }
    }

    // Ensure every key in shot_backends corresponds to an actual shot in cut.shots
    for (shot_id, sb) in &film.shot_backends {
        if !shot_ids_in_cut.contains(shot_id) {
            push_issue(
                &mut issues,
                "error",
                format!("shot_backends.{shot_id}"),
                format!("shot_backends references unknown shot_id '{shot_id}' not present in cut.shots"),
                Some(shot_id.clone()),
                Some("unknown_shot_id"),
                Some(format!("Remove shot_backends.{shot_id} or add shot '{shot_id}' to cut.shots.")),
            );
            if let Some(asset_id) = &sb.asset_id {
                if !film.assets.contains_key(asset_id) {
                    push_issue(
                        &mut issues,
                        "error",
                        format!("shot_backends.{shot_id}.asset_id"),
                        format!("Unknown shot '{shot_id}' also references missing asset_id '{asset_id}'"),
                        Some(shot_id.clone()),
                        Some("missing_asset"),
                        None,
                    );
                }
            }
        }
    }

    if total_frames > MAX_FILM_V2_FRAMES {
        push_issue(
            &mut issues,
            "error",
            "cut.shots",
            format!(
                "Total frames {} exceeds v2 limit {} frames",
                total_frames, MAX_FILM_V2_FRAMES
            ),
            None,
            Some("frame_limit"),
            Some(format!("Keep total film frames <= {}.", MAX_FILM_V2_FRAMES)),
        );
    }

    // Validate scenes (duplicate part_id warnings + 80/20 Rhai sandbox dry-compile)
    validate_scenes_rhai_and_parts(scenes.values(), &mut issues);

    // Validate score tracks & strict audio sample_rate % fps == 0 sync
    validate_score_tracks(&film.score, &mut issues);

    let audio_sync_enabled = film
        .render_defaults
        .as_ref()
        .and_then(|d| d.audio_sync)
        .unwrap_or(true);
    if audio_sync_enabled && film.cut.fps > 0 {
        if film.score.sample_rate == 0 || film.score.sample_rate % film.cut.fps != 0 {
            push_issue(
                &mut issues,
                "error",
                "score.sample_rate",
                format!(
                    "Audio sample_rate {} must be divisible by cut.fps {} for frame-locked v2 sync",
                    film.score.sample_rate, film.cut.fps
                ),
                None,
                Some("audio_fps_sync"),
                Some(format!(
                    "Use a sample_rate divisible by {} (for example 48000 at 24 fps).",
                    film.cut.fps
                )),
            );
        }
    }

    let ok = !issues.iter().any(|i| i.severity == "error");
    let duration_sec = if film.cut.fps > 0 {
        total_frames as f32 / film.cut.fps as f32
    } else {
        0.0
    };
    let recommended_aac_preroll =
        compute_aac_preroll(total_frames, film.score.sample_rate, film.cut.fps);

    ValidationReport {
        ok,
        project_dir: film
            .project_id
            .clone()
            .unwrap_or_else(|| "film.json".to_string()),
        total_frames,
        duration_sec,
        recommended_aac_preroll,
        issues,
        schema_version: Some(film.version),
        revision: film.revision.clone(),
    }
}

/// Export JSON schemas including `FilmSpecV2`.
pub fn export_json_schemas_v2() -> serde_json::Value {
    serde_json::json!({
        "film_v2_schema": schemars::schema_for!(FilmSpecV2),
        "cut_schema": schemars::schema_for!(CutSpec),
        "scene_schema": schemars::schema_for!(crate::SceneFile),
        "score_schema": schemars::schema_for!(ScoreSpec),
    })
}
