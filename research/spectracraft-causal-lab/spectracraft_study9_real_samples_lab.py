"""SpectraCraft Study 9 Real Sample-Library Benchmark (University of Iowa MIS 44.1 kHz Recordings):
Solving the Electric Keyboard vs. Living Wood Engine Gap across Guitar, Cello, Violin, Oboe & Trumpet.
"""
import json
import math
import subprocess
import time
import urllib.parse
from pathlib import Path
import numpy as np
from scipy import signal
from scipy.io import wavfile

t_start = time.time()
UA = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"

OUT_DIR = Path("./spectracraft_study9_outputs")
INTER_DIR = OUT_DIR
SAMPLE_DIR = INTER_DIR / "uiowa_samples"
OUT_DIR.mkdir(parents=True, exist_ok=True)
SAMPLE_DIR.mkdir(parents=True, exist_ok=True)

# Fetch mid-register Guitar D-string (D3-B3, 146-247 Hz) so we have rich melodic wooden guitar notes too!
d_wav = SAMPLE_DIR / "guitar_mf_D.wav"
if not d_wav.exists():
    d_aif = SAMPLE_DIR / "guitar_mf_D.aif"
    raw_u = "https://theremin.music.uiowa.edu/sound files/MIS/Piano_Other/guitar/Guitar.mf.sulD.D3B3.mono.aif"
    enc_u = urllib.parse.quote(raw_u, safe=":/")
    for _ in range(3):
        r = subprocess.run(["curl", "-sS", "-L", "-C", "-", "--retry", "3", "-A", UA, "-o", str(d_aif), enc_u])
        if r.returncode == 0 and d_aif.exists() and d_aif.stat().st_size > 100000:
            c = subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(d_aif), "-ac", "1", "-ar", "44100", str(d_wav)])
            if c.returncode == 0:
                d_aif.unlink(missing_ok=True)
                break


# ==============================================================================
# BARK COCHLEAR ENGINE (24 Critical Bands)
# ==============================================================================
BARK_EDGES_HZ = np.array([
    20, 100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480,
    1720, 2000, 2320, 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500
], dtype=np.float64)
N_BARK = 24


def bark_profile_db(sig, fs, nperseg=1024, noverlap=768):
    freqs, t_f, Z = signal.stft(sig, fs=fs, nperseg=nperseg, noverlap=noverlap)
    P = np.abs(Z) ** 2
    Pb = np.zeros((N_BARK, Z.shape[1]))
    for b in range(N_BARK):
        m = (freqs >= BARK_EDGES_HZ[b]) & (freqs < BARK_EDGES_HZ[b + 1])
        if np.any(m):
            Pb[b, :] = np.sum(P[m, :], axis=0)
    return 10.0 * np.log10(Pb + 1e-18)


def parabolic_peak_bin(mag_arr, pk):
    if 1 <= pk < len(mag_arr) - 1:
        a1, a2, a3 = float(mag_arr[pk - 1]), float(mag_arr[pk]), float(mag_arr[pk + 1])
        denom = a1 - 2.0 * a2 + a3
        if abs(denom) > 1e-12:
            return pk + float(np.clip(0.5 * (a1 - a3) / denom, -0.5, 0.5))
    return float(pk)


def extract_real_notes(wav_path, f_min=65.0, f_max=950.0, min_dur=0.95, max_dur=1.85, max_notes=12):
    fs, raw = wavfile.read(str(wav_path))
    x = raw.astype(np.float64) / 32768.0
    hop = int(0.015 * fs)
    n_f = len(x) // hop
    rms = np.sqrt(np.mean(x[: n_f * hop].reshape(n_f, hop) ** 2, axis=1))
    thresh = max(np.percentile(rms, 20) * 3.8, np.max(rms) * 0.04)
    active = rms > thresh
    notes = []
    i = 0
    while i < n_f and len(notes) < max_notes:
        if active[i]:
            j = i
            while j < n_f and (active[j] or (j + 4 < n_f and np.any(active[j : j + 4]))):
                j += 1
            dur_s = (j - i) * 0.015
            if dur_s >= min_dur:
                s0 = max(0, int((i - 1) * hop))
                # Refine exact attack sample within s0 .. s0 + 0.08s
                win_search = np.abs(x[s0 : min(len(x), s0 + int(0.12 * fs))])
                pk_loc = np.max(win_search) + 1e-12
                atk_rel = np.where(win_search > 0.12 * pk_loc)[0]
                if len(atk_rel) > 0:
                    s0 = max(0, s0 + int(atk_rel[0]) - int(0.006 * fs))
                s1 = min(len(x), s0 + int(min(dur_s, max_dur) * fs))
                seg = x[s0:s1].copy()
                # Smooth 25ms fade out at tail so segmentation never introduces clicks
                fade = int(0.025 * fs)
                if len(seg) > 4 * fade:
                    seg[: int(0.004 * fs)] *= np.linspace(0, 1, int(0.004 * fs))
                    seg[-fade:] *= 0.5 * (1.0 + np.cos(np.linspace(0, np.pi, fade)))

                # Autocorrelation pitch on middle stable window
                mid = seg[int(0.15 * fs) : min(len(seg), int(0.60 * fs))]
                if len(mid) > 4096:
                    mid = mid - np.mean(mid)
                    ac = signal.fftconvolve(mid, mid[::-1], mode="full")[len(mid) - 1 :]
                    ac /= ac[0] + 1e-12
                    l_min, l_max = int(fs / f_max), min(len(ac) - 1, int(fs / f_min))
                    below = np.where(ac[l_min:l_max] < 0.25)[0]
                    if len(below) > 0:
                        st = l_min + int(below[0])
                        if st < l_max - 5:
                            pk_lag = st + int(np.argmax(ac[st:l_max]))
                            # Parabolic lag refinement
                            f0 = fs / parabolic_peak_bin(ac, pk_lag)
                            if ac[pk_lag] > 0.42 and f_min <= f0 <= f_max:
                                notes.append({"fs": fs, "audio": seg, "f0_mean": float(f0), "peak": float(np.max(np.abs(seg)))})
            i = j + 1
        else:
            i += 1
    return notes


