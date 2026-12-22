"""Render original dry mechanical contacts as mono 48 kHz signed PCM."""
import math
from pathlib import Path
import random
import struct

folder = Path(__file__).resolve().parents[1] / "assets/soundpacks/mechanical"
rng = random.Random(481)
# Duration, rail texture, and contacts (onset, fundamental, decay, strength).
sounds = {
    "window_opened": (.105, .025, [(0, 515, .009, .52), (.022, 865, .012, .34)]),
    "window_closed": (.095, 0, [(0, 990, .005, .28), (.013, 355, .014, .68)]),
    "window_focused": (.055, 0, [(0, 675, .008, .4)]),
    "workspace_changed": (.184, .14, [(0, 440, .009, .26), (.13, 490, .009, .35)]),
    "fullscreen_changed": (.13, .05, [(0, 360, .012, .42), (.042, 720, .013, .46)]),
    "window_moved": (.115, .09, [(0, 620, .007, .3), (.06, 410, .009, .35)]),
}
for name, (length, rail, contacts) in sounds.items():
    noise = 0
    samples = []
    for i in range(round(length * 48000)):
        t = i / 48000
        noise = .78 * noise + .22 * rng.uniform(-1, 1)
        value = rail * noise * math.sin(math.pi * t / length)**2 * (1 + .22 * math.sin(520*t))
        for onset, freq, decay, level in contacts:
            age = t - onset
            if age < 0:
                continue
            phase = math.tau * freq * age
            ring = sum(gain * math.sin(phase * ratio) * math.exp(-age * damping / decay)
                       for ratio, gain, damping in [(1, .63, 1), (2.42, .32, 1.4), (4.17, .18, 2)])
            strike = noise * math.exp(-age / .003)
            value += level * min(1, age / .0007) * (ring + strike)
        samples.append(round(28000 * value * min(1, (length-t)/.005)))
    (folder / (name + ".pcm")).write_bytes(struct.pack(f"<{len(samples)}h", *samples))
