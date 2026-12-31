//! Torn paper shapes, typed lines and stamped labels.
use crate::{INK, RED, VeincastVideo, WHITE, around};
use fframes::Svgr;
use std::fmt::Write;

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) & 0xffff) as f32 / 65535.0
}

pub fn noise(seed: u32, i: u32) -> f32 {
    hash(seed.wrapping_mul(7919).wrapping_add(i))
}

pub fn boil(t: f32, seed: u32) -> u32 {
    seed * 3 + (t * 5.0) as u32 % 3
}

pub fn rough(x: f32, y: f32, w: f32, h: f32, rx: f32, amp: f32, seed: u32) -> String {
    let rx = rx.min(w / 2.0).min(h / 2.0).max(0.1);
    let (sx, sy, arc) = (w - 2.0 * rx, h - 2.0 * rx, rx * std::f32::consts::FRAC_PI_2);
    let total = 2.0 * (sx + sy) + 4.0 * arc;
    let n = ((total / 8.0) as u32).clamp(16, 420);
    let mut d = String::with_capacity(n as usize * 14);
    for i in 0..n {
        let mut s = total * i as f32 / n as f32;
        let mut p = (0.0, 0.0, 0.0, 0.0);
        let corners = [(x + w - rx, y + rx, -1.0f32), (x + w - rx, y + h - rx, 0.0), (x + rx, y + h - rx, 1.0), (x + rx, y + rx, 2.0)];
        let sides = [(x + rx, y, 1.0, 0.0, sx), (x + w, y + rx, 0.0, 1.0, sy), (x + w - rx, y + h, -1.0, 0.0, sx), (x, y + h - rx, 0.0, -1.0, sy)];
        for k in 0..4 {
            let (ox, oy, dx, dy, len) = sides[k];
            if s <= len {
                p = (ox + dx * s, oy + dy * s, dy, -dx);
                break;
            }
            s -= len;
            if s <= arc {
                let a = (corners[k].2 + s / arc) * std::f32::consts::FRAC_PI_2;
                p = (corners[k].0 + rx * a.cos(), corners[k].1 + rx * a.sin(), a.cos(), a.sin());
                break;
            }
            s -= arc;
        }
        let o = ((noise(seed, i / 3) - 0.5) * 1.3 + (noise(seed + 77, i) - 0.5) * 0.7) * amp;
        let _ = write!(d, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, p.0 + p.2 * o, p.1 + p.3 * o);
    }
    d.push('Z');
    d
}

#[derive(Clone, Copy)]
pub enum Word {
    Plain(&'static str),
    Ink(&'static str),
}

const TYPING: f32 = 42.0;

pub fn width(words: &[Word], size: f32) -> f32 {
    words.iter().map(|w| match w {
        Word::Plain(s) => s.chars().count() as f32 * size * 0.6,
        Word::Ink(s) => (s.chars().count() as f32 * 0.6 + 0.6) * size,
    }).sum()
}

impl VeincastVideo {
    pub fn label<'a>(&'a self, t: f32, x: f32, y: f32, size: f32, text: &str, start: f32, paper: &'static str, ink: &'static str) -> Svgr<'a> {
        if t < start {
            return Svgr::empty();
        }
        let w = (text.chars().count() as f32 * 0.6 + 0.6) * size;
        let k = self.spring(&self.stamp, t, start);
        let seed = boil(t, (x + y * 3.0) as u32);
        fframes::svgr!(<g transform={around(x + w / 2., y - size * 0.35, 1.45 - 0.45 * k)} opacity={self.go(&self.ease_out, t, start, 0.08)}>
            <path d={rough(x, y - size * 1.02, w, size * 1.34, 3., size * 0.11, seed)} fill={paper} />
            <text x={x + size * 0.3} y={y} font-family="JetBrains Mono" font-weight="700" font-size={size} fill={ink}>{text.to_owned()}</text>
        </g>)
    }

    pub fn mono<'a>(&'a self, x: f32, y: f32, size: f32, weight: &'static str, fill: &'static str, text: &str) -> Svgr<'a> {
        let body = text.trim_start();
        let x = x + (text.chars().count() - body.chars().count()) as f32 * size * 0.6;
        if body.is_empty() {
            return Svgr::empty();
        }
        fframes::svgr!(<text x={x} y={y} font-family="JetBrains Mono" font-weight={weight} font-size={size} fill={fill}>{body.to_owned()}</text>)
    }

    pub fn typed<'a>(&'a self, t: f32, x: f32, y: f32, size: f32, weight: &'static str, fill: &'static str, text: &str, start: f32) -> Svgr<'a> {
        let n = ((t - start) * TYPING).max(0.) as usize;
        if n == 0 {
            return Svgr::empty();
        }
        self.mono(x, y, size, weight, fill, &text.chars().take(n).collect::<String>())
    }

    /// Plain words are typed, inked words are stamped. Leaves at `end`.
    pub fn say<'a>(&'a self, t: f32, x: f32, y: f32, size: f32, words: &[Word], start: f32, end: f32) -> Svgr<'a> {
        if t < start || t > end {
            return Svgr::empty();
        }
        let out = self.go(&self.ease_in, t, end - 0.22, 0.22);
        let (mut x, mut s) = (x, start);
        let mut items: Vec<Svgr<'a>> = Vec::new();
        for word in words {
            items.push(match word {
                Word::Plain(text) => self.typed(t, x, y, size, "700", WHITE, text, s),
                Word::Ink(text) => self.label(t, x, y, size, text, s, RED, INK),
            });
            s += match word {
                Word::Plain(text) => text.chars().count() as f32 / TYPING,
                Word::Ink(_) => 0.12,
            };
            x += width(&[*word], size);
        }
        fframes::svgr!(<g transform={fframes::Transform::translate(-46. * out, 0.)} opacity={1. - out}>{items}</g>)
    }
}
