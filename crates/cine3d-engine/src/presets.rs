use cine3d_schema::{
    compute_aac_preroll, validate_project, BackgroundSpec, CameraMode, CameraSpec, CutSpec,
    EasingKind, FilmGrade, LightKind, LightSpec, MaterialSpec, ObjectParams, ObjectSpec,
    PrimitiveKind, SceneFile, SceneSpec, ScoreSpec, ScoreTrack, ScoreTrackKind, ShotCut,
    ValidationReport,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const UPSTREAM_630_JSON: &str = include_str!("../../../data/cpp3d-styles-630.json");

#[derive(Debug, Clone, Deserialize)]
struct RawUpstreamStyle {
    n: u32,
    id: String,
    name: String,
    collection: String,
    family: String,
    mood: String,
    scale: String,
    camera: String,
    light: String,
    movement: String,
    colour: String,
    signature: String,
    classic: Option<String>,
    adapt_title: Option<String>,
    adapt_note: Option<String>,
    #[serde(default)]
    adapt_terms: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylePreset {
    pub id: String,
    pub number: Option<u32>,
    pub upstream_id: Option<String>,
    pub name: String,
    pub style_ref: String,
    pub dau_faculty: String,
    pub collection: String,
    pub family: String,
    pub mood: String,
    pub scale: String,
    pub light: String,
    pub movement: String,
    pub colour: String,
    pub classic: Option<String>,
    pub signature: String,
    pub adapt_note: Option<String>,
    pub keywords: Vec<String>,
    pub camera_mode: CameraMode,
    pub sky_zenith: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub grade: FilmGrade,
    pub rhai_hint: String,
    pub prompt_template: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleFilter {
    pub query: Option<String>,
    pub family: Option<String>,
    pub mood: Option<String>,
    pub light: Option<String>,
    pub camera: Option<String>,
    pub movement: Option<String>,
    pub scale: Option<String>,
    pub collection: Option<String>,
    pub classic_only: bool,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyBucket {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleTaxonomy {
    pub total: usize,
    pub dau_presets: usize,
    pub cpp3d_styles: usize,
    pub classics: usize,
    pub families: Vec<TaxonomyBucket>,
    pub moods: Vec<TaxonomyBucket>,
    pub lights: Vec<TaxonomyBucket>,
    pub cameras: Vec<TaxonomyBucket>,
    pub movements: Vec<TaxonomyBucket>,
    pub scales: Vec<TaxonomyBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScaffoldReport {
    pub ok: bool,
    pub project_dir: String,
    pub style_id: String,
    pub style_number: Option<u32>,
    pub style_name: String,
    pub title: String,
    pub shots: u32,
    pub total_frames: u32,
    pub duration_sec: f32,
    pub files: Vec<String>,
    pub validation: ValidationReport,
}

fn map_camera_mode(camera_label: &str) -> CameraMode {
    let c = camera_label.to_lowercase();
    if c.contains("locked") {
        CameraMode::Static
    } else if c.contains("push") || c.contains("pull") {
        CameraMode::PushIn
    } else if c.contains("focus") || c.contains("handheld") {
        CameraMode::DollyZoom
    } else if c.contains("orbit") || c.contains("tilt") || c.contains("overhead") {
        CameraMode::Orbit
    } else {
        CameraMode::Track
    }
}

fn map_dau_faculty(family: &str, collection: &str) -> &'static str {
    match family {
        "Architecture" => "Khoa Kiến trúc & Quy hoạch",
        "Optics" | "Cinematography" => "Khoa Truyền thông & Kiến trúc / Đô thị",
        "Science" => "Khoa CNTT / Điện – Điện tử / Khoa học Cơ bản",
        "Materials" | "Sculpture" | "Paper" | "Craft" => "Khoa Xây dựng / Mỹ thuật Ứng dụng / Nội thất",
        "Graphics" | "Print" | "Textile" => "Khoa Thiết kế Đồ họa / Thời trang & Mỹ thuật",
        "Nature" | "Atmosphere" => "Khoa Du lịch / Môi trường / Hạ tầng Đô thị",
        _ => match collection {
            "Architecture" => "Khoa Kiến trúc",
            "Science" => "Khoa Kỹ thuật & Công nghệ",
            _ => "Liên ngành ĐH Kiến trúc Đà Nẵng (DAU)",
        },
    }
}

fn colour_accent_rgb(colour: &str) -> [f32; 3] {
    match colour.to_lowercase().as_str() {
        "red" | "crimson" => [0.88, 0.24, 0.22],
        "orange" | "amber" => [0.95, 0.56, 0.20],
        "yellow" | "gold" => [0.95, 0.78, 0.26],
        "green" | "emerald" => [0.22, 0.74, 0.44],
        "teal" | "cyan" => [0.16, 0.74, 0.76],
        "blue" | "indigo" => [0.26, 0.52, 0.92],
        "purple" | "violet" => [0.58, 0.34, 0.88],
        "pink" | "magenta" => [0.90, 0.38, 0.62],
        "brown" | "ochre" => [0.68, 0.46, 0.28],
        "black" | "charcoal" => [0.18, 0.20, 0.24],
        "white" | "silver" | "grey" | "gray" => [0.84, 0.86, 0.90],
        _ => [0.76, 0.68, 0.54],
    }
}

fn map_sky_and_grade(
    light: &str,
    mood: &str,
    colour: &str,
    _family: &str,
) -> ([f32; 3], [f32; 3], [f32; 3], f32, FilmGrade) {
    let accent = colour_accent_rgb(colour);
    let mut grade = FilmGrade::default();

    let (zenith, horizon, fog, fog_d) = match light.to_lowercase().as_str() {
        "night" => {
            grade.ev = 0.12;
            grade.contrast = 1.12;
            grade.sat = 1.14;
            grade.grain = 2.3;
            grade.bloom = 0.075;
            grade.fall = 0.072;
            grade.temp = -0.14;
            (
                [0.03, 0.06, 0.14],
                [0.14 + accent[0] * 0.14, 0.22 + accent[1] * 0.12, 0.34 + accent[2] * 0.18],
                [0.09, 0.13, 0.22],
                0.018,
            )
        }
        "sunset" => {
            grade.ev = 0.08;
            grade.contrast = 1.07;
            grade.sat = 1.10;
            grade.grain = 1.85;
            grade.bloom = 0.058;
            grade.temp = 0.24;
            ([0.14, 0.24, 0.50], [0.95, 0.56, 0.30], [0.84, 0.58, 0.42], 0.015)
        }
        "underwater" => {
            grade.contrast = 1.09;
            grade.sat = 1.10;
            grade.grain = 1.95;
            grade.bloom = 0.062;
            grade.fall = 0.082;
            grade.temp = -0.26;
            ([0.02, 0.11, 0.24], [0.10, 0.38, 0.50], [0.06, 0.24, 0.34], 0.024)
        }
        "chiaroscuro" => {
            grade.ev = 0.05;
            grade.contrast = 1.18;
            grade.sat = 0.94;
            grade.grain = 2.2;
            grade.bloom = 0.052;
            grade.fall = 0.09;
            ([0.04, 0.04, 0.06], [0.22, 0.20, 0.18], [0.14, 0.13, 0.12], 0.020)
        }
        "firelight" => {
            grade.ev = 0.06;
            grade.contrast = 1.12;
            grade.sat = 1.12;
            grade.grain = 2.15;
            grade.bloom = 0.068;
            grade.temp = 0.28;
            ([0.07, 0.04, 0.05], [0.46, 0.22, 0.12], [0.28, 0.14, 0.09], 0.019)
        }
        "emissive" => {
            grade.ev = 0.06;
            grade.contrast = 1.10;
            grade.sat = 1.16;
            grade.grain = 1.75;
            grade.bloom = 0.078;
            grade.temp = -0.06;
            (
                [0.05, 0.07, 0.14],
                [accent[0] * 0.32, accent[1] * 0.36, accent[2] * 0.46],
                [0.10, 0.12, 0.20],
                0.014,
            )
        }
        "backlit" => {
            grade.ev = 0.04;
            grade.contrast = 1.09;
            grade.bloom = 0.066;
            grade.temp = 0.10;
            ([0.22, 0.34, 0.52], [0.88, 0.78, 0.64], [0.76, 0.70, 0.60], 0.016)
        }
        "overcast" => {
            grade.ev = 0.03;
            grade.contrast = 0.98;
            grade.sat = 0.88;
            grade.grain = 1.5;
            grade.bloom = 0.030;
            grade.temp = -0.08;
            ([0.46, 0.52, 0.60], [0.74, 0.77, 0.82], [0.68, 0.72, 0.77], 0.020)
        }
        "false colour" => {
            grade.ev = 0.05;
            grade.contrast = 1.10;
            grade.sat = 1.25;
            grade.grain = 1.3;
            grade.bloom = 0.050;
            ([0.12, 0.08, 0.34], [0.22, 0.68, 0.78], [0.20, 0.40, 0.56], 0.012)
        }
        "studio" => {
            grade.ev = 0.04;
            grade.contrast = 1.04;
            grade.sat = 0.96;
            grade.grain = 1.25;
            grade.bloom = 0.032;
            grade.fall = 0.040;
            ([0.52, 0.60, 0.72], [0.86, 0.88, 0.92], [0.80, 0.82, 0.86], 0.010)
        }
        _ => {
            // Daylight / Reflected / Transmitted
            grade.ev = 0.05;
            grade.contrast = 1.05;
            grade.sat = 1.04;
            grade.grain = 1.55;
            grade.bloom = 0.044;
            (
                [0.24, 0.48, 0.82],
                [0.74 + accent[0] * 0.16, 0.82 + accent[1] * 0.10, 0.88],
                [0.72, 0.78, 0.86],
                0.012,
            )
        }
    };

    if mood.eq_ignore_ascii_case("Eerie") || mood.eq_ignore_ascii_case("Tense") {
        grade.contrast = (grade.contrast + 0.05).min(1.25);
        grade.grain = (grade.grain + 0.25).min(2.8);
    }

    (zenith, horizon, fog, fog_d, grade)
}

fn rhai_hint_for(movement: &str, light: &str) -> String {
    let m = movement.to_lowercase();
    let l = light.to_lowercase();
    if l == "night" || l == "reflected" || l == "underwater" {
        "motion_rhai: `[0.0, 0.08 * sin(t * 6.283 + idx), 0.0]` | material_rhai: `let r = 0.06 * sin(px * 4.0 + t * 6.283) * cos(pz * 3.5); [0.12 + r, 0.20 + r, 0.28 + r]`".into()
    } else if m == "turn" || m == "orbit" || m == "flight" {
        "motion_rhai: `[0.35 * sin(t * 6.283), 0.18 * (1.0 - cos(t * 3.14159)), 0.0]`".into()
    } else if m == "reveal" || m == "unfold" || m == "growth" {
        "motion_rhai: `[0.0, -0.4 + 0.4 * smoothstep(0.1, 0.85, t), 0.0]`".into()
    } else {
        "motion_rhai: `[0.25 * smoothstep(0.0, 1.0, t), 0.05 * sin(t * 6.283), 0.0]`".into()
    }
}

pub fn builtin_dau_presets() -> Vec<StylePreset> {
    vec![
        StylePreset {
            id: "danang-golden-hour".into(),
            number: None,
            upstream_id: None,
            name: "Nắng Chiều Sông Hàn · Lam Chắn Nắng 16.05°N".into(),
            style_ref: "Night Shift #01 Borrowed Light + Golden Sunset Glaze".into(),
            dau_faculty: "Khoa Kiến trúc & Quy hoạch".into(),
            collection: "Architecture".into(),
            family: "Architecture".into(),
            mood: "Warm Sunset".into(),
            scale: "Building".into(),
            light: "Sunset".into(),
            movement: "Reveal".into(),
            colour: "Amber".into(),
            classic: Some("DAU Architecture".into()),
            signature: "Nắng xiên hướng Tây qua hệ 9 thanh lam nhôm và sân nước phản chiếu.".into(),
            adapt_note: None,
            keywords: vec![
                "kien truc".into(),
                "lam chan nang".into(),
                "da nang".into(),
                "golden hour".into(),
                "sunset".into(),
                "louver".into(),
                "sun".into(),
            ],
            camera_mode: CameraMode::Orbit,
            sky_zenith: [0.12, 0.25, 0.52],
            sky_horizon: [0.95, 0.58, 0.30],
            fog_color: [0.84, 0.62, 0.46],
            fog_density: 0.014,
            grade: FilmGrade {
                ev: 0.08,
                contrast: 1.06,
                sat: 1.08,
                grain: 1.85,
                bloom: 0.055,
                fall: 0.052,
                temp: 0.22,
                black: 0.0012,
                soft: 0.07,
            },
            rhai_hint: "motion_rhai: `[0.0, 0.04 * sin(t * 6.28318), 0.0]`".into(),
            prompt_template: "Dựng cảnh kiến trúc Đà Nẵng 16:30 nắng chiều (preset danang-golden-hour), dùng prism_louvers + sân nước phản chiếu.".into(),
        },
        StylePreset {
            id: "night-shift-wet-neon".into(),
            number: None,
            upstream_id: None,
            name: "Night Shift #503 · Mặt Đường Ướt & Đèn Phố Đêm".into(),
            style_ref: "cpp-3d-styles #503 Wet streets at night".into(),
            dau_faculty: "Khoa Cầu đường & Đô thị".into(),
            collection: "Cinematography".into(),
            family: "Cinematography".into(),
            mood: "Dreamlike".into(),
            scale: "Street".into(),
            light: "Night".into(),
            movement: "Turn".into(),
            colour: "Blue".into(),
            classic: Some("Night Shift".into()),
            signature: "Đêm mưa mặt nhựa phản quang mạnh, bloom đèn cao áp và hạt phim điện ảnh.".into(),
            adapt_note: None,
            keywords: vec![
                "night".into(),
                "rain".into(),
                "wet".into(),
                "neon".into(),
                "cau duong".into(),
                "do thi".into(),
                "503".into(),
            ],
            camera_mode: CameraMode::Track,
            sky_zenith: [0.03, 0.05, 0.11],
            sky_horizon: [0.14, 0.20, 0.30],
            fog_color: [0.09, 0.12, 0.20],
            fog_density: 0.018,
            grade: FilmGrade {
                ev: 0.1,
                contrast: 1.12,
                sat: 1.15,
                grain: 2.35,
                bloom: 0.075,
                fall: 0.075,
                temp: -0.15,
                black: 0.002,
                soft: 0.065,
            },
            rhai_hint: rhai_hint_for("Turn", "Night"),
            prompt_template: "Dùng preset #503 Wet streets at night / night-shift-wet-neon: mặt đường ướt phản chiếu đèn đèn pha/đèn tín hiệu trong đêm mưa.".into(),
        },
        StylePreset {
            id: "architectural-clay-blueprint".into(),
            number: None,
            upstream_id: None,
            name: "Parkour Clay Study · Khối Bê tông & Ánh sáng Studio".into(),
            style_ref: "cpp-3d-styles Parkour Clay / Maquette".into(),
            dau_faculty: "Khoa Kiến trúc & Nội thất & Xây dựng".into(),
            collection: "Architecture".into(),
            family: "Architecture".into(),
            mood: "Elegant".into(),
            scale: "Room".into(),
            light: "Studio".into(),
            movement: "Reveal".into(),
            colour: "White".into(),
            classic: Some("Parkour Clay".into()),
            signature: "Sa bàn trắng/bê tông sạch, ánh sáng bắc dịu, nhấn hình khối & kết cấu.".into(),
            adapt_note: None,
            keywords: vec![
                "clay".into(),
                "noi that".into(),
                "xay dung".into(),
                "maquette".into(),
                "parkour".into(),
                "structure".into(),
            ],
            camera_mode: CameraMode::PushIn,
            sky_zenith: [0.68, 0.76, 0.86],
            sky_horizon: [0.92, 0.93, 0.95],
            fog_color: [0.85, 0.87, 0.90],
            fog_density: 0.010,
            grade: FilmGrade {
                ev: 0.04,
                contrast: 1.03,
                sat: 0.85,
                grain: 1.15,
                bloom: 0.028,
                fall: 0.035,
                temp: 0.02,
                black: 0.0008,
                soft: 0.08,
            },
            rhai_hint: rhai_hint_for("Reveal", "Studio"),
            prompt_template: "Dùng preset architectural-clay-blueprint: mô hình sa bàn clay trắng/bê tông sạch chuyển sang cảnh có màu kiểu Parkour.".into(),
        },
        StylePreset {
            id: "logistics-tactile-teal".into(),
            number: None,
            upstream_id: None,
            name: "Tactile Pipeline · Khối Dữ liệu & Dây chuyền Cảng".into(),
            style_ref: "Night Shift #02 Automatic + Braun Hardware Look".into(),
            dau_faculty: "Khoa Kinh tế & CNTT & Điện – Điện tử".into(),
            collection: "Design".into(),
            family: "Graphics".into(),
            mood: "Kinetic".into(),
            scale: "Room".into(),
            light: "Studio".into(),
            movement: "Flow".into(),
            colour: "Teal".into(),
            classic: None,
            signature: "Kỹ thuật số rõ nét, độ tương phản cao, màu xanh teal – hổ phách đặc trưng.".into(),
            adapt_note: None,
            keywords: vec![
                "logistics".into(),
                "kinh te".into(),
                "cntt".into(),
                "hardware".into(),
                "data".into(),
                "automatic".into(),
            ],
            camera_mode: CameraMode::Track,
            sky_zenith: [0.07, 0.16, 0.24],
            sky_horizon: [0.22, 0.42, 0.46],
            fog_color: [0.15, 0.30, 0.36],
            fog_density: 0.012,
            grade: FilmGrade {
                ev: 0.05,
                contrast: 1.08,
                sat: 1.05,
                grain: 1.35,
                bloom: 0.04,
                fall: 0.045,
                temp: -0.05,
                black: 0.001,
                soft: 0.06,
            },
            rhai_hint: rhai_hint_for("Flow", "Studio"),
            prompt_template: "Dùng preset logistics-tactile-teal: khối công nghiệp Braun tactile màu teal – hổ phách chạy nhịp cơ học.".into(),
        },
        StylePreset {
            id: "deep-ocean-volumetric".into(),
            number: None,
            upstream_id: None,
            name: "Whale Fall #15 · Biển Sâu & Ánh sáng Khúc xạ".into(),
            style_ref: "Night Shift #15 Whale Fall".into(),
            dau_faculty: "Khoa Du lịch & Ngoại ngữ".into(),
            collection: "Nature".into(),
            family: "Optics".into(),
            mood: "Awe".into(),
            scale: "Monumental".into(),
            light: "Underwater".into(),
            movement: "Drift".into(),
            colour: "Cyan".into(),
            classic: Some("Whale Fall".into()),
            signature: "Tĩnh lặng, tia sáng xuyên tầng nước biển xanh thẳm, âm hưởng không gian.".into(),
            adapt_note: None,
            keywords: vec![
                "ocean".into(),
                "sea".into(),
                "du lich".into(),
                "whale".into(),
                "water".into(),
                "caustic".into(),
            ],
            camera_mode: CameraMode::DollyZoom,
            sky_zenith: [0.02, 0.09, 0.22],
            sky_horizon: [0.08, 0.34, 0.48],
            fog_color: [0.05, 0.22, 0.32],
            fog_density: 0.024,
            grade: FilmGrade {
                ev: 0.0,
                contrast: 1.1,
                sat: 1.12,
                grain: 2.0,
                bloom: 0.065,
                fall: 0.085,
                temp: -0.25,
                black: 0.0015,
                soft: 0.075,
            },
            rhai_hint: rhai_hint_for("Drift", "Underwater"),
            prompt_template: "Dùng preset deep-ocean-volumetric: ánh sáng khúc xạ đáy biển sâu kết hợp âm thanh ocean_noise & pad.".into(),
        },
    ]
}

fn convert_upstream_style(raw: RawUpstreamStyle) -> StylePreset {
    let cam_mode = map_camera_mode(&raw.camera);
    let (sky_zenith, sky_horizon, fog_color, fog_density, grade) =
        map_sky_and_grade(&raw.light, &raw.mood, &raw.colour, &raw.family);
    let rhai_hint = rhai_hint_for(&raw.movement, &raw.light);

    let mut keywords = vec![
        format!("#{}", raw.n),
        raw.n.to_string(),
        raw.id.to_lowercase(),
        raw.family.to_lowercase(),
        raw.collection.to_lowercase(),
        raw.mood.to_lowercase(),
        raw.light.to_lowercase(),
        raw.camera.to_lowercase(),
        raw.movement.to_lowercase(),
        raw.colour.to_lowercase(),
        raw.scale.to_lowercase(),
    ];
    for t in &raw.adapt_terms {
        keywords.push(t.to_lowercase());
    }

    let prompt_template = format!(
        "Dùng hiệu ứng #{num:03} \"{name}\" (id `{uid}`, họ {fam}, collection {col}): giữ mood {mood}, ánh sáng {light}, góc máy {cam}, chuyển động {mov}, tỷ lệ {scale}. Đặc trưng thị giác: {sig}. Dùng MCP scaffold_short_film(style_key=\"{num}\") rồi tinh chỉnh hình khối & {rhai}.",
        num = raw.n,
        name = raw.name,
        uid = raw.id,
        fam = raw.family,
        col = raw.collection,
        mood = raw.mood,
        light = raw.light,
        cam = raw.camera,
        mov = raw.movement,
        scale = raw.scale,
        sig = raw.signature,
        rhai = rhai_hint,
    );

    StylePreset {
        id: format!("style-{:03}", raw.n),
        number: Some(raw.n),
        upstream_id: Some(raw.id.clone()),
        name: format!("#{:03} · {}", raw.n, raw.name),
        style_ref: format!("cpp-3d-styles #{:03} ({}) — {}", raw.n, raw.id, raw.adapt_title.unwrap_or_else(|| raw.name.clone())),
        dau_faculty: map_dau_faculty(&raw.family, &raw.collection).into(),
        collection: raw.collection,
        family: raw.family,
        mood: raw.mood,
        scale: raw.scale,
        light: raw.light,
        movement: raw.movement,
        colour: raw.colour,
        classic: raw.classic,
        signature: raw.signature,
        adapt_note: raw.adapt_note,
        keywords,
        camera_mode: cam_mode,
        sky_zenith,
        sky_horizon,
        fog_color,
        fog_density,
        grade,
        rhai_hint,
        prompt_template,
    }
}

static ALL_PRESETS_CACHE: OnceLock<Vec<StylePreset>> = OnceLock::new();

pub fn all_style_presets() -> &'static [StylePreset] {
    ALL_PRESETS_CACHE
        .get_or_init(|| {
            let mut list = builtin_dau_presets();
            let raw: Vec<RawUpstreamStyle> = serde_json::from_str(UPSTREAM_630_JSON)
                .expect("embedded data/cpp3d-styles-630.json must be valid JSON");
            for item in raw {
                list.push(convert_upstream_style(item));
            }
            list
        })
        .as_slice()
}

pub fn get_style_recipe(key: &str) -> Option<StylePreset> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .trim_start_matches('#')
        .strip_prefix("style-")
        .unwrap_or(trimmed.trim_start_matches('#'));
    let parsed_num = stripped.parse::<u32>().ok();
    let lower = trimmed.to_lowercase();

    for p in all_style_presets() {
        if let Some(num) = parsed_num {
            if p.number == Some(num) {
                return Some(p.clone());
            }
        }
        if p.id.eq_ignore_ascii_case(trimmed)
            || p.upstream_id.as_deref().map(|u| u.eq_ignore_ascii_case(trimmed)).unwrap_or(false)
            || p.name.to_lowercase() == lower
        {
            return Some(p.clone());
        }
    }

    // Fallback substring match on name
    all_style_presets()
        .iter()
        .find(|p| p.name.to_lowercase().contains(&lower))
        .cloned()
}

pub fn search_style_presets_filtered(filter: &StyleFilter) -> Vec<StylePreset> {
    let limit = if filter.limit == 0 { 8 } else { filter.limit.min(30) };
    let q = filter.query.as_deref().unwrap_or("").trim().to_lowercase();
    let q_num = q
        .trim_start_matches('#')
        .strip_prefix("style-")
        .unwrap_or(q.trim_start_matches('#'))
        .parse::<u32>()
        .ok();
    let terms: Vec<&str> = q.split_whitespace().collect();

    let matches_field = |val: &str, expected: &Option<String>| -> bool {
        match expected {
            Some(ex) if !ex.trim().is_empty() => val.to_lowercase().contains(&ex.trim().to_lowercase()),
            _ => true,
        }
    };

    let mut scored: Vec<(i32, &StylePreset)> = all_style_presets()
        .iter()
        .filter(|p| {
            if filter.classic_only && p.classic.is_none() {
                return false;
            }
            matches_field(&p.family, &filter.family)
                && matches_field(&p.mood, &filter.mood)
                && matches_field(&p.light, &filter.light)
                && matches_field(&format!("{:?}", p.camera_mode), &filter.camera)
                && matches_field(&p.movement, &filter.movement)
                && matches_field(&p.scale, &filter.scale)
                && matches_field(&p.collection, &filter.collection)
        })
        .filter_map(|p| {
            if terms.is_empty() {
                let classic_boost = if p.classic.is_some() { 2 } else { 0 };
                let dau_boost = if p.number.is_none() { 3 } else { 0 };
                return Some((classic_boost + dau_boost, p));
            }
            if let Some(n) = q_num {
                if p.number == Some(n) {
                    return Some((1000, p));
                }
            }
            if p.upstream_id.as_deref().map(|u| u.eq_ignore_ascii_case(&q)).unwrap_or(false)
                || p.id.eq_ignore_ascii_case(&q)
            {
                return Some((900, p));
            }

            let name_l = p.name.to_lowercase();
            let sig_l = p.signature.to_lowercase();
            let kw_l = p.keywords.join(" ").to_lowercase();
            let meta_l = format!(
                "{} {} {} {} {} {} {} {} {}",
                p.id,
                p.style_ref,
                p.dau_faculty,
                p.collection,
                p.family,
                p.mood,
                p.light,
                p.movement,
                p.adapt_note.as_deref().unwrap_or("")
            )
            .to_lowercase();

            let mut score = 0_i32;
            for t in &terms {
                if name_l.contains(t) {
                    score += 8;
                }
                if sig_l.contains(t) {
                    score += 5;
                }
                if kw_l.contains(t) {
                    score += 4;
                }
                if meta_l.contains(t) {
                    score += 2;
                }
            }
            if score > 0 {
                if p.classic.is_some() {
                    score += 2;
                }
                Some((score, p))
            } else {
                None
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.number.cmp(&b.1.number)));
    scored.into_iter().map(|(_, p)| p.clone()).take(limit).collect()
}

pub fn search_style_presets(query: &str, limit: usize) -> Vec<StylePreset> {
    let hits = search_style_presets_filtered(&StyleFilter {
        query: if query.trim().is_empty() {
            None
        } else {
            Some(query.to_string())
        },
        limit: limit.max(1),
        ..Default::default()
    });
    if hits.is_empty() {
        all_style_presets().iter().take(limit.max(1)).cloned().collect()
    } else {
        hits
    }
}

fn bucket_counts<'a, I: Iterator<Item = &'a str>>(iter: I) -> Vec<TaxonomyBucket> {
    let mut map: BTreeMap<String, usize> = BTreeMap::new();
    for s in iter {
        if !s.trim().is_empty() {
            *map.entry(s.to_string()).or_insert(0) += 1;
        }
    }
    let mut out: Vec<TaxonomyBucket> = map
        .into_iter()
        .map(|(name, count)| TaxonomyBucket { name, count })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    out
}

pub fn list_style_taxonomy() -> StyleTaxonomy {
    let all = all_style_presets();
    let dau_presets = all.iter().filter(|p| p.number.is_none()).count();
    let cpp3d_styles = all.len() - dau_presets;
    let classics = all.iter().filter(|p| p.number.is_some() && p.classic.is_some()).count();

    StyleTaxonomy {
        total: all.len(),
        dau_presets,
        cpp3d_styles,
        classics,
        families: bucket_counts(all.iter().filter(|p| p.number.is_some()).map(|p| p.family.as_str())),
        moods: bucket_counts(all.iter().filter(|p| p.number.is_some()).map(|p| p.mood.as_str())),
        lights: bucket_counts(all.iter().filter(|p| p.number.is_some()).map(|p| p.light.as_str())),
        cameras: bucket_counts(all.iter().filter(|p| p.number.is_some()).map(|p| match p.camera_mode {
            CameraMode::Track => "Track",
            CameraMode::PushIn => "PushIn",
            CameraMode::Orbit => "Orbit",
            CameraMode::DollyZoom => "DollyZoom",
            CameraMode::Static => "Static",
        })),
        movements: bucket_counts(all.iter().filter(|p| p.number.is_some()).map(|p| p.movement.as_str())),
        scales: bucket_counts(all.iter().filter(|p| p.number.is_some()).map(|p| p.scale.as_str())),
    }
}

pub fn scaffold_short_film(
    project_dir: &Path,
    style_key: &str,
    title_opt: Option<&str>,
    shot_count: u32,
    fps_opt: u32,
) -> anyhow::Result<ScaffoldReport> {
    let style = get_style_recipe(style_key)
        .or_else(|| search_style_presets(style_key, 1).into_iter().next())
        .or_else(|| get_style_recipe("503"))
        .expect("preset catalog non-empty");

    let shots_n = shot_count.clamp(1, 12);
    let fps = fps_opt.clamp(12, 60);
    let frames_per_shot = 48_u32;
    let total_frames = shots_n * frames_per_shot;
    let title = title_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Cine3D Film — {}", style.name));

    let accent = colour_accent_rgb(&style.colour);
    let is_night = matches!(
        style.light.to_lowercase().as_str(),
        "night" | "chiaroscuro" | "underwater" | "emissive" | "firelight"
    );
    let ground_wetness = if is_night || style.light.eq_ignore_ascii_case("Reflected") {
        0.65
    } else {
        0.18
    };

    let mut cut_shots = Vec::with_capacity(shots_n as usize);
    let mut scenes = Vec::with_capacity(shots_n as usize);

    for i in 0..shots_n {
        let idx = i as usize;
        let shot_id = format!("{:02}", i + 1);
        let scene_id = format!("shot-{:02}-{}", i + 1, style.id);
        cut_shots.push(ShotCut {
            id: shot_id.clone(),
            scene_id: scene_id.clone(),
            frames: frames_per_shot,
            grain_start: i * frames_per_shot,
            fade_in: if i == 0 { 6 } else { 0 },
            fade_out: if i + 1 == shots_n { 8 } else { 0 },
            raw: false,
            label: Some(match i % 3 {
                0 => format!("Shot {} · Thiết lập không gian ({})", shot_id, style.name),
                1 => format!("Shot {} · Điểm nhấn chuyển động ({})", shot_id, style.movement),
                _ => format!("Shot {} · Dư âm & góc máy {}", shot_id, style.light),
            }),
        });

        let (cam_mode, cam_from, cam_to, look_at) = match i % 3 {
            0 => (
                style.camera_mode,
                [4.4, 2.2, 6.4],
                [-1.4, 2.0, 5.8],
                [0.0, 1.1, -0.3],
            ),
            1 => (
                CameraMode::PushIn,
                [-2.2, 1.4, 5.2],
                [-0.6, 1.05, 2.8],
                [-0.1, 0.85, 0.0],
            ),
            _ => (
                CameraMode::Orbit,
                [-3.2, 2.5, 5.4],
                [3.4, 1.85, 5.1],
                [0.0, 1.15, -0.2],
            ),
        };

        let key_light_color = if style.light.eq_ignore_ascii_case("Sunset") || style.light.eq_ignore_ascii_case("Firelight") {
            [1.0, 0.80, 0.54]
        } else if is_night {
            [0.64, 0.82, 1.0]
        } else {
            [1.0, 0.96, 0.90]
        };

        let hero_primitive = match style.family.as_str() {
            "Architecture" | "Sculpture" => PrimitiveKind::PrismLouvers,
            "Optics" | "Science" | "Nature" => PrimitiveKind::Sphere,
            _ => PrimitiveKind::Torus,
        };

        let objects = vec![
            ObjectSpec {
                part_id: "stage-backdrop".into(),
                primitive: PrimitiveKind::RoundBox,
                position: [0.0, 1.5, -2.0],
                rotation_deg: [0.0, 0.0, 0.0],
                scale: [6.4, 3.0, 0.8],
                params: ObjectParams {
                    round: Some(0.06),
                    ..Default::default()
                },
                material: MaterialSpec {
                    color: if is_night { [0.16, 0.18, 0.24] } else { [0.80, 0.78, 0.74] },
                    roughness: 0.72,
                    metallic: 0.08,
                    emissive: [0.0, 0.0, 0.0],
                    reflectivity: 0.05,
                    ..Default::default()
                },
                motion_rhai: None,
                material_rhai: None,
            },
            ObjectSpec {
                part_id: "wet-reflecting-plane".into(),
                primitive: PrimitiveKind::RoundBox,
                position: [0.0, 0.03, 1.2],
                rotation_deg: [0.0, 0.0, 0.0],
                scale: [6.8, 0.06, 4.2],
                params: ObjectParams {
                    round: Some(0.015),
                    ..Default::default()
                },
                material: MaterialSpec {
                    color: [
                        0.10 + accent[0] * 0.12,
                        0.12 + accent[1] * 0.12,
                        0.16 + accent[2] * 0.14,
                    ],
                    roughness: if ground_wetness > 0.5 { 0.08 } else { 0.42 },
                    metallic: 0.12,
                    emissive: [0.0, 0.0, 0.0],
                    reflectivity: ground_wetness,
                    ..Default::default()
                },
                motion_rhai: None,
                material_rhai: Some(
                    "let r = 0.04 * sin(px * 4.2 + t * 6.283) * cos(pz * 3.8); [0.10 + r, 0.16 + r, 0.22 + r]".into(),
                ),
            },
            ObjectSpec {
                part_id: "hero-subject".into(),
                primitive: hero_primitive,
                position: [0.0, 1.05, 0.0],
                rotation_deg: [0.0, (idx as f32) * 14.0, 0.0],
                scale: if hero_primitive == PrimitiveKind::PrismLouvers {
                    [3.4, 1.9, 0.4]
                } else {
                    [1.1, 1.1, 1.1]
                },
                params: ObjectParams {
                    radius: Some(0.85),
                    minor_radius: Some(0.24),
                    fin_count: Some(8),
                    fin_tilt_deg: Some(28.0),
                    fin_spacing: Some(0.24),
                    ..Default::default()
                },
                material: MaterialSpec {
                    color: accent,
                    roughness: 0.22,
                    metallic: 0.72,
                    emissive: if is_night {
                        [accent[0] * 0.25, accent[1] * 0.25, accent[2] * 0.25]
                    } else {
                        [0.0, 0.0, 0.0]
                    },
                    reflectivity: 0.32,
                    ..Default::default()
                },
                motion_rhai: Some(if idx % 2 == 0 {
                    "[0.22 * sin(t * 6.28318), 0.10 * cos(t * 6.28318), 0.0]".into()
                } else {
                    "[0.35 * smoothstep(0.0, 0.85, t), 0.08 * sin(t * 6.28318), 0.0]".into()
                }),
                material_rhai: None,
            },
            ObjectSpec {
                part_id: "accent-beacon".into(),
                primitive: PrimitiveKind::Sphere,
                position: [-2.1, 0.65, 1.0],
                rotation_deg: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                params: ObjectParams {
                    radius: Some(0.45),
                    ..Default::default()
                },
                material: MaterialSpec {
                    color: [1.0, 0.78, 0.34],
                    roughness: 0.18,
                    metallic: 0.35,
                    emissive: if is_night { [0.95, 0.56, 0.18] } else { [0.16, 0.10, 0.04] },
                    reflectivity: 0.35,
                    ..Default::default()
                },
                motion_rhai: Some("[0.4 * sin(t * 3.14159), 0.0, 0.0]".into()),
                material_rhai: None,
            },
        ];

        scenes.push(SceneSpec {
            id: scene_id,
            name: format!("{} — Shot {}", style.name, shot_id),
            style_preset: Some(style.id.clone()),
            background: BackgroundSpec {
                sky_zenith: style.sky_zenith,
                sky_horizon: style.sky_horizon,
                fog_color: style.fog_color,
                fog_density: style.fog_density,
                ground_y: Some(0.0),
                rain_intensity: if ground_wetness > 0.4 { 0.55 } else { 0.0 },
                ..Default::default()
            },
            camera: CameraSpec {
                mode: cam_mode,
                from: cam_from,
                to: cam_to,
                look_at,
                fov_deg: 44.0,
                roll_deg: 0.0,
                easing: EasingKind::Smoothstep,
            },
            lights: vec![
                LightSpec {
                    kind: LightKind::Directional,
                    position: [-0.65, 0.55, 0.52],
                    color: key_light_color,
                    intensity: 3.1,
                },
                LightSpec {
                    kind: LightKind::Directional,
                    position: [0.60, 0.72, -0.34],
                    color: [0.58, 0.76, 1.0],
                    intensity: 1.35,
                },
                LightSpec {
                    kind: LightKind::Point,
                    position: [-1.8, 1.4, 1.4],
                    color: accent,
                    intensity: 2.8,
                },
            ],
            objects,
        });
    }

    let cut = CutSpec {
        title: title.clone(),
        size: [1280, 720],
        fps,
        crf: 16.5,
        aac_preroll: compute_aac_preroll(total_frames, 48_000, fps),
        grade: style.grade.clone(),
        shots: cut_shots,
    };

    let ambient_kind = if style.light.eq_ignore_ascii_case("Night") {
        ScoreTrackKind::RainNoise
    } else if style.light.eq_ignore_ascii_case("Underwater") {
        ScoreTrackKind::OceanNoise
    } else {
        ScoreTrackKind::Pad
    };
    let mut tracks = vec![
        ScoreTrack {
            id: Some("base-drone".into()),
            kind: ScoreTrackKind::Drone,
            start_frame: 0,
            end_frame: total_frames,
            freq_hz: 110.0,
            gain: 0.22,
            pan: 0.0,
        },
        ScoreTrack {
            id: Some("atmosphere".into()),
            kind: ambient_kind,
            start_frame: 0,
            end_frame: total_frames,
            freq_hz: 196.0,
            gain: 0.14,
            pan: -0.15,
        },
    ];
    for i in 0..shots_n {
        tracks.push(ScoreTrack {
            id: Some(format!("beat-chime-{:02}", i + 1)),
            kind: ScoreTrackKind::Chime,
            start_frame: i * frames_per_shot + 4,
            end_frame: ((i + 1) * frames_per_shot).min(total_frames),
            freq_hz: 392.0 + ((i % 3) as f32) * 65.0,
            gain: 0.16,
            pan: if i % 2 == 0 { -0.25 } else { 0.25 },
        });
    }
    let score = ScoreSpec {
        sample_rate: 48_000,
        channels: 2,
        master_gain: 0.80,
        tracks,
    };

    fs::create_dir_all(project_dir)?;
    let cut_path = project_dir.join("cut.json");
    let scene_path = project_dir.join("scene.json");
    let score_path = project_dir.join("score.json");
    fs::write(&cut_path, serde_json::to_string_pretty(&cut)? + "\n")?;
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&SceneFile::Bundle { scenes })? + "\n",
    )?;
    fs::write(&score_path, serde_json::to_string_pretty(&score)? + "\n")?;

    let validation = validate_project(project_dir);
    let mut files = vec![
        cut_path.display().to_string(),
        scene_path.display().to_string(),
        score_path.display().to_string(),
    ];
    if validation.ok {
        if let Ok(web_rep) = crate::web_player::export_web_cinema(project_dir, None) {
            files.push(web_rep.output_html);
        }
    }
    Ok(ScaffoldReport {
        ok: validation.ok,
        project_dir: project_dir.display().to_string(),
        style_id: style.id,
        style_number: style.number,
        style_name: style.name,
        title,
        shots: shots_n,
        total_frames,
        duration_sec: validation.duration_sec,
        files,
        validation,
    })
}

pub fn export_presets_sql() -> String {
    let mut sql = String::from(
        "CREATE TABLE IF NOT EXISTS style_presets (\n  id TEXT PRIMARY KEY,\n  number INTEGER,\n  name TEXT NOT NULL,\n  style_ref TEXT NOT NULL,\n  family TEXT NOT NULL,\n  mood TEXT NOT NULL,\n  light TEXT NOT NULL,\n  dau_faculty TEXT NOT NULL\n);\n",
    );
    for p in all_style_presets() {
        let esc = |s: &str| s.replace('\'', "''");
        let num_sql = p
            .number
            .map(|n| n.to_string())
            .unwrap_or_else(|| "NULL".to_string());
        sql.push_str(&format!(
            "INSERT OR REPLACE INTO style_presets (id, number, name, style_ref, family, mood, light, dau_faculty) VALUES ('{}', {}, '{}', '{}', '{}', '{}', '{}', '{}');\n",
            esc(&p.id),
            num_sql,
            esc(&p.name),
            esc(&p.style_ref),
            esc(&p.family),
            esc(&p.mood),
            esc(&p.light),
            esc(&p.dau_faculty)
        ));
    }
    sql
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_all_630_cpp3d_styles_plus_5_dau_presets() {
        let all = all_style_presets();
        assert_eq!(all.len(), 635);
        let tax = list_style_taxonomy();
        assert_eq!(tax.cpp3d_styles, 630);
        assert_eq!(tax.dau_presets, 5);
        assert_eq!(tax.classics, 100);
        assert_eq!(tax.families.len(), 15);
    }

    #[test]
    fn looks_up_and_filters_style_recipes_accurately() {
        let s503 = get_style_recipe("503").expect("#503 must exist");
        assert_eq!(s503.number, Some(503));
        assert_eq!(s503.upstream_id.as_deref(), Some("126c"));
        assert!(s503.name.contains("Wet streets at night"));

        assert_eq!(get_style_recipe("#503").unwrap().id, "style-503");
        assert_eq!(get_style_recipe("126c").unwrap().id, "style-503");

        let night_hits = search_style_presets_filtered(&StyleFilter {
            light: Some("Night".into()),
            limit: 10,
            ..Default::default()
        });
        assert!(!night_hits.is_empty());
        assert!(night_hits.iter().all(|s| s.light.eq_ignore_ascii_case("Night")));
    }

    #[test]
    fn scaffolds_valid_multi_shot_short_film() {
        let tmp = std::env::temp_dir().join(format!("cine3d-scaffold-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let report = scaffold_short_film(&tmp, "503", Some("Test Ferry"), 3, 24).unwrap();
        assert!(report.ok, "issues: {:?}", report.validation.issues);
        assert_eq!(report.style_number, Some(503));
        assert_eq!(report.total_frames, 144);
        assert!(tmp.join("cut.json").is_file());
        assert!(tmp.join("scene.json").is_file());
        assert!(tmp.join("score.json").is_file());
        let _ = fs::remove_dir_all(&tmp);
    }
}
