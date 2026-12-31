//! Launch video for Veincast: one vein carries the screen, the race, the numbers and the agent.
mod device;
mod ink;
mod letters;

use device::{CONNECTIONS, List, PLAIN, SETTINGS, Skin, pose};
use fframes::{
    AudioMap, AudioTimestamp::*, AudioTrack, Color, Duration, FFramesContext, Frame, Scale, Shader, ShaderUniforms,
    Svgr, Transform, Video,
    animation::{AnimationRuntime, Easing},
    include_media_dir,
};
use ink::{Word::{Ink, Plain}, boil, noise, rough, width};
use std::fmt::Write;

include_media_dir!(pub struct VeincastMedia, "media");

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;

const RED: &str = "#dc1f3a";
const INK: &str = "#0b0b0b";
const WHITE: &str = "#f4efee";
const GREY: &str = "#a89c9a";

const END: f32 = 50.0;
const DIVE: f32 = 5.0;
const FLOOD: f32 = 5.9;
const LANES: f32 = 8.4;
const GO: f32 = 10.0;
/// One second on screen is 20 ms of the measurement.
const SLOW: f32 = 20.0;
const OURS: f32 = 46.2;
const THEIRS: f32 = 59.2;
const CPU: f32 = 15.0;
const MEMORY: f32 = 18.25;
const GATHER: f32 = 21.3;
const AGENT: f32 = 21.9;
const OPEN_TYPED: f32 = 23.0;
const OPEN_ENTER: f32 = 24.15;
const TAP_TYPED: f32 = 25.9;
const TAP_ENTER: f32 = 26.7;
const TAP_DONE: f32 = 27.7;
const BENCH: f32 = 30.0;
const READ: f32 = 31.0;
const SHOT: f32 = 34.0;
const HEADLESS: f32 = 37.6;
const SPLIT: f32 = 38.6;
const CLOSE: f32 = 44.0;
const TAPS: [(usize, f32); 6] = [(2, 39.5), (4, 40.25), (1, 41.0), (5, 41.75), (3, 42.5), (0, 43.2)];

const TRUNK: (f32, f32) = (728.75, 646.);
const LANE: (f32, f32, f32) = (170., 1160., 430.);
const LANE_GAP: f32 = 300.;
const HAND: (f32, f32) = (1500., 560.);

const CORE: [f32; 3] = [0.863, 0.122, 0.227];
const DOT: [f32; 3] = [0.702, 0.075, 0.173];
const HOT: [f32; 3] = [1.0, 0.50, 0.42];

pub struct VeincastVideo {
    veins: Shader,
    room: Shader,
    hatch: String,
    ease_in: AnimationRuntime,
    ease_out: AnimationRuntime,
    ease: AnimationRuntime,
    snappy: AnimationRuntime,
    stamp: AnimationRuntime,
}

impl std::fmt::Debug for VeincastVideo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VeincastVideo")
    }
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn at(x: f32, y: f32, s: f32) -> Transform {
    Transform { translate_x: x as f64, translate_y: y as f64, scale: Scale { x: s as f64, y: s as f64 }, ..Default::default() }
}

/// Scales around a point.
fn around(x: f32, y: f32, s: f32) -> Transform {
    at(x * (1. - s), y * (1. - s), s)
}

struct Flow {
    map: &'static str,
    zoom: f32,
    focus: (f32, f32),
    center: (f32, f32),
    grow: f32,
    pulse: [f32; 4],
    width: f32,
    bulge: f32,
    split: f32,
    heat: f32,
    alpha: f32,
}

impl Default for Flow {
    fn default() -> Self {
        Self { map: "", zoom: 1., focus: (0., 0.), center: (0., 0.), grow: 4000., pulse: [-9999.; 4], width: 110., bulge: 4., split: -1., heat: 1., alpha: 1. }
    }
}

/// Four pulses that leave the origin one after the other, `every` seconds, at `speed` px/s.
fn pulses(t: f32, start: f32, every: f32, speed: f32) -> [f32; 4] {
    let s = t - start;
    let k = (s / every).floor();
    std::array::from_fn(|i| {
        let n = k - i as f32;
        if n < 0. { -9999. } else { (s - n * every) * speed - 120. }
    })
}

impl VeincastVideo {
    pub fn new() -> Self {
        let spring = |stiffness, damping| AnimationRuntime::new(4., &Easing::Spring { mass: 1.0, stiffness, damping });
        let mut hatch = String::new();
        for i in 0..90 {
            let x = -680. + i as f32 * 9.9;
            let _ = write!(hatch, "M{x} 280L{} -280", x + 560.);
        }
        Self {
            veins: Shader::sksl(include_str!("shaders/veins.sksl")),
            room: Shader::sksl(include_str!("shaders/room.sksl")),
            hatch,
            ease_in: AnimationRuntime::new(1., &Easing::EaseIn),
            ease_out: AnimationRuntime::new(1., &Easing::EaseOut),
            ease: AnimationRuntime::new(1., &Easing::EaseInOut),
            snappy: spring(230., 22.),
            stamp: spring(620., 30.),
        }
    }

    fn go(&self, r: &AnimationRuntime, t: f32, start: f32, dur: f32) -> f32 {
        let k = ((t - start) / dur).clamp(0., 1.);
        if k <= 0. { 0. } else if k >= 1. { 1. } else { r.solve(&k) }
    }

