use rhai::{Dynamic, Engine, Scope};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub mod v2;
pub use v2::*;

#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("I/O error reading {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("JSON parse error in {path}: {source}")]
    Json {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

/// Film optical grade matching Night Shift `common/print.cpp` finishing parameters.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct FilmGrade {
    pub ev: f32,
    pub contrast: f32,
    pub sat: f32,
    pub grain: f32,
    pub bloom: f32,
    pub fall: f32,
    pub temp: f32,
    pub black: f32,
    pub soft: f32,
}

impl Default for FilmGrade {
    fn default() -> Self {
        Self {
            ev: 0.0,
            contrast: 1.0,
            sat: 1.0,
            grain: 2.25,
            bloom: 0.044,
            fall: 0.052,
            temp: 0.0,
            black: 0.0012,
            soft: 0.065,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ShotCut {
    pub id: String,
    pub scene_id: String,
    pub frames: u32,
    pub grain_start: u32,
    pub fade_in: u32,
    pub fade_out: u32,
    pub raw: bool,
    pub label: Option<String>,
}

impl Default for ShotCut {
    fn default() -> Self {
        Self {
            id: "01".to_string(),
            scene_id: "scene-01".to_string(),
            frames: 48,
            grain_start: 0,
            fade_in: 0,
            fade_out: 0,
            raw: false,
            label: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct CutSpec {
    pub title: String,
    pub size: [u32; 2],
    pub fps: u32,
    pub crf: f32,
    pub aac_preroll: u32,
    pub grade: FilmGrade,
    pub shots: Vec<ShotCut>,
}

impl Default for CutSpec {
    fn default() -> Self {
        Self {
            title: "Untitled Cine3D Film".to_string(),
            size: [1280, 720],
            fps: 24,
            crf: 16.5,
            aac_preroll: 0,
            grade: FilmGrade::default(),
            shots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CameraMode {
    Track,
    PushIn,
    Orbit,
    DollyZoom,
    Static,
}

impl Default for CameraMode {
    fn default() -> Self {
        Self::Orbit
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EasingKind {
    Linear,
    Smoothstep,
    EaseInOut,
}

impl Default for EasingKind {
    fn default() -> Self {
        Self::Smoothstep
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct CameraSpec {
    pub mode: CameraMode,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub look_at: [f32; 3],
    pub fov_deg: f32,
    pub roll_deg: f32,
    pub easing: EasingKind,
}

impl Default for CameraSpec {
    fn default() -> Self {
        Self {
            mode: CameraMode::Orbit,
            from: [0.0, 2.2, 6.5],
            to: [2.4, 2.0, 5.8],
            look_at: [0.0, 1.0, 0.0],
            fov_deg: 45.0,
            roll_deg: 0.0,
            easing: EasingKind::Smoothstep,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Auto,
    WetAsphalt,
    Granite,
    Concrete,
    Brick,
    Wood,
    Water,
    Glass,
    WindowGrid,
    BrushedMetal,
    Foliage,
    Ceramic,
    Plaster,
    EmissiveLens,
    MatteClay,
}

impl Default for SurfaceKind {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct BackgroundSpec {
    pub sky_zenith: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub ground_y: Option<f32>,
    /// `< 0.0` auto-infers rain intensity when the scene is dark/wet.
    pub rain_intensity: f32,
    pub ground_surface: SurfaceKind,
    pub haze_strength: f32,
}

impl Default for BackgroundSpec {
    fn default() -> Self {
        Self {
            sky_zenith: [0.12, 0.24, 0.48],
            sky_horizon: [0.92, 0.58, 0.34],
            fog_color: [0.82, 0.62, 0.48],
            fog_density: 0.015,
            ground_y: Some(0.0),
            rain_intensity: -1.0,
            ground_surface: SurfaceKind::Auto,
            haze_strength: 0.35,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LightKind {
    Directional,
    Point,
}

impl Default for LightKind {
    fn default() -> Self {
        Self::Directional
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct LightSpec {
    pub kind: LightKind,
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
}

impl Default for LightSpec {
    fn default() -> Self {
        Self {
            kind: LightKind::Directional,
            position: [-0.6, 0.55, -0.58],
            color: [1.0, 0.9, 0.78],
            intensity: 1.35,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveKind {
    Sphere,
    RoundBox,
    Cylinder,
    Torus,
    Plane,
    PrismLouvers,
    SplineTube,
}

impl Default for PrimitiveKind {
    fn default() -> Self {
        Self::RoundBox
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct MaterialSpec {
    pub color: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub emissive: [f32; 3],
    pub reflectivity: f32,
    pub surface: SurfaceKind,
    pub bump_strength: f32,
    /// `< 0.0` auto-infers surface wetness from reflectivity and wet-scene cues.
    pub wetness: f32,
    /// Smooth boolean SDF blend radius (`> 0.0` enables `smin`).
    pub blend_k: f32,
}

impl Default for MaterialSpec {
    fn default() -> Self {
        Self {
            color: [0.78, 0.78, 0.80],
            roughness: 0.4,
            metallic: 0.0,
            emissive: [0.0, 0.0, 0.0],
            reflectivity: 0.0,
            surface: SurfaceKind::Auto,
            bump_strength: 0.45,
            wetness: -1.0,
            blend_k: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(default)]
pub struct ObjectParams {
    pub radius: Option<f32>,
    pub minor_radius: Option<f32>,
    pub round: Option<f32>,
    pub fin_count: Option<u32>,
    pub fin_tilt_deg: Option<f32>,
    pub fin_spacing: Option<f32>,
    pub points: Option<Vec<[f32; 3]>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ObjectSpec {
    pub part_id: String,
    pub primitive: PrimitiveKind,
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale: [f32; 3],
    pub params: ObjectParams,
    pub material: MaterialSpec,
    /// Optional 80/20 sandboxed Rhai expression returning `[dx, dy, dz]` motion offset.
    pub motion_rhai: Option<String>,
    /// Optional 80/20 sandboxed Rhai expression returning `[r, g, b]` color modulation.
    pub material_rhai: Option<String>,
}

impl Default for ObjectSpec {
    fn default() -> Self {
        Self {
            part_id: "part-01".to_string(),
            primitive: PrimitiveKind::RoundBox,
            position: [0.0, 0.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            params: ObjectParams::default(),
            material: MaterialSpec::default(),
            motion_rhai: None,
            material_rhai: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct SceneSpec {
    pub id: String,
    pub name: String,
    pub style_preset: Option<String>,
    pub background: BackgroundSpec,
    pub camera: CameraSpec,
    pub lights: Vec<LightSpec>,
    pub objects: Vec<ObjectSpec>,
}

impl Default for SceneSpec {
    fn default() -> Self {
        Self {
            id: "scene-01".to_string(),
            name: "Main Scene".to_string(),
            style_preset: None,
            background: BackgroundSpec::default(),
            camera: CameraSpec::default(),
            lights: vec![LightSpec::default()],
            objects: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum SceneFile {
    Bundle { scenes: Vec<SceneSpec> },
    Single(SceneSpec),
}

impl SceneFile {
    pub fn into_scenes(self) -> Vec<SceneSpec> {
        match self {
            SceneFile::Bundle { scenes } => scenes,
            SceneFile::Single(s) => vec![s],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScoreTrackKind {
    Pad,
    Drone,
    Pulse,
    Chime,
    RainNoise,
    OceanNoise,
    Sweep,
}

impl Default for ScoreTrackKind {
    fn default() -> Self {
        Self::Pad
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ScoreTrack {
    pub id: Option<String>,
    pub kind: ScoreTrackKind,
    pub start_frame: u32,
    pub end_frame: u32,
    pub freq_hz: f32,
    pub gain: f32,
    pub pan: f32,
}

impl Default for ScoreTrack {
    fn default() -> Self {
        Self {
            id: None,
            kind: ScoreTrackKind::Pad,
            start_frame: 0,
            end_frame: 48,
            freq_hz: 220.0,
            gain: 0.2,
            pan: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ScoreSpec {
    pub sample_rate: u32,
    pub channels: u16,
    pub master_gain: f32,
    pub tracks: Vec<ScoreTrack>,
}

impl Default for ScoreSpec {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
            master_gain: 0.8,
            tracks: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProjectSpec {
    pub root_dir: PathBuf,
    pub cut: CutSpec,
    pub scenes: HashMap<String, SceneSpec>,
    pub score: ScoreSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub severity: String,
    pub field: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub ok: bool,
    pub project_dir: String,
    pub total_frames: u32,
    pub duration_sec: f32,
    pub recommended_aac_preroll: u32,
    pub issues: Vec<ValidationIssue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

pub fn new_sandboxed_rhai_engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(10_000);
    engine.set_max_expr_depths(16, 12);
    engine.register_fn("sin", |x: f64| x.sin());
    engine.register_fn("cos", |x: f64| x.cos());
    engine.register_fn("abs", |x: f64| x.abs());
    engine.register_fn("sqrt", |x: f64| x.max(0.0).sqrt());
    engine.register_fn("clamp", |x: f64, lo: f64, hi: f64| x.clamp(lo, hi));
    engine.register_fn("fract", |x: f64| x.fract());
    engine.register_fn("smoothstep", |e0: f64, e1: f64, x: f64| {
        let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    });
    engine
}

pub(crate) fn read_json_file<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, SchemaError> {
    let raw = fs::read_to_string(path).map_err(|source| SchemaError::Io {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_str(&raw).map_err(|source| SchemaError::Json {
        path: path.display().to_string(),
        source,
    })
}

pub fn load_project(dir: &Path) -> Result<ProjectSpec, SchemaError> {
    let cut: CutSpec = read_json_file(&dir.join("cut.json"))?;
    let scene_file: SceneFile = read_json_file(&dir.join("scene.json"))?;
    let score_path = dir.join("score.json");
    let score: ScoreSpec = if score_path.exists() {
        read_json_file(&score_path)?
    } else {
        ScoreSpec::default()
    };

    let mut scenes = HashMap::new();
    for scene in scene_file.into_scenes() {
        scenes.insert(scene.id.clone(), scene);
    }

    Ok(ProjectSpec {
        root_dir: dir.to_path_buf(),
        cut,
        scenes,
        score,
    })
}

pub fn compute_aac_preroll(total_frames: u32, sample_rate: u32, fps: u32) -> u32 {
    if fps == 0 {
        return 0;
    }
    let pairs_per_frame = (sample_rate / fps) as i64;
    let total_pairs = (total_frames as i64) * pairs_per_frame;
    ((-total_pairs).rem_euclid(1024)) as u32
}

pub(crate) fn validate_scenes_rhai_and_parts<'a>(
    scenes: impl Iterator<Item = &'a SceneSpec>,
    issues: &mut Vec<ValidationIssue>,
) {
    let engine = new_sandboxed_rhai_engine();
    for scene in scenes {
        let mut part_ids = HashSet::new();
        for obj in &scene.objects {
            if !part_ids.insert(obj.part_id.clone()) {
                issues.push(ValidationIssue {
                    severity: "warning".to_string(),
                    field: format!("scene.{}.objects", scene.id),
                    message: format!("Duplicate part_id '{}' in scene '{}'", obj.part_id, scene.id),
                    shot_id: None,
                    feature: None,
                    remediation: None,
                });
            }
            if let Some(expr) = &obj.motion_rhai {
                match engine.compile(expr) {
                    Ok(ast) => {
                        let mut scope = Scope::new();
                        scope.push("t", 0.5_f64);
                        scope.push("idx", 0_i64);
                        scope.push("x", obj.position[0] as f64);
                        scope.push("y", obj.position[1] as f64);
                        scope.push("z", obj.position[2] as f64);
                        if let Err(err) = engine.eval_ast_with_scope::<Dynamic>(&mut scope, &ast) {
                            issues.push(ValidationIssue {
                                severity: "error".to_string(),
                                field: format!("scene.{}.{}.motion_rhai", scene.id, obj.part_id),
                                message: format!("Rhai motion sandbox execution failed: {err}"),
                                shot_id: None,
                                feature: None,
                                remediation: None,
                            });
                        }
                    }
                    Err(err) => issues.push(ValidationIssue {
                        severity: "error".to_string(),
                        field: format!("scene.{}.{}.motion_rhai", scene.id, obj.part_id),
                        message: format!("Rhai motion syntax error: {err}"),
                        shot_id: None,
                        feature: None,
                        remediation: None,
                    }),
                }
            }
            if let Some(expr) = &obj.material_rhai {
                match engine.compile(expr) {
                    Ok(ast) => {
                        let mut scope = Scope::new();
                        scope.push("t", 0.5_f64);
                        scope.push("px", 0.0_f64);
                        scope.push("py", 0.0_f64);
                        scope.push("pz", 0.0_f64);
                        scope.push("ny", 1.0_f64);
                        if let Err(err) = engine.eval_ast_with_scope::<Dynamic>(&mut scope, &ast) {
                            issues.push(ValidationIssue {
                                severity: "error".to_string(),
                                field: format!("scene.{}.{}.material_rhai", scene.id, obj.part_id),
                                message: format!("Rhai material sandbox execution failed: {err}"),
                                shot_id: None,
                                feature: None,
                                remediation: None,
                            });
                        }
                    }
                    Err(err) => issues.push(ValidationIssue {
                        severity: "error".to_string(),
                        field: format!("scene.{}.{}.material_rhai", scene.id, obj.part_id),
                        message: format!("Rhai material syntax error: {err}"),
                        shot_id: None,
                        feature: None,
                        remediation: None,
                    }),
                }
            }
        }
    }
}

pub(crate) fn validate_score_tracks(score: &ScoreSpec, issues: &mut Vec<ValidationIssue>) {
    for (idx, tr) in score.tracks.iter().enumerate() {
        if tr.end_frame <= tr.start_frame {
            issues.push(ValidationIssue {
                severity: "error".to_string(),
                field: format!("score.tracks[{idx}]"),
                message: "end_frame must be greater than start_frame".to_string(),
                shot_id: None,
                feature: None,
                remediation: None,
            });
        }
    }
}

pub fn validate_project(dir: &Path) -> ValidationReport {
    let mut issues: Vec<ValidationIssue> = Vec::new();
    let project = match load_project(dir) {
        Ok(p) => p,
        Err(e) => {
            issues.push(ValidationIssue {
                severity: "error".to_string(),
                field: "project".to_string(),
                message: e.to_string(),
                shot_id: None,
                feature: None,
                remediation: None,
            });
            return ValidationReport {
                ok: false,
                project_dir: dir.display().to_string(),
                total_frames: 0,
                duration_sec: 0.0,
                recommended_aac_preroll: 0,
                issues,
                schema_version: None,
                revision: None,
            };
        }
    };

    if project.cut.size[0] < 64 || project.cut.size[1] < 48 {
        issues.push(ValidationIssue {
            severity: "error".to_string(),
            field: "cut.size".to_string(),
            message: "Resolution must be at least 64x48".to_string(),
            shot_id: None,
            feature: None,
            remediation: None,
        });
    }
    if project.cut.fps == 0 || project.cut.fps > 120 {
        issues.push(ValidationIssue {
            severity: "error".to_string(),
            field: "cut.fps".to_string(),
            message: "FPS must be between 1 and 120".to_string(),
            shot_id: None,
            feature: None,
            remediation: None,
        });
    }
    if project.cut.shots.is_empty() {
        issues.push(ValidationIssue {
            severity: "error".to_string(),
            field: "cut.shots".to_string(),
            message: "At least one shot is required in cut.json".to_string(),
            shot_id: None,
            feature: None,
            remediation: None,
        });
    }

    let mut seen_shots = HashSet::new();
    let mut total_frames: u32 = 0;
    for (idx, shot) in project.cut.shots.iter().enumerate() {
        if !seen_shots.insert(shot.id.clone()) {
            issues.push(ValidationIssue {
                severity: "error".to_string(),
                field: format!("cut.shots[{idx}].id"),
                message: format!("Duplicate shot id '{}'", shot.id),
                shot_id: None,
                feature: None,
                remediation: None,
            });
        }
        if shot.frames == 0 {
            issues.push(ValidationIssue {
                severity: "error".to_string(),
                field: format!("cut.shots[{idx}].frames"),
                message: format!("Shot '{}' must have frames > 0", shot.id),
                shot_id: None,
                feature: None,
                remediation: None,
            });
        }
        if !project.scenes.contains_key(&shot.scene_id) {
            issues.push(ValidationIssue {
                severity: "error".to_string(),
                field: format!("cut.shots[{idx}].scene_id"),
                message: format!("Missing scene_id '{}' in scene.json", shot.scene_id),
                shot_id: None,
                feature: None,
                remediation: None,
            });
        }
        total_frames = total_frames.saturating_add(shot.frames);
    }

    // Dry-compile and sandbox-evaluate every 80/20 Rhai script in scenes
    validate_scenes_rhai_and_parts(project.scenes.values(), &mut issues);
    validate_score_tracks(&project.score, &mut issues);

    let ok = !issues.iter().any(|i| i.severity == "error");
    let duration_sec = if project.cut.fps > 0 {
        total_frames as f32 / project.cut.fps as f32
    } else {
        0.0
    };
    let recommended_aac_preroll =
        compute_aac_preroll(total_frames, project.score.sample_rate, project.cut.fps);

    ValidationReport {
        ok,
        project_dir: dir.display().to_string(),
        total_frames,
        duration_sec,
        recommended_aac_preroll,
        issues,
        schema_version: None,
        revision: None,
    }
}

pub fn export_json_schemas() -> serde_json::Value {
    serde_json::json!({
        "cut_schema": schemars::schema_for!(CutSpec),
        "scene_schema": schemars::schema_for!(SceneFile),
        "score_schema": schemars::schema_for!(ScoreSpec),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_aac_preroll_and_schemas() {
        // 240 frames * 2000 pairs = 480,000 -> (-480000) mod 1024 = 256
        assert_eq!(compute_aac_preroll(240, 48_000, 24), 256);
        let schemas = export_json_schemas();
        assert!(schemas.get("cut_schema").is_some());
        assert!(schemas.get("scene_schema").is_some());
        assert!(schemas.get("score_schema").is_some());
    }

    #[test]
    fn enforces_rhai_sandbox_operation_limit() {
        let engine = new_sandboxed_rhai_engine();
        let ast = engine.compile("let a = 0; for i in 0..50000 { a += 1; } a").unwrap();
        let mut scope = Scope::new();
        let res = engine.eval_ast_with_scope::<Dynamic>(&mut scope, &ast);
        assert!(res.is_err(), "infinite/heavy loop must trip operation budget");
    }

    fn make_24_shot_v2_film() -> FilmSpecV2 {
        let mut shots = Vec::with_capacity(24);
        let mut shot_backends = std::collections::BTreeMap::new();
        let mut scenes = std::collections::BTreeMap::new();
        scenes.insert("sdf-scene".to_string(), SceneSpec {
            id: "sdf-scene".to_string(),
            ..SceneSpec::default()
        });
        for i in 0..24 {
            let id = format!("{:02}", i + 1);
            shots.push(ShotCut {
                id: id.clone(),
                scene_id: if i % 2 == 0 { "sdf-scene".to_string() } else { "mesh-empty".to_string() },
                frames: 117, // 24 * 117 = 2808 frames = 117s @ 24fps
                ..ShotCut::default()
            });
            if i % 2 == 1 {
                shot_backends.insert(
                    id,
                    ShotBackendSpec {
                        backend: RenderBackendKind::JolteonCpu,
                        profile: Some(RenderProfile::Fast),
                        asset_id: Some("stage".to_string()),
                        env: Some("studio_soft".to_string()),
                        fill: Some(0.95),
                        ..ShotBackendSpec::default()
                    },
                );
            }
        }
        let mut assets = std::collections::BTreeMap::new();
        assets.insert(
            "stage".to_string(),
            AssetSpecV2 {
                kind: AssetKindV2::ScultaSource,
                source: Some("units(\"mm\")\nbase = box(100, 70, 4, at=(0,0,2))".to_string()),
                units: Some("mm".to_string()),
                ..AssetSpecV2::default()
            },
        );
        FilmSpecV2 {
            version: 2,
            revision: Some("rev-001".to_string()),
            project_id: Some("film-24-shots".to_string()),
            cut: CutSpec {
                title: "24-shot v2 film".to_string(),
                size: [480, 270],
                fps: 24,
                shots,
                ..CutSpec::default()
            },
            scenes,
            scene: None,
            score: ScoreSpec {
                sample_rate: 48_000,
                channels: 2,
                master_gain: 0.8,
                tracks: vec![ScoreTrack {
                    id: Some("bed".to_string()),
                    kind: ScoreTrackKind::Pad,
                    start_frame: 0,
                    end_frame: 2808,
                    freq_hz: 220.0,
                    gain: 0.25,
                    pan: 0.0,
                }],
            },
            assets,
            shot_backends,
            render_defaults: Some(RenderDefaultsV2::default()),
        }
    }

    #[test]
    fn v1_project_converts_to_resolved_and_preserves_validation() {
        let dir = std::env::temp_dir().join(format!(
            "cine3d_schema_v1_compat_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cut = CutSpec {
            shots: vec![ShotCut {
                id: "01".to_string(),
                scene_id: "scene-01".to_string(),
                frames: 24,
                ..ShotCut::default()
            }],
            ..CutSpec::default()
        };
        let scene = SceneSpec::default();
        fs::write(dir.join("cut.json"), serde_json::to_string_pretty(&cut).unwrap()).unwrap();
        fs::write(dir.join("scene.json"), serde_json::to_string_pretty(&scene).unwrap()).unwrap();

        let report = validate_project(&dir);
        assert!(report.ok, "v1 validate_project failed: {:?}", report.issues);
        assert_eq!(report.total_frames, 24);
        assert!(report.schema_version.is_none());
        let json = serde_json::to_value(&report).unwrap();
        assert!(json.get("schema_version").is_none());

        let v1 = load_project(&dir).unwrap();
        let resolved = v1.into_resolved();
        assert_eq!(resolved.schema_version, 1);
        assert!(resolved.revision.is_none());
        assert!(resolved.assets.is_empty());
        assert_eq!(resolved.backend_for_shot("01"), RenderBackendKind::Sdf);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v2_24_shot_117s_24fps_48khz_validates_and_resolves() {
        let film = make_24_shot_v2_film();
        let report = validate_film_v2(&film);
        assert!(report.ok, "expected valid 24-shot film: {:?}", report.issues);
        assert_eq!(report.total_frames, 2_808);
        assert!((report.duration_sec - 117.0).abs() < 1e-4);
        assert_eq!(report.schema_version, Some(2));
        assert_eq!(report.revision.as_deref(), Some("rev-001"));

        let resolved = film.into_resolved();
        assert_eq!(resolved.schema_version, 2);
        assert_eq!(resolved.revision.as_deref(), Some("rev-001"));
        assert!(resolved.assets.contains_key("stage"));
        assert_eq!(resolved.backend_for_shot("01"), RenderBackendKind::Sdf);
        assert_eq!(resolved.backend_for_shot("02"), RenderBackendKind::JolteonCpu);
        assert_eq!(resolved.cut.shots.len(), 24);
    }

    #[test]
    fn v2_rejects_invalid_versions_missing_assets_and_unknown_shots() {
        let mut film = make_24_shot_v2_film();
        film.version = 1;
        let rep = validate_film_v2(&film);
        assert!(!rep.ok);
        assert!(rep.issues.iter().any(|i| i.feature.as_deref() == Some("schema_version")));

        // Omitted "version" in raw JSON must fail version == 2 check
        let parsed: FilmSpecV2 = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed.version, 0);
        assert!(!validate_film_v2(&parsed).ok);

        // Missing asset reference
        let mut film = make_24_shot_v2_film();
        film.shot_backends.get_mut("02").unwrap().asset_id = Some("nonexistent".to_string());
        let rep = validate_film_v2(&film);
        assert!(!rep.ok);
        assert!(rep.issues.iter().any(|i| {
            i.feature.as_deref() == Some("missing_asset") && i.shot_id.as_deref() == Some("02")
        }));

        // Unknown shot_id in shot_backends
        let mut film = make_24_shot_v2_film();
        film.shot_backends.insert("99".to_string(), ShotBackendSpec::default());
        let rep = validate_film_v2(&film);
        assert!(!rep.ok);
        assert!(rep.issues.iter().any(|i| {
            i.feature.as_deref() == Some("unknown_shot_id") && i.shot_id.as_deref() == Some("99")
        }));
    }

    #[test]
    fn v2_rejects_path_traversal_prefixes_and_drives() {
        for bad in [
            "../secret.glb",
            "assets/../../etc/passwd",
            "/abs/path.glb",
            "\\unc\\share\\mesh.glb",
            "C:\\Windows\\mesh.glb",
            "d:/data/mesh.glb",
        ] {
            assert!(!is_safe_relative_asset_path(bad), "expected unsafe: {bad}");
            let mut film = make_24_shot_v2_film();
            film.assets.insert(
                "bad_glb".to_string(),
                AssetSpecV2 {
                    kind: AssetKindV2::GlbPath,
                    path: Some(bad.to_string()),
                    ..AssetSpecV2::default()
                },
            );
            let rep = validate_film_v2(&film);
            assert!(!rep.ok, "expected failure for path '{bad}'");
            assert!(
                rep.issues.iter().any(|i| i.feature.as_deref() == Some("path_traversal")),
                "missing path_traversal feature for '{bad}': {:?}",
                rep.issues
            );
        }
        assert!(is_safe_relative_asset_path("assets/models/mam.glb"));
    }

    #[test]
    fn v2_rejects_mixed_sdf_and_mesh_with_structured_error() {
        // Case 1: JolteonCpu shot pointing to a SceneSpec that contains SDF objects
        let mut film = make_24_shot_v2_film();
        film.scenes.insert(
            "mixed-scene".to_string(),
            SceneSpec {
                id: "mixed-scene".to_string(),
                objects: vec![ObjectSpec::default()],
                ..SceneSpec::default()
            },
        );
        film.cut.shots[1].scene_id = "mixed-scene".to_string();
        let rep = validate_film_v2(&film);
        assert!(!rep.ok);
        let issue = rep
            .issues
            .iter()
            .find(|i| i.feature.as_deref() == Some("mixed_sdf_and_mesh"))
            .expect("expected mixed_sdf_and_mesh issue");
        assert_eq!(issue.shot_id.as_deref(), Some("02"));
        assert!(issue.remediation.as_deref().is_some_and(|r| !r.is_empty()));

        // Case 2: Sdf shot with asset_id binding
        let mut film2 = make_24_shot_v2_film();
        film2.shot_backends.insert(
            "01".to_string(),
            ShotBackendSpec {
                backend: RenderBackendKind::Sdf,
                asset_id: Some("stage".to_string()),
                ..ShotBackendSpec::default()
            },
        );
        let rep2 = validate_film_v2(&film2);
        assert!(!rep2.ok);
        assert!(rep2.issues.iter().any(|i| {
            i.feature.as_deref() == Some("mixed_sdf_and_mesh")
                && i.shot_id.as_deref() == Some("01")
                && i.remediation.is_some()
        }));
    }

    #[test]
    fn v2_rejects_non_divisible_audio_sample_rate() {
        let mut film = make_24_shot_v2_film();
        film.score.sample_rate = 44_100; // 44100 % 24 != 0
        let rep = validate_film_v2(&film);
        assert!(!rep.ok);
        assert!(rep
            .issues
            .iter()
            .any(|i| i.feature.as_deref() == Some("audio_fps_sync")));
    }
}
