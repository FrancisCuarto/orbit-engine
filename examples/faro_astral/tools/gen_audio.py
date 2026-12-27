import math
import os
import tempfile
import subprocess
import wave
import numpy as np

ASSETS_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
TMP_WAV_DIR = os.path.join(tempfile.gettempdir(), "faro_astral", "tmp_audio")
os.makedirs(ASSETS_DIR, exist_ok=True)
os.makedirs(TMP_WAV_DIR, exist_ok=True)

SR = 44100


def midi_to_hz(m):
    return 440.0 * (2.0 ** ((m - 69.0) / 12.0))


def one_pole_lpf(x, cutoff_hz):
    """Simple warm one-pole lowpass filter on mono or stereo array."""
    rc = 1.0 / (2.0 * math.pi * cutoff_hz)
    dt = 1.0 / SR
    alpha = dt / (rc + dt)
    # Vectorized via FFT-based Butterworth-style smooth LPF (fast & zero-phase/clean)
    n = x.shape[0]
    freqs = np.fft.rfftfreq(n, 1.0 / SR)
    resp = 1.0 / np.sqrt(1.0 + (freqs / cutoff_hz) ** 4)
    if x.ndim == 2:
        out = np.empty_like(x)
        for ch in range(x.shape[1]):
            out[:, ch] = np.fft.irfft(np.fft.rfft(x[:, ch]) * resp, n=n)
        return out
    return np.fft.irfft(np.fft.rfft(x) * resp, n=n)


def bandpass_fft(x, low_hz, high_hz):
    n = x.shape[0]
    freqs = np.fft.rfftfreq(n, 1.0 / SR)
    lp = 1.0 / np.sqrt(1.0 + (freqs / high_hz) ** 4)
    hp = 1.0 / np.sqrt(1.0 + (low_hz / np.maximum(freqs, 1e-3)) ** 4)
    resp = lp * hp
    if x.ndim == 2:
        out = np.empty_like(x)
        for ch in range(x.shape[1]):
            out[:, ch] = np.fft.irfft(np.fft.rfft(x[:, ch]) * resp, n=n)
        return out
    return np.fft.irfft(np.fft.rfft(x) * resp, n=n)


def stereo_reverb(sig, wet=0.32, decay=1.8, predelay_ms=18.0, bright=5200.0):
    """Lush convolution stereo reverb using exponentially decaying stereo diffuse noise IR."""
    ir_len = int(SR * min(decay * 1.4, 3.2))
    rng = np.random.default_rng(12345)
    t = np.arange(ir_len, dtype=np.float64) / SR
    env = np.exp(-t * (5.0 / max(decay, 0.2)))
    # Smooth onset ramp after predelay
    pd = int(SR * predelay_ms / 1000.0)
    ir = np.zeros((ir_len, 2), dtype=np.float64)
    noise = rng.standard_normal((ir_len, 2))
    # Early reflections taps
    for tap_ms, amp, pan in [(14, 0.55, -0.5), (27, 0.45, 0.6), (43, 0.38, -0.35), (68, 0.30, 0.45)]:
        idx = int(SR * tap_ms / 1000.0)
        if idx < ir_len:
            ir[idx, 0] += amp * (0.5 - 0.5 * pan)
            ir[idx, 1] += amp * (0.5 + 0.5 * pan)
    diffuse = noise * env[:, None]
    diffuse = one_pole_lpf(diffuse, bright)
    if pd < ir_len:
        ramp = np.minimum(np.arange(ir_len - pd) / (SR * 0.025), 1.0)
        ir[pd:, :] += diffuse[: ir_len - pd, :] * ramp[:, None] * 0.22
    # Normalize IR energy
    ir /= np.sqrt(np.sum(ir ** 2) / 2.0 + 1e-12)

    n_sig = sig.shape[0]
    n_fft = 1 << int(math.ceil(math.log2(n_sig + ir_len)))
    out = np.zeros((n_sig + ir_len - 1, 2), dtype=np.float64)
    for ch in range(2):
        S = np.fft.rfft(sig[:, ch], n=n_fft)
        H = np.fft.rfft(ir[:, ch], n=n_fft)
        conv = np.fft.irfft(S * H, n=n_fft)[: n_sig + ir_len - 1]
        out[:, ch] = conv
    dry_pad = np.zeros_like(out)
    dry_pad[:n_sig, :] = sig
    return dry_pad * (1.0 - wet * 0.35) + out * wet