    fn spring(&self, r: &AnimationRuntime, t: f32, start: f32) -> f32 {
        let s = t - start;
        if s <= 0. { 0. } else if s >= r.get_duration() { 1. } else { r.solve(&s) }
    }

    /// Appears at `a`, is gone at `b`.
    fn shown(&self, t: f32, a: f32, b: f32) -> f32 {
        self.go(&self.ease_out, t, a, 0.3) * (1. - self.go(&self.ease_in, t, b - 0.22, 0.22))
    }

    fn flow<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, f: Flow) -> Svgr<'a> {
        let Some(map) = ctx.get_image(f.map) else { return Svgr::empty() };
        if f.alpha <= 0.003 {
            return Svgr::empty();
        }
        let [p0, p1, p2, p3] = f.pulse;
        let layer = self.veins.draw(
            frame,
            ShaderUniforms::new()
                .image("uMap", &map)
                .float2("uFocus", f.focus.0, f.focus.1)
                .float2("uCenter", f.center.0, f.center.1)
                .float("uZoom", f.zoom)
                .float("uGrow", f.grow)
                .float4("uPulse", p0, p1, p2, p3)
                .float("uWidth", f.width)
                .float("uBulge", f.bulge)
                .float("uSplit", f.split)
                .float("uHeat", f.heat)
                .float("uAlpha", f.alpha)
                .float3("uCoreA", CORE[0], CORE[1], CORE[2])
                .float3("uDotA", DOT[0], DOT[1], DOT[2])
                .float3("uHotA", HOT[0], HOT[1], HOT[2])
                .float3("uCoreB", 0.52, 0.47, 0.46)
                .float3("uDotB", 0.33, 0.29, 0.29)
                .float3("uHotB", 0.96, 0.94, 0.93),
        );
        fframes::svgr!(<image href={layer.href()} x="0" y="0" width="1920" height="1080" />)
    }

    fn note<'a>(&'a self, t: f32, text: &'static str, a: f32, b: f32) -> Svgr<'a> {
        fframes::svgr!(<g opacity={self.shown(t, a, b)}>{self.mono(170., 1012., 28., "400", GREY, text)}</g>)
    }

    fn cursor<'a>(&'a self, x: f32, y: f32, press: f32) -> Svgr<'a> {
        fframes::svgr!(<g transform={at(x, y, 1.5 - 0.22 * press)}>
            <path d="M0 0L0 30L7.5 23.5L12.5 35L18 32.5L13 21.5L23 21Z" fill={WHITE} stroke={INK} stroke-width="3" stroke-linejoin="round" />
        </g>)
    }

    fn opening<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let k = self.go(&self.ease_in, t, DIVE, FLOOD - DIVE);
        let zoom = (1. + 0.012 * t) * (92f32.ln() * k).exp();
        let toward = self.go(&self.ease, t, DIVE, FLOOD - DIVE);
        let center = (mix(TRUNK.0, 960., toward), mix(TRUNK.1, 540., toward));

        let scroll = |t: f32| 150. * self.go(&self.ease_out, t, 2.5, 0.55) + 205. * self.go(&self.ease_out, t, 3.4, 0.6);
        let press = |s: f32| (self.go(&self.ease, t, s - 0.12, 0.1) - self.go(&self.ease, t, s + 0.42, 0.1)).clamp(0., 1.);
        let held = press(2.5) + press(3.4);
        let drag = 118. * (self.go(&self.ease_out, t, 2.5, 0.45) - self.go(&self.ease, t, 2.98, 0.34) + self.go(&self.ease_out, t, 3.4, 0.45));
        let tap = |t: f32| Some((9, self.go(&self.ease_out, t, 4.35, 0.08)));
        let rows = |t: f32| List { rows: &PLAIN, scroll: scroll(t), hot: tap(t), refs: 0., skin: Skin::Real };
        let window = self.screen("mirror", Skin::Real, self.list(t, rows(t - 0.05)));
        let open = self.spring(&self.snappy, t, 1.35);
        let arrive = self.go(&self.ease_out, t, 1.7, 0.6);
        let last = self.go(&self.ease, t, 3.95, 0.35);
        let pointer = self.cursor(mix(mix(1960., 1590., arrive), 1560., last), mix(mix(1120., 740., arrive) - drag, 700., last), held + press(4.35));
        let mut pulse = pulses(t, 0.55, 0.5, 950.);
        for p in &mut pulse {
            if *p > 2200. { *p = -9999. }
        }
        fframes::svgr!(<g>
            {self.flow(frame, ctx, Flow { map: "conn.png", zoom, focus: TRUNK, center, grow: 420. + 1150. * t, pulse, bulge: 6., heat: 1. - self.go(&self.ease, t, DIVE - 0.1, 0.4), ..Default::default() })}
            <g transform={at(center.0 - TRUNK.0 * zoom, center.1 - TRUNK.1 * zoom, zoom)} opacity={1. - self.go(&self.ease_in, t, DIVE + 0.35, 0.3)}>
                <g transform={pose(340., 610., 1.42, -2.)}>{self.phone(t, "hand", Skin::Real, self.list(t, rows(t)))}</g>
                <g transform={Transform::translate(0., 34. * (1. - self.spring(&self.snappy, t, 0.35)))} opacity={self.go(&self.ease_out, t, 0.35, 0.3)}>{self.monitor(t, window, open)}</g>
                {pointer}
                {self.say(t, 640., 205., 64., &[Plain("Your "), Ink("ANDROID"), Plain(" screen")], -0.32, 99.)}
                {self.say(t, 640., 298., 64., &[Plain("on your computer.")], 0.45, 99.)}
                {self.typed(t, 640., 362., 34., "400", WHITE, "Nothing to install on the phone.", 1.7)}
            </g>
        </g>)
    }

    /// Blood cells that drift past while the camera is inside the vein.
    fn stream<'a>(&'a self, t: f32) -> Svgr<'a> {
        let seen = self.go(&self.ease_out, t, FLOOD, 0.3) * (1. - self.go(&self.ease_in, t, LANES - 0.6, 0.2));
        if seen <= 0. {
            return Svgr::empty();
        }
        let cells: Vec<Svgr<'a>> = (0..30u32).map(|i| {
            let r = 34. + 92. * noise(11, i).powi(2);
            let rush = 1500. * self.go(&self.ease_out, t, FLOOD - 0.2, 1.2);
            let x = (noise(12, i) * 2300. + (t - FLOOD) * (170. + r * 2.6) + rush * (0.5 + r / 160.)).rem_euclid(2300.) - 190.;
            let y = noise(13, i) * 1080. + 22. * (t * 1.4 + i as f32).sin();
            let turn = noise(14, i) * 360. + t * (noise(15, i) - 0.5) * 90.;
            let flat = 0.62 + 0.3 * noise(16, i);
            fframes::svgr!(<g transform={pose(x, y, r / 100., turn)}>
                <ellipse cx="0" cy="0" rx="100" ry={100. * flat} fill="#c3152f" />
                <ellipse cx="6" cy="5" rx="54" ry={50. * flat} fill="#ad1029" />
            </g>)
        }).collect();
        fframes::svgr!(<g opacity={seen}>{cells}</g>)
    }

    fn flood<'a>(&'a self, t: f32) -> Svgr<'a> {
        let k = self.go(&self.ease, t, LANES - 0.4, 0.55);
        let (x, w) = (mix(-20., LANE.0, k), mix(1960., LANE.1, k));
        let (y, h) = (mix(-20., LANE.2 - 8., k), mix(1120., 16., k));
        let gone = self.go(&self.ease_out, t, LANES + 0.55, 0.3);
        let word = |x: f32, y: f32, s: f32, text: &'static str| {
            let up = self.spring(&self.snappy, t, s);
            let out = self.go(&self.ease_in, t, LANES - 0.55, 0.2);
            fframes::svgr!(<g transform={Transform::translate(0., (1. - up) * 80.)} opacity={self.go(&self.ease_out, t, s, 0.16) * (1. - out)}>
                {self.mono(x, y, 124., "700", INK, text)}
            </g>)
        };
        fframes::svgr!(<g opacity={self.go(&self.ease_out, t, FLOOD - 0.1, 0.1) * (1. - gone)}>
            <path d={rough(x, y, w, h, 2., mix(24., 5., k), boil(t, 3))} fill={RED} />
            {self.stream(t)}
            {word(170., 490., FLOOD + 0.05, "The")}
            {word(170. + 4. * 74.4, 490., FLOOD + 0.13, "scrcpy")}
            {word(170. + 11. * 74.4, 490., FLOOD + 0.21, "client,")}
            {word(170., 650., FLOOD + 0.55, "rewritten")}
            {word(170. + 10. * 74.4, 650., FLOOD + 0.63, "in")}
            <g opacity={1. - self.go(&self.ease_in, t, LANES - 0.55, 0.2)}>{self.label(t, 170. + 13. * 74.4 - 20., 650., 124., "BLOOD", FLOOD + 0.85, INK, RED)}</g>
        </g>)
    }

    fn race<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let ms = ((t - GO) * SLOW).max(0.);
        let out = self.go(&self.ease_in, t, CPU - 0.15, 0.3);
        let run = |goal: f32| if ms <= 0. { -9999. } else { ms / goal * LANE.1 };
        let lane = |y: f32, name: &'static str, goal: f32, tone: &'static str, start: f32| {
            let done = GO + goal / SLOW;
            let hit = self.spring(&self.stamp, t, done);
            let flash = if t < done { 0. } else { 1. - self.go(&self.ease, t, done, 0.5) };
            let bump = 1. + 0.5 * flash * hit;
            let rows: Vec<Svgr<'a>> = (0..4).map(|i| {
                let on = self.go(&self.ease_out, t, done + i as f32 * 0.05, 0.1);
                fframes::svgr!(<rect x="-20" y={-38. + i as f32 * 20.} width={40. * on.max(0.02)} height="11" rx="3" fill={if flash > 0.5 { INK } else { tone }} opacity={on} />)
            }).collect();
            fframes::svgr!(<g opacity={self.go(&self.ease_out, t, start, 0.3)}>
                {self.mono(LANE.0, y - 56., 42., "700", if goal < 50. { WHITE } else { GREY }, name)}
                <g transform={at(LANE.0 + LANE.1, y, bump)}>
                    <path d={rough(-31., -55., 62., 110., 13., 2., boil(t, y as u32))} fill={if flash > 0.5 { WHITE } else { INK }} stroke={tone} stroke-width="5" />
                    {rows}
                </g>
                <g transform={around(1550., y, 1. + 0.1 * flash * hit)}>
                    {self.mono(1404., y + 36., 100., "700", if goal < 50. { WHITE } else { GREY }, &format!("{:>4.1}", ms.min(goal)))}
                    {self.mono(1656., y + 36., 46., "400", tone, "ms")}
                </g>
            </g>)
        };
        fframes::svgr!(<g opacity={1. - out}>
            {self.flow(frame, ctx, Flow {
                map: "lanes.png", grow: 1500. * self.go(&self.ease, t, LANES, 1.1), pulse: [run(OURS), -9999., run(THEIRS), -9999.],
                width: 84., bulge: 15., split: 580., ..Default::default()
            })}
            {lane(LANE.2, "Veincast", OURS, RED, LANES + 0.3)}
            {lane(LANE.2 + LANE_GAP, "scrcpy", THEIRS, GREY, LANES + 0.5)}
            {self.say(t, 170., 190., 56., &[Plain("From scroll to picture, "), Ink("IN SLOW MOTION")], LANES + 0.2, CPU)}
            {self.say(t, 170., 920., 56., &[Plain("The picture reacts "), Ink("13 ms SOONER")], GO + THEIRS / SLOW + 0.25, CPU)}
            {self.note(t, "Median. Galaxy S21+ over USB at 60 Hz, scrcpy 5.2 in its default mode.", LANES + 0.7, CPU)}
        </g>)
    }

    fn cells<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let throb = |c: f32| {
            let s = (t - c).rem_euclid(1.0);
            (-s * 9.).exp() * (s * 40.).min(1.)
        };
        let spot = |i: usize, c: f32| {
            let (a, r) = (i as f32 * 2.399_963, c * (i as f32 + 0.5).sqrt());
            (a.cos() * r, a.sin() * r)
        };
        let side = |cx: f32, lane: f32, few: usize, many: usize, ours: bool| {
            let mut d = String::new();
            for i in 0..many {
                let (sx, sy) = spot(i % few, 29.);
                let born = CPU + 0.02 + noise(3, i as u32 % few as u32) * 0.35;
                let k1 = self.go(&self.ease, t, born, 0.75);
                let from = (LANE.0 + LANE.1 * ((i % few) as f32 + 0.5) / few as f32, lane);
                let (x1, y1) = (mix(from.0, cx + sx, k1), mix(from.1, 520. + sy, k1) - (k1 * (1. - k1)) * 260. * (noise(4, i as u32) - 0.3));
                let k2 = self.go(&self.ease, t, MEMORY + noise(5, i as u32) * 0.4, 0.6);
                if i >= few && k2 <= 0. {
                    continue;
                }
                let (ex, ey) = spot(i, 18.6);
                let beat = 1. + 0.035 * throb(if ours { 0. } else { 0.5 });
                let (mut x, mut y) = (mix(x1, cx + ex * beat, k2), mix(y1, 520. + ey * beat, k2));
                let mut r = mix(11.5, 7.6, k2) * mix(0.5, 1., k1);
                let late = GATHER + noise(6, i as u32) * 0.28;
                if ours {
                    let g = self.go(&self.ease_in, t, late, 0.5);
                    (x, y) = (mix(x, HAND.0, g), mix(y, HAND.1, g) - g * (1. - g) * 420.);
                    r *= if g >= 1. { 0. } else { 1. };
                } else {
                    let s = (t - late + 0.15).max(0.);
                    x += (noise(7, i as u32) - 0.5) * 260. * s;
                    y += 2600. * s * s - 260. * s;
                }
                if r > 0.1 && y < 1120. {
                    let _ = write!(d, "M{:.1} {:.1}a{r:.1} {r:.1} 0 1 0 {:.1} 0a{r:.1} {r:.1} 0 1 0 {:.1} 0Z", x - r, y, 2. * r, -2. * r);
                }
            }
            let first = self.go(&self.ease_out, t, CPU + 0.2, 0.9);
            let second = self.go(&self.ease, t, MEMORY + 0.1, 0.8);
            let count = if second > 0. { mix(few as f32, many as f32, second) } else { few as f32 * first };
            let unit = if t < MEMORY + 0.1 { "ms" } else { "MB" };
            let text = format!("{}", count.round() as u32);
            let w = text.len() as f32 * 72.;
            let left = cx - (w + 90.) / 2. - if ours { 90. } else { 0. };
            let tone = if ours { WHITE } else { GREY };
            let badge = |s: f32, e: f32, text: &'static str| {
                if !ours || t < s || t > e { return Svgr::empty() }
                self.label(t, left + w + 118., 916., 56., text, s, RED, INK)
            };
            let gone = 1. - self.go(&self.ease_in, t, GATHER - 0.1, 0.25);
            fframes::svgr!(<g>
                <path d={if d.is_empty() { "M0 0Z".to_owned() } else { d }} fill={if ours { RED } else { "#cfc4c1" }} />
                <g opacity={self.go(&self.ease_out, t, CPU + 0.15, 0.3) * gone}>
                    {self.mono(cx - if ours { 4. } else { 3. } * 25.2, 228., 42., "700", tone, if ours { "Veincast" } else { "scrcpy" })}
                    {self.mono(left, 922., 120., "700", tone, &text)}
                    {self.mono(left + w + 14., 922., 52., "400", tone, unit)}
                    {badge(CPU + 1.3, MEMORY + 0.05, "-53%")}
                    {badge(MEMORY + 1.2, 99., "-61%")}
                </g>
            </g>)
        };
        let end = GATHER + 0.1;
        fframes::svgr!(<g>
            {self.edge(frame, ctx, t, CPU + 0.1, GATHER + 0.5)}
            {self.say(t, 170., 156., 56., &[Plain("CPU per second at 60 fps")], CPU + 0.2, MEMORY + 0.05)}
            {self.say(t, 170., 156., 56., &[Plain("Memory")], MEMORY + 0.1, end)}
            <g opacity={self.shown(t, CPU + 0.6, MEMORY + 0.05)}>{self.mono(1387., 156., 38., "400", GREY, "1 dot = 1 ms")}</g>
            <g opacity={self.shown(t, MEMORY + 0.25, end)}>{self.mono(1387., 156., 38., "400", GREY, "1 dot = 1 MB")}</g>
            {side(600., LANE.2, 28, 70, true)}
            {side(1320., LANE.2 + LANE_GAP, 59, 181, false)}
            {self.note(t, "Same replayed video on the same PC. Memory is PSS.", CPU + 0.7, end)}
        </g>)
    }

    fn edge<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32, a: f32, b: f32) -> Svgr<'a> {
        let back = self.go(&self.ease_in, t, b - 0.5, 0.5);
        self.flow(frame, ctx, Flow { map: "edge.png", grow: 1700. * self.go(&self.ease_out, t, a, 1.6) * (1. - back), pulse: pulses(t, a, 1., 1100.), alpha: 0.9, ..Default::default() })
    }

    fn agent<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let out = self.go(&self.ease_in, t, BENCH - 0.35, 0.35);
        let pop = self.spring(&self.snappy, t, AGENT);
        let scan = self.go(&self.ease, t, OPEN_ENTER + 0.05, 0.75);
        let push = self.go(&self.ease, t, TAP_ENTER + 0.3, 0.35);
        let hot = self.go(&self.ease_out, t, TAP_ENTER, 0.06);
        let again = self.go(&self.ease, t, TAP_DONE - 0.35, 0.5);
        let beam = |k: f32| {
            if k <= 0. || k >= 1. { return Svgr::empty() }
            let y = mix(-215., 262., k);
            fframes::svgr!(<g><rect x="-127" y={y - 46.} width="254" height="46" fill={WHITE} opacity="0.22" /><rect x="-127" y={y - 3.} width="254" height="6" fill={WHITE} /></g>)
        };
        let content = fframes::svgr!(<g>
            <g transform={Transform::translate(-262. * push, 0.)}>{self.list(t, List { rows: &SETTINGS, scroll: 0., hot: Some((1, hot)), refs: scan * 7.6, skin: Skin::Real })}</g>
            <g transform={Transform::translate(262. * (1. - push), 0.)}>{self.list(t, List { rows: &CONNECTIONS, scroll: 0., hot: None, refs: again * 7.6, skin: Skin::Real })}</g>
            {beam(scan)}{beam(again)}
        </g>);

        let mut lines: Vec<Svgr<'a>> = Vec::new();
        let y = |i: usize| 326. + i as f32 * 47.;
        let mut cmd = |i: usize, s: f32, enter: f32, text: &'static str| {
            if t < s - 0.25 { return }
            let n = (((t - s) / (enter - 0.12 - s)).clamp(0., 1.) * text.len() as f32) as usize;
            lines.push(self.mono(192., y(i), 29., "700", RED, "$"));
            lines.push(self.mono(227., y(i), 29., "700", WHITE, &text[..n]));
            if t < enter && ((t * 3.).fract() < 0.6 || t > s) {
                lines.push(fframes::svgr!(<rect x={229. + n as f32 * 17.4} y={y(i) - 25.} width="15" height="32" fill={RED} />));
            }
        };
        cmd(0, OPEN_TYPED, OPEN_ENTER, "veincast agent open com.android.settings -s");
        cmd(6, TAP_TYPED, TAP_ENTER, "veincast agent tap e5 -s");
        let mut print = |i: usize, s: f32, text: &'static str, mark: &'static str| {
            if t < s { return }
            let k = self.go(&self.ease_out, t, s, 0.16);
            lines.push(fframes::svgr!(<g opacity={k} transform={Transform::translate((1. - k) * 60., 0.)}>
                {self.mono(192., y(i), 29., "400", "#d8cfcd", text)}
                {self.mono(192. + text.chars().count() as f32 * 17.4, y(i), 29., "700", "#ff5a5f", mark)}
            </g>));
        };
        for (i, (text, mark)) in [
            ("window com.android.settings \"Settings\"", ""),
            ("  button \"Search settings\" ", "ref=e1"),
            ("  list scrollable ", "ref=e2"),
            ("    item \"Connections · Wi-Fi • Bluetooth\" ", "ref=e5"),
        ].into_iter().enumerate() {
            print(i + 1, OPEN_ENTER + 0.18 + i as f32 * 0.15, text, mark);
        }
        for (i, (text, mark)) in [
            ("window com.android.settings \"Connections\"", ""),
            ("  item \"Wi-Fi\" ", "ref=e12"),
            ("  item \"Bluetooth\" ", "ref=e13"),
        ].into_iter().enumerate() {
            print(i + 7, TAP_DONE - 0.2 + i as f32 * 0.15, text, mark);
        }
        let mut pulse = [-9999.; 4];
        for (p, s) in pulse.iter_mut().zip([AGENT + 0.2, OPEN_ENTER, TAP_ENTER, TAP_DONE - 0.3]) {
            if t > s { *p = (t - s) * 1500. - 100. }
        }
        let panel = self.go(&self.ease_out, t, AGENT + 0.35, 0.4);
        fframes::svgr!(<g>
            {self.flow(frame, ctx, Flow { map: "agent.png", grow: 2300. * self.go(&self.ease_out, t, AGENT, 1.8) * (1. - out), pulse, bulge: 6., width: 150., ..Default::default() })}
            <g transform={Transform::translate(-70. * out, 0.)} opacity={1. - out}>
                {self.say(t, 150., 196., 64., &[Plain("Now give it to "), Ink("YOUR AGENT")], AGENT + 0.25, 99.)}
                <g opacity={panel} transform={Transform::translate(0., 40. * (1. - panel))}>
                    <path d={rough(150., 256., 1040., 566., 10., 4., boil(t, 61))} fill={INK} stroke={RED} stroke-width="4" />
                    {lines}
                </g>
                {self.typed(t, 150., 890., 40., "700", WHITE, "Reads the screen as text.", OPEN_ENTER + 0.4)}
                {self.typed(t, 150. + 26. * 24., 890., 40., "700", WHITE, "Taps by reference.", TAP_ENTER + 0.1)}
            </g>
            <g transform={pose(HAND.0 + 620. * out, HAND.1 + 6. * (t * 1.1).sin(), 1.45 * pop.max(0.01), 5. + 9. * (1. - pop))}>{self.phone(t, "agent", Skin::Real, content)}</g>
        </g>)
    }

    /// Both bars grow in real time, at the same scale. Each number rides on the tip of its bar.
    fn stopwatch<'a>(&'a self, t: f32, y: f32, start: f32, name: &'static str, slow: f32, each: f32, ours: &'static str, tool: &'static str, verdict: &'static str) -> Svgr<'a> {
        const X: f32 = 520.;
        const SPEED: f32 = 400.;
        let shown = self.go(&self.ease_out, t, start - 0.7, 0.3);
        let bar = |y: f32, goal: f32, tone: &'static str, seed: u32| {
            let w = (t - start).clamp(0., goal) * SPEED;
            if w <= 0. { return Svgr::empty() }
            fframes::svgr!(<path d={rough(X, y - 19., w.max(4.), 38., 4., 4., seed)} fill={tone} />)
        };
        let hit = self.spring(&self.stamp, t, start + each);
        let tip = X + (t - start).clamp(0., slow) * SPEED + 26.;
        let clock = if t < start { Svgr::empty() } else { self.mono(tip, y + 197., 54., "700", GREY, &format!("{:.1} s", (t - start).min(slow))) };
        fframes::svgr!(<g opacity={shown} transform={Transform::translate(0., 30. * (1. - shown))}>
            {self.mono(150., y, 46., "700", WHITE, name)}
            {self.mono(150., y + 89., 32., "700", WHITE, "veincast agent")}
            {self.mono(150., y + 189., 32., "400", GREY, tool)}
            {bar(y + 78., each, RED, 8)}
            {bar(y + 178., slow, GREY, 9)}
            <g opacity={self.go(&self.ease_out, t, start + each, 0.08)} transform={around(X + each * SPEED + 140., y + 78., 1.35 - 0.35 * hit)}>
                {self.mono(X + each * SPEED + 26., y + 97., 54., "700", WHITE, ours)}
            </g>
            {clock}
            {self.label(t, 150. + name.len() as f32 * 27.6 + 36., y, 40., verdict, start + slow + 0.1, RED, INK)}
        </g>)
    }

    fn bench<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let out = self.go(&self.ease_in, t, HEADLESS - 0.3, 0.3);
        fframes::svgr!(<g>
            {self.edge(frame, ctx, t, BENCH, HEADLESS)}
            <g opacity={1. - out} transform={Transform::translate(-80. * out, 0.)}>
                {self.say(t, 150., 176., 56., &[Plain("Against plain adb, in "), Ink("REAL TIME")], BENCH + 0.05, 99.)}
                {self.stopwatch(t, 312., READ, "Read the screen", 2.5, 0.075, "60-75 ms", "uiautomator dump", "33x FASTER")}
                {self.stopwatch(t, 652., SHOT, "Screenshot", 1.5, 0.110, "55-110 ms", "screencap -p", "13x FASTER")}
            </g>
            <g transform={Transform::translate(-20., 0.)}>{self.note(t, "Galaxy S21+ over USB, Settings app. Our bars show the slowest time measured.", BENCH + 0.6, HEADLESS)}</g>
        </g>)
    }

    fn headless<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let rise = self.spring(&self.snappy, t, HEADLESS);
        let apart = self.spring(&self.snappy, t, SPLIT);
        let sink = self.go(&self.ease_in, t, CLOSE - 0.45, 0.45);
        let out = self.go(&self.ease_in, t, CLOSE - 0.45, 0.3);
        let done = TAPS.iter().filter(|(_, s)| t >= *s + 0.3).count();
        let page = |i: usize| if i % 2 == 0 { &SETTINGS } else { &CONNECTIONS };
        let hot = TAPS.get(done).filter(|(_, s)| t >= *s).map(|(row, s)| (*row, self.go(&self.ease_out, t, *s, 0.05)));
        let push = if done == 0 { 1. } else { self.go(&self.ease, t, TAPS[done - 1].1 + 0.3, 0.22) };
        let sheet = |i: usize, x: f32, hot| fframes::svgr!(<g transform={Transform::translate(x, 0.)}>{self.list(t, List { rows: page(i), scroll: 0., hot, refs: 9., skin: Skin::Ghost })}</g>);
        let before = if push < 1. { sheet(done + 1, -262. * push, None) } else { Svgr::empty() };
        let ghost = fframes::svgr!(<g>{before}{sheet(done, 262. * (1. - push), hot)}</g>);
        let mut pulse = [-9999.; 4];
        for (i, (_, s)) in TAPS.iter().enumerate() {
            if t > *s { pulse[i % 4] = (t - s) * 1500. - 100. }
        }
        let place = |x: f32, y: f32, s: f32, r: f32| pose(mix(x, 960., sink), mix(y, 340., sink), (s * (1. - sink)).max(0.01), r + sink * 40.);
        let up = 900. * (1. - rise);
        let bob = 6. * (t * 1.2).sin();
        let line = |y: f32, s: f32, text: &'static str| self.typed(t, 150., y, 42., "700", WHITE, text, s);
        fframes::svgr!(<g>
            {self.flow(frame, ctx, Flow { map: "agent.png", grow: 2300. * self.go(&self.ease_out, t, HEADLESS, 1.6) * (1. - sink), pulse, bulge: 6., width: 150., ..Default::default() })}
            <g transform={place(mix(1170., 1570., apart), mix(590., 530., apart) + up - bob, 1.3, mix(-3., 5., apart))}>{self.phone(t, "virtual", Skin::Ghost, ghost)}
                <g opacity={1. - out}>{self.label(t, -52., -302., 27., "AGENT", SPLIT + 0.35, WHITE, INK)}</g>
            </g>
            <g transform={place(1170., 590. + up + bob, 1.3, -3.)}>{self.phone(t, "yours", Skin::Real, self.chat(t, HEADLESS))}
                <g opacity={1. - out}>{self.label(t, -34., -302., 27., "YOU", SPLIT + 0.2, RED, INK)}</g>
            </g>
            <g opacity={1. - out} transform={Transform::translate(-60. * out, 0.)}>
                {self.label(t, 150., 400., 128., "HEADLESS", HEADLESS + 0.4, RED, INK)}
                {line(530., SPLIT + 0.2, "The agent works on a")}
                {line(588., SPLIT + 0.7, "virtual display.")}
                {line(690., 40.6, "No window on the PC.")}
                {line(748., 41.4, "Your phone stays free.")}
            </g>
        </g>)
    }

    fn signature<'a>(&'a self, frame: &Frame, ctx: &FFramesContext<'a, '_>, t: f32) -> Svgr<'a> {
        let pop = self.spring(&self.snappy, t, CLOSE - 0.02);
        let beat = (t - CLOSE).rem_euclid(1.0);
        let throb = 1. + 0.03 * (-beat * 9.).exp() * (beat * 40.).min(1.);
        let mark = ctx.get_image("mark.png").map(|i| fframes::svgr!(<g transform={at(960., 330., (0.35 + 0.65 * pop) * throb)} opacity={self.go(&self.ease_out, t, CLOSE - 0.02, 0.1)}>
            <image href={i.href()} x="-155" y="-155" width="310" height="310" />
        </g>)).unwrap_or_default();
        let word: Vec<Svgr<'a>> = letters::LETTERS.iter().enumerate().map(|(i, d)| {
            let s = CLOSE + 0.3 + i as f32 * 0.05;
            let k = self.spring(&self.snappy, t, s);
            fframes::svgr!(<g transform={Transform::translate(0., (1. - k) * 90.)} opacity={self.go(&self.ease_out, t, s, 0.2)}><path d={*d} fill="#fff" /></g>)
        }).collect();
        let a = [Plain("your "), Ink("ANDROID"), Plain(" screen on your computer,")];
        let b = [Plain("for you and "), Ink("YOUR AGENTS")];
        fframes::svgr!(<g>
            {self.flow(frame, ctx, Flow { map: "logo.png", grow: 1900. * self.go(&self.ease_out, t, CLOSE, 2.4), pulse: pulses(t, CLOSE, 1., 1000.), bulge: 5., width: 130., ..Default::default() })}
            {mark}
            <g transform={at(960. - 1218. * 0.74, 520. - 112. * 0.74, 0.74)}>{word}</g>
            {self.say(t, 960. - width(&a, 40.) / 2., 810., 40., &a, CLOSE + 1.0, 99.)}
            {self.say(t, 960. - width(&b, 40.) / 2., 876., 40., &b, CLOSE + 1.9, 99.)}
            {self.typed(t, 960. - 14. * 20.4, 972., 34., "400", "#ff7a78", "github.com/leonavas/veincast", CLOSE + 2.8)}
        </g>)
    }
}

