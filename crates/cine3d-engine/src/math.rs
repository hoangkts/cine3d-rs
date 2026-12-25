use cine3d_schema::EasingKind;

#[derive(Debug, Clone, Copy, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub const fn from_arr(a: [f32; 3]) -> Self {
        Self {
            x: a[0],
            y: a[1],
            z: a[2],
        }
    }

    #[inline]
    pub const fn to_arr(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: Self) -> Self {
        Self {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }

    #[inline]
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }

    #[inline]
    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-6 {
            self * (1.0 / l)
        } else {
            Self::new(0.0, 1.0, 0.0)
        }
    }

    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    #[inline]
    pub fn max_comp(self, k: f32) -> Self {
        Self::new(self.x.max(k), self.y.max(k), self.z.max(k))
    }

    #[inline]
    pub fn clamp(self, lo: f32, hi: f32) -> Self {
        Self::new(
            self.x.clamp(lo, hi),
            self.y.clamp(lo, hi),
            self.z.clamp(lo, hi),
        )
    }

    #[inline]
    pub fn lum(self) -> f32 {
        0.224 * self.x + 0.693 * self.y + 0.083 * self.z
    }

    #[inline]
    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }

    #[inline]
    pub fn reflect(self, n: Self) -> Self {
        self - n * (2.0 * self.dot(n))
    }
}

impl std::ops::Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl std::ops::AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        self.x += o.x;
        self.y += o.y;
        self.z += o.z;
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl std::ops::Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

impl std::ops::Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl std::ops::Mul<Vec3> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, o: Self) -> Self {
        Self::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

#[inline]
pub fn ease_t(t: f32, kind: EasingKind) -> f32 {
    let x = t.clamp(0.0, 1.0);
    match kind {
        EasingKind::Linear => x,
        EasingKind::Smoothstep => x * x * (3.0 - 2.0 * x),
        EasingKind::EaseInOut => {
            if x < 0.5 {
                4.0 * x * x * x
            } else {
                1.0 - (-2.0 * x + 2.0).powi(3) * 0.5
            }
        }
    }
}

#[inline]
pub fn hash32(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}

#[inline]
pub fn randomf(n: u32) -> f32 {
    ((hash32(n) >> 8) as f32) * (1.0 / 16_777_216.0) - 0.5
}

#[inline]
pub fn rotate_inv_euler(p: Vec3, deg: [f32; 3]) -> Vec3 {
    let mut v = p;
    // Apply inverse Y, X, Z rotations cleanly for SDF object space transform
    let ry = -deg[1].to_radians();
    if ry.abs() > 1e-5 {
        let (s, c) = ry.sin_cos();
        v = Vec3::new(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
    }
    let rx = -deg[0].to_radians();
    if rx.abs() > 1e-5 {
        let (s, c) = rx.sin_cos();
        v = Vec3::new(v.x, c * v.y - s * v.z, s * v.y + c * v.z);
    }
    let rz = -deg[2].to_radians();
    if rz.abs() > 1e-5 {
        let (s, c) = rz.sin_cos();
        v = Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z);
    }
    v
}

#[inline]
pub fn noise2(x: f32, z: f32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - x.floor();
    let fz = z - z.floor();
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let h = |a: i32, b: i32| -> f32 {
        let k = ((a.wrapping_mul(374_761_393)) ^ (b.wrapping_mul(668_265_263))) as u32;
        ((hash32(k) >> 8) as f32) * (1.0 / 16_777_216.0)
    };
    let a = h(ix, iz);
    let b = h(ix + 1, iz);
    let c = h(ix, iz + 1);
    let d = h(ix + 1, iz + 1);
    let x1 = a + (b - a) * ux;
    let x2 = c + (d - c) * ux;
    x1 + (x2 - x1) * uz
}

#[inline]
pub fn hash21(x: f32, y: f32) -> f32 {
    let p3x = (x * 0.1031).fract();
    let p3y = (y * 0.1031).fract();
    let p3z = p3x;
    let d = p3x * (p3y + 33.33) + p3y * (p3z + 33.33) + p3z * (p3x + 33.33);
    let sx = p3x + d;
    let sy = p3y + d;
    let sz = p3z + d;
    ((sx + sy) * sz).fract().abs()
}

#[inline]
pub fn hash22(ix: i32, iy: i32) -> [f32; 2] {
    let k1 = ((ix.wrapping_mul(374_761_393)) ^ (iy.wrapping_mul(668_265_263))) as u32;
    let k2 = ((ix.wrapping_mul(1_274_126_177)) ^ (iy.wrapping_mul(2_246_822_519_u32 as i32))) as u32;
    [
        ((hash32(k1) >> 8) as f32) * (1.0 / 16_777_216.0),
        ((hash32(k2) >> 8) as f32) * (1.0 / 16_777_216.0),
    ]
}

#[inline]
pub fn hash31(p: Vec3) -> f32 {
    let ix = p.x.floor() as i32;
    let iy = p.y.floor() as i32;
    let iz = p.z.floor() as i32;
    let k = (ix.wrapping_mul(374_761_393)
        ^ iy.wrapping_mul(668_265_263)
        ^ iz.wrapping_mul(2_147_483_647)) as u32;
    ((hash32(k) >> 8) as f32) * (1.0 / 16_777_216.0)
}

#[inline]
pub fn value_noise2(x: f32, y: f32) -> f32 {
    noise2(x, y)
}

#[inline]
pub fn fbm2(mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let mut sum = 0.0_f32;
    let mut amp = 0.5_f32;
    let mut norm = 0.0_f32;
    for _ in 0..octaves.clamp(1, 6) {
        sum += amp * noise2(x, y);
        norm += amp;
        let nx = 0.80 * x - 0.60 * y + 17.3;
        let ny = 0.60 * x + 0.80 * y + 31.7;
        x = nx * 2.02;
        y = ny * 2.02;
        amp *= 0.5;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.5
    }
}

#[inline]
pub fn value_noise3(p: Vec3) -> f32 {
    let ix = p.x.floor() as i32;
    let iy = p.y.floor() as i32;
    let iz = p.z.floor() as i32;
    let fx = p.x - p.x.floor();
    let fy = p.y - p.y.floor();
    let fz = p.z - p.z.floor();
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let h = |dx: i32, dy: i32, dz: i32| -> f32 {
        let k = ((ix + dx).wrapping_mul(374_761_393)
            ^ (iy + dy).wrapping_mul(668_265_263)
            ^ (iz + dz).wrapping_mul(1_274_126_177)) as u32;
        ((hash32(k) >> 8) as f32) * (1.0 / 16_777_216.0)
    };
    let c000 = h(0, 0, 0);
    let c100 = h(1, 0, 0);
    let c010 = h(0, 1, 0);
    let c110 = h(1, 1, 0);
    let c001 = h(0, 0, 1);
    let c101 = h(1, 0, 1);
    let c011 = h(0, 1, 1);
    let c111 = h(1, 1, 1);

    let x00 = c000 + (c100 - c000) * ux;
    let x10 = c010 + (c110 - c010) * ux;
    let x01 = c001 + (c101 - c001) * ux;
    let x11 = c011 + (c111 - c011) * ux;
    let y0 = x00 + (x10 - x00) * uy;
    let y1 = x01 + (x11 - x01) * uy;
    y0 + (y1 - y0) * uz
}

#[inline]
pub fn fbm3(mut p: Vec3, octaves: u32) -> f32 {
    let mut sum = 0.0_f32;
    let mut amp = 0.5_f32;
    let mut norm = 0.0_f32;
    for _ in 0..octaves.clamp(1, 5) {
        sum += amp * value_noise3(p);
        norm += amp;
        p = Vec3::new(p.x * 2.03 + 13.1, p.y * 2.01 - 7.4, p.z * 2.05 + 29.7);
        amp *= 0.5;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.5
    }
}

#[inline]
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-5 {
        return a.min(b);
    }
    let h = ((k - (a - b).abs()).max(0.0)) / k;
    a.min(b) - h * h * k * 0.25
}