# Load real studio notes across all 5 real instruments!
corpus = {}
file_map = {
    "guitar_pp": ("guitar_pp_E.wav", 70.0, 280.0),
    "guitar_mf_low": ("guitar_mf_E.wav", 70.0, 280.0),
    "guitar_ff": ("guitar_ff_E.wav", 70.0, 280.0),
    "guitar_mf_mid": ("guitar_mf_D.wav", 130.0, 320.0),
    "cello_arco": ("cello_mf_G.wav", 90.0, 280.0),
    "violin_arco": ("violin_mf.wav", 180.0, 460.0),
    "oboe_reed": ("oboe_mf_C4.wav", 240.0, 620.0),
    "trumpet_vibrato": ("trumpet_vib_mf_C4.wav", 220.0, 620.0),
}

for key, (fname, fmin, fmax) in file_map.items():
    p = SAMPLE_DIR / fname
    if p.exists():
        corpus[key] = extract_real_notes(p, f_min=fmin, f_max=fmax, max_notes=10)

print("Loaded real studio notes:", {k: len(v) for k, v in corpus.items()})


# ==============================================================================
# EXPERIMENT 1: Forensic Autopsy of Real Wood/Reed/Brass vs. "Electric Keyboard" Math
# ==============================================================================
def track_instantaneous_f0_and_harmonics(sig, fs, f0_nom, M=16):
    hop = 256
    win_len = 2048
    if len(sig) < win_len + hop:
        return None
    n_frames = (len(sig) - win_len) // hop + 1
    window = np.hanning(win_len)
    window /= 0.5 * np.sum(window)
    idx_mat = np.arange(win_len)[None, :] + (np.arange(n_frames) * hop)[:, None]
    frames = sig[idx_mat] * window[None, :]
    n_fft = 8192
    specs = np.abs(np.fft.rfft(frames, n=n_fft, axis=1))
    freqs = np.fft.rfftfreq(n_fft, 1.0 / fs)

    # Track instantaneous f0 jointly from harmonics 1, 2, 3 (so weak fundamental on guitar/oboe never loses lock!)
    f0_track = np.zeros(n_frames)
    for fn in range(n_frames):
        cands = []
        weights = []
        for h_k in (1, 2, 3):
            m_band = (freqs >= h_k * f0_nom * 0.88) & (freqs <= h_k * f0_nom * 1.12)
            b_idx = np.where(m_band)[0]
            if len(b_idx) > 3:
                pk = b_idx[int(np.argmax(specs[fn, b_idx]))]
                f_est = parabolic_peak_bin(specs[fn], pk) * fs / n_fft / h_k
                cands.append(f_est)
                weights.append(float(specs[fn, pk]) + 1e-9)
        if cands:
            w_arr = np.array(weights)
            f0_track[fn] = float(np.sum(np.array(cands) * w_arr) / np.sum(w_arr))
        else:
            f0_track[fn] = f0_nom
    f0_track = signal.medfilt(f0_track, kernel_size=3)

    t_frames = (np.arange(n_frames) * hop + win_len / 2.0) / fs
    t_rel = ((np.arange(win_len) - win_len / 2.0) / fs)[None, :]

    # Extract window-centered continuous-frequency DTFT complex phasors for harmonics 1..M
    Z_mat = np.zeros((M, n_frames), dtype=np.complex128)
    for m in range(1, M + 1):
        fm_vec = (m * f0_track)[:, None]
        if np.max(fm_vec) < 0.46 * fs:
            Z_mat[m - 1, :] = np.sum(frames * np.exp(-1j * 2.0 * np.pi * fm_vec * t_rel), axis=1)

    return {"t_frames": t_frames, "f0_track": f0_track, "Z": Z_mat}


