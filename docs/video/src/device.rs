//! The simulated phone, monitor and their screens. No real device or app is shown.
use crate::ink::{boil, rough};
use crate::{GREY, INK, RED, VeincastVideo, WHITE, around, at};
use fframes::{Scale, Svgr, Transform};

pub type Row = (&'static str, &'static str, f32);

pub const PLAIN: [Row; 12] = [
    ("", "", 150.), ("", "", 104.), ("", "", 132.), ("", "", 90.), ("", "", 140.), ("", "", 112.),
    ("", "", 126.), ("", "", 98.), ("", "", 144.), ("", "", 86.), ("", "", 120.), ("", "", 136.),
];
pub const SETTINGS: [Row; 7] = [
    ("e1", "Search settings", 0.), ("e5", "Connections", 120.), ("e6", "Devices", 90.), ("e7", "Sounds", 104.),
    ("e8", "Notifications", 80.), ("e9", "Display", 112.), ("e10", "Battery", 70.),
];
pub const CONNECTIONS: [Row; 7] = [
    ("e12", "Wi-Fi", 96.), ("e13", "Bluetooth", 70.), ("e14", "NFC", 110.), ("e15", "Airplane mode", 84.),
    ("e16", "SIM manager", 100.), ("e17", "Networks", 76.), ("e18", "Data usage", 92.),
];
const ROW: f32 = 64.;

#[derive(Clone, Copy, PartialEq)]
pub enum Skin {
    Real,
    Ghost,
}

pub struct List<'l> {
    pub rows: &'l [Row],
    pub scroll: f32,
    pub hot: Option<(usize, f32)>,
    /// How far down the refs were already read, in rows.
    pub refs: f32,
    pub skin: Skin,
}

pub fn pose(x: f32, y: f32, s: f32, rotate: f32) -> Transform {
    Transform { translate_x: x as f64, translate_y: y as f64, scale: Scale { x: s as f64, y: s as f64 }, rotate: (rotate as f64).into(), ..Default::default() }
}