/// Voronoi-jittered concentric raindrop ripples (inspirational homage to cpp-3d-styles #503).
/// Returns `(height, dh_dx, dh_dz)` across two staggered scales.
pub fn rain_ripples(xz: [f32; 2], time: f32) -> (f32, f32, f32) {
    let mut h_total = 0.0_f32;
    let mut gx_total = 0.0_f32;
    let mut gz_total = 0.0_f32;

    for layer in 0..2 {
        let scale = if layer == 0 { 1.45_f32 } else { 2.35_f32 };
        let speed = if layer == 0 { 0.85_f32 } else { 1.15_f32 };
        let weight = if layer == 0 { 1.0_f32 } else { 0.65_f32 };
        let px = xz[0] * scale;
        let pz = xz[1] * scale;
        let ix = px.floor() as i32;
        let iz = pz.floor() as i32;

        for dz in -1..=1 {
            for dx in -1..=1 {
                let cx = ix + dx;
                let cz = iz + dz;
                let rnd = hash22(cx + layer * 97, cz - layer * 53);
                let center_x = (cx as f32) + 0.18 + 0.64 * rnd[0];
                let center_z = (cz as f32) + 0.18 + 0.64 * rnd[1];
                let phase = (time * speed + rnd[0] * 3.7 + rnd[1] * 2.1).fract();
                let life = (1.0 - phase) * (phase * 8.0).min(1.0);
                if life <= 0.005 {
                    continue;
                }
                let vx = px - center_x;
                let vz = pz - center_z;
                let dist = (vx * vx + vz * vz).sqrt();
                let radius = phase * 0.88;
                let delta = dist - radius;
                if delta.abs() < 0.22 {
                    let env = (-delta * delta * 85.0).exp() * life * weight;
                    let arg = delta * 34.0;
                    let w = arg.cos() * env;
                    let dw = (-arg.sin() * 34.0 - delta * 170.0 * arg.cos()) * env;
                    let inv_d = if dist > 1e-4 { 1.0 / dist } else { 0.0 };
                    h_total += w * 0.12;
                    gx_total += dw * vx * inv_d * scale * 0.035;
                    gz_total += dw * vz * inv_d * scale * 0.035;
                }
            }
        }
    }

    (h_total, gx_total, gz_total)
}

#[inline]
pub fn aces_film(c: Vec3) -> Vec3 {
    let tone = |x: f32| -> f32 {
        let v = x.max(0.0);
        ((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0)
    };
    Vec3::new(tone(c.x), tone(c.y), tone(c.z))
}
