use crate::math::randomf;
use cine3d_schema::{ScoreSpec, ScoreTrackKind};
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn synthesize_score_stereo(
    score: &ScoreSpec,
    fps: u32,
    start_frame: u32,
    frame_count: u32,
) -> Vec<f32> {
    let sr = score.sample_rate.max(8_000);
    let pairs_per_frame = (sr / fps.max(1)).max(1) as usize;
    let total_pairs = (frame_count as usize) * pairs_per_frame;
    let mut pcm = vec![0.0_f32; total_pairs * 2];

    for track in &score.tracks {
        let tr_start = track.start_frame;
        let tr_end = track.end_frame;
        if tr_end <= start_frame || tr_start >= start_frame + frame_count {
            continue;
        }
        let overlap_start = tr_start.max(start_frame);
        let overlap_end = tr_end.min(start_frame + frame_count);

        let local_sample_start = ((overlap_start - start_frame) as usize) * pairs_per_frame;
        let local_sample_end = ((overlap_end - start_frame) as usize) * pairs_per_frame;

        let track_total_samples = ((tr_end - tr_start) as usize) * pairs_per_frame;
        let pan = track.pan.clamp(-1.0, 1.0);
        let gain_l = track.gain * ((1.0 - pan) * 0.5 + 0.25).sqrt();
        let gain_r = track.gain * ((1.0 + pan) * 0.5 + 0.25).sqrt();

        let mut lp_state = 0.0_f32;
        for i in local_sample_start..local_sample_end {
            let abs_sample = (start_frame as usize) * pairs_per_frame + i;
            let track_sample = abs_sample.saturating_sub((tr_start as usize) * pairs_per_frame);
            let t = (abs_sample as f32) / (sr as f32);
            let progress = (track_sample as f32) / (track_total_samples.max(1) as f32);

            let env = (progress * 8.0).min(1.0) * ((1.0 - progress) * 8.0).min(1.0);
            let base = match track.kind {
                ScoreTrackKind::Pad => {
                    let f = track.freq_hz;
                    0.5 * (TAU * f * t).sin()
                        + 0.3 * (TAU * (f * 1.5) * t).sin()
                        + 0.2 * (TAU * (f * 0.5) * t).sin()
                }
                ScoreTrackKind::Drone => {
                    let f = track.freq_hz;
                    0.65 * (TAU * f * t).sin() + 0.35 * (TAU * (f * 1.004) * t).sin()
                }
                ScoreTrackKind::Pulse => {
                    let beat = (TAU * 2.0 * t).sin().max(0.0).powi(3);
                    (TAU * track.freq_hz * t).sin() * beat
                }
                ScoreTrackKind::Chime => {
                    let hit_t = (track_sample as f32) / (sr as f32);
                    let decay = (-hit_t * 3.2).exp();
                    ((TAU * track.freq_hz * t).sin()
                        + 0.35 * (TAU * track.freq_hz * 2.756 * t).sin())
                        * decay
                }
                ScoreTrackKind::RainNoise => {
                    let white = randomf(abs_sample as u32);
                    lp_state = lp_state * 0.86 + white * 0.14;
                    let drop = if (abs_sample & 511) == 0 {
                        randomf((abs_sample as u32).wrapping_mul(17)) * 0.65
                    } else {
                        0.0
                    };
                    (lp_state * 2.1 + white * 0.18 + drop) * 0.72
                }
                ScoreTrackKind::OceanNoise => {
                    let swell = 0.35 + 0.65 * (0.5 + 0.5 * (TAU * 0.16 * t).sin());
                    let white = randomf((abs_sample / 2) as u32);
                    lp_state = lp_state * 0.92 + white * 0.08;
                    lp_state * 2.4 * swell
                }
                ScoreTrackKind::Sweep => {
                    let f = track.freq_hz * (0.65 + 0.85 * progress);
                    (TAU * f * t).sin()
                }
            };

            let s = base * env * score.master_gain;
            pcm[i * 2] += s * gain_l;
            pcm[i * 2 + 1] += s * gain_r;
        }
    }

    for sample in &mut pcm {
        *sample = sample.tanh().clamp(-0.98, 0.98);
    }
    pcm
}

pub fn write_wav_stereo(path: &Path, sample_rate: u32, pcm_stereo: &[f32]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    let data_bytes = (pcm_stereo.len() * 2) as u32;
    let byte_rate = sample_rate * 2 * 2;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_bytes).to_le_bytes())?;
    w.write_all(b"WAVE")?;
    w.write_all(b"fmt ")?;
    w.write_all(&16_u32.to_le_bytes())?;
    w.write_all(&1_u16.to_le_bytes())?; // PCM
    w.write_all(&2_u16.to_le_bytes())?; // Stereo
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&byte_rate.to_le_bytes())?;
    w.write_all(&4_u16.to_le_bytes())?; // Block align
    w.write_all(&16_u16.to_le_bytes())?; // Bits per sample
    w.write_all(b"data")?;
    w.write_all(&data_bytes.to_le_bytes())?;
    for &s in pcm_stereo {
        let q = (s * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
        w.write_all(&q.to_le_bytes())?;
    }
    w.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cine3d_schema::ScoreTrack;

    #[test]
    fn synthesizes_exact_48khz_frame_locked_pairs() {
        let spec = ScoreSpec {
            sample_rate: 48_000,
            channels: 2,
            master_gain: 0.75,
            tracks: vec![ScoreTrack {
                id: Some("bed".into()),
                kind: ScoreTrackKind::Pad,
                start_frame: 0,
                end_frame: 48,
                freq_hz: 220.0,
                gain: 0.3,
                pan: 0.0,
            }],
        };
        let pcm = synthesize_score_stereo(&spec, 24, 0, 24);
        assert_eq!(pcm.len(), 24 * 2000 * 2);
        let energy: f32 = pcm.iter().map(|v| v.abs()).sum();
        assert!(energy > 10.0);
    }
}
