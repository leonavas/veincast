# Compare with scrcpy

Measures Veincast and the original scrcpy 5.2 client on the same PC, with the same options: 8 Mbit/s, H.264, no sound.

```sh
tools/bench/bench.py                # everything: about 4 min, with the phone on USB
tools/bench/bench.py --no-phone     # only the recorded video, about 2 min
tools/bench/bench.py --runs 10 --json /tmp/r.json
```

Needs `sway`, `ffmpeg`, `ninja`, `git`, `uv` (or `meson`), `adb`, Blood, and the SDL3 and FFmpeg headers. The scrcpy clone is expected in `/work/veincast-ref/scrcpy`; use `--scrcpy` for another path or a URL. The first use builds scrcpy in `/tmp/veincast-bench`. Veincast is built again each time, in a copy.

## What is measured

- **Three clients:** `veincast`, `scrcpy-sw` (`--hwdec=disabled`) and `scrcpy-hw` (`--hwdec=vaapi`, which is what scrcpy chooses by itself here).
- **With the phone:** the Settings list on a virtual display. The scroll comes from a virtual mouse, and the time runs until the first picture that changed. Only scrolling down counts, because its first picture is larger than 60 kB and cannot be confused with the previous animation.
- **Without the phone:** the script plays the part of `adb` and the server, and always sends the same video at 60 fps, then as fast as the client accepts it. This is the most stable number to compare optimizations.
- **CPU and memory:** on the unchanged binaries. "Still screen" is 10 pictures per second, because the phone repeats the last picture at that rate when nothing changes.

Each cell has the value of all samples and, in parentheses, the lowest and the highest run. A difference smaller than that range is noise. The order of the clients rotates in each round, and each run waits for the machine to calm down; if other programs use more than 5 cores, the run is repeated.

The end point is the return of `SDL_RenderPresent`, in both clients. A client that decodes on the GPU can leave work for after that return, so the "packet to card done" rows replay the recorded video with `finish.c` loaded through `LD_PRELOAD`: it waits for the GPU to finish drawing each picture (`vkQueueWaitIdle` or `glFinish`). What the monitor does after that does not show.

"start to picture, less the phone" leaves out the 0.7 s that the pretended phone takes to answer; a real one takes longer.

**Be careful with the phone:** each run creates a virtual display. With one every 5 seconds, the phone's interface hung and Android restarted it. That is why there are only 2 long runs per client (`--phone-runs`), with 5 s of rest.

## Trace points

`scrcpy.patch` (in scrcpy) and the `POINTS` list in the script (in Veincast) add the same lines on stderr to both clients, `T <point> <now> <packet arrival> <value>`, in microseconds (`CLOCK_MONOTONIC`):

| Point | When |
|---|---|
| `R` | the whole packet arrived (value: size) |
| `D` | the picture left the decoder; with GPU decoding this can be only the hand-over of the work, and then "packet to card done" is the one to trust |
| `U` | the texture was updated |
| `P` | the present returned |
| `E` | the client received the click or the scroll |
| `S` | the message was written to the socket |

The list looks for lines in `app/`, not for an exact passage, so that it survives other changes. If a line disappears, the script says which point lost its place: adjust the list.

## What it changes

Nothing stays changed. The window opens in a `sway` without a monitor, and the clients and `sway` are stopped at the end, also with Ctrl+C. On the phone there are only the virtual display and the server, which go away with the client. The phone is used under the lock `/tmp/vc/phone.lock` (`--lock`), if the folder exists.