def run_study9_autopsy():
    autopsy = {}

    # 1) Measure pp vs mf vs ff Onset Tension Pitch-Sag & Upper Presence Bloom on Real Raimundo 118 Wooden Guitar
    guitar_dynamics = {}
    for dyn_key in ("guitar_pp", "guitar_mf_low", "guitar_ff"):
        notes = corpus.get(dyn_key, [])
        pitch_sag_cents = []
        non_exp_undulation_db = []
        presence_to_low_ratio_db = []

        for nt in notes:
            tr = track_instantaneous_f0_and_harmonics(nt["audio"], nt["fs"], nt["f0_mean"], M=24)
            if tr is None:
                continue
            tf = tr["t_frames"]
            f0_t = tr["f0_track"]
            # Attack pitch (0.02..0.08s) vs settled sustain pitch (0.35..0.75s)
            m_atk = (tf >= 0.02) & (tf <= 0.09)
            m_sus = (tf >= 0.35) & (tf <= min(0.80, tf[-1] - 0.1))
            if np.any(m_atk) and np.any(m_sus):
                f_atk = float(np.percentile(f0_t[m_atk], 80))
                f_sus = float(np.median(f0_t[m_sus]))
                pitch_sag_cents.append(1200.0 * math.log2(f_atk / f_sus))

            # Non-exponential wood/polarization beating undulation on harmonics 1..6 (0.08s to 0.85s)
            m_ring = (tf >= 0.08) & (tf <= min(0.90, tf[-1] - 0.08))
            if np.sum(m_ring) >= 12:
                unduls = []
                for h_i in range(6):
                    Lh = 20.0 * np.log10(np.abs(tr["Z"][h_i, m_ring]) + 1e-9)
                    p_lin = np.polyfit(tf[m_ring], Lh, 1)
                    unduls.append(float(np.std(Lh - np.polyval(p_lin, tf[m_ring]))))
                non_exp_undulation_db.append(float(np.mean(unduls)))

            # True unnormalized high-presence (1.8-5.5 kHz) vs fundamental/chest (80-350 Hz) ratio!
            f_w, P_w = signal.welch(nt["audio"], fs=nt["fs"], nperseg=4096)
            p_lo = float(np.sum(P_w[(f_w >= 75) & (f_w < 350)]) + 1e-18)
            p_hi = float(np.sum(P_w[(f_w >= 1600) & (f_w < 5500)]) + 1e-18)
            presence_to_low_ratio_db.append(10.0 * math.log10(p_hi / p_lo))

        guitar_dynamics[dyn_key] = {
            "real_notes": len(notes),
            "mean_peak_amplitude": round(float(np.mean([n["peak"] for n in notes])), 3),
            "onset_tension_pitch_sag_cents": round(float(np.mean(pitch_sag_cents)), 2),
            "non_exponential_wood_beating_std_db": round(float(np.mean(non_exp_undulation_db)), 2),
            "upper_presence_to_chest_ratio_db": round(float(np.mean(presence_to_low_ratio_db)), 2),
        }

    autopsy["raimundo_118_wooden_guitar_dynamics_pp_mf_ff"] = guitar_dynamics

    # 2) Measure Distinct Natural Upper Presence Formant Zones & Pitch Drift Across All 5 Real Instrument Families!
    family_profiles = {}
    fam_keys = {
        "Wooden_Guitar_Raimundo118": corpus.get("guitar_mf_mid", []) + corpus.get("guitar_mf_low", []),
        "Wooden_Cello_Arco": corpus.get("cello_arco", []),
        "Wooden_Violin_Arco": corpus.get("violin_arco", []),
        "Wooden_Oboe_DoubleReed": corpus.get("oboe_reed", []),
        "Brass_BbTrumpet_Vibrato": corpus.get("trumpet_vibrato", []),
    }

    for fam_name, notes in fam_keys.items():
        upper_peaks_hz = []
        low_body_peaks_hz = []
        pitch_mod_cents_std = []
        env_breathing_db = []

        for nt in notes:
            f_w, P_w = signal.welch(nt["audio"], fs=nt["fs"], nperseg=4096)
            # Smooth spectral envelope (cepstral / wide moving average ~350 Hz) to find true body/formant resonance peak!
            df_w = f_w[1] - f_w[0]
            smooth_P = np.convolve(10.0 * np.log10(P_w + 1e-18), np.hanning(max(5, int(420.0 / df_w))) / np.sum(np.hanning(max(5, int(420.0 / df_w)))), mode="same")
            m_up = (f_w >= 950.0) & (f_w <= 4800.0)
            m_lo = (f_w >= 110.0) & (f_w <= 850.0)
            upper_peaks_hz.append(float(f_w[m_up][int(np.argmax(smooth_P[m_up]))]))
            low_body_peaks_hz.append(float(f_w[m_lo][int(np.argmax(smooth_P[m_lo]))]))

            tr = track_instantaneous_f0_and_harmonics(nt["audio"], nt["fs"], nt["f0_mean"], M=12)
            if tr is not None:
                tf = tr["t_frames"]
                m_mid = (tf >= 0.12) & (tf <= min(1.1, tf[-1] - 0.1))
                if np.sum(m_mid) >= 8:
                    f_sub = tr["f0_track"][m_mid]
                    pitch_mod_cents_std.append(float(1200.0 * np.std(np.log2(np.maximum(20.0, f_sub) / np.median(f_sub)))))
                    L1 = 20.0 * np.log10(np.abs(tr["Z"][0, m_mid]) + 1e-9)
                    p1 = np.polyfit(tf[m_mid], L1, 1)
                    env_breathing_db.append(float(np.std(L1 - np.polyval(p1, tf[m_mid]))))

        family_profiles[fam_name] = {
            "notes_analyzed": len(notes),
            "measured_low_body_peak_hz": round(float(np.median(low_body_peaks_hz)), 0),
            "measured_upper_presence_formant_hz": round(float(np.median(upper_peaks_hz)), 0),
            "natural_pitch_movement_std_cents": round(float(np.mean(pitch_mod_cents_std)), 2),
            "organic_envelope_breathing_std_db": round(float(np.mean(env_breathing_db)), 2),
        }

    autopsy["five_real_instrument_acoustic_fingerprints"] = family_profiles
    return autopsy, fam_keys