def stereo_pan(mono, pan):
    """Equal-power pan: pan in [-1, 1]."""
    ang = (pan + 1.0) * math.pi * 0.25
    return np.stack([mono * math.cos(ang), mono * math.sin(ang)], axis=-1)


def add_voice(buf, start_s, voice_stereo):
    i0 = int(round(start_s * SR))
    if i0 < 0 or i0 >= buf.shape[0]:
        return
    i1 = min(i0 + voice_stereo.shape[0], buf.shape[0])
    buf[i0:i1, :] += voice_stereo[: i1 - i0, :]


def synth_harp_celesta(freq, dur, vel=0.5, bright=1.0, pan=0.0):
    """Crystalline music-box / celestial harp voice via gentle FM + harmonic overtones."""
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    att = np.minimum(t / 0.006, 1.0)
    dec1 = np.exp(-t * (2.6 / max(dur * 0.65, 0.2)))
    dec2 = np.exp(-t * (7.5 / max(dur * 0.5, 0.15)))
    # Subtle FM sparkle
    fm = 0.22 * bright * np.exp(-t * 12.0) * np.sin(2.0 * math.pi * freq * 3.0 * t)
    sig = (
        1.00 * np.sin(2.0 * math.pi * freq * t + fm) * dec1
        + 0.32 * bright * np.sin(2.0 * math.pi * freq * 2.0 * t) * dec2
        + 0.14 * bright * np.sin(2.0 * math.pi * freq * 3.003 * t) * np.exp(-t * 11.0)
        + 0.06 * bright * np.sin(2.0 * math.pi * freq * 5.01 * t) * np.exp(-t * 18.0)
    )
    fade_out = np.minimum((dur - t) / 0.04, 1.0).clip(0.0, 1.0)
    return stereo_pan(sig * att * fade_out * vel, pan)


def synth_marimba(freq, dur, vel=0.5, pan=0.0):
    """Warm wooden marimba voice: fundamental + 4th harmonic mallet strike."""
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    att = np.minimum(t / 0.004, 1.0)
    sig = (
        1.00 * np.sin(2.0 * math.pi * freq * t) * np.exp(-t * 6.5)
        + 0.26 * np.sin(2.0 * math.pi * freq * 3.98 * t) * np.exp(-t * 24.0)
        + 0.08 * np.sin(2.0 * math.pi * freq * 2.0 * t) * np.exp(-t * 16.0)
    )
    fade_out = np.minimum((dur - t) / 0.02, 1.0).clip(0.0, 1.0)
    return stereo_pan(sig * att * fade_out * vel, pan)


def synth_tubular_bell(freq, dur, vel=0.45, pan=0.0):
    """Majestic warm observatory tubular bell with lush harmonic partials."""
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    att = np.minimum(t / 0.008, 1.0)
    partials = [(1.0, 1.0, 0.9), (2.0, 0.45, 1.5), (2.756, 0.22, 2.4), (4.0, 0.12, 3.8), (5.404, 0.06, 5.2)]
    sig = np.zeros(n, dtype=np.float64)
    for ratio, amp, rate in partials:
        sig += amp * np.sin(2.0 * math.pi * freq * ratio * t) * np.exp(-t * rate)
    fade_out = np.minimum((dur - t) / 0.12, 1.0).clip(0.0, 1.0)
    return stereo_pan(sig * att * fade_out * vel, pan)


def synth_pad_chord(midi_notes, dur, vel=0.22, cutoff=1750.0, attack=0.7, release=0.9):
    """Lush detuned stereo coral/string pad with warm gentle vibrato."""
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    env = np.minimum(t / max(attack, 0.05), 1.0) * np.minimum((dur - t) / max(release, 0.05), 1.0)
    env = np.clip(env, 0.0, 1.0)
    # Smooth S-curve envelope
    env = env * env * (3.0 - 2.0 * env)
    out = np.zeros((n, 2), dtype=np.float64)
    for idx, m in enumerate(midi_notes):
        f0 = midi_to_hz(m)
        vib = 1.0 + 0.0022 * np.sin(2.0 * math.pi * (4.2 + 0.3 * idx) * t)
        for det, pan in [(-0.0045, -0.55), (0.0, 0.0), (0.0045, 0.55)]:
            f = f0 * (1.0 + det)
            ph = 2.0 * math.pi * np.cumsum(f * vib) / SR
            # Soft warm saw-like additive sum (first 5 harmonics rolling off)
            w = (
                1.00 * np.sin(ph)
                + 0.42 * np.sin(2 * ph)
                + 0.20 * np.sin(3 * ph)
                + 0.10 * np.sin(4 * ph)
                + 0.05 * np.sin(5 * ph)
            )
            out += stereo_pan(w, pan)
    out /= max(len(midi_notes) * 3.0, 1.0)
    out = one_pole_lpf(out, cutoff)
    return out * env[:, None] * vel


