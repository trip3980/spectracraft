//! Pure-Rust Zero-Dependency Media Stager (`media_stager.rs`)
//! Materializes all three `24-bit` `48 kHz` A/B/C listening `.wav` reels and both three-way
//! Clean-Baseline ("Dollar-Bill") `.png` comparison charts inside
//! `assets/vx_voice_foundation_oem_kit_v3_2/` without requiring any `.zip` upload or external crates.

use std::f32::consts::PI;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

use crate::kit_zip::vx_crc32_ieee;
use crate::oem_core::{VxBiquad, VxOemEndpointProfile, VxVoiceOemConfig, VxVoiceOemState};

fn vx_adler32(bytes: &[u8]) -> u32 {
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    (s2 << 16) | s1
}

fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let crc = vx_crc32_ieee(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

struct RgbCanvas {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

impl RgbCanvas {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        let mut rgb = Vec::with_capacity(w * h * 3);
        for _ in 0..(w * h) {
            rgb.extend_from_slice(&bg);
        }
        Self { w, h, rgb }
    }

    fn blend_px(&mut self, x: i32, y: i32, col: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || (x as usize) >= self.w || (y as usize) >= self.h {
            return;
        }
        let idx = ((y as usize) * self.w + (x as usize)) * 3;
        let a = alpha.clamp(0.0, 1.0);
        for (c, &ch) in col.iter().enumerate() {
            let base = f32::from(self.rgb[idx + c]);
            self.rgb[idx + c] = (base * (1.0 - a) + f32::from(ch) * a).round() as u8;
        }
    }

    fn draw_line(&mut self, p0: (i32, i32), p1: (i32, i32), col: [u8; 3], alpha: f32) {
        let steps = (p1.0 - p0.0).abs().max((p1.1 - p0.1).abs()).max(1);
        for i in 0..=steps {
            let t = (i as f32) / (steps as f32);
            let x = (p0.0 as f32 + (p1.0 - p0.0) as f32 * t).round() as i32;
            let y = (p0.1 as f32 + (p1.1 - p0.1) as f32 * t).round() as i32;
            self.blend_px(x, y, col, alpha);
        }
    }

    fn encode_png(&self) -> Vec<u8> {
        let mut raw_scanlines = Vec::with_capacity(self.h * (1 + self.w * 3));
        for y in 0..self.h {
            raw_scanlines.push(0u8);
            let row_start = y * self.w * 3;
            raw_scanlines.extend_from_slice(&self.rgb[row_start..row_start + self.w * 3]);
        }

        let mut zlib =
            Vec::with_capacity(raw_scanlines.len() + (raw_scanlines.len() / 65_535 + 2) * 5 + 6);
        zlib.push(0x78);
        zlib.push(0x01);
        let total = raw_scanlines.len();
        let mut pos = 0usize;
        while pos < total {
            let blk_len = (total - pos).min(65_535);
            let is_final = (pos + blk_len) >= total;
            zlib.push(if is_final { 0x01 } else { 0x00 });
            let len_u16 = blk_len as u16;
            zlib.extend_from_slice(&len_u16.to_le_bytes());
            zlib.extend_from_slice(&(!len_u16).to_le_bytes());
            zlib.extend_from_slice(&raw_scanlines[pos..pos + blk_len]);
            pos += blk_len;
        }
        zlib.extend_from_slice(&vx_adler32(&raw_scanlines).to_be_bytes());

        let mut png = Vec::with_capacity(zlib.len() + 64);
        png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&(self.w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(self.h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        push_png_chunk(&mut png, b"IHDR", &ihdr);
        push_png_chunk(&mut png, b"IDAT", &zlib);
        push_png_chunk(&mut png, b"IEND", &[]);
        png
    }
}

fn render_dollar_bill_png(
    path: &Path,
    studio: &[f32],
    degraded: &[f32],
    restored: &[f32],
    fs: u32,
) -> Result<(), String> {
    let w = 1400usize;
    let h = 840usize;
    let mut canvas = RgbCanvas::new(w, h, [0x0B, 0x0C, 0x0E]);

    let pad_l = 48usize;
    let plot_w = w - 96;
    let panels = [
        (36usize, 230usize),
        (298usize, 230usize),
        (560usize, 240usize),
    ];
    for &(py, ph) in &panels {
        for y in py..(py + ph) {
            for x in pad_l..(pad_l + plot_w) {
                let idx = (y * w + x) * 3;
                canvas.rgb[idx] = 0x12;
                canvas.rgb[idx + 1] = 0x14;
                canvas.rgb[idx + 2] = 0x17;
            }
        }
        canvas.draw_line(
            (pad_l as i32, py as i32),
            ((pad_l + plot_w) as i32, py as i32),
            [45, 52, 64],
            1.0,
        );
        canvas.draw_line(
            (pad_l as i32, (py + ph) as i32),
            ((pad_l + plot_w) as i32, (py + ph) as i32),
            [45, 52, 64],
            1.0,
        );
    }

    let n_min = studio.len().min(degraded.len()).min(restored.len()).max(1);
    let lag = 608usize.min(n_min / 4);
    let tracks: [(&[f32], usize, [u8; 3]); 3] = [
        (studio, 0, [56, 189, 248]),
        (degraded, 0, [245, 158, 11]),
        (restored, lag, [52, 211, 153]),
    ];

    for (ti, &(sig, off, col)) in tracks.iter().enumerate() {
        let cy = (panels[0].0 + 38 + ti * 76) as i32;
        for px_x in 0..plot_w {
            let s0 = off + (px_x * (n_min - lag)) / plot_w;
            let s1 = (off + ((px_x + 1) * (n_min - lag)) / plot_w).min(sig.len());
            if s0 < s1 {
                let mut lo = 0.0f32;
                let mut hi = 0.0f32;
                for &v in &sig[s0..s1] {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
                let y_hi = cy - (hi.clamp(-0.9, 0.9) * 34.0).round() as i32;
                let y_lo = cy - (lo.clamp(-0.9, 0.9) * 34.0).round() as i32;
                let x = (pad_l + px_x) as i32;
                canvas.draw_line((x, y_hi), (x, y_lo), col, 0.88);
            }
        }
    }

    let win = ((fs as usize) / 50).max(1);
    let map_db_y = |rms: f32| -> i32 {
        let db = (20.0 * rms.max(1.0e-4).log10()).clamp(-65.0, -3.0);
        let norm = (db + 65.0) / 62.0;
        (panels[1].0 + panels[1].1 - 14) as i32 - (norm * (panels[1].1 - 28) as f32).round() as i32
    };
    for &(sig, off, col) in &tracks {
        let mut prev_y = 0i32;
        for px_x in 0..plot_w {
            let center = off + (px_x * (n_min - lag)) / plot_w;
            let a = center.saturating_sub(win / 2);
            let b = (a + win).min(sig.len());
            let mut sq = 0.0f32;
            for &v in &sig[a..b] {
                sq += v * v;
            }
            let rms = (sq / ((b.saturating_sub(a)).max(1) as f32)).sqrt();
            let y = map_db_y(rms);
            if px_x > 0 {
                canvas.draw_line(
                    ((pad_l + px_x - 1) as i32, prev_y),
                    ((pad_l + px_x) as i32, y),
                    col,
                    0.92,
                );
            }
            prev_y = y;
        }
    }

    let zoom_len = ((fs as usize) * 35 / 1000).max(64);
    let zoom_start = (n_min / 3).min(n_min.saturating_sub(zoom_len + lag + 1));
    let cy3 = (panels[2].0 + panels[2].1 / 2) as i32;
    for &(sig, off, col) in &[tracks[0], tracks[2]] {
        let mut prev_x = pad_l as i32;
        let mut prev_y = cy3;
        for i in 0..zoom_len {
            let idx = (zoom_start + off + i).min(sig.len() - 1);
            let x = (pad_l + (i * plot_w) / zoom_len) as i32;
            let y = cy3 - (sig[idx].clamp(-0.75, 0.75) * 135.0).round() as i32;
            if i > 0 {
                canvas.draw_line((prev_x, prev_y), (x, y), col, 0.95);
            }
            prev_x = x;
            prev_y = y;
        }
    }

    fs::write(path, canvas.encode_png()).map_err(|e| format!("PNG write failed: {e}"))
}

fn read_wav_mono_f32(path: &Path) -> Option<Vec<f32>> {
    if !path.exists() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut bits = 16u16;
    let mut samples = Vec::new();
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let b0 = pos + 8;
        let b1 = (b0 + size).min(bytes.len());
        if tag == b"fmt " && size >= 16 {
            channels = u16::from_le_bytes([bytes[b0 + 2], bytes[b0 + 3]]);
            bits = u16::from_le_bytes([bytes[b0 + 14], bytes[b0 + 15]]);
        } else if tag == b"data" && bits == 16 {
            let step = 2 * (channels as usize).max(1);
            for fr in bytes[b0..b1].chunks_exact(step) {
                samples.push(f32::from(i16::from_le_bytes([fr[0], fr[1]])) / 32768.0);
            }
        }
        pos = b0 + size + (size & 1);
    }
    if samples.len() > 8_000 {
        Some(samples)
    } else {
        None
    }
}

fn write_wav_24bit_mono(path: &Path, sample_rate: u32, samples: &[f32]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| format!("create failed: {e}"))?;
    let data_bytes = (samples.len() * 3) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 3;
    file.write_all(b"RIFF").map_err(|e| e.to_string())?;
    file.write_all(&riff_size.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(b"WAVEfmt ").map_err(|e| e.to_string())?;
    file.write_all(&16u32.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(&1u16.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(&1u16.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(&sample_rate.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(&byte_rate.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(&3u16.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(&24u16.to_le_bytes())
        .map_err(|e| e.to_string())?;
    file.write_all(b"data").map_err(|e| e.to_string())?;
    file.write_all(&data_bytes.to_le_bytes())
        .map_err(|e| e.to_string())?;
    let mut pcm = Vec::with_capacity(samples.len() * 3);
    for &s in samples {
        let q = (s.clamp(-0.99999, 0.99999) * 8_388_607.0).round() as i32;
        let b = q.to_le_bytes();
        pcm.extend_from_slice(&b[0..3]);
    }
    file.write_all(&pcm).map_err(|e| e.to_string())
}

fn upsample_16k_to_48k(src: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(src.len() * 3);
    for i in 0..src.len() {
        let p0 = src[i.saturating_sub(1)];
        let p1 = src[i];
        let p2 = src[(i + 1).min(src.len() - 1)];
        let p3 = src[(i + 2).min(src.len() - 1)];
        for sub in 0..3 {
            let t = (sub as f32) / 3.0;
            let v = 0.5
                * ((2.0 * p1)
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t);
            out.push(v);
        }
    }
    let mut lp1 = VxBiquad::lowpass(48_000.0, 7_600.0, 0.707);
    let mut lp2 = VxBiquad::lowpass(48_000.0, 7_600.0, 0.707);
    for s in &mut out {
        *s = lp2.tick(lp1.tick(*s));
    }
    out
}

fn synthesize_fallback_glottal_phrase_16k(f0_base: f32, dur_sec: f32) -> Vec<f32> {
    let n_tot = (16_000.0 * dur_sec) as usize;
    let mut out = Vec::with_capacity(n_tot);
    let mut phase = 0.0f32;
    for n in 0..n_tot {
        let t = (n as f32) / 16_000.0;
        let syll = ((PI * 2.8 * t).sin().abs()).powf(0.65);
        let f0 = f0_base * (1.0 + 0.06 * (2.0 * PI * 1.3 * t).sin());
        phase = (phase + f0 / 16_000.0).fract();
        let mut s = 0.0f32;
        let mut k = 1usize;
        while (k as f32) * f0 < 7_200.0 && k <= 36 {
            let fk = (k as f32) * f0;
            let f1 = 1.0 / (1.0 + ((fk - 520.0) / 180.0).powi(2));
            let f2 = 0.7 / (1.0 + ((fk - 1_850.0) / 260.0).powi(2));
            let f3 = 0.35 / (1.0 + ((fk - 2_850.0) / 350.0).powi(2));
            let air = 0.14 / (1.0 + ((fk - 5_200.0) / 900.0).powi(2));
            let amp = (0.35 / (k as f32).powf(0.85)) * (0.22 + f1 + f2 + f3 + air);
            s += amp * (2.0 * PI * (k as f32) * phase).sin();
            k += 1;
        }
        out.push((s * syll * 0.42).clamp(-0.65, 0.65));
    }
    out
}

fn load_or_fetch_reference_16k(local_candidates: &[&str], url: &str, f0_fallback: f32) -> Vec<f32> {
    for cand in local_candidates {
        if let Some(v) = read_wav_mono_f32(Path::new(cand)) {
            return v;
        }
    }
    let fallback_name = std::ffi::OsStr::new("cmu_ref.wav");
    let chosen_name = match local_candidates.first() {
        Some(first) => match Path::new(first).file_name() {
            Some(name) => name,
            None => fallback_name,
        },
        None => fallback_name,
    };
    let cache_path = Path::new("/tmp").join(chosen_name);
    let _ = Command::new("curl")
        .args([
            "-fsSL",
            "-A",
            "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)",
            url,
            "-o",
        ])
        .arg(&cache_path)
        .status();
    if let Some(v) = read_wav_mono_f32(&cache_path) {
        return v;
    }
    synthesize_fallback_glottal_phrase_16k(f0_fallback, 2.8)
}

struct XorRng(u32);
impl XorRng {
    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    }
}

pub fn stage_kit_media_if_missing(kit_root: &Path) -> Result<(), String> {
    let charts_dir = kit_root.join("charts");
    let audio_dir = kit_root.join("audio");
    fs::create_dir_all(&charts_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&audio_dir).map_err(|e| e.to_string())?;

    let p_png_f = charts_dir.join("VX_Voice_DollarBill_Comparison_Female.png");
    let p_png_m = charts_dir.join("VX_Voice_DollarBill_Comparison_Male.png");
    let p_wav_1 = audio_dir
        .join("VX_Voice_Test1_Male_Shipboard_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav");
    let p_wav_2 =
        audio_dir.join("VX_Voice_Test2_Female_ATC_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav");
    let p_wav_3 = audio_dir
        .join("VX_Voice_Test3_AlertChime_And_ShipboardBroadcast_1_Before_2_Restored_24Bit.wav");

    if p_png_f.exists()
        && p_png_m.exists()
        && p_wav_1.exists()
        && p_wav_2.exists()
        && p_wav_3.exists()
    {
        return Ok(());
    }

    let fs = 48_000u32;
    let fs_f = fs as f32;
    let raw_m = load_or_fetch_reference_16k(
        &[
            "../vx_voice_oem_rd/cmu_male_rms_01.wav",
            "cmu_male_rms_01.wav",
            "arctic_a0001.wav",
        ],
        "http://festvox.org/cmu_arctic/cmu_arctic/cmu_us_rms_arctic/wav/arctic_a0001.wav",
        112.0,
    );
    let raw_f = load_or_fetch_reference_16k(
        &[
            "../vx_voice_oem_rd/cmu_female_clb.wav",
            "cmu_female_clb.wav",
            "arctic_a0009.wav",
        ],
        "http://festvox.org/cmu_arctic/cmu_arctic/cmu_us_clb_arctic/wav/arctic_a0009.wav",
        214.0,
    );

    let mut male_studio = vec![0.0f32; 12_000];
    male_studio.extend_from_slice(&upsample_16k_to_48k(&raw_m));
    male_studio.extend_from_slice(&vec![0.0f32; 14_400]);

    let mut fem_studio = vec![0.0f32; 12_000];
    fem_studio.extend_from_slice(&upsample_16k_to_48k(&raw_f));
    fem_studio.extend_from_slice(&vec![0.0f32; 14_400]);

    let mut rng = XorRng(0x5EED_C0DE);
    let mut hp_m1 = VxBiquad::highpass(fs_f, 335.0, 0.85);
    let mut hp_m2 = VxBiquad::highpass(fs_f, 335.0, 0.85);
    let mut lp_m1 = VxBiquad::lowpass(fs_f, 2_900.0, 0.85);
    let mut lp_m2 = VxBiquad::lowpass(fs_f, 2_900.0, 0.85);
    let mut hull_lp = VxBiquad::lowpass(fs_f, 165.0, 0.9);

    let m_len = male_studio.len();
    let mut male_deg = Vec::with_capacity(m_len);
    for (n, &s) in male_studio.iter().enumerate() {
        let bl = lp_m2
            .tick(lp_m1.tick(hp_m2.tick(hp_m1.tick(s * 2.5))))
            .clamp(-0.36, 0.40);
        let wn = rng.next_bipolar();
        let hull = hull_lp.tick(wn) * 0.055
            + 0.015 * (2.0 * PI * 60.0 * (n as f32) / fs_f).sin()
            + 0.009 * (2.0 * PI * 400.0 * (n as f32) / fs_f).sin();
        let rf = rng.next_bipolar() * 0.016;
        let sq = if n >= m_len - 12_000 && n < m_len - 4_800 {
            rng.next_bipolar() * 0.12
        } else {
            0.0
        };
        male_deg.push((bl + hull + rf + sq).clamp(-0.95, 0.95));
    }
    let mut male_res = male_deg.clone();
    let mut st_m = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    for blk in male_res.chunks_mut(128) {
        st_m.process_block(blk);
    }

    let mut hp_f1 = VxBiquad::highpass(fs_f, 340.0, 0.85);
    let mut hp_f2 = VxBiquad::highpass(fs_f, 340.0, 0.85);
    let mut lp_f1 = VxBiquad::lowpass(fs_f, 2_850.0, 0.85);
    let mut lp_f2 = VxBiquad::lowpass(fs_f, 2_850.0, 0.85);
    let f_len = fem_studio.len();
    let mut fem_deg = Vec::with_capacity(f_len);
    for (n, &s) in fem_studio.iter().enumerate() {
        let bl = lp_f2
            .tick(lp_f1.tick(hp_f2.tick(hp_f1.tick(s * 2.2))))
            .clamp(-0.38, 0.38);
        let st = rng.next_bipolar() * 0.018;
        let sq = if n >= f_len - 12_000 && n < f_len - 5_200 {
            rng.next_bipolar() * 0.11
        } else {
            0.0
        };
        fem_deg.push((bl + st + sq).clamp(-0.95, 0.95));
    }
    let mut fem_res = fem_deg.clone();
    let mut st_f = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    for blk in fem_res.chunks_mut(128) {
        st_f.process_block(blk);
    }

    let total_t3 = (4.85 * fs_f) as usize;
    let mut t3_bef = Vec::with_capacity(total_t3);
    let mut hp_t1 = VxBiquad::highpass(fs_f, 335.0, 0.85);
    let mut hp_t2 = VxBiquad::highpass(fs_f, 335.0, 0.85);
    let mut lp_t1 = VxBiquad::lowpass(fs_f, 2_900.0, 0.85);
    let mut lp_t2 = VxBiquad::lowpass(fs_f, 2_900.0, 0.85);
    let mut hull_t = VxBiquad::lowpass(fs_f, 165.0, 0.9);
    let male_raw_48k = upsample_16k_to_48k(&raw_m);
    let voice_off = (1.40 * fs_f) as usize;
    for n in 0..total_t3 {
        let t = (n as f32) / fs_f;
        let wn = rng.next_bipolar();
        let bg = hull_t.tick(wn) * 0.050
            + 0.014 * (2.0 * PI * 60.0 * t).sin()
            + 0.008 * (2.0 * PI * 400.0 * t).sin()
            + rng.next_bipolar() * 0.015;
        let chime = if (0.30..0.70).contains(&t) {
            let fd = ((t - 0.30) / 0.01).min(1.0) * ((0.70 - t) / 0.01).min(1.0);
            fd * (0.28 * (2.0 * PI * 312.6 * t).sin() + 0.28 * (2.0 * PI * 716.1 * t).sin())
        } else if (0.78..1.18).contains(&t) {
            let fd = ((t - 0.78) / 0.01).min(1.0) * ((1.18 - t) / 0.01).min(1.0);
            fd * (0.28 * (2.0 * PI * 794.3 * t).sin() + 0.28 * (2.0 * PI * 977.2 * t).sin())
        } else {
            0.0
        };
        let v = if n >= voice_off && (n - voice_off) < male_raw_48k.len() {
            lp_t2
                .tick(lp_t1.tick(hp_t2.tick(hp_t1.tick(male_raw_48k[n - voice_off] * 2.5))))
                .clamp(-0.36, 0.40)
        } else {
            0.0
        };
        let sq = if (4.45..4.60).contains(&t) {
            rng.next_bipolar() * 0.12
        } else {
            0.0
        };
        t3_bef.push((bg + chime + v + sq).clamp(-0.95, 0.95));
    }
    let mut t3_aft = t3_bef.clone();
    let mut st_t3 = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::MaritimeCompartmentSpeaker,
        fs,
    ));
    for blk in t3_aft.chunks_mut(128) {
        st_t3.process_block(blk);
    }

    let gap = vec![0.0f32; 24_000];
    if !p_wav_1.exists() {
        let mut s1 = Vec::new();
        s1.extend_from_slice(&male_studio);
        s1.extend_from_slice(&gap);
        s1.extend_from_slice(&male_deg);
        s1.extend_from_slice(&gap);
        s1.extend_from_slice(&male_res);
        write_wav_24bit_mono(&p_wav_1, fs, &s1)?;
    }
    if !p_wav_2.exists() {
        let mut s2 = Vec::new();
        s2.extend_from_slice(&fem_studio);
        s2.extend_from_slice(&gap);
        s2.extend_from_slice(&fem_deg);
        s2.extend_from_slice(&gap);
        s2.extend_from_slice(&fem_res);
        write_wav_24bit_mono(&p_wav_2, fs, &s2)?;
    }
    if !p_wav_3.exists() {
        let mut s3 = Vec::new();
        s3.extend_from_slice(&t3_bef);
        s3.extend_from_slice(&gap);
        s3.extend_from_slice(&t3_aft);
        write_wav_24bit_mono(&p_wav_3, fs, &s3)?;
    }
    if !p_png_m.exists() {
        render_dollar_bill_png(&p_png_m, &male_studio, &male_deg, &male_res, fs)?;
    }
    if !p_png_f.exists() {
        render_dollar_bill_png(&p_png_f, &fem_studio, &fem_deg, &fem_res, fs)?;
    }
    Ok(())
}