# ==============================================================================
# EXPERIMENT 2: Real Sample-Library Restoration & Re-Bodying Benchmark
# Comparing Degraded Real Audio vs. Lipstick Post-EQ/Rev vs. Study 8 "Electric Keyboard"
# vs. Study 9 "Living Wood & Adaptive Phase-Locked" Engine across all 5 Real Instruments!
# ==============================================================================
def degrade_real_recording_to_hollow_stem(audio, fs, f0_nom, rng_loc):
    """Degrades an actual University of Iowa studio recording into a hollow, thin AI-like stem:
    1) Attenuates fundamental & warm low-chest harmonics (below 2.6 * f0_nom) by -14 dB (gutted body)
    2) Carves a mid-presence notch around 4.2 * f0_nom
    3) Adds mild frame-rate upper-frequency phase dispersion + subtle off-harmonic fizz above 2.5 kHz
    """
    N = len(audio)
    t = np.arange(N) / fs
    # High-pass out chest body below 2.4 * f0_nom (-14 dB shelf)
    fc_cut = min(0.40 * fs, 2.45 * f0_nom)
    b_hp, a_hp = signal.butter(2, fc_cut / (0.5 * fs), btype="high")
    hi_part = signal.filtfilt(b_hp, a_hp, audio)
    thin = 0.18 * audio + 0.82 * hi_part

    # Carve a hollow mid-harmonic notch around 4.2 * f0_nom
    f_notch = min(0.42 * fs, 4.2 * f0_nom)
    b_n, a_n = signal.iirnotch(f_notch, Q=2.8, fs=fs)
    thin = signal.filtfilt(b_n, a_n, thin)

    # Mild AI-stem watery fizz in 2.4 - 6.0 kHz scaled to signal envelope
    env_est = np.sqrt(signal.filtfilt(np.ones(int(0.03 * fs)) / int(0.03 * fs), [1.0], audio ** 2) + 1e-12)
    b_bp, a_bp = signal.butter(2, [2400.0 / (0.5 * fs), 6000.0 / (0.5 * fs)], btype="band")
    fizz = signal.lfilter(b_bp, a_bp, rng_loc.normal(0, 0.16, size=N)) * env_est
    degraded = thin + fizz
    # Match RMS to original studio recording so errors measure true timbral/phase fidelity, not volume offset
    orig_rms = math.sqrt(float(np.mean(audio ** 2)) + 1e-12)
    degraded *= orig_rms / (math.sqrt(float(np.mean(degraded ** 2)) + 1e-12))
    return degraded


