"""Original soundtrack for the CapyCat promo: 120 BPM, 62 s, synthesized.

python3 music.py <clips-dir> <out.wav>
"""
import json
import sys
import wave

import numpy as np
from scipy.signal import butter, sosfilt, fftconvolve

SR = 44100
DUR = 62.0
N = int(SR * DUR)
BPM = 120
BEAT = 60 / BPM
BAR = BEAT * 4
rng = np.random.default_rng(7)

L = np.zeros(N)
R = np.zeros(N)
# Separate buses: music (ducked by kick), drums, fx, reverb send.
bus = {k: [np.zeros(N), np.zeros(N)] for k in ("pad", "music", "drums", "fx", "verb")}


def midi(n):
    return 440.0 * 2 ** ((n - 69) / 12)


def place(name, t, sig, gain=1.0, pan=0.0, verb=0.0):
    i0 = int(t * SR)
    if i0 >= N:
        return
    sig = sig[: N - i0]
    lg = gain * np.cos((pan + 1) * np.pi / 4)
    rg = gain * np.sin((pan + 1) * np.pi / 4)
    bus[name][0][i0 : i0 + len(sig)] += sig * lg
    bus[name][1][i0 : i0 + len(sig)] += sig * rg
    if verb:
        bus["verb"][0][i0 : i0 + len(sig)] += sig * lg * verb
        bus["verb"][1][i0 : i0 + len(sig)] += sig * rg * verb


def env_adsr(n, a, d, s, r_len, total):
    t = np.arange(n) / SR
    e = np.where(t < a, t / max(a, 1e-4), s + (1 - s) * np.exp(-(t - a) / max(d, 1e-4)))
    rel_start = total
    e = np.where(t > rel_start, e * np.exp(-(t - rel_start) / max(r_len, 1e-4)), e)
    return e


def lp(x, f, order=2):
    sos = butter(order, f, "low", fs=SR, output="sos")
    return sosfilt(sos, x)


def hp(x, f, order=2):
    sos = butter(order, f, "high", fs=SR, output="sos")
    return sosfilt(sos, x)


def bp(x, lo, hi, order=2):
    sos = butter(order, [lo, hi], "band", fs=SR, output="sos")
    return sosfilt(sos, x)


# ------------------------------------------------------------------ voices
def pad_note(f, dur):
    n = int((dur + 1.5) * SR)
    t = np.arange(n) / SR
    s = np.zeros(n)
    for det in (-0.12, 0.0, 0.11):
        ff = f * 2 ** (det / 12)
        ph = rng.uniform(0, 6.28)
        # Soft saw from a few harmonics.
        for h in range(1, 7):
            s += np.sin(2 * np.pi * ff * h * t + ph * h) / h ** 1.3
    s *= env_adsr(n, 0.6, 1.0, 0.8, 0.9, dur)
    return s / 9


def pluck(f, dur=0.45, bright=1.0):
    n = int((dur + 0.6) * SR)
    t = np.arange(n) / SR
    s = (np.sin(2 * np.pi * f * t) + 0.45 * bright * np.sin(2 * np.pi * 2 * f * t) * np.exp(-t * 9)
         + 0.2 * bright * np.sin(2 * np.pi * 3 * f * t) * np.exp(-t * 14))
    return s * np.exp(-t * 6.5) * np.minimum(1, t / 0.003)


def bell(f, dur=1.6):
    n = int(dur * SR)
    t = np.arange(n) / SR
    s = (np.sin(2 * np.pi * f * t) * np.exp(-t * 2.2)
         + 0.5 * np.sin(2 * np.pi * f * 2.0 * t) * np.exp(-t * 3.5)
         + 0.25 * np.sin(2 * np.pi * f * 3.01 * t) * np.exp(-t * 6)
         + 0.18 * np.sin(2 * np.pi * f * 4.2 * t) * np.exp(-t * 9))
    return s * np.minimum(1, t / 0.002)


def piano(f, dur=2.5):
    n = int(dur * SR)
    t = np.arange(n) / SR
    s = np.zeros(n)
    for h, a in enumerate([1, 0.55, 0.3, 0.18, 0.1, 0.06], start=1):
        s += a * np.sin(2 * np.pi * f * h * 1.0007 ** (h - 1) * t) * np.exp(-t * (1.2 + h * 0.9))
    return s * np.minimum(1, t / 0.004)


