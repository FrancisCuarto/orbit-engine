"""Makes every sound of the example into `assets/`: mono, 22050 Hz, 16 bits.

    python3 examples/sonido/tools/make_sounds.py

Deterministic: the same code always writes the same bytes."""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 22050
ASSETS = Path(__file__).resolve().parent.parent / "assets"


def save(name, samples):
    data = [round(max(-1.0, min(1.0, s)) * 32767) for s in samples]
    with wave.open(str(ASSETS / name), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(struct.pack(f"<{len(data)}h", *data))


def tone(seconds, freq, volume=0.5, decay=6.0):
    """A soft tone; `freq` is a number or a function of the time from 0 to 1."""
    count = int(seconds * RATE)
    phase = 0.0
    for i in range(count):
        t = i / count
        phase += (freq(t) if callable(freq) else freq) / RATE
        wave_ = math.sin(2 * math.pi * phase) + 0.3 * math.sin(4 * math.pi * phase)
        fade = min(1.0, i / 60, (count - i) / 200)
        yield volume * wave_ / 1.3 * math.exp(-decay * t) * fade


def note(number):
    return 440.0 * 2 ** ((number - 69) / 12)


def music(melody, bass):
    """Notes of a quarter of a second. Every note ends before the next one starts, so the music
    joins its beginning when it repeats."""
    step = RATE // 4
    out = [0.0] * (step * len(melody))
    for line, length, volume, decay in ((melody, 1, 0.22, 3.0), (bass, 4, 0.25, 1.5)):
        for i, number in enumerate(line):
            if number:
                start = i * length * step
                for j, s in enumerate(tone(length * step / RATE, note(number), volume, decay)):
                    out[start + j] += s
    return out


save("salto.wav", tone(0.18, lambda t: 300 + 420 * t, 0.4, 2.0))
noise = random.Random(7)
save("caida.wav", (s + noise.uniform(-0.1, 0.1) * math.exp(-i / 400)
                   for i, s in enumerate(tone(0.14, lambda t: 140 - 70 * t, 0.6))))
save("golpe.wav", tone(0.3, lambda t: 330 - 220 * t + 30 * math.sin(60 * t), 0.5, 3.0))
save("moneda.wav", [*tone(0.07, note(83), 0.35, 1.0), *tone(0.3, note(88), 0.35, 5.0)])
save("ganar.wav", [s for n in (72, 76, 79, 84) for s in tone(0.14, note(n), 0.4, 2.0)])

DIA = [72, 76, 79, 76, 72, 76, 79, 0, 69, 72, 76, 72, 69, 72, 76, 0,
       65, 69, 72, 69, 65, 69, 72, 0, 67, 71, 74, 71, 67, 74, 71, 0]
save("dia.wav", music(DIA, [48, 48, 45, 45, 41, 41, 43, 43]))
CUEVA = [57, 0, 60, 0, 64, 0, 60, 0, 56, 0, 59, 0, 52, 0, 56, 0]
save("cueva.wav", music(CUEVA, [45, 45, 44, 40]))
