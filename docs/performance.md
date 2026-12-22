# Local measurements

## Memory after deferred audio initialization

The same Linux host and PipeWire backend ran each release binary with
an isolated configuration and no compositor. RSS comes from
`/proc/PID/smaps_rollup` two seconds after launch with the GUI closed.

| State | RSS |
| --- | ---: |
| Earlier build, idle | 8,540 KiB |
| Deferred initialization, idle before playback | 3,476 KiB |
| Deferred initialization, 32 seconds after one preview | 6,824 KiB |

These are individual samples, including shared mappings. They do not
measure the GUI, macOS or Windows. Moving initialization to the first
audible event reduced fresh idle RSS by 59% here. It can increase the
delay before the first sound, including after a long idle period. The
backend now unloads after 30 quiet seconds. The device closes after one.

## Earlier Hyprland playback baseline

The following timing and CPU results predate deferred initialization.
They should be repeated for cold starts with the current build.

A release build ran on an AMD Ryzen 7 4800H under Hyprland 0.57.2 nested in
virtual KWin. All six IPC event types appeared during window and workspace
operations. SDL 3.4.22 used PipeWire 1.6.12 with a 48 kHz stereo virtual
sink and a requested 256-frame buffer.

| Workload | CPU, one core | Sampled RSS |
| --- | --- | --- |
| Idle, 10 seconds | 0 recorded ticks | 8,688 KiB |
| 12 workspace switches over 6.1 seconds | 0.66% | 10,140 KiB |
| Muted, 12 switches over 6.1 seconds | 0 recorded ticks | 8,704 KiB |

CPU figures use differences in Linux process user and system ticks. Zero
ticks means below measurement resolution. RSS was sampled at the end of
each interval. These are short local measurements.

A second IPC listener timestamped workspace events. A monitor of the virtual
sink reported the first signal above threshold in 5 ms blocks. Median delay
across 11 warm switches was 14.1 ms. The first switch after idle took 33.7 ms,
above the 30 ms target. This includes monitor buffering and excludes
physical playback. A separate 128-frame trial raised active CPU to about
0.99% and still took 30.3 ms after idle, so the default remains 256.
Validate cold starts with a synchronized hardware loopback, hotplug and
longer sessions before making end-to-end latency claims.