def bass(f, dur):
    n = int((dur + 0.05) * SR)
    t = np.arange(n) / SR
    s = np.sin(2 * np.pi * f * t) + 0.25 * np.sin(2 * np.pi * 2 * f * t)
    s = np.tanh(1.6 * s)
    e = np.minimum(1, t / 0.006) * np.exp(-t * 2.5)
    e[int(dur * SR):] *= np.exp(-np.arange(n - int(dur * SR)) / SR / 0.01)
    return s * e


def kick():
    n = int(0.5 * SR)
    t = np.arange(n) / SR
    f = 45 + 110 * np.exp(-t * 28)
    ph = 2 * np.pi * np.cumsum(f) / SR
    s = np.sin(ph) * np.exp(-t * 7.5)
    click = hp(rng.standard_normal(n), 2000) * np.exp(-t * 300) * 0.25
    return np.tanh(1.4 * (s + click))


def clap():
    n = int(0.4 * SR)
    t = np.arange(n) / SR
    noise = bp(rng.standard_normal(n), 900, 5000)
    e = np.zeros(n)
    for off in (0, 0.011, 0.022):
        e += np.where(t >= off, np.exp(-(t - off) * (60 if off < 0.02 else 14)), 0)
    return noise * e * 0.5


def hat(open_=False):
    n = int((0.3 if open_ else 0.08) * SR)
    t = np.arange(n) / SR
    s = hp(rng.standard_normal(n), 7000)
    return s * np.exp(-t * (14 if open_ else 70))


def key_click():
    n = int(0.06 * SR)
    t = np.arange(n) / SR
    s = bp(rng.standard_normal(n), 2500, 7000) * np.exp(-t * 160)
    thock = np.sin(2 * np.pi * rng.uniform(180, 240) * t) * np.exp(-t * 90) * 0.6
    return s * 0.7 + thock


def pop(f0=600, f1=1400):
    n = int(0.16 * SR)
    t = np.arange(n) / SR
    f = f0 + (f1 - f0) * np.minimum(1, t / 0.06)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 26)


def whoosh(dur=0.9, up=True):
    n = int(dur * SR)
    t = np.arange(n) / SR
    noise = rng.standard_normal(n)
    out = np.zeros(n)
    # Swept band-pass made of short segments.
    seg = 1024
    for i in range(0, n, seg):
        k = i / n
        fc = (300 + 6000 * k ** 2) if up else (6000 - 5600 * k)
        out[i:i + seg] = bp(noise[max(0, i - 2048):i + seg], fc * 0.7, min(fc * 1.4, 18000))[-len(out[i:i + seg]):]
    e = np.sin(np.pi * np.minimum(1, t / dur)) ** 2 if not up else (t / dur) ** 2 * np.exp(-np.maximum(0, t - dur * 0.92) * 80)
    return out * e


def impact():
    n = int(2.5 * SR)
    t = np.arange(n) / SR
    boom = np.sin(2 * np.pi * (38 + 60 * np.exp(-t * 10)) * t) * np.exp(-t * 2.2)
    crash = hp(rng.standard_normal(n), 3000) * np.exp(-t * 2.6) * 0.35
    return np.tanh(1.5 * boom) + crash


# ------------------------------------------------------------- harmony
# Cmaj7 - Am7 - Fmaj7 - G6, one chord per bar (2 s).
CHORDS = [
    (48, [60, 64, 67, 71]),
    (45, [57, 60, 64, 67]),
    (41, [57, 60, 64, 65]),
    (43, [59, 62, 64, 67]),
]
HOOK = [  # (eighth index in the 4-bar loop, midi note)
    (0, 76), (2, 79), (4, 83), (6, 81), (7, 79),
    (8, 76), (10, 72), (12, 76), (14, 79),
    (16, 81), (18, 79), (20, 76), (22, 72),
    (24, 74), (26, 76), (28, 79), (30, 83),
]


def chord_at(bar):
    return CHORDS[bar % 4]


def section(t):
    if t < 6:
        return "intro"
    if t < 12:
        return "drop"
    if t < 28:
        return "groove"
    if t < 34:
        return "break"
    if t < 60:
        return "full"
    return "end"


