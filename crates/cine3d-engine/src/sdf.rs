use crate::math::{
    ease_t, fbm2, fbm3, noise2, rain_ripples, rotate_inv_euler, smin, value_noise2, Vec3,
};
use crate::script::CompiledSceneScripts;
use cine3d_schema::{
    CameraMode, LightKind, MaterialSpec, ObjectSpec, PrimitiveKind, SceneSpec, SurfaceKind,
};
use rayon::prelude::*;

struct EvalObject<'a> {
    spec: &'a ObjectSpec,
    pos: Vec3,
    bound_radius: f32,
    surface: SurfaceKind,
    wetness: f32,
}

struct Hit {
    t: f32,
    obj_idx: Option<usize>,
    is_ground: bool,
}

#[derive(Clone, Copy)]
struct SurfaceEval {
    albedo: Vec3,
    normal: Vec3,
    roughness: f32,
    metallic: f32,
    reflectivity: f32,
    wetness: f32,
    emissive: Vec3,
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn has_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

/// Automatically infers a photorealistic `SurfaceKind` from semantic `part_id`,
/// primitive geometry, and material cues when `mat.surface == SurfaceKind::Auto`.
pub fn infer_surface_kind(
    part_id: &str,
    primitive: PrimitiveKind,
    mat: &MaterialSpec,
    is_wet_scene: bool,
) -> SurfaceKind {
    if mat.surface != SurfaceKind::Auto {
        return mat.surface;
    }
    let id = part_id.to_ascii_lowercase();
    let em_lum = mat.emissive[0] * 0.25 + mat.emissive[1] * 0.65 + mat.emissive[2] * 0.10;
    if em_lum > 0.28 || has_any(&id, &["led", "neon", "beacon", "bulb", "glow", "lamp", "lantern", "sign", "headlight"]) {
        return SurfaceKind::EmissiveLens;
    }
    if has_any(&id, &["pot", "terracotta", "ceramic", "tile", "portal", "planter"]) {
        return SurfaceKind::Ceramic;
    }
    if has_any(&id, &["brick", "masonry"]) {
        return SurfaceKind::Brick;
    }
    if has_any(&id, &["tree", "bonsai", "foliage", "leaf", "canopy", "bush", "hedge", "shrub", "palm"]) {
        // Vertical brown cylinders inside tree assemblies represent bark/trunks
        if matches!(primitive, PrimitiveKind::Cylinder | PrimitiveKind::SplineTube)
            && mat.color[0] > mat.color[1] * 1.12
        {
            return SurfaceKind::Wood;
        }
        return SurfaceKind::Foliage;
    }
    if has_any(&id, &["water", "puddle", "sea", "ocean", "river", "lake", "pool", "pond", "canal"]) {
        return SurfaceKind::Water;
    }
    if has_any(&id, &["forecourt", "asphalt", "road", "street", "pavement", "runway", "lane"]) {
        return SurfaceKind::WetAsphalt;
    }
    if has_any(&id, &["step", "stair", "granite", "stone", "plaza", "landing", "cap", "curb", "terrace", "slab", "tread", "coping"]) {
        return SurfaceKind::Granite;
    }
    if has_any(&id, &["window", "curtain", "glazing", "facade_glass"]) {
        return SurfaceKind::WindowGrid;
    }
    if has_any(&id, &["glass", "mirror", "lens", "acrylic"]) {
        return SurfaceKind::Glass;
    }
    if has_any(&id, &["wall", "pier", "parapet", "concrete", "wing", "pillar", "column", "facade", "arch", "bridge", "beam", "deck"]) {
        return SurfaceKind::Concrete;
    }
    if has_any(&id, &["robot", "metal", "steel", "chrome", "rail", "iron", "alum", "frame", "pole", "wire", "drone", "hull", "louver", "chassis", "body"]) {
        return SurfaceKind::BrushedMetal;
    }
    if has_any(&id, &["wood", "trunk", "timber", "plank", "bench", "door", "log", "bark"]) {
        return SurfaceKind::Wood;
    }
    if has_any(&id, &["petal", "flower", "ribbon", "plaster", "stucco", "chalk"]) {
        return SurfaceKind::Plaster;
    }
    if mat.metallic >= 0.45 {
        return SurfaceKind::BrushedMetal;
    }
    if mat.reflectivity >= 0.35 && is_wet_scene {
        return SurfaceKind::WetAsphalt;
    }
    if mat.roughness >= 0.82 {
        return SurfaceKind::MatteClay;
    }
    SurfaceKind::Concrete
}

pub fn infer_scene_rain_and_wetness(scene: &SceneSpec) -> (bool, f32) {
    let sky_lum = scene.background.sky_zenith[0] * 0.22
        + scene.background.sky_zenith[1] * 0.70
        + scene.background.sky_zenith[2] * 0.08;
    let has_wet_cue = scene.objects.iter().any(|o| {
        let id = o.part_id.to_ascii_lowercase();
        o.material.reflectivity >= 0.25
            || o.material.wetness > 0.2
            || has_any(&id, &["puddle", "rain", "wet", "gutter", "splash", "forecourt", "street"])
    });
    let is_wet = scene.background.rain_intensity > 0.05 || (sky_lum < 0.28 && has_wet_cue);
    let rain = if scene.background.rain_intensity >= 0.0 {
        scene.background.rain_intensity.clamp(0.0, 1.0)
    } else if is_wet {
        0.55
    } else {
        0.0
    };
    (is_wet, rain)
}

fn compute_bound_radius(obj: &ObjectSpec) -> f32 {
    let s = Vec3::from_arr(obj.scale);
    match obj.primitive {
        PrimitiveKind::Sphere => obj.params.radius.unwrap_or(1.0) * s.x.max(s.y).max(s.z) + 0.22,
        PrimitiveKind::RoundBox => {
            0.5 * (s.x * s.x + s.y * s.y + s.z * s.z).sqrt() + 0.12
        }
        PrimitiveKind::Cylinder => {
            let rad = obj.params.radius.unwrap_or(0.5) * s.x.max(s.z);
            let hh = s.y * 0.5;
            (rad * rad + hh * hh).sqrt() + 0.12
        }
        PrimitiveKind::Torus => {
            obj.params.radius.unwrap_or(1.0) * s.x + obj.params.minor_radius.unwrap_or(0.18) * s.y + 0.15
        }
        PrimitiveKind::Plane => 1.0e6,
        PrimitiveKind::PrismLouvers => {
            let fins = obj.params.fin_count.unwrap_or(8).clamp(1, 28) as f32;
            let spacing = obj.params.fin_spacing.unwrap_or(0.28).max(0.05);
            let total_h = fins * spacing;
            0.5 * (s.x * s.x + total_h * total_h + s.z * s.z).sqrt() + 0.35
        }
        PrimitiveKind::SplineTube => {
            let rad = obj.params.minor_radius.unwrap_or(0.12);
            let max_p = obj
                .params
                .points
                .as_ref()
                .map(|pts| pts.iter().map(|p| Vec3::from_arr(*p).len()).fold(0.5_f32, f32::max))
                .unwrap_or(1.5);
            max_p + rad + 0.25
        }
    }
}

#[inline]
fn sd_box(p: Vec3, b: Vec3) -> f32 {
    let q = p.abs() - b;
    let out = q.max_comp(0.0).len();
    let inside = q.x.max(q.y.max(q.z)).min(0.0);
    out + inside
}

#[inline]
fn sd_capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let denom = ba.dot(ba).max(1e-6);
    let h = (pa.dot(ba) / denom).clamp(0.0, 1.0);
    (pa - ba * h).len() - r
}