def synth_warm_bass(freq, dur, vel=0.35):
    """Warm rounded acoustic/synth sub-bass pulse."""
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    att = np.minimum(t / 0.015, 1.0)
    dec = np.exp(-t * 2.2)
    rel = np.minimum((dur - t) / 0.04, 1.0).clip(0.0, 1.0)
    sig = (
        1.0 * np.sin(2.0 * math.pi * freq * t)
        + 0.30 * np.sin(2.0 * math.pi * freq * 2.0 * t) * np.exp(-t * 5.0)
        + 0.08 * np.sin(2.0 * math.pi * freq * 3.0 * t) * np.exp(-t * 9.0)
    )
    return stereo_pan(sig * att * dec * rel * vel, 0.0)


def synth_clock_tick(accent=False, pan=0.0):
    """Subtle clockwork escapement tick-tock for observatory rhythm."""
    dur = 0.045
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    f = 2450.0 if accent else 1820.0
    sig = np.sin(2.0 * math.pi * f * t) * np.exp(-t * 95.0)
    sig += 0.4 * np.sin(2.0 * math.pi * (f * 1.62) * t) * np.exp(-t * 140.0)
    return stereo_pan(sig * (0.14 if accent else 0.09), pan)


def wrap_loop(wet_stereo, loop_sec):
    """Folds reverb tail back into the start of the loop for a 100% seamless click-free loop."""
    n_loop = int(round(loop_sec * SR))
    out = np.zeros((n_loop, 2), dtype=np.float64)
    out += wet_stereo[:n_loop, :]
    tail = wet_stereo[n_loop:, :]
    n_tail = min(tail.shape[0], n_loop)
    out[:n_tail, :] += tail[:n_tail, :]
    # Tiny 3ms cosine crossfade guard at exact boundary
    xf = int(SR * 0.003)
    w = 0.5 * (1.0 - np.cos(np.linspace(0, math.pi, xf)))[:, None]
    seam_start = out[:xf, :].copy()
    seam_end = out[-xf:, :].copy()
    out[:xf, :] = seam_start * w + seam_end * (1.0 - w) * 0.5 + seam_start * (1.0 - w) * 0.5
    return out


def normalize_stereo(sig, peak_db=-1.5):
    sig = np.nan_to_num(sig, nan=0.0, posinf=0.0, neginf=0.0)
    peak = np.max(np.abs(sig))
    if peak < 1e-9:
        raise ValueError("Silent audio buffer!")
    target = 10.0 ** (peak_db / 20.0)
    sig = sig * (target / peak)
    # Soft saturation safety net
    return np.clip(sig, -0.99, 0.99)


def write_wav_16bit(path, stereo):
    pcm = np.round(stereo * 32767.0).astype(np.int16)
    with wave.open(path, "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm.tobytes())


def write_ogg(ogg_path, stereo):
    tmp_wav = os.path.join(TMP_WAV_DIR, os.path.basename(ogg_path) + ".wav")
    write_wav_16bit(tmp_wav, stereo)
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-i", tmp_wav, "-c:a", "libvorbis", "-q:a", "5", ogg_path],
        check=True,
    )