n_bars = int(DUR / BAR)
for b in range(n_bars):
    t0 = b * BAR
    sec = section(t0)
    root, notes = chord_at(b)
    # Pads everywhere.
    pad_gain = {"intro": 0.5, "break": 0.65, "end": 0.8}.get(sec, 0.42)
    dur = BAR if sec != "end" else 3.2
    for k, nn in enumerate(notes):
        place("pad", t0, pad_note(midi(nn), dur), pad_gain * 0.25, pan=(k - 1.5) * 0.35, verb=0.5)
    # Intro: sparse piano on the hook's strong notes.
    if sec == "intro":
        for e8, nn in HOOK:
            if e8 // 8 == b % 4 and e8 % 2 == 0:
                place("music", t0 + (e8 % 8) * BEAT / 2, piano(midi(nn - 12)), 0.16, pan=0.1, verb=0.6)
        place("music", t0, piano(midi(root + 12)), 0.16, pan=-0.1, verb=0.6)
    if sec == "end":
        place("music", t0, piano(midi(root + 12), 3.5), 0.22, verb=0.8)
        place("music", t0, bell(midi(84), 3.0), 0.12, verb=0.9)
        place("drums", t0, impact(), 0.35)
        continue
    for beat in range(4):
        bt = t0 + beat * BEAT
        drums_on = sec in ("drop", "groove", "full")
        if drums_on:
            place("drums", bt, kick(), 0.8)
            if beat in (1, 3):
                place("drums", bt, clap(), 0.42, verb=0.25)
            for h in range(2 if sec == "drop" else 4 if t0 >= 20 else 2):
                step = BEAT / (2 if sec == "drop" or t0 < 20 else 4)
                ht = bt + h * step
                is_off = (h % 2 == 1) if step < BEAT / 2 else h == 1
                place("drums", ht, hat(open_=(is_off and step == BEAT / 2)), 0.12 if is_off else 0.07,
                      pan=0.3)
        elif sec == "break" and beat == 0:
            place("drums", bt, kick(), 0.35)
        # Bass: off-beat eighths with a root on the one.
        if sec in ("drop", "groove", "full", "break"):
            bg = 0.26 if sec != "break" else 0.14
            for e in range(2):
                et = bt + e * BEAT / 2
                place("music", et, bass(midi(root - 12 if e == 0 else root), BEAT / 2 * 0.85), bg)
        # Arpeggio from 12 s.
        if t0 >= 12 and sec in ("groove", "full", "break"):
            arp = notes + [notes[1] + 12, notes[2] + 12]
            for s16 in range(4):
                st = bt + s16 * BEAT / 4
                idx = (beat * 4 + s16) % len(arp)
                g = 0.10 if sec != "break" else 0.07
                place("music", st, pluck(midi(arp[idx] + 12), bright=0.7 if sec == "break" else 1.0), g,
                      pan=0.45 if s16 % 2 else -0.45, verb=0.35)
    # Lead hook in the full sections.
    if sec == "full" or (sec == "groove" and t0 >= 20):
        for e8, nn in HOOK:
            if e8 // 8 == b % 4:
                place("music", t0 + (e8 % 8) * BEAT / 2, bell(midi(nn)), 0.075 if sec == "groove" else 0.11,
                      pan=0.15, verb=0.45)
    # Chord stabs in the Rust section.
    if 42 <= t0 < 48:
        for nn in notes:
            place("music", t0, pluck(midi(nn), 0.8), 0.12, verb=0.6)

# ------------------------------------------------------------- sound fx
place("fx", 3.5, whoosh(2.5, up=True), 0.22)
place("drums", 6.0, impact(), 0.5)
for cut in (12, 20, 28, 34, 42, 48, 54):
    place("fx", cut - 0.55, whoosh(0.6, up=True), 0.16)
place("fx", 32.0, whoosh(2.0, up=True), 0.18)
place("drums", 34.0, impact(), 0.3)
place("drums", 42.0, impact(), 0.4)
place("drums", 54.0, impact(), 0.3)

clips = sys.argv[1]


def key_times(name, offset, limit=None):
    frames = json.load(open(f"{clips}/{name}/meta.json"))["frames"]
    out = []
    for i in range(1, len(frames)):
        if frames[i]["k"] > frames[i - 1]["k"]:
            if limit is None or frames[i]["k"] <= limit:
                out.append(offset + i / 60)
    return out