impl Video for VeincastVideo {
    const FPS: usize = 60;
    const WIDTH: usize = WIDTH;
    const HEIGHT: usize = HEIGHT;
    const BACKGROUND_COLOR: Color = Color::BLACK;

    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(END)
    }

    fn audio(&self) -> AudioMap<'_> {
        let fx = |name: &'static str, s: f32, db: f32, pan: f32| AudioTrack::new(name, Second(s)..Eof).gain_db(db).pan(pan);
        let mut all = vec![
            AudioTrack::new("music.wav", Second(0.)..Eof).gain_db(-3.),
            fx("tick.wav", 0.55, -14., -0.4),
            fx("tick.wav", 1.35, -10., 0.4),
            fx("swish.wav", 2.4, -13., 0.4),
            fx("swish.wav", 3.3, -13., 0.4),
            fx("thumb.wav", 4.35, -7., 0.4),
            fx("dive.wav", DIVE - 0.12, -5., 0.),
            fx("boom.wav", FLOOD, -5., 0.),
            fx("stamp.wav", FLOOD + 0.85, -4., 0.2),
            fx("swish.wav", LANES - 0.4, -9., 0.),
            fx("stamp.wav", LANES + 0.77, -9., 0.),
            fx("thumb.wav", GO, -5., -0.6),
            fx("boom.wav", GO + OURS / SLOW, -4., 0.3),
            fx("dull.wav", GO + THEIRS / SLOW, -5., 0.3),
            fx("stamp.wav", GO + THEIRS / SLOW + 0.7, -6., 0.),
            fx("swish.wav", CPU, -9., 0.),
            fx("stamp.wav", CPU + 1.3, -8., -0.3),
            fx("swish.wav", MEMORY, -9., 0.),
            fx("stamp.wav", MEMORY + 1.2, -8., -0.3),
            fx("swish.wav", GATHER + 0.2, -8., 0.4),
            fx("stamp.wav", AGENT + 0.6, -8., -0.2),
            fx("key.wav", OPEN_ENTER, -2., -0.2),
            fx("swish.wav", OPEN_ENTER + 0.1, -12., 0.5),
            fx("key.wav", TAP_ENTER, -2., -0.2),
            fx("thumb.wav", TAP_ENTER + 0.02, -5., 0.5),
            fx("stamp.wav", BENCH + 0.57, -8., 0.),
            fx("dull.wav", READ + 2.5, -5., 0.2),
            fx("stamp.wav", READ + 2.62, -6., 0.),
            fx("dull.wav", SHOT + 1.5, -5., 0.2),
            fx("stamp.wav", SHOT + 1.62, -6., 0.),
            fx("boom.wav", HEADLESS + 0.4, -5., -0.2),
            fx("swish.wav", SPLIT - 0.1, -8., 0.4),
            fx("dive.wav", CLOSE - 1.05, -9., 0.),
            fx("boom.wav", CLOSE, -4., 0.),
            fx("stamp.wav", CLOSE + 1.12, -11., 0.),
            fx("stamp.wav", CLOSE + 2.18, -11., 0.),
        ];
        let keys = |a: f32, b: f32, n: usize| (0..n).map(move |i| a + (b - 0.12 - a) * i as f32 / n as f32);
        all.extend(keys(OPEN_TYPED, OPEN_ENTER, 15).chain(keys(TAP_TYPED, TAP_ENTER, 9)).map(|s| fx("key.wav", s, -12., -0.2)));
        all.extend([READ + 0.075, SHOT + 0.110].map(|s| fx("thumb.wav", s, -4., -0.3)));
        all.extend((1..10).map(|i| READ + i as f32 * 0.25).chain((1..6).map(|i| SHOT + i as f32 * 0.25)).map(|s| fx("key.wav", s, -13., 0.2)));
        all.extend(TAPS.iter().map(|(_, s)| fx("thumb.wav", *s, -10., 0.5)));
        AudioMap::from(all)
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let mut layers = Vec::new();
        if t < FLOOD + 0.05 { layers.push(self.opening(&frame, ctx, t)) }
        if (LANES - 0.4..CPU + 0.2).contains(&t) { layers.push(self.race(&frame, ctx, t)) }
        if (FLOOD - 0.1..LANES + 0.9).contains(&t) { layers.push(self.flood(t)) }
        if (CPU..GATHER + 0.9).contains(&t) { layers.push(self.cells(&frame, ctx, t)) }
        if (AGENT..BENCH).contains(&t) { layers.push(self.agent(&frame, ctx, t)) }
        if (BENCH..HEADLESS).contains(&t) { layers.push(self.bench(&frame, ctx, t)) }
        if (HEADLESS..CLOSE).contains(&t) { layers.push(self.headless(&frame, ctx, t)) }
        if t >= CLOSE - 0.02 { layers.push(self.signature(&frame, ctx, t)) }
        let room = self.room.draw(&frame, ShaderUniforms::new()
            .float2("uCenter", 1200. + (t * 0.3).sin() * 320., 540.)
            .float("uGlow", 0.8 + 0.14 * (t * 1.3).sin()));
        fframes::svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" width={WIDTH} height={HEIGHT}>
                <image href={room.href()} x="0" y="0" width="1920" height="1080" />
                {layers}
            </svg>
        )
    }
}