impl VeincastVideo {
    pub fn list<'a>(&'a self, t: f32, l: List) -> Svgr<'a> {
        let n = l.rows.len() as i32;
        let first = (l.scroll / ROW).floor() as i32 - 1;
        let rows: Vec<Svgr<'a>> = (first..first + 10).filter(|i| *i >= 0).map(|i| {
            let (name, label, w) = l.rows[(i % n) as usize];
            if i >= n && !name.is_empty() {
                return Svgr::empty();
            }
            let y = -196. + i as f32 * ROW - l.scroll;
            let hot = l.hot.filter(|h| h.0 as i32 == i).map_or(0., |h| h.1);
            let lit = hot > 0.5;
            let (paper, bar, word) = match (lit, l.skin) {
                (true, _) => (WHITE, INK, INK),
                (_, Skin::Real) => (INK, RED, WHITE),
                (_, Skin::Ghost) => ("#4d0b18", RED, WHITE),
            };
            let read = (l.refs - i as f32).clamp(0., 1.);
            let text = if label.is_empty() {
                fframes::svgr!(<g>
                    <rect x="-52" y={y + 15.} width={w} height="8" rx="4" fill={bar} />
                    <rect x="-52" y={y + 30.} width={w * 0.6} height="6" rx="3" fill={bar} opacity="0.5" />
                </g>)
            } else {
                let under = if w > 0. { fframes::svgr!(<rect x="-56" y={y + 34.} width={w} height="6" rx="3" fill={bar} opacity="0.7" />) } else { Svgr::empty() };
                fframes::svgr!(<g>{self.mono(-56., y + if w > 0. { 24. } else { 31. }, 16., "700", word, label)}{under}</g>)
            };
            fframes::svgr!(<g transform={around(0., y + 26., 1. - 0.06 * hot)}>
                <path d={rough(-111., y, 222., 52., 7., 1.8, boil(t, 40 + i as u32))} fill={paper} />
                {text}
                <g opacity={read}>{self.mono(-98., y + 31., 16., "700", if lit { RED } else { WHITE }, name)}</g>
            </g>)
        }).collect();
        fframes::svgr!(<g>{rows}</g>)
    }

    /// Chat bubbles that keep coming, so the phone is clearly in use.
    pub fn chat<'a>(&'a self, t: f32, start: f32) -> Svgr<'a> {
        let step = 0.72;
        let last = ((t - start) / step).floor().max(0.) as i32 + 5;
        let up = self.spring(&self.snappy, t, start + (last - 5) as f32 * step) * ROW;
        let items: Vec<Svgr<'a>> = ((last - 9).max(0)..=last).map(|i| {
            let y = 150. - up - (last - 1 - i) as f32 * ROW;
            let mine = i % 3 != 1;
            let w = [150., 118., 172., 96., 140.][i as usize % 5];
            let x = if mine { 108. - w } else { -108. };
            let k = if i == last { self.spring(&self.snappy, t, start + (last - 5) as f32 * step) } else { 1. };
            let (paper, bar) = if mine { (WHITE, INK) } else { (INK, RED) };
            fframes::svgr!(<g transform={around(if mine { 108. } else { -108. }, y + 46., 0.6 + 0.4 * k)} opacity={k.clamp(0., 1.)}>
                <path d={rough(x, y, w, 48., 14., 1.8, boil(t, 90 + i as u32))} fill={paper} />
                <rect x={x + 18.} y={y + 14.} width={w - 36.} height="7" rx="3.5" fill={bar} />
                <rect x={x + 18.} y={y + 28.} width={(w - 36.) * 0.55} height="6" rx="3" fill={bar} opacity="0.5" />
            </g>)
        }).collect();
        fframes::svgr!(<g>{items}<path d={rough(-111., 218., 222., 38., 18., 1.6, boil(t, 5))} fill={INK} />
            <rect x="-92" y="233" width={2. + 90. * ((t - start) / step).fract()} height="8" rx="4" fill={WHITE} /></g>)
    }

    pub fn screen<'a>(&'a self, id: &'static str, skin: Skin, content: Svgr<'a>) -> Svgr<'a> {
        let (paper, lines) = if skin == Skin::Real { (RED, INK) } else { ("#1a060a", RED) };
        fframes::svgr!(<g>
            <defs><clipPath id={id}><rect x="-127" y="-271" width="254" height="542" rx="27" /></clipPath><clipPath id={format!("{id}-body")}><rect x="-127" y="-216" width="254" height="487" /></clipPath></defs>
            <g clip-path={format!("url(#{id})")}>
                <rect x="-127" y="-271" width="254" height="542" fill={paper} />
                <path d={self.hatch.as_str()} stroke={lines} stroke-width="3.4" opacity="0.16" />
                <g clip-path={format!("url(#{id}-body)")}>{content}</g>
                <rect x="-38" y="-256" width="76" height="17" rx="8.5" fill={if skin == Skin::Real { INK } else { "#4d0b18" }} />
            </g>
        </g>)
    }

    pub fn phone<'a>(&'a self, t: f32, id: &'static str, skin: Skin, content: Svgr<'a>) -> Svgr<'a> {
        let seed = boil(t, 9);
        let body = rough(-140., -284., 280., 568., 40., 3.2, seed);
        let case = if skin == Skin::Real {
            fframes::svgr!(<path d={body} fill={INK} stroke={RED} stroke-width="5" />)
        } else {
            fframes::svgr!(<path d={body} fill={INK} fill-opacity="0.85" stroke={RED} stroke-width="5" stroke-dasharray="20 13" stroke-dashoffset={-t * 40.} />)
        };
        fframes::svgr!(<g>{case}{self.screen(id, skin, content)}</g>)
    }

    pub fn monitor<'a>(&'a self, t: f32, window: Svgr<'a>, open: f32) -> Svgr<'a> {
        let bars: Vec<Svgr<'a>> = [210., 150., 240., 96., 180., 224., 130.].iter().enumerate().map(|(i, w)| {
            fframes::svgr!(<rect x="1078" y={528. + i as f32 * 30.} width={*w} height="9" rx="4.5" fill={if i % 3 == 0 { RED } else { GREY }} opacity="0.55" />)
        }).collect();
        fframes::svgr!(<g>
            <path d="M1330 860L1320 946L1240 962L1240 976L1520 976L1520 962L1440 946L1430 860Z" fill={INK} stroke={RED} stroke-width="5" />
            <path d={rough(1000., 410., 760., 460., 24., 3.4, boil(t, 21))} fill={INK} stroke={RED} stroke-width="5" />
            <rect x="1020" y="430" width="720" height="420" rx="10" fill="#22070d" />
            <path d={rough(1052., 478., 340., 292., 8., 2.4, boil(t, 22))} fill={INK} />
            {bars}
            <g transform={at(1570., 640., 0.72 * open.max(0.01))} opacity={open.clamp(0., 1.)}>
                <path d={rough(-133., -277., 266., 554., 30., 2.6, boil(t, 23))} fill={INK} />
                {window}
            </g>
        </g>)
    }
}