fn eval_object_sdf(p_world: Vec3, obj: &EvalObject<'_>) -> f32 {
    let diff = p_world - obj.pos;
    if obj.bound_radius < 1.0e5 {
        let bdist = diff.len() - obj.bound_radius;
        if bdist > 0.35 {
            return bdist;
        }
    }

    let mut p = rotate_inv_euler(diff, obj.spec.rotation_deg);
    let s = Vec3::from_arr(obj.spec.scale);

    let mut d = match obj.spec.primitive {
        PrimitiveKind::Sphere => {
            let r = obj.spec.params.radius.unwrap_or(1.0) * s.x.max(s.y).max(s.z);
            p.len() - r
        }
        PrimitiveKind::RoundBox => {
            let r = obj.spec.params.round.unwrap_or(0.04);
            let half = Vec3::new(
                (s.x * 0.5 - r).max(0.02),
                (s.y * 0.5 - r).max(0.02),
                (s.z * 0.5 - r).max(0.02),
            );
            sd_box(p, half) - r
        }
        PrimitiveKind::Cylinder => {
            let rad = obj.spec.params.radius.unwrap_or(0.5) * s.x;
            let half_h = s.y * 0.5;
            let d_xz = (p.x * p.x + p.z * p.z).sqrt() - rad;
            let d_y = p.y.abs() - half_h;
            d_xz.max(d_y).min(0.0) + (d_xz.max(0.0).powi(2) + d_y.max(0.0).powi(2)).sqrt()
        }
        PrimitiveKind::Torus => {
            let major = obj.spec.params.radius.unwrap_or(1.0) * s.x;
            let minor = obj.spec.params.minor_radius.unwrap_or(0.18) * s.y;
            let qx = (p.x * p.x + p.z * p.z).sqrt() - major;
            (qx * qx + p.y * p.y).sqrt() - minor
        }
        PrimitiveKind::Plane => p.y,
        PrimitiveKind::PrismLouvers => {
            let fins = obj.spec.params.fin_count.unwrap_or(8).clamp(1, 28) as i32;
            let tilt_deg = obj.spec.params.fin_tilt_deg.unwrap_or(32.0);
            let spacing = obj.spec.params.fin_spacing.unwrap_or(0.28).max(0.05);
            let total_h = (fins as f32) * spacing;
            let bound = sd_box(
                p,
                Vec3::new(s.x * 0.55 + 0.15, total_h * 0.55 + 0.25, s.z * 0.65 + 0.25),
            );
            if bound > 0.25 {
                return bound;
            }
            let fin_half = Vec3::new(s.x * 0.5, 0.022, s.z * 0.5);
            let tilt_rad = -tilt_deg.to_radians();
            let (st, ct) = tilt_rad.sin_cos();
            let start_y = -0.5 * ((fins - 1) as f32) * spacing;
            let mut min_d = 1e6_f32;
            for i in 0..fins {
                let fy = start_y + (i as f32) * spacing;
                let qy = p.y - fy;
                let ry = ct * qy - st * p.z;
                let rz = st * qy + ct * p.z;
                let df = sd_box(Vec3::new(p.x, ry, rz), fin_half) - 0.008;
                if df < min_d {
                    min_d = df;
                }
            }
            min_d
        }
        PrimitiveKind::SplineTube => {
            let rad = obj.spec.params.minor_radius.unwrap_or(0.12);
            let default_pts = vec![[-1.0, 0.0, 0.0], [0.0, 0.8, 0.0], [1.0, 0.0, 0.0]];
            let pts = obj.spec.params.points.as_deref().unwrap_or(&default_pts);
            if pts.len() < 2 {
                return p.len() - rad;
            }
            let mut min_d = 1e6_f32;
            for win in pts.windows(2) {
                let a = Vec3::from_arr(win[0]);
                let b = Vec3::from_arr(win[1]);
                let ds = sd_capsule(p, a, b, rad);
                if ds < min_d {
                    min_d = ds;
                }
            }
            min_d
        }
    };

    // Sculpted 3D botanical displacement on Foliage volumes so spheres read as leafy canopies
    if obj.surface == SurfaceKind::Foliage && d < 0.28 {
        let leaf = fbm3(p_world * 3.4, 3) - 0.48;
        let fine = fbm3(p_world * 9.5 + Vec3::new(4.2, -1.7, 8.1), 2) - 0.5;
        d = d * 0.88 - 0.16 * leaf - 0.045 * fine;
        p = Vec3::default();
        let _ = p;
    }

    d
}

