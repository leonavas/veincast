# Veincast against scrcpy 5.2, 2026-12-30

PC with an RTX 4070 Laptop (driver 620.85), Linux 7.3 and SDL 3.4. Galaxy S21+ phone (Exynos 2100, Android 15) over USB 2.0, in power saving mode, screen at 60 Hz. H.264 video at 1080x2400, 8 Mbit/s, no sound. Times in ms: median / p95 / p99 of all samples together.

scrcpy runs in the mode that it chooses by itself here, with decoding on the GPU (VA-API). The software mode is in the files.

## Final result

With the phone, version with GPU and fast encoder (`final-phone.json`):

| | Veincast | scrcpy |
|---|---|---|
| From the scroll until the picture changes | **46.2 / 55.6 / 58.6** | 59.2 / 66.0 / 69.7 |
| Share of the phone and the cable | **43.4 / 49.7 / 55.7** | 55.3 / 61.6 / 61.9 |
| From the packet to the screen | **2.5 / 4.9 / 7.2** | 3.3 / 5.9 / 7.6 |
| From start to picture, in the 2 runs | **859 and 863** | 1009 and 1238 |

These are only 2 runs per client, with a game open on the PC (GPU at 44 to 79%). scrcpy lost 4 of the 30 scroll samples, for an unknown reason.

With a recorded video, without the phone and without the game, 7 runs (`final-replay.json`):

| | Veincast | scrcpy |
|---|---|---|
| From the packet until the GPU is done | 2.1 / 3.7 / 6.0 | 2.1 / **2.8 / 3.8** |
| CPU at 60 fps, per second | **28** | 59 |
| CPU with a still screen, per second | **6** | 20 |
| Memory (PSS) | **70 MB** | 181 MB |
| Maximum fps, decoded / shown | 626 / **625** | **756** / 554 |

## Progress

From the scroll until the picture changes, with the phone. Each row is a different session, so compare the two clients within a row:

| Version | Veincast | scrcpy | File |
|---|---|---|---|
| First, decoder on the CPU | 65.8 | **58.4** | `initial.json` |
| Decoder on the GPU | 56.9 | **54.1** | `gpu-default-encoder.json` |
| GPU and fast encoder | **46.2** | 59.2 | `final-phone.json` |

## The phone's encoder

From the capture until the arrival at the PC, 2 sessions of 17 s each, median of each session:

| | Fast encoder | scrcpy default |
|---|---|---|
| Sessions | **9.31 and 9.33** | 18.08 and 18.06 |
| p95 | **10.9 and 10.8** | 22.0 and 22.0 |
| QP in motion, p50 / p95 (lower is better) | 22 / 28 | **19 / 27** |

## Limits

- Not measured at 120 Hz, nor with power saving off.
- The last change to the GPU synchronization came after the measurements above. With the recorded video, it gave about 0.1 ms.
- The time that the monitor takes is not included.

## Files

Output of `bench.py --json`: `replay` is the recorded video, `finish` waits for the GPU, `load` is CPU and memory, `phone` is the phone. `latency` is from the packet to the present, `input` is from the scroll to the picture, `device` is the share of the phone and the cable.
