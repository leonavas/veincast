# Veincast video

50 s, 1920x1080, 60 fps, made with [fframes](https://github.com/dmtrKovalenko/fframes). The finished video is [`veincast.mp4`](veincast.mp4). `media/` and `audio/` are not in git: `generate.py` builds them.

- Everything on screen is simulated in code (`src/device.rs`), in the look of the cover. No real phone was recorded.
- The numbers come from the main README and `tools/bench/results/2026-12-30`. They are constants in `src/lib.rs`: change them there if the benchmark changes.
- The race runs 50 times slower than the measurement. The comparison with adb runs in real time, and the Veincast bars show the slowest time measured.
- The veins are a shader (`src/shaders/veins.sksl`) over maps from `generate.py`. The music and the effects are synthesis from the same script, with no third-party license.

```sh
cd docs/video
uv run --no-project --with numpy,scipy,pillow,fonttools python generate.py
cargo run --release -- preview 0s
cargo run --release -- render -o veincast.mp4
```

`generate.py` needs the JetBrainsMono Nerd Font in `/usr/share/fonts/TTF`. It also takes `veins`, `fonts` or `sound`, to rebuild only that part. The scene times are in both `src/lib.rs` and `music()`: change them together.

`Cargo.lock` pins fframes 1.2.0, because 1.3.0 did not compile on 2026-12-30.
