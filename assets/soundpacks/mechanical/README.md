# Mechanical

SonicDesk contributors dedicate all six PCM files in this directory to the
public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
They are original offline renders of damped oscillators and seeded noise.
No recordings, third-party samples or generative audio models were used.

Run `python3 scripts/samples.py` from the repository root to regenerate the
48 kHz mono signed 16-bit little-endian files before building.

| File | Gesture | Duration |
| --- | --- | --- |
| window_opened.pcm | Rising spring release | 105 ms |
| window_closed.pcm | Catch and low latch | 95 ms |
| window_focused.pcm | Light contact | 55 ms |
| workspace_changed.pcm | Rail travel between two stops | 184 ms |
| fullscreen_changed.pcm | Expanding double click | 130 ms |
| window_moved.pcm | Sliding catch | 115 ms |