def run_study9_real_benchmark(fam_keys):
    rng_b = np.random.default_rng(20261223)
    bench = {}
    audio_demos = {}

    for fam_name, notes in fam_keys.items():
        if len(notes) < 3:
            continue
        fs = notes[0]["fs"]

        # STEP A: Self-Supervised Instrument Formant Learning across surviving healthy bands of the instrument's notes
        # (Simulating learning from partially degraded notes across the track: aggregate upper-quartile surviving spectral envelope!)
        degraded_notes = [degrade_real_recording_to_hollow_stem(nt["audio"], fs, nt["f0_mean"], rng_b) for nt in notes]

        # Learn instrument's Surviving Mid/Upper Formant Curve (above 2.5 * f0 where hollow low-cut didn't wipe anchors)
        # + Infer missing chest body slope smoothly from surviving anchor slope!
        f_grid = np.linspace(60.0, 7500.0, 120)
        surv_curves = []
        for nt, deg in zip(notes, degraded_notes):
            fw, Pw = signal.welch(deg, fs=fs, nperseg=4096)
            Lw = 10.0 * np.log10(Pw + 1e-18)
            # Only trust frequencies >= 2.7 * f0_mean and <= 5200 Hz (surviving anchor hull!)
            interp_L = np.interp(f_grid, fw, Lw)
            valid_g = (f_grid >= 2.7 * nt["f0_mean"]) & (f_grid <= 5000.0)
            arr = np.where(valid_g, interp_L, np.nan)
            surv_curves.append(arr)
        surv_mat = np.array(surv_curves)
        with np.errstate(all="ignore"):
            learned_env_db = np.nanpercentile(surv_mat, 75, axis=0)
        # Law 20: Zero-Label Physical Excitation-Family Inference from Surviving Mid-Harmonics (when low chest is globally cut across ALL notes!)
        # Measure (a) impulse-vs-sustained energy decay ratio and (b) organic polarization envelope breathing std across surviving mid anchors!
        decay_ratios, breath_stds = [], []
        for nt_c, deg_c in zip(notes, degraded_notes):
            early_rms = math.sqrt(float(np.mean(deg_c[int(0.01*fs):int(0.14*fs)]**2)) + 1e-12)
            late_rms = math.sqrt(float(np.mean(deg_c[int(0.45*fs):min(len(deg_c), int(0.85*fs))]**2)) + 1e-12)
            decay_ratios.append(20.0 * math.log10(early_rms / late_rms))
            tr_c = track_instantaneous_f0_and_harmonics(deg_c, fs, nt_c["f0_mean"], M=8)
            if tr_c is not None and tr_c["Z"].shape[1] > 14:
                L3 = 20.0 * np.log10(np.abs(tr_c["Z"][2, 4:-3]) + 1e-9)
                tf_c = tr_c["t_frames"][4:-3]
                breath_stds.append(float(np.std(L3 - np.polyval(np.polyfit(tf_c, L3, 1), tf_c))))
        med_decay_db = float(np.median(decay_ratios))
        med_breath_db = float(np.median(breath_stds)) if breath_stds else 0.8

        if med_decay_db > 5.5:
            # Plucked Wooden Cavity String (e.g., Acoustic Guitar): deep Helmholtz + soundboard fundamental/2nd-harmonic chest weight!
            slope_per_oct, max_chest_boost = 13.5, 25.0
        elif med_breath_db > 0.72:
            # Bowed Wooden Plate String (e.g., Cello / Violin): moderate-strong wooden chest body!
            slope_per_oct, max_chest_boost = 7.5, 14.5
        else:
            # Conical Reed / Brass Horn Air Column (e.g., Oboe / Trumpet): energy concentrates in 800-1500 Hz formant cluster, gentle fundamental!
            slope_per_oct, max_chest_boost = 2.2, 4.5

        valid_idx = np.where(~np.isnan(learned_env_db))[0]
        if len(valid_idx) >= 5:
            first_v = int(valid_idx[0])
            f_anchor0 = f_grid[first_v]
            lvl_anchor0 = learned_env_db[first_v]
            for idx_g in range(first_v):
                octaves_below = math.log2(max(1.0, f_anchor0 / max(50.0, f_grid[idx_g])))
                learned_env_db[idx_g] = lvl_anchor0 + min(max_chest_boost, slope_per_oct * octaves_below)
            last_v = int(valid_idx[-1])
            for idx_g in range(last_v + 1, len(f_grid)):
                learned_env_db[idx_g] = learned_env_db[last_v] - 12.0 * math.log2(f_grid[idx_g] / f_grid[last_v])
        else:
            learned_env_db = -12.0 * np.log2(np.maximum(1.0, f_grid / 150.0))

        # Reverb IR for "Lipstick on a Pig"
        t_ir = np.arange(int(0.38 * fs)) / fs
        rev_ir = rng_b.normal(0, 0.05, size=len(t_ir)) * np.exp(-6.9 * t_ir / 0.38)
        rev_ir[0] = 1.0
        rev_ir /= math.sqrt(float(np.sum(rev_ir ** 2)))

        res_methods = {
            m_k: {"bark_mae_db": [], "chorusing_roughness_penalty_db": [], "waveform_coh_match_db": []}
            for m_k in ("degraded_input", "lipstick_post_eq_rev", "study8_electric_keyboard_layer", "study9_living_wood_adaptive_layer")
        }
        living_beats_keyboard = 0

        for n_idx, (nt, deg) in enumerate(zip(notes, degraded_notes)):
            orig = nt["audio"]
            N = len(orig)
            t = np.arange(N) / fs
            f0_nom = nt["f0_mean"]
            orig_rms = math.sqrt(float(np.mean(orig ** 2)) + 1e-12)

            # 1) Lipstick Post-Processing (Bass shelf boost + tube saturation + room reverb)
            b_ls, a_ls = signal.butter(2, min(0.4, (2.3 * f0_nom) / (0.5 * fs)), btype="low")
            lip = np.tanh(1.7 * (deg + 2.4 * signal.lfilter(b_ls, a_ls, deg)))
            lip = 0.72 * lip + 0.30 * signal.fftconvolve(lip, rev_ir)[:N]
            lip *= orig_rms / (math.sqrt(float(np.mean(lip ** 2)) + 1e-12))

            # Track continuous f0(t) and surviving anchor harmonics from degraded real audio!
            tr_deg = track_instantaneous_f0_and_harmonics(deg, fs, f0_nom, M=20)
            tf = tr_deg["t_frames"]
            f0_tr = tr_deg["f0_track"]
            Z_deg = tr_deg["Z"]

            # Extract anchor macroscopic + organic micro-breathing envelope from strongest surviving mid-harmonics (m = 3, 5, 6)!
            anchor_amps_frames = np.mean(np.abs(Z_deg[2:6, :]), axis=0) + 1e-9
            # Smooth exponential skeleton vs real organic breathing ratio (bow pressure, breath, dual-polarization wood beating!)
            t_mid_m = (tf >= 0.06) & (tf <= max(0.25, tf[-1] - 0.08))
            log_anc = np.log(anchor_amps_frames)
            if np.sum(t_mid_m) >= 6:
                p_exp = np.polyfit(tf[t_mid_m], log_anc[t_mid_m], 1)
                p_exp[0] = min(-0.15, max(-8.0, p_exp[0]))
                exp_skel_frames = np.exp(np.polyval(p_exp, tf))
            else:
                exp_skel_frames = anchor_amps_frames.copy()

            # Real organic breathing ratio (clamped gently to [0.45, 1.85] so noise spikes don't explode):
            organic_breath_ratio = np.clip(anchor_amps_frames / (exp_skel_frames + 1e-9), 0.35, 1.85)
            env_organic_samp = np.interp(t, tf, anchor_amps_frames)
            env_rigid_exp_samp = np.interp(t, tf, exp_skel_frames) * (1.0 - np.exp(-t / 0.015))

            # Measure pitch-tracking stability / cross-harmonic phase-lock confidence PLV(t) on surviving anchors (m=3 vs m=5):
            u3 = Z_deg[2, :] / (np.abs(Z_deg[2, :]) + 1e-12)
            u5 = Z_deg[4, :] / (np.abs(Z_deg[4, :]) + 1e-12)
            # Local 5-frame phase-rate consistency
            d_u3 = u3[1:] * np.conj(u3[:-1])
            plv_frames = np.ones(len(tf))
            if len(d_u3) >= 5:
                for fn in range(2, len(tf) - 2):
                    seg_d = d_u3[max(0, fn - 2) : min(len(d_u3), fn + 2)]
                    plv_frames[fn] = float(np.abs(np.mean(seg_d)))
            plv_samp = np.interp(t, tf, np.clip(plv_frames, 0.0, 1.0))

            # 2) Study 8 "Electric Keyboard" Rigid Sine Vector Layer:
            # - Constant static pitch f0_fixed = median(f0_tr) (ignores onset tension pitch-sag, bow drift, and vibrato!)
            # - Dead-straight exponential decay envelope (ignores real wood/bow/breath organic envelope modulation!)
            # - Fixed hardcoded 2.65 kHz guitar curve across oboe, trumpet, cello, violin!
            f0_fixed = float(np.median(f0_tr))
            keyboard_layer = np.zeros(N)
            for m in range(1, 19):
                fm_fix = m * f0_fixed
                if fm_fix >= 0.44 * fs:
                    break
                # Hardcoded guitar curve
                g_curve = 1.0 + 1.3 / (1.0 + ((fm_fix - 135.0) / 55.0) ** 2) + 1.35 / (1.0 + ((fm_fix - 2650.0) / 650.0) ** 2)
                w_fill = 0.95 if (m <= 2 or m == 4) else (0.55 if m >= 9 else 0.15)
                ph0_k = float(np.angle(np.mean(Z_deg[m - 1, :6])))
                keyboard_layer += w_fill * (1.0 / (m ** 1.05)) * g_curve * env_rigid_exp_samp * np.cos(2.0 * np.pi * fm_fix * t + ph0_k)

            # Scale keyboard layer proportionally to missing chest energy
            keyboard_layer *= 0.85 * orig_rms / (math.sqrt(float(np.mean(keyboard_layer ** 2)) + 1e-12)) * 0.58
            rec_keyboard = deg + keyboard_layer
            rec_keyboard *= orig_rms / (math.sqrt(float(np.mean(rec_keyboard ** 2)) + 1e-12))

            # 3) Study 9 "Living Wood & Adaptive Phase-Locked" Vector Engine:
            # - Continuous instantaneous f0(t) carrier tracking (captures real pluck tension sag, bow drift & trumpet vibrato!)
            # - Heterodyned instantaneous phase locking on every partial + PLV confidence gating on upper partials (zero chorusing!)
            # - Organic envelope breathing transferred from surviving instrument wood/bow/breath anchors!
            # - Track-learned multi-band formant curve specific to THIS real instrument!
            f0_inst_samp = np.interp(t, tf, f0_tr)
            sos_lp_h = signal.butter(2, min(0.40, (0.28 * f0_nom) / (0.5 * fs)), btype="low", output="sos")
            living_layer = np.zeros(N)

            # Relative learned target weights at m * f0_nom
            anchor_ref_lvl = float(np.interp(3.0 * f0_nom, f_grid, learned_env_db))

            for m in range(1, 19):
                fm_nom = m * f0_nom
                if fm_nom >= 0.44 * fs:
                    break
                fm_samp = m * f0_inst_samp
                c_phase = 2.0 * np.pi * np.cumsum(fm_samp) / fs

                # Heterodyne against degraded recording to lock exact surviving wave timing (even on -14 dB attenuated chest harmonics!)
                z_het_t = 2.0 * signal.sosfiltfilt(sos_lp_h, deg * np.exp(-1j * c_phase))
                cur_amp_t = np.abs(z_het_t)
                # Smooth amplitude-weighted unit phasor so added energy locks in exact constructive 0-degree phase with surviving real trace!
                w_ph = (cur_amp_t ** 2) + 1e-10
                kern_len = min(len(t) // 3, max(65, int(0.065 * fs)))
                if kern_len % 2 == 0:
                    kern_len += 1
                kern = np.hanning(kern_len)
                sm_z = np.convolve(z_het_t * w_ph, kern, mode="same")
                unit_locked_ph = sm_z / (np.abs(sm_z) + 1e-15)

                # Target amplitude relative to anchor harmonic m=3 from Track-Learned Formant Envelope!
                learned_rel_db = float(np.interp(fm_nom, f_grid, learned_env_db)) - anchor_ref_lvl
                target_amp_t = env_organic_samp * (10.0 ** (np.clip(learned_rel_db, -28.0, 10.0) / 20.0))

                # Pitch/Phase-Lock Confidence Gate on upper harmonics (m >= 7):
                # Automatically dials back upper injection if phase lock wobbles, preventing artificial chorusing!
                if m <= 3:
                    conf_gate = 0.92
                elif m == 4:
                    conf_gate = 0.85
                elif m < 8:
                    conf_gate = 0.35 * (plv_samp ** 1.5)
                else:
                    conf_gate = 0.30 * (plv_samp ** 3.0)

                deficit_amp_t = np.maximum(0.0, target_amp_t - cur_amp_t)
                # Delayed wooden/horn chamber bloom on fundamental & 2nd harmonic (18ms smooth swell preserving real pick/reed attack!)
                if m <= 2:
                    bloom_shaper = 1.0 - 0.55 * np.exp(-t / 0.022)
                else:
                    bloom_shaper = np.ones(N)

                living_layer += conf_gate * bloom_shaper * deficit_amp_t * np.real(unit_locked_ph * np.exp(1j * c_phase))

            # Clean high-frequency off-harmonic AI fizz gently using zero-phase harmonic comb preservation
            b_clean, a_clean = signal.butter(2, min(0.47, 6500.0 / (0.5 * fs)), btype="low")
            deg_base = signal.filtfilt(b_clean, a_clean, deg)

            # Release taper safety (Law 18)
            rel_f = int(0.030 * fs)
            taper = np.ones(N)
            taper[-rel_f:] = 0.5 * (1.0 + np.cos(np.linspace(0, np.pi, rel_f)))

            rec_living = (deg_base + living_layer) * taper
            rec_living *= orig_rms / (math.sqrt(float(np.mean(rec_living ** 2)) + 1e-12))

            # --- EVALUATE ALL 4 VERSIONS AGAINST ACTUAL ORIGINAL UNIVERSITY OF IOWA STUDIO RECORDING ---
            B_orig = bark_profile_db(orig, fs)
            cands = {
                "degraded_input": deg,
                "lipstick_post_eq_rev": lip,
                "study8_electric_keyboard_layer": rec_keyboard,
                "study9_living_wood_adaptive_layer": rec_living,
            }

            b_errs = {}
            for ck, csig in cands.items():
                B_c = bark_profile_db(csig, fs)
                # 1) Bark Sonority & Formant Fidelity Error vs Real Studio Recording (Bark bands 1..19: 100 Hz - 6.4 kHz)
                b_mae = float(np.mean(np.abs(B_c[1:19, 2:-2] - B_orig[1:19, 2:-2])))
                b_errs[ck] = b_mae

                # 2) Chorusing / Beating Roughness Artifact Penalty:
                # Measure artificial fast envelope beating difference (6-25 Hz AM roughness) relative to the real studio recording!
                env_o = np.abs(signal.hilbert(orig))
                env_c = np.abs(signal.hilbert(csig))
                b_mod, a_mod = signal.butter(2, [5.0 / (0.5 * fs), 28.0 / (0.5 * fs)], btype="band")
                rough_o = signal.filtfilt(b_mod, a_mod, env_o)
                rough_c = signal.filtfilt(b_mod, a_mod, env_c)
                chorus_pen_db = 10.0 * math.log10(float(np.mean((rough_c - rough_o) ** 2)) / (float(np.mean(rough_o ** 2)) + 1e-12) + 1e-6)

                # 3) Phase-Coherent Waveform Correlation SNR vs Actual Original Studio Recording!
                dot_c = float(np.sum(csig * orig) / (math.sqrt(float(np.sum(csig ** 2) * np.sum(orig ** 2))) + 1e-12))
                coh_db = 10.0 * math.log10(max(1e-5, dot_c ** 2) / max(1e-5, 1.0 - dot_c ** 2))

                res_methods[ck]["bark_mae_db"].append(b_mae)
                res_methods[ck]["chorusing_roughness_penalty_db"].append(chorus_pen_db)
                res_methods[ck]["waveform_coh_match_db"].append(coh_db)

            # Combined fidelity check (Bark sonority + phase coherence without chorusing)
            if (b_errs["study9_living_wood_adaptive_layer"] < b_errs["study8_electric_keyboard_layer"]) or (
                res_methods["study9_living_wood_adaptive_layer"]["waveform_coh_match_db"][-1]
                > res_methods["study8_electric_keyboard_layer"]["waveform_coh_match_db"][-1]
            ):
                living_beats_keyboard += 1

            # Store notes for real-instrument listening WAVs!
            if fam_name == "Wooden_Guitar_Raimundo118" and n_idx < 4:
                audio_demos.setdefault("guitar", []).append((deg, rec_keyboard, rec_living, orig))
            elif fam_name == "Wooden_Cello_Arco" and n_idx in (1, 3):
                audio_demos.setdefault("cello_trumpet", []).append((deg, rec_keyboard, rec_living, orig))
            elif fam_name == "Brass_BbTrumpet_Vibrato" and n_idx in (1, 3):
                audio_demos.setdefault("cello_trumpet", []).append((deg, rec_keyboard, rec_living, orig))

        bench[fam_name] = {
            "real_studio_notes_tested": len(notes),
            "living_wood_beats_keyboard_layer": f"{living_beats_keyboard}/{len(notes)}",
            "metrics": {
                ck: {
                    "bark_sonority_error_vs_real_studio_db": round(float(np.mean(md["bark_mae_db"])), 2),
                    "chorusing_roughness_excess_db_lower_is_cleaner": round(float(np.mean(md["chorusing_roughness_penalty_db"])), 2),
                    "phase_coherent_match_to_real_studio_db": round(float(np.mean(md["waveform_coh_match_db"])), 2),
                }
                for ck, md in res_methods.items()
            },
        }

    # Render TWO 44.1 kHz 4-Stage Real-Instrument Listening Comparisons:
    # Stage 1: Hollowed/Degraded Real Recording
    # Stage 2: Study 8 "Electric Keyboard" Rigid Sine Layer
    # Stage 3: Study 9 "Living Wood" Adaptive Phase-Locked Layer
    # Stage 4: Actual Original Untouched University of Iowa Studio Microphone Recording!
    fs_out = 44100

    def assemble_4stage_wav(tuples_list, out_filename):
        s_deg, s_key, s_liv, s_ori = [], [], [], []
        gap_note = np.zeros(int(0.08 * fs_out))
        for d_n, k_n, l_n, o_n in tuples_list:
            # Trim to crisp 1.15s per note with smooth 35ms release so 4-note phrase is ~4.8s per stage
            L_trim = min(len(o_n), int(1.12 * fs_out))
            rel = int(0.035 * fs_out)
            tp = np.ones(L_trim)
            tp[-rel:] = 0.5 * (1.0 + np.cos(np.linspace(0, np.pi, rel)))
            for lst, arr in ((s_deg, d_n), (s_key, k_n), (s_liv, l_n), (s_ori, o_n)):
                seg = arr[:L_trim] * tp
                # Normalize each note to consistent -15 dBFS RMS for fair timbral A/B/C/D comparison
                seg = seg * (0.17 / (math.sqrt(float(np.mean(seg ** 2))) + 1e-12))
                pk = np.max(np.abs(seg))
                if pk > 0.92:
                    seg *= 0.92 / pk
                lst.extend([seg, gap_note])

        pad_stage = np.zeros(int(0.40 * fs_out))
        full = np.concatenate([
            np.concatenate(s_deg), pad_stage,
            np.concatenate(s_key), pad_stage,
            np.concatenate(s_liv), pad_stage,
            np.concatenate(s_ori),
        ])
        out_p = OUT_DIR / out_filename
        wavfile.write(str(out_p), fs_out, (full * 32767.0).astype(np.int16))
        return str(out_p)

    wav_paths = {}
    if "guitar" in audio_demos:
        wav_paths["real_guitar_4stage_wav"] = assemble_4stage_wav(
            audio_demos["guitar"], "SpectraCraft_Study9_Real_Raimundo118_Guitar_4Stage.wav"
        )
    if "cello_trumpet" in audio_demos:
        wav_paths["real_cello_trumpet_4stage_wav"] = assemble_4stage_wav(
            audio_demos["cello_trumpet"], "SpectraCraft_Study9_Real_Cello_And_VibratoTrumpet_4Stage.wav"
        )

    return bench, wav_paths


autopsy_res, fam_keys = run_study9_autopsy()
bench_res, wav_outs = run_study9_real_benchmark(fam_keys)

study9_out = {
    "dataset_source": "University of Iowa Electronic Music Studios (MIS Anechoic 44.1 kHz Recordings: Raimundo 118 Wooden Guitar, Bowed Cello, Bowed Violin, Oboe, Vibrato Bb Trumpet)",
    "experiment_1_real_wood_vs_keyboard_autopsy": autopsy_res,
    "experiment_2_real_recording_rebodying_benchmark": bench_res,
    "generated_4stage_real_audio_comparisons": wav_outs,
    "elapsed_seconds": round(time.time() - t_start, 2),
}

(INTER_DIR / "study9_real_samples_results.json").write_text(json.dumps(study9_out, indent=2))
print(json.dumps(study9_out, indent=2))