def gen_bgm_title():
    """24.0s seamless loop: crystalline music-box/celestial harp arpeggios + warm pad in D Dorian."""
    loop_sec = 24.0
    beat = 0.75  # 80 BPM -> 8 bars of 4/4 = 32 beats = 24.0s
    buf = np.zeros((int(SR * (loop_sec + 3.0)), 2), dtype=np.float64)

    # 8-bar D Dorian progression
    chords = [
        [50, 57, 60, 64, 69],  # Dm9
        [43, 55, 59, 62, 67],  # G
        [41, 53, 57, 60, 64],  # Fmaj7
        [48, 55, 60, 62, 67],  # Cadd9
        [50, 57, 60, 64, 69],  # Dm9
        [45, 52, 57, 60, 64],  # Am7
        [46, 53, 57, 62, 65],  # Bbmaj7 (warm modal lift) -> or G/B for pure Dorian! Let's use G/B [47,55,59,62,67]
        [45, 52, 57, 62, 64],  # Asus4
    ]
    chords[6] = [47, 55, 59, 62, 67]  # G/B (pure D Dorian!)

    for bar, ch in enumerate(chords):
        t0 = bar * 4.0 * beat
        # Lush warm stereo pad
        add_voice(buf, t0, synth_pad_chord(ch[:4], 4.2 * beat, vel=0.22, cutoff=1500.0, attack=0.65, release=0.95))
        # Crystalline music-box / harp eighth-note arpeggio
        arp_notes = [ch[0] + 12, ch[1] + 12, ch[2] + 12, ch[3] + 12, ch[4] + 12, ch[3] + 12, ch[2] + 12, ch[4] + 12]
        for step, mn in enumerate(arp_notes):
            ts = t0 + step * 0.5 * beat
            pan = math.sin(step * 0.9 + bar) * 0.45
            vel = 0.34 if step % 4 == 0 else 0.24
            add_voice(buf, ts, synth_harp_celesta(midi_to_hz(mn), 1.8, vel=vel, bright=1.05, pan=pan))
        # High delicate starlight bell melody notes
        melody = {
            0: [(0.0, 81), (2.5, 79)],
            1: [(0.0, 76), (2.0, 74)],
            2: [(0.0, 72), (1.5, 74), (3.0, 76)],
            3: [(0.0, 79), (2.0, 76)],
            4: [(0.0, 81), (1.5, 84), (3.0, 81)],
            5: [(0.0, 79), (2.0, 76)],
            6: [(0.0, 74), (1.5, 76), (3.0, 79)],
            7: [(0.0, 76), (2.0, 74)],
        }
        for b_off, mn in melody[bar]:
            add_voice(buf, t0 + b_off * beat, synth_harp_celesta(midi_to_hz(mn), 2.4, vel=0.28, bright=1.25, pan=0.25 if bar % 2 == 0 else -0.25))

    wet = stereo_reverb(buf, wet=0.38, decay=2.2, predelay_ms=22.0, bright=4800.0)
    loop = normalize_stereo(wrap_loop(wet, loop_sec), peak_db=-1.8)
    write_ogg(os.path.join(ASSETS_DIR, "bgm_title.ogg"), loop)
    print("Generated bgm_title.ogg")


