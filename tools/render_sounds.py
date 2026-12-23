"""Render Solas UI sounds with Python, numpy, scipy and ffmpeg/libopus."""
import json
import subprocess
from pathlib import Path

import numpy as np
from scipy.signal import butter, sosfilt

out = Path(__file__).resolve().parents[1] / "ui" / "sounds"
rate = 48000
t = np.arange(round(.4 * rate)) / rate
bank = []
rng = np.random.default_rng(47)


def note(hz, decay, bend=0, delay=0, attack=1.4):
    """Damped resonances. Times in ms, bend is the initial frequency offset."""
    x = np.maximum(t * 1000 - delay, 0)
    glide = decay * .42
    phase = .002 * np.pi * hz * (x + bend * glide * (1 - np.exp(-x / glide)))
    return (1 - np.exp(-x / attack)) * np.exp(-x / decay) * (
        np.sin(phase) + .21 * np.sin(2.01 * phase) * np.exp(-x / decay)
        + .09 * np.sin(3.7 * phase) * np.exp(-3 * x / decay))


def air(low, high, rise, fall):
    filt = butter(2, (low, high), fs=rate, btype="bandpass", output="sos")
    noise = sosfilt(filt, rng.standard_normal(len(t)))
    return noise / noise.std() * (1 - np.exp(-t * 1000 / rise)) ** 2 * np.exp(-t * 1000 / fall)


def tap(hz, decay):
    return (note(hz, decay, .28, attack=.75)
            + .32 * note(hz * 2.53, decay * .42, .09, attack=.45)
            + .16 * air(650, 3200, .45, decay * .32))


def render(name, ms, db, signal):
    # Match energy over a fixed 400 ms window, with headroom for fast sequences.
    # Tame the initial high-frequency burst before matching energy.
    cutoff = {"tick": 1440, "click": 1550, "switch": 1390, "whoosh": 1700}.get(name)
    if cutoff:
        signal = sosfilt(butter(3, cutoff, fs=rate, output="sos"), signal)
    samples = signal[:round(ms * rate / 1000)].copy()
    samples[-240:] *= np.linspace(1, 0, 240)
    samples *= min(.44 / abs(samples).max(), 10 ** (db / 20) * np.sqrt(len(t) / (samples @ samples)))
    file = name + ".webm"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "f32le", "-ar", str(rate),
                    "-ac", "1", "-i", "-", "-c:a", "libopus", "-b:a", "96k", "-bitexact",
                    str(out / file)], input=samples.astype("<f4").tobytes(), check=True)
    bank.append(dict(name=name, file=file, dur_s=ms / 1000))


render("tick", 38, -39, tap(660, 6))
render("click", 62, -34, tap(415, 10) + .23 * note(315, 7, delay=7))
render("toggle", 86, -32, .48 * tap(335, 7) + note(610, 11, -.16, 16))
render("switch", 74, -35, tap(475, 9) + .52 * note(385, 9, .12, 12))
render("pop", 124, -31, note(565, 19, -.57) + .2 * tap(360, 8))
render("close", 98, -32, note(275, 15, .76) + .35 * tap(495, 8))
render("open", 148, -33, note(440, 22, -.31) + .46 * note(660, 18, -.11, 21, 5) + .18 * air(400, 1850, 9, 20))
render("shut", 122, -34, note(330, 18, .38) + .45 * note(220, 15, .12, 17) + .16 * air(300, 1400, 4, 18))
render("whoosh", 192, -35, air(200, 980, 24, 32) + .30 * air(720, 1850, 12, 22) + .24 * note(260, 29, .68, 6, 18))
render("star", 292, -29, note(587.33, 42) + .78 * note(880, 39, 0, 54, 4) + .24 * note(1174.66, 31, 0, 60, 6))
render("unstar", 214, -32, note(659.25, 30) + .87 * note(440, 29, 0, 42, 3))
render("error", 238, -28, note(349.23, 25, .04, attack=3) + .94 * note(293.66, 28, .04, 74, 3))

# Chat dos agentes: balão enchendo (envio), balão estourando (resposta) e nuvem de pensamento.
render("send", 210, -30, note(392, 26, -.46, attack=6) + .62 * note(784, 21, -.38, 46, 4) + .22 * air(420, 1700, 14, 26))
render("recv", 230, -30, note(698.46, 24, -.52, attack=2) + .58 * note(523.25, 34, -.12, 38, 3) + .12 * tap(330, 8))
render("think", 330, -38, note(293.66, 62, -.1, attack=22) + .5 * note(440, 56, -.06, 70, 24))

(out / "manifest.json").write_text(json.dumps(dict(theme="Solas", format="webm", sounds=bank), indent=2) + "\n")