def bubble_times(name, offset, until=None):
    frames = json.load(open(f"{clips}/{name}/meta.json"))["frames"]
    out = []
    for i in range(len(frames)):
        if frames[i]["b"] and (i == 0 or frames[i - 1]["b"] != frames[i]["b"]):
            t = offset + i / 60
            if until is None or t < until:
                out.append(t)
    return out


for kt in key_times("kapi_type", 12.0):
    place("fx", kt - 0.01, key_click(), 0.22, pan=0.35)
for kt in key_times("murko_privacy", 28.0):
    place("fx", kt - 0.01, key_click(), 0.18, pan=-0.3)
for name, off in (("kapi_hello", 6.0), ("kapi_type", 12.0), ("murko_privacy", 28.0)):
    for bt in bubble_times(name, off, until=off + 7.9):
        place("fx", bt, pop(), 0.16, verb=0.3)
for name, off, d in (("mood_caps", 20.0, 0.0), ("mood_worry", 20.0, 0.0), ("mood_happy", 20.0, 0.0)):
    for bt in bubble_times(name, off, until=28.0):
        place("fx", bt, pop(700, 1600), 0.1, verb=0.3)
place("fx", 18.37, bell(midi(88), 1.2), 0.16, verb=0.5)  # saved
place("fx", 18.45, bell(midi(91), 1.2), 0.12, verb=0.5)

# ------------------------------------------------------------- mix
kick_env = np.ones(N)
for b in range(n_bars):
    t0 = b * BAR
    if section(t0) in ("drop", "groove", "full"):
        for beat in range(4):
            i0 = int((t0 + beat * BEAT) * SR)
            n = min(int(0.42 * SR), N - i0)
            tt = np.arange(n) / SR
            kick_env[i0:i0 + n] = np.minimum(kick_env[i0:i0 + n], 1 - 0.55 * np.exp(-tt * 9))

# Intro pad opens up (low-pass sweep emulated by blending a dark copy).
for ch in range(2):
    pad = bus["pad"][ch]
    dark = lp(pad, 700)
    k = np.clip(np.arange(N) / SR / 6.0, 0, 1)
    brk = (np.arange(N) / SR >= 28) & (np.arange(N) / SR < 34)
    k = np.where(brk, 0.35, k)
    bus["pad"][ch] = (dark * (1 - k) + pad * k) * kick_env
    bus["music"][ch] = bus["music"][ch] * (0.6 + 0.4 * kick_env)

# Simple stereo delay on the music bus.
for ch, d in ((0, 0.375), (1, 0.5)):
    src = bus["music"][ch].copy()
    out = bus["music"][ch]
    for tap in range(1, 4):
        sh = int(d * tap * SR)
        out[sh:] += lp(src[:-sh], 3500) * 0.22 ** tap

# Reverb: decaying noise impulse.
ir_n = int(2.2 * SR)
ti = np.arange(ir_n) / SR
for ch in range(2):
    ir = rng.standard_normal(ir_n) * np.exp(-ti * 3.0)
    ir = lp(ir, 5000)
    ir /= np.sqrt(np.sum(ir ** 2))
    wet = fftconvolve(bus["verb"][ch], ir)[:N]
    L_or_R = L if ch == 0 else R
    L_or_R += wet * 0.55

for name, g in (("pad", 1.0), ("music", 1.0), ("drums", 0.85), ("fx", 1.0)):
    L += bus[name][0] * g
    R += bus[name][1] * g

mix = np.stack([L, R])
mix = hp(mix, 30)
# Glue: gentle saturation then peak-normalize to -1 dBFS.
mix = np.tanh(mix * 1.2) / np.tanh(1.2)
fade_in = np.clip(np.arange(N) / (0.05 * SR), 0, 1)
fade_out = np.clip((DUR - np.arange(N) / SR) / 1.4, 0, 1) ** 1.5
mix *= fade_in * fade_out
mix *= 10 ** (-1 / 20) / np.max(np.abs(mix))
pcm = (mix.T * 32767).astype(np.int16)
with wave.open(sys.argv[2], "wb") as w:
    w.setnchannels(2)
    w.setsampwidth(2)
    w.setframerate(SR)
    w.writeframes(pcm.tobytes())
print("wrote", sys.argv[2])