def gen_bgm_islands():
    """32.0s seamless loop: adventurous marimba/plucked harp melody + warm bass pulse + airy pad + clockwork tick-tock."""
    loop_sec = 32.0
    beat = 0.5  # 120 BPM -> 16 bars of 4/4 = 64 beats = 32.0s
    buf = np.zeros((int(SR * (loop_sec + 3.0)), 2), dtype=np.float64)

    prog = [
        # Part A (bars 0-7): bright adventurous D Dorian
        (50, [50, 57, 60, 64]),  # Dm7
        (48, [48, 55, 60, 64]),  # C
        (43, [43, 55, 59, 62]),  # G
        (45, [45, 52, 57, 60]),  # Am7
        (50, [50, 57, 60, 64]),  # Dm7
        (41, [41, 53, 57, 60]),  # F
        (43, [43, 55, 59, 62]),  # G
        (45, [45, 52, 57, 62]),  # Asus4
        # Part B (bars 8-15): lifted soaring phrase
        (41, [41, 53, 57, 60]),  # F
        (43, [43, 55, 59, 62]),  # G
        (45, [45, 52, 57, 60]),  # Am7
        (48, [48, 55, 60, 62]),  # Cadd9
        (50, [50, 57, 60, 64]),  # Dm7
        (43, [43, 55, 59, 62]),  # G
        (48, [48, 55, 60, 64]),  # C
        (45, [45, 52, 57, 60]),  # Am7
    ]

    mel_bars = [
        [(0, 74, 0.6), (1.0, 77, 0.5), (1.5, 79, 0.6), (2.5, 81, 0.8), (3.5, 79, 0.5)],
        [(0, 76, 0.8), (1.5, 72, 0.6), (2.5, 74, 0.7), (3.5, 76, 0.5)],
        [(0, 79, 0.8), (1.0, 76, 0.5), (2.0, 74, 0.8), (3.0, 71, 0.6)],
        [(0, 72, 0.9), (1.5, 74, 0.6), (2.5, 76, 0.8)],
        [(0, 74, 0.6), (1.0, 77, 0.5), (1.5, 81, 0.7), (2.5, 84, 0.9), (3.5, 81, 0.5)],
        [(0, 81, 0.7), (1.0, 79, 0.5), (2.0, 77, 0.7), (3.0, 76, 0.6)],
        [(0, 74, 0.8), (1.5, 76, 0.6), (2.5, 79, 0.9)],
        [(0, 76, 1.0), (2.0, 74, 0.8), (3.0, 72, 0.6)],
        # Part B
        [(0, 81, 0.7), (1.0, 84, 0.6), (2.0, 81, 0.7), (3.0, 79, 0.6)],
        [(0, 79, 0.8), (1.5, 76, 0.6), (2.5, 79, 0.7), (3.5, 81, 0.5)],
        [(0, 84, 0.8), (1.0, 81, 0.5), (2.0, 79, 0.7), (3.0, 76, 0.6)],
        [(0, 79, 1.0), (2.0, 76, 0.7), (3.0, 74, 0.6)],
        [(0, 74, 0.6), (1.0, 77, 0.6), (2.0, 81, 0.8), (3.0, 79, 0.6)],
        [(0, 79, 0.7), (1.0, 83, 0.6), (2.0, 81, 0.7), (3.0, 79, 0.6)],
        [(0, 76, 0.8), (1.5, 74, 0.6), (2.5, 72, 0.8)],
        [(0, 76, 0.9), (1.5, 74, 0.6), (2.5, 72, 0.5), (3.5, 74, 0.5)],
    ]

    for bar, (bass_m, ch) in enumerate(prog):
        t0 = bar * 4.0 * beat
        # Airy choral pad every 2 bars or each bar
        add_voice(buf, t0, synth_pad_chord([n + 12 for n in ch[1:]], 4.2 * beat, vel=0.14, cutoff=1850.0, attack=0.35, release=0.55))
        # Warm rhythmic bass pulse (beats 0, 1.5, 2.5)
        for bo, bv in [(0.0, 0.34), (1.5, 0.24), (2.5, 0.28)]:
            add_voice(buf, t0 + bo * beat, synth_warm_bass(midi_to_hz(bass_m - 12), 0.75 * beat, vel=bv))
        # Plucked harp accompaniment arpeggio
        for step in range(8):
            note = ch[step % len(ch)] + (12 if step >= 4 else 0)
            pan = -0.45 + (step % 4) * 0.3
            add_voice(buf, t0 + step * 0.5 * beat, synth_harp_celesta(midi_to_hz(note), 0.9, vel=0.17, bright=0.85, pan=pan))
        # Subtle clockwork escapement tick-tock on 8th notes
        for step in range(8):
            if step % 2 == 0 or step == 5:
                add_voice(buf, t0 + step * 0.5 * beat, synth_clock_tick(accent=(step % 4 == 0), pan=0.35 if step % 2 == 0 else -0.35))
        # Adventurous marimba + layered harp melody
        for bo, mn, dur_b in mel_bars[bar]:
            tm = t0 + bo * beat
            add_voice(buf, tm, synth_marimba(midi_to_hz(mn), dur_b * beat + 0.35, vel=0.38, pan=-0.12))
            add_voice(buf, tm, synth_harp_celesta(midi_to_hz(mn), dur_b * beat + 0.6, vel=0.16, bright=1.0, pan=0.18))

    wet = stereo_reverb(buf, wet=0.28, decay=1.5, predelay_ms=15.0, bright=5200.0)
    loop = normalize_stereo(wrap_loop(wet, loop_sec), peak_db=-1.6)
    write_ogg(os.path.join(ASSETS_DIR, "bgm_islands.ogg"), loop)
    print("Generated bgm_islands.ogg")


