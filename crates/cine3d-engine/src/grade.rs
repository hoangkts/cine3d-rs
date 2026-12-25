use crate::math::{aces_film, hash32, randomf, Vec3};
use cine3d_schema::FilmGrade;
use rayon::prelude::*;

#[inline]
fn ease_ramp(x: f32) -> f32 {
    let s = x.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

fn gaussian_4pass(buf: &mut [Vec3], cols: usize, rows: usize, radius: usize) {
    let mut scratch = vec![Vec3::default(); cols * rows];
    let inv_len = 1.0 / ((2 * radius + 1) as f32);
    for pass in 0..4 {
        let vertical = (pass & 1) == 1;
        let (step, count, length) = if vertical {
            (cols, cols, rows)
        } else {
            (1, rows, cols)
        };
        for a in 0..count {
            let offset = if vertical { a } else { a * cols };
            let sample = |x: isize| -> Vec3 {
                let c = x.clamp(0, (length as isize) - 1) as usize;
                buf[offset + step * c]
            };
            let r_i = radius as isize;
            let mut sum = Vec3::default();
            for i in -r_i..=r_i {
                sum += sample(i);
            }
            for i in 0..length {
                scratch[offset + step * i] = sum * inv_len;
                let ii = i as isize;
                sum += sample(ii + r_i + 1) - sample(ii - r_i);
            }
        }
        buf.copy_from_slice(&scratch);
    }
}

fn sample_halo(p: &[Vec3], cols: usize, rows: usize, x: usize, y: usize) -> Vec3 {
    let a = (x as f32 - 1.5) * 0.25;
    let b = (y as f32 - 1.5) * 0.25;
    let i = a.floor() as isize;
    let j = b.floor() as isize;
    let fx = a - (i as f32);
    let fy = b - (j as f32);
    let x0 = i.clamp(0, (cols as isize) - 1) as usize;
    let x1 = (i + 1).clamp(0, (cols as isize) - 1) as usize;
    let y0 = (j.clamp(0, (rows as isize) - 1) as usize) * cols;
    let y1 = ((j + 1).clamp(0, (rows as isize) - 1) as usize) * cols;
    let top = p[y0 + x0].lerp(p[y0 + x1], fx);
    let bot = p[y1 + x0].lerp(p[y1 + x1], fx);
    top.lerp(bot, fy)
}

/// Parallel Rust port of Night Shift's `common/print.cpp` optical finishing pass.
pub fn apply_film_grade_rgb24(
    linear_pixels: &[Vec3],
    w: u32,
    h: u32,
    frame_in_shot: u32,
    total_shot_frames: u32,
    grain_start: u32,
    fade_in: u32,
    fade_out: u32,
    grade: &FilmGrade,
    raw: bool,
) -> Vec<u8> {
    let width = w as usize;
    let height = h as usize;
    if raw {
        return linear_pixels
            .par_iter()
            .flat_map_iter(|c| {
                [
                    (c.x.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (c.y.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (c.z.clamp(0.0, 1.0) * 255.0).round() as u8,
                ]
            })
            .collect();
    }

    let cols = (width + 3) >> 2;
    let rows = (height + 3) >> 2;
    let exp = grade.ev.exp2();
    let flare = grade.bloom.max(0.0);

    let mut bloom_grid = Vec::new();
    if flare > 0.0 && cols > 0 && rows > 0 {
        let mut p = vec![Vec3::default(); cols * rows];
        for y in 0..height {
            let ry = (y >> 2) * cols;
            let row_off = y * width;
            for x in 0..width {
                let v = linear_pixels[row_off + x].clamp(0.0, 12.0);
                let mx = v.x.max(v.y.max(v.z));
                let z = ease_ramp((v.lum() * 0.62 + mx * 0.38 - 0.58) * 1.45);
                p[ry + (x >> 2)] += v * (z * (0.4 + 0.6 * z) / 16.0);
            }
        }
        let r_tight = (((width as f32) * 0.0016).round() as usize).max(1);
        let r_wide = (((width as f32) * 0.0065).round() as usize).max(2);
        gaussian_4pass(&mut p, cols, rows, r_tight);
        let tight = p.clone();
        gaussian_4pass(&mut p, cols, rows, r_wide);
        for i in 0..p.len() {
            p[i] = (p[i] * 0.42 + tight[i] * 0.58) * (flare * 2.4);
        }
        bloom_grid = p;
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

    let abs_frame = grain_start.wrapping_add(frame_in_shot);
    let phase = hash32(abs_frame.wrapping_mul(0x652c7343).wrapping_add(grain_start));
    let halo_tint = Vec3::new(1.10, 1.01, 0.94);
    let warm_vec = Vec3::new(0.032, 0.004, -0.036);

    let rows_out: Vec<Vec<u8>> = (0..height)
        .into_par_iter()
        .map(|y| {
            let mut out = Vec::with_capacity(width * 3);
            let yn = ((y as f32) + 0.5) / (height as f32) - 0.5;
            for x in 0..width {
                let i = y * width + x;
                let mut c = linear_pixels[i].max_comp(0.0);

                // Exposure & optical vignette in linear HDR space BEFORE ACES filmic rolloff
                let xn = ((x as f32) + 0.5) / (width as f32) - 0.5;
                let d = 2.27 * xn * xn + 1.35 * yn * yn;
                let v = exp * (1.0 - grade.fall * d * (0.54 + 0.46 * d)).max(0.2);
                c = c * v;

                if flare > 0.0 && !bloom_grid.is_empty() {
                    let h = sample_halo(&bloom_grid, cols, rows, x, y);
                    c += h * halo_tint;
                }

                // True ACES Filmic tone mapping preserves bright LED/streetlamp cores cleanly
                c = aces_film(c);

                let l = c.lum();
                let b = ease_ramp((0.44 - l) * 2.5);
                c = Vec3::new(l, l, l).lerp(c, grade.sat);
                let lift = (l - 0.365) * (grade.contrast - 1.0) + grade.black * b;
                c = c + Vec3::new(lift, lift, lift);
                c += warm_vec * (grade.temp * (0.12 + l * 0.7));

                let iu = i as u32;
                let g = (randomf(phase ^ iu.wrapping_mul(0x41b642e5))
                    + randomf(phase.wrapping_add(iu.wrapping_mul(0xaddb6b71))))
                    * (grade.grain * (0.49 + 1.83 * l * (1.0 - l)));

                let put = |mut a: f32| -> u8 {
                    if grade.soft > 0.0 && a > 1.0 - grade.soft {
                        a = 1.0 - grade.soft + grade.soft * (1.0 - (-((a - (1.0 - grade.soft)) / grade.soft)).exp());
                    }
                    // Linear -> display gamma 2.2 subtle curve via powf(1/1.12) keeps mids rich
                    let disp = a.clamp(0.0, 1.0).powf(0.90);
                    ((disp * 255.0 + g) * envelope).round().clamp(0.0, 255.0) as u8
                };

                out.push(put(c.x));
                out.push(put(c.y));
                out.push(put(c.z));
            }
            out
        })
        .collect();

    rows_out.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_grade_preserves_dimensions_and_fades() {
        let pixels = vec![Vec3::new(0.85, 0.75, 0.65); 64 * 48];
        let grade = FilmGrade::default();
        let mid = apply_film_grade_rgb24(&pixels, 64, 48, 20, 48, 0, 8, 8, &grade, false);
        let first = apply_film_grade_rgb24(&pixels, 64, 48, 0, 48, 0, 8, 8, &grade, false);
        assert_eq!(mid.len(), 64 * 48 * 3);
        assert!(mid[0] > first[0], "fade-in frame 0 should be darker than frame 20");
    }
}