fn eval_scene_sdf(p: Vec3, objects: &[EvalObject<'_>], ground_y: Option<f32>) -> (f32, Option<usize>, bool) {
    let mut best_d = 1e6_f32;
    let mut best_idx = None;
    let mut is_ground = false;

    if let Some(gy) = ground_y {
        let dg = p.y - gy;
        if dg < best_d {
            best_d = dg;
            is_ground = true;
        }
    }

    for (idx, obj) in objects.iter().enumerate() {
        let d = eval_object_sdf(p, obj);
        let k = obj.spec.material.blend_k;
        if k > 1e-4 && best_d < 1.0e5 {
            let hard_closer = d < best_d;
            best_d = smin(best_d, d, k);
            if hard_closer {
                best_idx = Some(idx);
                is_ground = false;
            }
        } else if d < best_d {
            best_d = d;
            best_idx = Some(idx);
            is_ground = false;
        }
    }

    (best_d, best_idx, is_ground)
}

fn estimate_normal(p: Vec3, objects: &[EvalObject<'_>], ground_y: Option<f32>) -> Vec3 {
    let e = 0.0025;
    let d0 = eval_scene_sdf(p + Vec3::new(e, -e, -e), objects, ground_y).0;
    let d1 = eval_scene_sdf(p + Vec3::new(-e, -e, e), objects, ground_y).0;
    let d2 = eval_scene_sdf(p + Vec3::new(-e, e, -e), objects, ground_y).0;
    let d3 = eval_scene_sdf(p + Vec3::new(e, e, e), objects, ground_y).0;
    (Vec3::new(e, -e, -e) * d0
        + Vec3::new(-e, -e, e) * d1
        + Vec3::new(-e, e, -e) * d2
        + Vec3::new(e, e, e) * d3)
        .norm()
}

#[inline]
fn triplanar_fbm2(p: Vec3, n: Vec3, scale: f32, octaves: u32) -> f32 {
    let ax = n.x.abs();
    let ay = n.y.abs();
    let az = n.z.abs();
    let wx = ax * ax;
    let wy = ay * ay;
    let wz = az * az;
    let inv = 1.0 / (wx + wy + wz).max(1e-4);
    let sx = fbm2(p.z * scale + 11.3, p.y * scale - 4.7, octaves);
    let sy = fbm2(p.x * scale - 3.1, p.z * scale + 7.9, octaves);
    let sz = fbm2(p.x * scale + 17.5, p.y * scale + 2.3, octaves);
    (sx * wx + sy * wy + sz * wz) * inv
}

fn surface_height_field(p: Vec3, n: Vec3, surface: SurfaceKind, bump_scale: f32) -> f32 {
    if bump_scale <= 0.001 {
        return 0.0;
    }
    match surface {
        SurfaceKind::Granite | SurfaceKind::Auto => {
            let macro_var = triplanar_fbm2(p, n, 2.4, 3);
            let fine_grit = triplanar_fbm2(p, n, 12.0, 2);
            let seam_x = (p.x / 1.35).fract().abs();
            let seam_z = (p.z / 1.35).fract().abs();
            let jx = smoothstep(0.0, 0.016, seam_x.min(1.0 - seam_x));
            let jz = smoothstep(0.0, 0.016, seam_z.min(1.0 - seam_z));
            let joint = (jx * jz).lerp(1.0, 1.0 - n.y.abs());
            (macro_var * 0.45 + fine_grit * 0.25 + joint * 0.30) * bump_scale
        }
        SurfaceKind::WetAsphalt => {
            let grit = fbm2(p.x * 20.0, p.z * 20.0, 3);
            let macro_undul = value_noise2(p.x * 0.85, p.z * 0.85) * 0.45;
            (grit * 0.50 + macro_undul) * bump_scale
        }
        SurfaceKind::Concrete | SurfaceKind::Plaster | SurfaceKind::MatteClay => {
            let grain = triplanar_fbm2(p, n, 3.8, 3);
            let fy = (p.y * 1.4).fract().abs();
            let form_line = smoothstep(0.0, 0.025, fy.min(1.0 - fy));
            (grain * 0.78 + form_line * 0.22) * bump_scale
        }
        SurfaceKind::Brick | SurfaceKind::Ceramic => {
            let row = (p.y * 4.5).floor();
            let bx = ((p.x + p.z) * 1.8 + row * 0.5).fract().abs();
            let by = (p.y * 4.5).fract().abs();
            let mortar = smoothstep(0.0, 0.05, bx.min(1.0 - bx)) * smoothstep(0.0, 0.06, by.min(1.0 - by));
            let clay = triplanar_fbm2(p, n, 8.0, 2);
            (mortar * 0.65 + clay * 0.35) * bump_scale
        }
        SurfaceKind::Wood => {
            let bark = fbm2((p.x + p.z) * 4.5, p.y * 14.0, 3);
            bark * bump_scale * 0.75
        }
        SurfaceKind::Foliage => {
            let cl = fbm3(p * 8.5, 3);
            cl * bump_scale * 1.1
        }
        SurfaceKind::BrushedMetal => {
            let brush = triplanar_fbm2(p, n, 18.0, 2);
            brush * bump_scale * 0.09
        }
        SurfaceKind::Water | SurfaceKind::Glass | SurfaceKind::WindowGrid | SurfaceKind::EmissiveLens => 0.0,
    }
}

fn perturb_normal(p: Vec3, n: Vec3, surface: SurfaceKind, bump_scale: f32) -> Vec3 {
    if bump_scale <= 0.002 {
        return n;
    }
    let eps = 0.010_f32;
    let h0 = surface_height_field(p, n, surface, bump_scale);
    let hx = surface_height_field(p + Vec3::new(eps, 0.0, 0.0), n, surface, bump_scale);
    let hy = surface_height_field(p + Vec3::new(0.0, eps, 0.0), n, surface, bump_scale);
    let hz = surface_height_field(p + Vec3::new(0.0, 0.0, eps), n, surface, bump_scale);
    let grad = Vec3::new((hx - h0) / eps, (hy - h0) / eps, (hz - h0) / eps);
    let tangent_grad = grad - n * grad.dot(n);
    (n - tangent_grad * 0.12).norm()
}

/// Evaluates photorealistic procedural albedo, micro-normal, roughness, wetness & raindrop ripples.
fn eval_surface_material(
    p: Vec3,
    geom_n: Vec3,
    surface: SurfaceKind,
    base_col: Vec3,
    mat: &MaterialSpec,
    wetness_in: f32,
    rain_strength: f32,
    time_sec: f32,
) -> SurfaceEval {
    let mut albedo = base_col;
    let mut roughness = mat.roughness.clamp(0.04, 0.98);
    let mut metallic = mat.metallic.clamp(0.0, 1.0);
    let mut reflectivity = mat.reflectivity.clamp(0.0, 0.92);
    let mut emissive = Vec3::from_arr(mat.emissive);
    let bump_strength = mat.bump_strength.clamp(0.0, 1.5);

    // Puddle pooling concentrated on upward-facing surfaces when scene has wetness
    let up_facing = smoothstep(0.55, 0.92, geom_n.y);
    let puddle_noise = fbm2(p.x * 0.65 + 4.3, p.z * 0.65 - 2.9, 3);
    let puddle_mask = up_facing * smoothstep(0.42, 0.66, puddle_noise) * wetness_in;
    let wetness = (wetness_in * (0.45 + 0.55 * up_facing)).clamp(0.0, 1.0);

    match surface {
        SurfaceKind::WetAsphalt | SurfaceKind::Auto => {
            let grit = fbm2(p.x * 16.0, p.z * 16.0, 3);
            let macro_patch = fbm2(p.x * 0.85 - 5.1, p.z * 0.85 + 8.3, 3);
            let stone_tone = 0.74 + 0.34 * grit + 0.22 * (macro_patch - 0.5);
            albedo = base_col * stone_tone;
            let sx = (p.x / 1.4).fract().abs();
            let sz = (p.z / 1.4).fract().abs();
            let joint = smoothstep(0.0, 0.015, sx.min(1.0 - sx)) * smoothstep(0.0, 0.015, sz.min(1.0 - sz));
            albedo = albedo * (0.68 + 0.32 * joint);
            roughness = (0.30 + 0.20 * (1.0 - grit)) * (1.0 - 0.82 * puddle_mask);
            roughness = roughness.clamp(0.045, 0.82);
            reflectivity = reflectivity.max(0.30).lerp(0.78, puddle_mask);
        }
        SurfaceKind::Granite => {
            let macro_tone = triplanar_fbm2(p, geom_n, 2.2, 3);
            let fleck = triplanar_fbm2(p, geom_n, 16.0, 2);
            let tile_x = (p.x / 1.35).fract().abs();
            let tile_z = (p.z / 1.35).fract().abs();
            let seam_flat = smoothstep(0.0, 0.016, tile_x.min(1.0 - tile_x))
                * smoothstep(0.0, 0.016, tile_z.min(1.0 - tile_z));
            let seam = seam_flat.lerp(1.0, 1.0 - up_facing);
            let streak = triplanar_fbm2(Vec3::new(p.x, p.y * 0.25, p.z), geom_n, 2.5, 2);
            albedo = base_col * (0.78 + 0.30 * macro_tone + 0.14 * (fleck - 0.5)) * (0.72 + 0.28 * seam);
            albedo = albedo * (1.0 - 0.18 * streak * (1.0 - up_facing));
            roughness = (roughness * (0.85 + 0.25 * fleck)) * (1.0 - 0.78 * wetness);
            roughness = roughness.clamp(0.055, 0.85);
            reflectivity = reflectivity.max(0.24 * wetness).lerp(0.72, puddle_mask);
        }
        SurfaceKind::Concrete | SurfaceKind::Plaster | SurfaceKind::MatteClay => {
            let trowel = triplanar_fbm2(p, geom_n, 3.6, 3);
            let drip = triplanar_fbm2(Vec3::new(p.x, p.y * 0.22, p.z), geom_n, 2.4, 2);
            let weather = smoothstep(0.45, 0.82, drip) * (1.0 - up_facing * 0.5);
            albedo = base_col * (0.82 + 0.28 * trowel) * (1.0 - 0.22 * weather);
            roughness = (roughness * (0.88 + 0.22 * trowel)) * (1.0 - 0.45 * wetness);
            reflectivity = reflectivity.max(0.12 * wetness).lerp(0.48, puddle_mask);
        }
        SurfaceKind::Brick | SurfaceKind::Ceramic => {
            let glaze = triplanar_fbm2(p, geom_n, 7.5, 3);
            let row = (p.y * 4.5).floor();
            let bx = ((p.x + p.z) * 1.8 + row * 0.5).fract().abs();
            let by = (p.y * 4.5).fract().abs();
            let mortar = smoothstep(0.0, 0.05, bx.min(1.0 - bx)) * smoothstep(0.0, 0.06, by.min(1.0 - by));
            let mortar_col = Vec3::new(0.22, 0.20, 0.19);
            albedo = mortar_col.lerp(base_col * (0.84 + 0.28 * glaze), if matches!(surface, SurfaceKind::Brick) { mortar } else { 0.45 + 0.55 * mortar });
            roughness = (roughness * (0.78 + 0.26 * glaze)) * (1.0 - 0.55 * wetness);
            reflectivity = reflectivity.max(0.18 * wetness);
        }
        SurfaceKind::Wood => {
            let grain = triplanar_fbm2(Vec3::new(p.x, p.y * 0.25, p.z), geom_n, 6.0, 3);
            albedo = base_col * (0.68 + 0.52 * grain);
            roughness = (roughness * (0.8 + 0.30 * (1.0 - grain))) * (1.0 - 0.4 * wetness);
        }
        SurfaceKind::Foliage => {
            let canopy = fbm3(p * 3.8, 3);
            let highlight = fbm3(p * 11.5 + Vec3::new(2.1, 7.4, -3.3), 2);
            let sun_leaf = base_col * Vec3::new(1.25, 1.35, 0.85);
            let deep_leaf = base_col * Vec3::new(0.32, 0.44, 0.36);
            albedo = deep_leaf.lerp(sun_leaf, (canopy * 0.72 + highlight * 0.35).clamp(0.0, 1.0));
            roughness = (0.58 - 0.25 * wetness + 0.22 * (1.0 - highlight)).clamp(0.24, 0.88);
            reflectivity = 0.08 * wetness;
        }
        SurfaceKind::BrushedMetal => {
            let brush = triplanar_fbm2(p, geom_n, 14.0, 2);
            albedo = base_col * (0.90 + 0.16 * brush);
            metallic = metallic.max(0.70);
            roughness = (0.20 + 0.12 * brush) * (1.0 - 0.45 * wetness);
            reflectivity = reflectivity.max(0.42);
        }
        SurfaceKind::Water => {
            albedo = base_col * 0.65;
            roughness = 0.04;
            reflectivity = reflectivity.max(0.78);
        }
        SurfaceKind::Glass => {
            roughness = 0.05;
            reflectivity = reflectivity.max(0.72);
        }
        SurfaceKind::WindowGrid => {
            let gx = (p.x * 0.85 + p.z * 0.85).fract().abs();
            let gy = (p.y * 0.75).fract().abs();
            let pane_x = smoothstep(0.08, 0.14, gx) * (1.0 - smoothstep(0.86, 0.92, gx));
            let pane_y = smoothstep(0.10, 0.16, gy) * (1.0 - smoothstep(0.84, 0.90, gy));
            let is_pane = pane_x * pane_y;
            let cell_seed = noise2((p.x * 0.85 + p.z * 0.85).floor(), (p.y * 0.75).floor());
            let warm_lit = smoothstep(0.45, 0.68, cell_seed);
            let win_col = Vec3::new(1.0, 0.76, 0.42) * warm_lit * 1.45;
            albedo = base_col * (1.0 - 0.45 * is_pane);
            emissive += win_col * is_pane;
            roughness = (0.55 * (1.0 - is_pane) + 0.06 * is_pane).clamp(0.05, 0.9);
            reflectivity = 0.18 + 0.65 * is_pane;
        }
        SurfaceKind::EmissiveLens => {
            roughness = 0.12;
            let glow_boost = 1.65 + 0.35 * (p.x * 9.0 + time_sec * 3.0).sin().abs();
            emissive = emissive * glow_boost;
        }
    }

    // Wetness darkens porous architectural surfaces via internal light trapping
    if wetness > 0.01 && !matches!(surface, SurfaceKind::EmissiveLens | SurfaceKind::BrushedMetal) {
        let darken = 1.0 - (0.36 * wetness * (1.0 - metallic) + 0.18 * puddle_mask);
        albedo = albedo * darken.clamp(0.42, 1.0);
    }

    let mut n = perturb_normal(
        p,
        geom_n,
        surface,
        bump_strength * (1.0 - 0.72 * puddle_mask),
    );

    // Expanding concentric raindrop ripples on puddles & open wet horizontal surfaces
    let rip_weight = if matches!(surface, SurfaceKind::Water) {
        0.95
    } else {
        puddle_mask.max(wetness * up_facing * 0.55) * rain_strength.max(0.25)
    };
    if rip_weight > 0.03 {
        let (_rh, gx, gz) = rain_ripples([p.x, p.z], time_sec);
        n = Vec3::new(n.x - gx * rip_weight, n.y, n.z - gz * rip_weight).norm();
    }

    SurfaceEval {
        albedo,
        normal: n,
        roughness: roughness.clamp(0.04, 0.98),
        metallic,
        reflectivity: reflectivity.clamp(0.0, 0.92),
        wetness,
        emissive,
    }
}

trait LerpScalar {
    fn lerp(self, other: Self, t: f32) -> Self;
}
impl LerpScalar for f32 {
    #[inline]
    fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

fn soft_shadow(
    ro: Vec3,
    rd: Vec3,
    mint: f32,
    maxt: f32,
    k: f32,
    objects: &[EvalObject<'_>],
    ground_y: Option<f32>,
) -> f32 {
    let mut res = 1.0_f32;
    let mut t = mint;
    for _ in 0..22 {
        let (h, _, _) = eval_scene_sdf(ro + rd * t, objects, ground_y);
        if h < 0.002 {
            return 0.0;
        }
        res = res.min(k * h / t);
        t += h.clamp(0.03, 0.45);
        if t > maxt {
            break;
        }
    }
    res.clamp(0.0, 1.0)
}

fn calc_ao(p: Vec3, n: Vec3, objects: &[EvalObject<'_>], ground_y: Option<f32>) -> f32 {
    let mut occ = 0.0_f32;
    let mut weight = 1.0_f32;
    for i in 0..4 {
        let h = 0.025 + 0.16 * (i as f32);
        let (d, _, _) = eval_scene_sdf(p + n * h, objects, ground_y);
        occ += (h - d) * weight;
        weight *= 0.58;
    }
    (1.0 - 2.35 * occ).clamp(0.06, 1.0)
}

fn raymarch(
    ro: Vec3,
    rd: Vec3,
    max_dist: f32,
    objects: &[EvalObject<'_>],
    ground_y: Option<f32>,
) -> Option<Hit> {
    let mut t = 0.01_f32;
    for _ in 0..84 {
        let p = ro + rd * t;
        let (d, obj_idx, is_ground) = eval_scene_sdf(p, objects, ground_y);
        if d < 0.0018 * t.max(1.0) {
            return Some(Hit {
                t,
                obj_idx,
                is_ground,
            });
        }
        t += d.max(0.005);
        if t > max_dist {
            break;
        }
    }
    None
}

fn sample_sky(rd: Vec3, scene: &SceneSpec, time_sec: f32) -> Vec3 {
    let h = rd.y.clamp(0.0, 1.0).powf(0.55);
    let zenith = Vec3::from_arr(scene.background.sky_zenith);
    let horizon = Vec3::from_arr(scene.background.sky_horizon);
    let mut col = horizon.lerp(zenith, h);

    // Subtle multi-octave cloud drift so night/twilight skies feel atmospheric instead of flat
    if rd.y > 0.02 {
        let proj = 3.2 / rd.y.max(0.08);
        let cl = fbm2(rd.x * proj + time_sec * 0.06, rd.z * proj - time_sec * 0.04, 3);
        let cloud_mask = smoothstep(0.44, 0.78, cl) * smoothstep(0.02, 0.25, rd.y);
        let cloud_tint = horizon.lerp(zenith * 1.45, 0.45);
        col = col.lerp(cloud_tint, cloud_mask * 0.36);
    }

    if let Some(sun) = scene
        .lights
        .iter()
        .find(|l| l.kind == LightKind::Directional)
    {
        let sun_dir = Vec3::from_arr(sun.position).norm();
        let sun_amt = rd.dot(sun_dir).clamp(0.0, 1.0);
        let sun_col = Vec3::from_arr(sun.color);
        col += sun_col * (sun_amt.powf(16.0) * 0.35 + sun_amt.powf(180.0) * 1.15);
    }
    col
}

fn compute_camera_basis(scene: &SceneSpec, t_norm: f32) -> (Vec3, Vec3, Vec3, Vec3, f32) {
    let e = ease_t(t_norm, scene.camera.easing);
    let from = Vec3::from_arr(scene.camera.from);
    let to = Vec3::from_arr(scene.camera.to);
    let look_at = Vec3::from_arr(scene.camera.look_at);

    let (pos, fov_deg) = match scene.camera.mode {
        CameraMode::Static => (from, scene.camera.fov_deg),
        CameraMode::Track | CameraMode::PushIn => (from.lerp(to, e), scene.camera.fov_deg),
        CameraMode::DollyZoom => {
            let pos = from.lerp(to, e);
            let d0 = (look_at - from).len().max(0.5);
            let d1 = (look_at - pos).len().max(0.5);
            let half_fov = (scene.camera.fov_deg * 0.5).to_radians().tan() * (d0 / d1);
            let fov = 2.0 * half_fov.atan().to_degrees();
            (pos, fov.clamp(22.0, 82.0))
        }
        CameraMode::Orbit => {
            let start_off = from - look_at;
            let end_off = to - look_at;
            let r0 = (start_off.x * start_off.x + start_off.z * start_off.z).sqrt();
            let r1 = (end_off.x * end_off.x + end_off.z * end_off.z).sqrt();
            let a0 = start_off.z.atan2(start_off.x);
            let mut a1 = end_off.z.atan2(end_off.x);
            if a1 - a0 > std::f32::consts::PI {
                a1 -= std::f32::consts::TAU;
            } else if a0 - a1 > std::f32::consts::PI {
                a1 += std::f32::consts::TAU;
            }
            let r = r0 + (r1 - r0) * e;
            let ang = a0 + (a1 - a0) * e;
            let y = from.y + (to.y - from.y) * e;
            (
                Vec3::new(look_at.x + r * ang.cos(), y, look_at.z + r * ang.sin()),
                scene.camera.fov_deg,
            )
        }
    };

    let forward = (look_at - pos).norm();
    let world_up = Vec3::new(0.0, 1.0, 0.0);
    let mut right = forward.cross(world_up).norm();
    let mut up = right.cross(forward).norm();

    if scene.camera.roll_deg.abs() > 1e-4 {
        let (sr, cr) = scene.camera.roll_deg.to_radians().sin_cos();
        let r2 = right * cr + up * sr;
        let u2 = up * cr - right * sr;
        right = r2;
        up = u2;
    }

    (pos, forward, right, up, fov_deg)
}

#[inline]
fn distribution_ggx(ndoth: f32, rough: f32) -> f32 {
    let a = rough * rough;
    let a2 = a * a;
    let d = ndoth * ndoth * (a2 - 1.0) + 1.0;
    a2 / (std::f32::consts::PI * d * d).max(1e-5)
}

#[inline]
fn geometry_schlick_ggx(ndotv: f32, rough: f32) -> f32 {
    let r = rough + 1.0;
    let k = (r * r) * 0.125;
    ndotv / (ndotv * (1.0 - k) + k).max(1e-4)
}

fn shade_surface(
    p: Vec3,
    rd: Vec3,
    ev: &SurfaceEval,
    surface: SurfaceKind,
    scene: &SceneSpec,
    objects: &[EvalObject<'_>],
    do_shadows: bool,
) -> Vec3 {
    let n = ev.normal;
    let view_dir = -rd;
    let ndotv = n.dot(view_dir).max(0.001);
    let ao = calc_ao(p, n, objects, scene.background.ground_y);

    // Directional hemisphere ambient (sky + subtle warm ground bounce)
    let hemi = (n.y * 0.5 + 0.5).clamp(0.0, 1.0);
    let zenith = Vec3::from_arr(scene.background.sky_zenith);
    let horizon = Vec3::from_arr(scene.background.sky_horizon);
    let sky_amb = (horizon * 0.42).lerp(zenith * 0.65, hemi);
    let bounce = horizon * 0.08;
    let mut col = ev.emissive + ev.albedo * (sky_amb + bounce) * ao * (1.0 - 0.55 * ev.metallic);

    let f0 = Vec3::new(0.04, 0.04, 0.04).lerp(ev.albedo, ev.metallic);
    let pi = std::f32::consts::PI;

    for light in &scene.lights {
        let lcol = Vec3::from_arr(light.color) * light.intensity;
        let (ldir, atten, max_shadow_t) = match light.kind {
            LightKind::Directional => (Vec3::from_arr(light.position).norm(), 1.0, 28.0),
            LightKind::Point => {
                let dvec = Vec3::from_arr(light.position) - p;
                let dist = dvec.len().max(0.05);
                (
                    dvec * (1.0 / dist),
                    1.0 / (1.0 + 0.075 * dist + 0.024 * dist * dist),
                    dist,
                )
            }
        };
        let ndotl = n.dot(ldir).max(0.0);

        // Foliage translucent backlight wrap
        if surface == SurfaceKind::Foliage && ndotl <= 0.0 {
            let back = (-n).dot(ldir).max(0.0) * 0.25;
            col += ev.albedo * lcol * (atten * back);
            continue;
        }
        if ndotl <= 0.0 {
            continue;
        }

        let sh = if do_shadows {
            soft_shadow(
                p + n * 0.018,
                ldir,
                0.035,
                max_shadow_t,
                12.0,
                objects,
                scene.background.ground_y,
            )
        } else {
            1.0
        };

        let hvec = (ldir + view_dir).norm();
        let ndoth = n.dot(hvec).max(0.0);
        let vdoth = view_dir.dot(hvec).max(0.0);

        let d_term = distribution_ggx(ndoth, ev.roughness);
        let g_term = geometry_schlick_ggx(ndotv, ev.roughness) * geometry_schlick_ggx(ndotl, ev.roughness);
        let f_term = f0 + (Vec3::new(1.0, 1.0, 1.0) - f0) * (1.0 - vdoth).powi(5);
        let mut spec = f_term * ((d_term * g_term) / (4.0 * ndotv * ndotl).max(1e-3));

        // #503 wet-street vertically-stretched clearcoat reflection column on wet floors/treads
        if ev.wetness > 0.20 && n.y > 0.65 {
            let streak_h = (ldir + Vec3::new(view_dir.x, view_dir.y * 0.42, view_dir.z)).norm();
            let s_ndoth = n.dot(streak_h).max(0.0);
            let clearcoat = distribution_ggx(s_ndoth, (0.065 + ev.roughness * 0.14).clamp(0.04, 0.28));
            spec += Vec3::new(1.0, 1.0, 1.0) * (clearcoat * 0.18 * ev.wetness);
        }

        let diff = ev.albedo * (1.0 - ev.metallic * 0.88) * (ndotl / pi);
        col += (diff + spec * ndotl) * lcol * (atten * sh);
    }

    // Local emissive objects also illuminate nearby wet floors & walls as bounce glow!
    if ev.wetness > 0.15 || ev.roughness < 0.45 {
        for obj in objects {
            if obj.surface != SurfaceKind::EmissiveLens {
                continue;
            }
            let evec = obj.pos - p;
            let dist = evec.len().max(0.15);
            if dist > 9.0 {
                continue;
            }
            let edir = evec * (1.0 / dist);
            let ndotl = n.dot(edir).max(0.0);
            if ndotl <= 0.0 {
                continue;
            }
            let ecol = Vec3::from_arr(obj.spec.material.emissive) * 1.4;
            let atten = 1.0 / (1.0 + 0.55 * dist * dist);
            let hvec = (edir + view_dir).norm();
            let s = n.dot(hvec).max(0.0).powf(24.0);
            col += (ev.albedo * (ndotl * 0.35) + Vec3::new(0.8, 0.85, 1.0) * (s * 0.45 * ev.wetness.max(0.2))) * ecol * atten;
        }
    }

    col
}

/// Evaluates soft Mie volumetric haze around Point lights & glowing EmissiveLens emitters.
fn evaluate_volumetric_haze(
    ro: Vec3,
    rd: Vec3,
    hit_t: f32,
    scene: &SceneSpec,
    objects: &[EvalObject<'_>],
    haze_strength: f32,
) -> Vec3 {
    if haze_strength <= 0.001 {
        return Vec3::default();
    }
    let mut glow = Vec3::default();

    for light in &scene.lights {
        if light.kind != LightKind::Point {
            continue;
        }
        let lp = Vec3::from_arr(light.position);
        let rel = lp - ro;
        let t_proj = rel.dot(rd).clamp(0.0, hit_t);
        let closest = ro + rd * t_proj;
        let d2 = (closest - lp).dot(closest - lp);
        let lcol = Vec3::from_arr(light.color) * light.intensity;
        let halo = (1.0 / (1.0 + d2 * 1.35)) * (-d2.sqrt() * 0.28).exp();
        glow += lcol * (halo * 0.14 * haze_strength);
    }

    for obj in objects {
        if obj.surface != SurfaceKind::EmissiveLens {
            continue;
        }
        let lp = obj.pos;
        let rel = lp - ro;
        let t_proj = rel.dot(rd).clamp(0.0, hit_t);
        let closest = ro + rd * t_proj;
        let d2 = (closest - lp).dot(closest - lp);
        let ecol = Vec3::from_arr(obj.spec.material.emissive);
        let halo = 1.0 / (1.0 + d2 * 4.8);
        glow += ecol * (halo * 0.16 * haze_strength);
    }

    glow
}

/// Delicate, razor-thin falling rain glints across two depth layers.
#[inline]
fn eval_rain_streaks(uv_x: f32, uv_y: f32, time_sec: f32, rain_strength: f32) -> f32 {
    if rain_strength <= 0.02 {
        return 0.0;
    }
    let mut intensity = 0.0_f32;
    for layer in 0..2 {
        let sx = if layer == 0 { 185.0_f32 } else { 310.0_f32 };
        let sy = if layer == 0 { 4.8_f32 } else { 8.2_f32 };
        let speed = if layer == 0 { 4.2_f32 } else { 5.8_f32 };
        let tilt = if layer == 0 { 0.14_f32 } else { 0.17_f32 };
        let u = (uv_x + uv_y * tilt) * sx + (layer as f32) * 31.7;
        let col_idx = u.floor();
        let fx = (u - col_idx - 0.5).abs();
        let h = ((col_idx * 127.1 + (layer as f32) * 311.7).sin() * 43758.547).fract().abs();
        let v = uv_y * sy + time_sec * speed + h * 23.0;
        let fv = v.fract();
        let cell_y = v.floor();
        let h2 = ((col_idx * 269.5 + cell_y * 183.3).sin() * 19642.349).fract().abs();
        if h2 > 0.91 {
            let line = smoothstep(0.032, 0.0, fx);
            let streak = smoothstep(0.08, 0.45, fv) * (1.0 - smoothstep(0.55, 0.96, fv));
            intensity += line * streak * if layer == 0 { 0.11 } else { 0.065 };
        }
    }
    (intensity * rain_strength).clamp(0.0, 0.18)
}

pub fn render_scene_frame(
    scene: &SceneSpec,
    scripts: &CompiledSceneScripts,
    width: u32,
    height: u32,
    t_norm: f32,
    time_sec: f32,
) -> Vec<Vec3> {
    let (is_wet_scene, rain_strength) = infer_scene_rain_and_wetness(scene);

    let eval_objects: Vec<EvalObject<'_>> = scene
        .objects
        .iter()
        .enumerate()
        .map(|(idx, obj)| {
            let offset = scripts.eval_motion(&obj.part_id, t_norm, idx, obj.position);
            let surface =
                infer_surface_kind(&obj.part_id, obj.primitive, &obj.material, is_wet_scene);
            let wetness = if obj.material.wetness >= 0.0 {
                obj.material.wetness.clamp(0.0, 1.0)
            } else if is_wet_scene {
                0.45 + 0.45 * obj.material.reflectivity.clamp(0.0, 1.0)
            } else {
                0.0
            };
            EvalObject {
                spec: obj,
                pos: Vec3::from_arr(obj.position) + Vec3::from_arr(offset),
                bound_radius: compute_bound_radius(obj),
                surface,
                wetness,
            }
        })
        .collect();

    let ground_surface = if scene.background.ground_surface != SurfaceKind::Auto {
        scene.background.ground_surface
    } else if is_wet_scene {
        SurfaceKind::WetAsphalt
    } else {
        SurfaceKind::Granite
    };
    let ground_wetness = if is_wet_scene { 0.86 } else { 0.10 };
    let haze_strength = scene.background.haze_strength.clamp(0.0, 1.5);

    let (ro, forward, right, up, fov_deg) = compute_camera_basis(scene, t_norm);
    let aspect = (width as f32) / (height.max(1) as f32);
    let tan_half_fov = (fov_deg * 0.5).to_radians().tan();
    let fog_col = Vec3::from_arr(scene.background.fog_color);
    let max_dist = 48.0_f32;

    let rows: Vec<Vec<Vec3>> = (0..height)
        .into_par_iter()
        .map(|y| {
            let mut row = Vec::with_capacity(width as usize);
            let uv_y = ((y as f32) + 0.5) / (height as f32);
            let ndc_y = 1.0 - 2.0 * uv_y;
            for x in 0..width {
                let uv_x = ((x as f32) + 0.5) / (width as f32);
                let ndc_x = 2.0 * uv_x - 1.0;
                let rd = (forward
                    + right * (ndc_x * aspect * tan_half_fov)
                    + up * (ndc_y * tan_half_fov))
                    .norm();

                let mut hit_t = max_dist;
                let mut pixel = match raymarch(ro, rd, max_dist, &eval_objects, scene.background.ground_y) {
                    None => sample_sky(rd, scene, time_sec),
                    Some(hit) => {
                        hit_t = hit.t;
                        let p = ro + rd * hit.t;
                        let geom_n = if hit.is_ground {
                            Vec3::new(0.0, 1.0, 0.0)
                        } else {
                            estimate_normal(p, &eval_objects, scene.background.ground_y)
                        };

                        let (mat_spec, base_col, obj_surface, obj_wet) = if hit.is_ground {
                            let ground_mat = MaterialSpec {
                                color: [0.095, 0.105, 0.125],
                                roughness: 0.24,
                                metallic: 0.04,
                                emissive: [0.0, 0.0, 0.0],
                                reflectivity: if is_wet_scene { 0.58 } else { 0.18 },
                                surface: ground_surface,
                                bump_strength: 0.55,
                                wetness: ground_wetness,
                                blend_k: 0.0,
                            };
                            (ground_mat, Vec3::new(0.095, 0.105, 0.125), ground_surface, ground_wetness)
                        } else if let Some(oi) = hit.obj_idx {
                            let ev_obj = &eval_objects[oi];
                            let spec = ev_obj.spec;
                            let c = if spec.material_rhai.is_some() {
                                Vec3::from_arr(scripts.eval_material(
                                    &spec.part_id,
                                    t_norm,
                                    p.to_arr(),
                                    geom_n.y,
                                    spec.material.color,
                                ))
                            } else {
                                Vec3::from_arr(spec.material.color)
                            };
                            (spec.material.clone(), c, ev_obj.surface, ev_obj.wetness)
                        } else {
                            (MaterialSpec::default(), Vec3::new(0.7, 0.7, 0.7), SurfaceKind::Concrete, 0.0)
                        };

                        let se = eval_surface_material(
                            p,
                            geom_n,
                            obj_surface,
                            base_col,
                            &mat_spec,
                            obj_wet,
                            rain_strength,
                            time_sec,
                        );
                        let mut col = shade_surface(p, rd, &se, obj_surface, scene, &eval_objects, true);

                        // Perturbed single-bounce wet reflection
                        if se.reflectivity > 0.04 {
                            let r_dir = rd.reflect(se.normal).norm();
                            let r_orig = p + geom_n * 0.025;
                            let refl_col = match raymarch(
                                r_orig,
                                r_dir,
                                24.0,
                                &eval_objects,
                                scene.background.ground_y,
                            ) {
                                None => sample_sky(r_dir, scene, time_sec),
                                Some(rh) => {
                                    let rp = r_orig + r_dir * rh.t;
                                    let rn = if rh.is_ground {
                                        Vec3::new(0.0, 1.0, 0.0)
                                    } else {
                                        estimate_normal(rp, &eval_objects, scene.background.ground_y)
                                    };
                                    if let Some(roi) = rh.obj_idx {
                                        let r_obj = &eval_objects[roi];
                                        let r_se = eval_surface_material(
                                            rp,
                                            rn,
                                            r_obj.surface,
                                            Vec3::from_arr(r_obj.spec.material.color),
                                            &r_obj.spec.material,
                                            r_obj.wetness,
                                            rain_strength,
                                            time_sec,
                                        );
                                        shade_surface(
                                            rp,
                                            r_dir,
                                            &r_se,
                                            r_obj.surface,
                                            scene,
                                            &eval_objects,
                                            false,
                                        )
                                    } else {
                                        sample_sky(r_dir, scene, time_sec)
                                    }
                                }
                            };
                            let ndotv = se.normal.dot(-rd).max(0.0);
                            let fres = se.reflectivity * (0.25 + 0.75 * (1.0 - ndotv).powi(3));
                            col = col.lerp(refl_col, fres.clamp(0.0, 0.86));
                        }

                        let fog_f = 1.0 - (-scene.background.fog_density * hit.t).exp();
                        col.lerp(fog_col, fog_f.clamp(0.0, 0.90))
                    }
                };

                // Volumetric light glow + falling rain streaks
                pixel += evaluate_volumetric_haze(ro, rd, hit_t, scene, &eval_objects, haze_strength);
                let rain = eval_rain_streaks(uv_x, uv_y, time_sec, rain_strength);
                if rain > 0.001 {
                    let rain_tint = Vec3::from_arr(scene.background.sky_horizon) * 0.55 + Vec3::new(0.45, 0.52, 0.65);
                    pixel += rain_tint * rain;
                }

                row.push(pixel);
            }
            row
        })
        .collect();

    rows.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cine3d_schema::{ObjectParams, ObjectSpec};

    #[test]
    fn infers_photorealistic_surface_kinds_and_renders_valid_pixels() {
        let m_default = MaterialSpec::default();
        assert_eq!(
            infer_surface_kind("dau-step-01", PrimitiveKind::RoundBox, &m_default, true),
            SurfaceKind::Granite
        );
        assert_eq!(
            infer_surface_kind("dau-forecourt", PrimitiveKind::RoundBox, &m_default, true),
            SurfaceKind::WetAsphalt
        );
        assert_eq!(
            infer_surface_kind("bonsai-tree-R", PrimitiveKind::Sphere, &MaterialSpec { color: [0.15, 0.35, 0.14], ..Default::default() }, true),
            SurfaceKind::Foliage
        );
        assert_eq!(
            infer_surface_kind("bonsai-tree-R", PrimitiveKind::Cylinder, &MaterialSpec { color: [0.35, 0.16, 0.08], ..Default::default() }, true),
            SurfaceKind::Wood
        );
        assert_eq!(
            infer_surface_kind("robot-led", PrimitiveKind::RoundBox, &MaterialSpec { emissive: [0.2, 0.8, 1.0], ..Default::default() }, true),
            SurfaceKind::EmissiveLens
        );

        let scene = SceneSpec {
            objects: vec![ObjectSpec {
                part_id: "dau-step-01".into(),
                primitive: PrimitiveKind::RoundBox,
                position: [0.0, 0.5, 0.0],
                rotation_deg: [0.0, 0.0, 0.0],
                scale: [2.0, 0.3, 1.0],
                params: ObjectParams::default(),
                material: MaterialSpec::default(),
                motion_rhai: None,
                material_rhai: None,
            }],
            ..Default::default()
        };
        let scripts = CompiledSceneScripts::compile(&scene).unwrap();
        let pixels = render_scene_frame(&scene, &scripts, 48, 28, 0.5, 1.25);
        assert_eq!(pixels.len(), 48 * 28);
        assert!(pixels.iter().all(|c| c.x.is_finite() && c.y.is_finite() && c.z.is_finite()));
    }
}