def gen_bgm_summit():
    """28.0s seamless loop: majestic ascending D Lydian / D Major progression with tubular bells & warm strings."""
    loop_sec = 28.0
    beat = 0.875  # 68.57 BPM -> 8 majestic bars of 4/4 = 32 beats = 28.0s
    buf = np.zeros((int(SR * (loop_sec + 3.5)), 2), dtype=np.float64)

    # Majestic ascending D Lydian -> D Major harmonic journey
    chords = [
        (38, [50, 57, 61, 66, 69]),  # Dmaj7
        (38, [52, 56, 59, 64, 68]),  # E/D (Lydian shimmer!)
        (43, [55, 59, 62, 66, 69]),  # Gmaj9
        (45, [57, 61, 64, 69, 73]),  # A
        (47, [59, 62, 66, 69, 73]),  # Bm9
        (42, [54, 57, 61, 64, 69]),  # F#m7
        (43, [55, 59, 62, 66, 71]),  # Gmaj7
        (45, [57, 62, 64, 69, 73]),  # Asus4 -> A resolve
    ]

    bell_phrases = [
        [(0.0, 74), (2.0, 78), (3.0, 81)],
        [(0.0, 80), (2.0, 76), (3.0, 83)],
        [(0.0, 83), (1.5, 81), (3.0, 78)],
        [(0.0, 81), (2.0, 85)],
        [(0.0, 86), (1.5, 85), (3.0, 81)],
        [(0.0, 81), (2.0, 78), (3.0, 76)],
        [(0.0, 79), (1.5, 81), (3.0, 83)],
        [(0.0, 85), (2.0, 81)],
    ]

    for bar, (bass_m, ch) in enumerate(chords):
        t0 = bar * 4.0 * beat
        # Soaring warm string/choral pad
        add_voice(buf, t0, synth_pad_chord(ch[:4], 4.3 * beat, vel=0.26, cutoff=2100.0, attack=0.75, release=1.1))
        # Deep cathedral pedal bass
        add_voice(buf, t0, synth_warm_bass(midi_to_hz(bass_m), 3.6 * beat, vel=0.34))
        # Rolling golden harp swells
        for step in range(8):
            mn = ch[step % len(ch)] + (12 if step >= 5 else 0)
            pan = -0.5 + (step / 7.0)
            add_voice(buf, t0 + step * 0.5 * beat, synth_harp_celesta(midi_to_hz(mn), 2.1, vel=0.20, bright=1.05, pan=pan))
        # Resonant observatory tubular bells
        for bo, mn in bell_phrases[bar]:
            add_voice(buf, t0 + bo * beat, synth_tubular_bell(midi_to_hz(mn), 3.2, vel=0.34, pan=0.18 if bar % 2 == 0 else -0.18))

    wet = stereo_reverb(buf, wet=0.42, decay=2.5, predelay_ms=24.0, bright=4600.0)
    loop = normalize_stereo(wrap_loop(wet, loop_sec), peak_db=-1.6)
    write_ogg(os.path.join(ASSETS_DIR, "bgm_summit.ogg"), loop)
    print("Generated bgm_summit.ogg")


def gen_all_sfx():
    rng = np.random.default_rng(909)

    # 1. sfx_jump.wav (~0.16s): soft mechanical servo + airy ascending chirp
    dur = 0.16
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    f_sweep = 260.0 * (2.6 ** (t / dur))
    ph = 2.0 * math.pi * np.cumsum(f_sweep) / SR
    env = np.minimum(t / 0.008, 1.0) * np.exp(-t * 15.0) * np.minimum((dur - t) / 0.02, 1.0)
    servo = 0.25 * np.sin(2.0 * math.pi * 1150.0 * t) * np.exp(-t * 75.0)
    air = bandpass_fft(rng.standard_normal(n), 900, 3800) * np.exp(-t * 26.0) * 0.18
    mono = (np.sin(ph) + 0.35 * np.sin(2.0 * ph) * np.exp(-t * 18.0)) * env + servo + air
    st = stereo_pan(mono, 0.0)
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_jump.wav"), normalize_stereo(st, -1.5))

    # 2. sfx_shard.wav (~0.46s): bright crystalline bell triad arpeggio + sparkle tail
    dur = 0.46
    buf = np.zeros((int(SR * dur), 2), dtype=np.float64)
    for idx, (ts, mn, pan) in enumerate([(0.0, 86, -0.35), (0.055, 90, 0.0), (0.11, 93, 0.35), (0.165, 98, 0.0)]):
        add_voice(buf, ts, synth_harp_celesta(midi_to_hz(mn), dur - ts, vel=0.52, bright=1.35, pan=pan))
    wet = stereo_reverb(buf, wet=0.30, decay=0.7, predelay_ms=10.0, bright=7000.0)[: int(SR * dur), :]
    fade = np.minimum(np.arange(wet.shape[0])[::-1] / (SR * 0.04), 1.0)[:, None]
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_shard.wav"), normalize_stereo(wet * fade, -1.2))

    # 3. sfx_switch.wav (~0.55s): stone/bronze mechanical click + ascending runic resonance
    dur = 0.55
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    buf = np.zeros((n, 2), dtype=np.float64)
    # Stone/bronze click-thunk at 0.00s and 0.06s
    thunk = (np.sin(2 * math.pi * 165 * t) * np.exp(-t * 32) + 0.5 * np.sin(2 * math.pi * 420 * t) * np.exp(-t * 55))
    click = bandpass_fft(rng.standard_normal(n), 800, 3200) * np.exp(-t * 80) * 0.65
    buf += stereo_pan((thunk + click) * 0.55, 0.0)
    # Ascending runic fifth resonance
    add_voice(buf, 0.05, synth_tubular_bell(midi_to_hz(62), 0.50, vel=0.38, pan=-0.25))
    add_voice(buf, 0.12, synth_tubular_bell(midi_to_hz(69), 0.43, vel=0.42, pan=0.25))
    add_voice(buf, 0.19, synth_harp_celesta(midi_to_hz(74), 0.36, vel=0.38, bright=1.2, pan=0.0))
    fade = np.minimum(np.arange(n)[::-1] / (SR * 0.05), 1.0)[:, None]
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_switch.wav"), normalize_stereo(buf * fade, -1.2))

    # 4. sfx_gate_open.wav (~0.70s): ancient stone slide rumble + energy dissolution chord
    dur = 0.70
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    buf = np.zeros((n, 2), dtype=np.float64)
    # Deep sliding stone rumble
    rumble_l = bandpass_fft(rng.standard_normal(n), 55, 290)
    rumble_r = bandpass_fft(rng.standard_normal(n), 60, 310)
    r_env = np.minimum(t / 0.06, 1.0) * np.exp(-t * 2.8) * np.minimum((dur - t) / 0.12, 1.0)
    buf[:, 0] += rumble_l * r_env * 0.85
    buf[:, 1] += rumble_r * r_env * 0.85
    # Dissolving ethereal energy chord
    for ts, mn, pan in [(0.08, 62, -0.4), (0.14, 69, 0.0), (0.20, 76, 0.4), (0.26, 81, -0.2)]:
        add_voice(buf, ts, synth_harp_celesta(midi_to_hz(mn), dur - ts, vel=0.32, bright=1.25, pan=pan))
    fade = np.minimum(np.arange(n)[::-1] / (SR * 0.06), 1.0)[:, None]
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_gate_open.wav"), normalize_stereo(buf * fade, -1.2))

    # 5. sfx_hurt.wav (~0.35s): metallic bronze impact + brief descending electric sweep
    dur = 0.35
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    f_down = 420.0 * (0.22 ** (t / dur))
    ph = 2.0 * math.pi * np.cumsum(f_down) / SR
    fm = 2.2 * np.exp(-t * 14.0) * np.sin(2.0 * math.pi * 195.0 * t)
    clang = (
        0.85 * np.sin(2 * math.pi * 110 * t) * np.exp(-t * 12)
        + 0.45 * np.sin(2 * math.pi * 318 * t) * np.exp(-t * 20)
        + 0.30 * np.sin(2 * math.pi * 587 * t) * np.exp(-t * 28)
    )
    zap = 0.55 * np.sin(ph + fm) * np.exp(-t * 9.5)
    fade = np.minimum((dur - t) / 0.03, 1.0).clip(0, 1)
    st = stereo_pan((clang + zap) * fade, 0.0)
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_hurt.wav"), normalize_stereo(st, -1.2))

    # 6. sfx_heal.wav (~0.42s): warm ascending emerald-crystal chord bloom
    dur = 0.42
    buf = np.zeros((int(SR * dur), 2), dtype=np.float64)
    for ts, mn, pan in [(0.0, 69, -0.3), (0.05, 73, 0.1), (0.10, 76, -0.1), (0.15, 81, 0.3), (0.20, 88, 0.0)]:
        add_voice(buf, ts, synth_harp_celesta(midi_to_hz(mn), dur - ts, vel=0.38, bright=1.15, pan=pan))
    wet = stereo_reverb(buf, wet=0.32, decay=0.65, predelay_ms=10.0, bright=6000.0)[: int(SR * dur), :]
    fade = np.minimum(np.arange(wet.shape[0])[::-1] / (SR * 0.04), 1.0)[:, None]
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_heal.wav"), normalize_stereo(wet * fade, -1.2))

    # 7. sfx_portal.wav (~0.65s): wide stereo astral whoosh + harmonic bell
    dur = 0.65
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    buf = np.zeros((n, 2), dtype=np.float64)
    # Swelling stereo whoosh moving left -> center -> right
    w_noise = bandpass_fft(rng.standard_normal(n), 240, 2600)
    w_env = np.sin(math.pi * (t / dur)) ** 1.4
    pan_l = np.cos((t / dur) * math.pi * 0.5)
    pan_r = np.sin((t / dur) * math.pi * 0.5)
    buf[:, 0] += w_noise * w_env * pan_l * 0.65
    buf[:, 1] += w_noise * w_env * pan_r * 0.65
    # Astral harmonic shimmer bell
    add_voice(buf, 0.06, synth_tubular_bell(midi_to_hz(74), 0.59, vel=0.36, pan=-0.3))
    add_voice(buf, 0.14, synth_harp_celesta(midi_to_hz(81), 0.51, vel=0.38, bright=1.3, pan=0.3))
    add_voice(buf, 0.22, synth_harp_celesta(midi_to_hz(86), 0.43, vel=0.34, bright=1.35, pan=0.0))
    fade = np.minimum(np.arange(n)[::-1] / (SR * 0.06), 1.0)[:, None]
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_portal.wav"), normalize_stereo(buf * fade, -1.2))

    # 8. sfx_victory.wav (~2.40s): triumphant celestial fanfare of bells & warm brass upon lighting the lighthouse
    dur = 2.40
    n = int(SR * dur)
    buf = np.zeros((n, 2), dtype=np.float64)
    # Soaring harp glissando in D Lydian/Major
    gliss = [62, 64, 66, 69, 71, 73, 74, 78, 81, 86]
    for i, mn in enumerate(gliss):
        add_voice(buf, i * 0.055, synth_harp_celesta(midi_to_hz(mn), 1.6, vel=0.26, bright=1.2, pan=-0.5 + i * 0.11))
    # Triumphant tubular bell fanfare melody: D5 -> A5 -> B5 -> D6!
    for ts, mn, pan in [(0.15, 74, -0.35), (0.42, 81, 0.35), (0.68, 83, -0.2), (0.96, 86, 0.0)]:
        add_voice(buf, ts, synth_tubular_bell(midi_to_hz(mn), dur - ts, vel=0.45, pan=pan))
    # Warm triumphant brass-like chord swell (Dmaj9)
    add_voice(buf, 0.35, synth_pad_chord([50, 57, 62, 66, 69], 1.95, vel=0.32, cutoff=2800.0, attack=0.22, release=0.75))
    add_voice(buf, 0.96, synth_pad_chord([62, 66, 69, 73, 74], 1.40, vel=0.30, cutoff=3200.0, attack=0.12, release=0.70))
    wet = stereo_reverb(buf, wet=0.38, decay=1.8, predelay_ms=18.0, bright=5500.0)[:n, :]
    fade = np.minimum(np.arange(n)[::-1] / (SR * 0.14), 1.0)[:, None]
    write_wav_16bit(os.path.join(ASSETS_DIR, "sfx_victory.wav"), normalize_stereo(wet * fade, -1.2))
    print("Generated all 8 WAV SFX")


if __name__ == "__main__":
    gen_bgm_title()
    gen_bgm_islands()
    gen_bgm_summit()
    gen_all_sfx()
    print("ALL 11 AUDIO ASSETS COMPLETE")
