// The curtain call at the foot of /games/: the cast of the games walks past at night while a train crosses the bridge
// behind them. Everyone is drawn in the page's palette; the spotlight (the pointer, or a slow wander without one) brings
// out their own colours. The pointed one stops, hops and shows its game's name; the page asks hit() what was clicked.
// Same module as the header scene: the page picks one before it starts the wasm (see wasm_main).

use crate::{mix, palette, rand_range, scale, text_width, HeaderAction, Pal, FONT, PAUSED, REDUCED};
use core::cell::RefCell;
use core::f32::consts::TAU;
use core::sync::atomic::{AtomicU32, Ordering};
use engine::{BloomSettings, Context, GameApp, RenderLayer, SkyParams, Vec2};
use wasm_bindgen::prelude::*;

const W: f32 = 500.0;
const H: f32 = 100.0;
const GROUND: f32 = 87.0;
const DECK: f32 = 50.0;
const FINE: f32 = 4.0; // the scene is drawn at four times its size, so things glide between its pixels
const PACE: f32 = 11.0; // units a second
const REACH: f32 = 62.0; // how far the spotlight colours

struct Hit {
    id: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

thread_local! {
    static POINTER: RefCell<Option<(f32, f32)>> = const { RefCell::new(None) };
    static HITS: RefCell<Vec<Hit>> = const { RefCell::new(Vec::new()) };
}

/// Pointer in scene units; anything negative means it left.
#[wasm_bindgen]
pub fn curtain_pointer(x: f32, y: f32) {
    POINTER.with(|p| *p.borrow_mut() = (x >= 0.0 && y >= 0.0).then_some((x, y)));
}

// How many games the page lists; the sky says it.
// How many games the sky text says. The portfolio sets it from its page; root has no list to count,
// so there this number is what shows: update it when a game is added to or removed from data/games.toml.
static GAMES: AtomicU32 = AtomicU32::new(22);
#[wasm_bindgen]
pub fn curtain_games(n: u32) {
    GAMES.store(n, Ordering::Relaxed);
}

/// The id of the game under a point, or an empty string.
#[wasm_bindgen]
pub fn curtain_hit(x: f32, y: f32) -> String {
    HITS.with(|h| {
        let hits = h.borrow();
        let inside = |b: &&Hit| x >= b.x - 3.0 && x <= b.x + b.w + 3.0 && y >= b.y - 4.0 && y <= b.y + b.h + 3.0;
        let far = |b: &Hit| (b.x + b.w / 2.0 - x).abs();
        hits.iter().filter(inside).min_by(|a, b| far(a).total_cmp(&far(b))).map_or(String::new(), |b| b.id.to_string())
    })
}

/// Where a game's character is now, in scene units: x, y, width, height. Empty if it isn't on stage.
#[wasm_bindgen]
pub fn curtain_box(id: &str) -> Vec<f32> {
    HITS.with(|h| h.borrow().iter().find(|b| b.id == id).map_or(Vec::new(), |b| vec![b.x, b.y, b.w, b.h]))
}

type Rgb = [f32; 3];
const fn rgb(hex: u32) -> Rgb {
    [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0]
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Walk,
    Car,
    Cube,
    Orbit,
    Snake,
    Hop,
    Metro,
    Blob,
    Dino,
}

struct Member {
    id: &'static str,
    name: &'static str,
    kind: Kind,
    rows: &'static [&'static str],
    legs: &'static [&'static str], // the second step: replaces the last rows
    ink: &'static [(char, u32)],
    room: f32, // width it takes in the line, gap included
}

const CAST: &[Member] = &[
    Member {
        id: "strike-a-note", name: "STRIKE A NOTE", kind: Kind::Walk, room: 50.0,
        rows: &[
            "...hhh....w.w",
            "..hhhhh...w.w",
            "..hhfff...w.w",
            ".hhhfkf...www",
            ".hh.fff....w.",
            ".h.bbb.....w.",
            "..bbbbb....w.",
            "..bbbbbbbfff.",
            ".Bbbbbbb...w.",
            ".Bbbbbb....w.",
            ".Bbbbbbb.....",
            "BBbbbbbb.....",
            "BBbbbbbbb....",
            "BBBbbbbbb....",
            "...l...l.....",
            "...l...ll....",
        ],
        legs: &["....l.l......", "....l.ll....."],
        ink: &[('h', 0xE9E4F2), ('f', 0xF2CDB0), ('k', 0x20202C), ('b', 0x4F74D9), ('B', 0x2C3F8C), ('w', 0xF4FBFF), ('l', 0x8C93AD)],
    },
    Member { id: "rubis", name: "RUBIS", kind: Kind::Cube, room: 44.0, rows: &[], legs: &[], ink: &[] },
    Member {
        id: "dino-blink", name: "DINO BLINK", kind: Kind::Dino, room: 42.0,
        rows: &[
            "....ggggg....",
            "..gggggggg...",
            ".gggggggwkg..",
            ".ggggggggggg.",
            "Ggggggggggggg",
            ".gggggGwwwww.",
            "GGggggggggg..",
            ".GGGggggggg..",
            "GG.GGGGGGG...",
            "...gg..gg....",
            "...g...g.....",
        ],
        legs: &["....gg.gg....", ".....g..g...."],
        ink: &[('g', 0x7EDB6E), ('G', 0x3F9150), ('w', 0xF6F8E8), ('k', 0x14301C)],
    },
    Member {
        id: "lights-out", name: "WHO PUT THE LIGHTS OUT?", kind: Kind::Walk, room: 46.0,
        rows: &[
            "....HHHH....",
            "...HHHHHH...",
            "...HHHfff...",
            "...HHfkfk...",
            "...HHffff...",
            "r..rrrrr....",
            "rrrrrrrr....",
            ".rrbbbbb....",
            "...bbbbbff..",
            "...bbbbb.o..",
            "...bbbbb.yy.",
            "...bbbbb.yy.",
            "...bbbbb....",
            "...k..kk....",
        ],
        legs: &["....kkk....."],
        ink: &[('H', 0x7A4A2E), ('f', 0xF3D2B3), ('k', 0x2C2A33), ('r', 0xD8433F), ('b', 0x4D7C95), ('o', 0x8A6A3C), ('y', 0xFFD766)],
    },
    Member {
        id: "stonk", name: "STONK CLIMB RACING", kind: Kind::Car, room: 52.0,
        rows: &[
            "......yyyyyy.......",
            ".....yy....yy......",
            ".....y..ww..y......",
            ".....y..ww...y.....",
            "yyyyyyyyyyyyyyyyy..",
            "yttttyyyyyyyyyyyyyy",
            "yyyyyyyyyyyyyyyyyyy",
            ".yyyyyyyyyyyyyyyyy.",
        ],
        legs: &[],
        ink: &[('y', 0xD6F534), ('t', 0x2BC4A0), ('w', 0xFFFFFF)],
    },
    Member {
        id: "8bitaxe", name: "8BITAXE", kind: Kind::Walk, room: 44.0,
        rows: &[
            "ss...yyyy...",
            "sss.yyyyyy..",
            "sso..ffff...",
            "..o..fkfk...",
            "...o.ffff...",
            "....ogggg...",
            "....gogggg..",
            "....ggoggff.",
            "....gggff...",
            "....ggggg...",
            "....bbbbb...",
            "....bb.bb...",
            "....k...kk..",
        ],
        legs: &[".....bbb....", ".....kkk...."],
        ink: &[('s', 0xC9D3DA), ('o', 0x9A6B3D), ('y', 0xD9B24C), ('f', 0xF0CDA6), ('k', 0x2B241F), ('g', 0xC4604E), ('b', 0x55627A)],
    },
    Member { id: "greedysnek", name: "GREEDYSNEK", kind: Kind::Snake, room: 58.0, rows: &[], legs: &[], ink: &[] },
    Member {
        id: "davefuck", name: "DAVEFUCK", kind: Kind::Walk, room: 42.0,
        rows: &[
            "...rrrrr...",
            "..rrrrrrrr.",
            "..rffff....",
            "..ffkfkf...",
            "..ffffff...",
            "....ff.....",
            "..wwwwww...",
            ".wwwwwwww..",
            ".f.wwww.f..",
            "...bbbb....",
            "...bbbb....",
            "...b..b....",
            "...k..kk...",
        ],
        legs: &["....bb.....", "....kkk...."],
        ink: &[('r', 0xE8312B), ('f', 0xF2C49C), ('k', 0x2A2020), ('w', 0xF3F1EA), ('b', 0x3B6CD4)],
    },
    Member { id: "requiem", name: "REQUIEM", kind: Kind::Orbit, room: 52.0, rows: &[], legs: &[], ink: &[] },
    Member {
        id: "chessengine", name: "CHESSENGINE", kind: Kind::Hop, room: 44.0,
        rows: &[
            "...w.w.....",
            "..wwwww....",
            ".wwwwkww...",
            ".wwwwwwwww.",
            "gwwwwwwwwww",
            "gwwwww..ww.",
            "gwwwww.....",
            ".gwwwww....",
            ".gwwwww....",
            "..gwwwww...",
            ".gwwwwwww..",
            "ggggggggggg",
            "gwwwwwwwwww",
        ],
        legs: &[],
        ink: &[('w', 0xF0EBDD), ('g', 0xA79F8D), ('k', 0x26231E)],
    },
    Member {
        id: "svg-metro", name: "SVG METRO", kind: Kind::Metro, room: 58.0,
        rows: &[
            ".wwwwwwwwwwwwwwwwwwwwww..",
            "wwwwwwwwwwwwwwwwwwwwwwww.",
            "wcccwwcccwwcccwwcccwwccc.",
            "wcccwwcccwwcccwwcccwwcccc",
            "wcccwwcccwwcccwwcccwwcccc",
            "wwwwwwwwwwwwwwwwwwwwwwwww",
            "rrrrrrrrrrrrrrrrrrrrrrrrr",
            "wwwwwwwwwwwwwwwwwwwwwwwww",
            ".kkkk..............kkkk..",
        ],
        legs: &[],
        ink: &[('w', 0xE9E6DD), ('c', 0x35586B), ('r', 0xE0393E), ('k', 0x6C6C72)],
    },
    Member {
        id: "baremetal", name: "BAREMETAL", kind: Kind::Blob, room: 42.0,
        rows: &[
            "....rrrr....",
            "..rrrrrrrr..",
            ".rrrrrrrrrr.",
            ".rrrrrwwwrr.",
            "rrrrrrwkkrrr",
            "rrrrrrwkkrrr",
            "RrrrrrrrrrrR",
            "RrrrrrrrrrrR",
            ".RrrrrrrrrR.",
            "..RRRRRRRR..",
        ],
        legs: &[],
        ink: &[('r', 0xF02A20), ('R', 0x9E1610), ('w', 0xFFE9E0), ('k', 0x2A0705)],
    },
    Member {
        id: "voxelhalla", name: "VOXELHALLA", kind: Kind::Walk, room: 48.0,
        rows: &[
            "w.......w....",
            "ww.sss.ww..s.",
            ".wsssssw...s.",
            "..sssss....s.",
            "..ffkfk....s.",
            "..ooooo....s.",
            "..ooooo....s.",
            ".tttoott..ooo",
            ".tttttttff.o.",
            ".ttttttt.....",
            "..ttttt......",
            "..tt.tt......",
            "..kk.kkk.....",
        ],
        legs: &["...ttt.......", "...kkkk......"],
        ink: &[('w', 0xF1E7CF), ('s', 0xB9CAD2), ('f', 0xEBC3A0), ('k', 0x2A2A30), ('o', 0xD98A3D), ('t', 0x5FC7A4)],
    },
];

const LANDER: &[&str] = &["....ww....", "...wccw...", "..wwccww..", ".tpppppp..", "ttppppppt.", ".tpppppp..", "...ssss...", "..l....l..", ".l......l.", "lll....lll"];
const LANDER_INK: &[(char, u32)] = &[('w', 0xF0C3A0), ('c', 0x8FD0D6), ('p', 0xD98C83), ('t', 0xA9686B), ('s', 0x9A5358), ('l', 0xB9A7BD)];

const CUBE: [u32; 9] = [0xF27E78, 0x63B8C2, 0xF7BC45, 0x9C86D2, 0xFFFFFF, 0xD86F95, 0x63B8C2, 0xF7BC45, 0xF27E78];

const SMOKE: f32 = 3.4; // seconds a puff lasts
struct Puff {
    seed: f32,
    x: f32,
    y: f32,
    age: f32,
}

pub struct Curtain {
    lag: Vec<f32>,  // how far each one has fallen behind its place while someone pointed at it
    hop: Vec<f32>,  // seconds since it was pointed at; negative when it isn't
    at: Vec<f32>,   // where its place begins in the line
    line: f32,      // length of the whole line
    stars: Vec<(f32, f32, f32)>,
    towers: Vec<(f32, f32, f32, u32)>, // skyline: x, width, height, window seed
    puffs: Vec<Puff>,
    puff_clock: f32,
    spot: f32,
    lit: f32,
    train: f32,
    line_two: bool, // which of the two trains is on the bridge
    pointed: Option<&'static str>,
    time: f32,
    age: f32, // since the strip appeared
}

fn lin(c: Rgb) -> Rgb {
    c.map(|v| v.max(0.0).powf(2.2))
}

struct Tone {
    dark: Rgb,
    mid: Rgb,
    light: Rgb,
}

impl Tone {
    fn new(p: &Pal) -> Self {
        let peak = p.accent[0].max(p.accent[1]).max(p.accent[2]).max(1e-4);
        let mid = scale(p.accent, (0.72 / peak).min(1.6));
        Tone { dark: mix(p.background, mid, 0.22), mid, light: mix(mid, [1.0, 0.97, 0.92], 0.78) }
    }
    // a colour's lightness, said in the page's palette
    fn say(&self, c: Rgb) -> Rgb {
        let l = 0.3 * c[0] + 0.55 * c[1] + 0.15 * c[2];
        if l < 0.5 { mix(self.dark, self.mid, l * 2.0) } else { mix(self.mid, self.light, l * 2.0 - 1.0) }
    }
}

// to the nearest quarter of a scene pixel
fn snap(v: f32) -> f32 {
    (v * FINE).round() / FINE
}

type Cx<'a> = Context<HeaderAction>;

fn px(ctx: &mut Cx, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
    let c = lin(c);
    ctx.draw_rect_layer(RenderLayer::World, Vec2::new(x * FINE, y * FINE), Vec2::new(w * FINE, h * FINE), [c[0], c[1], c[2], a]);
}

fn glow(ctx: &mut Cx, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
    let c = lin(c);
    ctx.draw_rect_additive(Vec2::new(x * FINE, y * FINE), Vec2::new(w * FINE, h * FINE), [c[0], c[1], c[2], a]);
}

// A level beam from x, going `dir`, widening as it goes and fading out: whole columns side by side, a bright core inside.
fn beam(ctx: &mut Cx, x: f32, y: f32, dir: f32, len: f32, spread: f32, c: Rgb, a: f32) {
    for k in 0..len.round().max(0.0) as i32 {
        let k = k as f32;
        let fade = (1.0 - k / len).powf(1.6);
        let half = 1.0 + (k * spread).floor();
        let cx = if dir < 0.0 { x - k - 1.0 } else { x + k };
        glow(ctx, cx, y - half, 1.0, half * 2.0, c, a * fade);
        let core = (half * 0.5).floor().max(1.0);
        glow(ctx, cx, y - core, 1.0, core * 2.0, c, a * fade * 0.8);
    }
}

// A round light: discs one inside the other, brightest in the middle. `flat` squashes it into a pool on the ground.
fn halo(ctx: &mut Cx, cx: f32, cy: f32, r: f32, flat: f32, c: Rgb, a: f32) {
    for ring in 1..=3 {
        let r = r * ring as f32 / 3.0;
        let rows = (r * flat).round().max(1.0) as i32;
        for y in -rows..=rows {
            let half = (r * (1.0 - (y as f32 / (rows as f32 + 0.5)).powi(2)).max(0.0).sqrt()).round();
            if half > 0.0 && cy + (y as f32) < GROUND - 0.5 {
                glow(ctx, snap(cx) - half, snap(cy) + y as f32, half * 2.0, 1.0, c, a);
            }
        }
    }
}

// Rows of letters, runs of the same letter drawn as one rectangle.
fn art(ctx: &mut Cx, rows: &[&str], legs: &[&str], step: bool, ink: &[(char, u32)], x: f32, y: f32, tone: &Tone, own: f32, a: f32) {
    let (x, y) = (snap(x), snap(y));
    let swap = rows.len() - legs.len();
    for (r, row) in rows.iter().enumerate() {
        let row = if step && r >= swap { legs[r - swap] } else { row };
        let b = row.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let mut j = i + 1;
            while j < b.len() && b[j] == b[i] {
                j += 1;
            }
            if let Some(&(_, hex)) = ink.iter().find(|(ch, _)| *ch as u8 == b[i]) {
                let c = rgb(hex);
                px(ctx, x + i as f32, y + r as f32, (j - i) as f32, 1.0, mix(tone.say(c), c, own), a);
            }
            i = j;
        }
    }
}

// The header's letters, but an N that still reads as one at this size.
fn glyph(ch: char) -> Option<[&'static str; 5]> {
    if ch == 'N' {
        return Some(["110", "101", "101", "101", "101"]);
    }
    FONT.iter().find(|(f, _)| *f == ch).map(|(_, g)| *g)
}

fn words(ctx: &mut Cx, text: &str, centre: f32, y: f32, c: Rgb, plate: Rgb) {
    let w = text_width(text, 1.0, 1.0);
    let x0 = (centre - w / 2.0).clamp(4.0, W - w - 4.0).round();
    px(ctx, x0 - 3.0, y - 3.0, w + 6.0, 11.0, plate, 0.9);
    for (i, ch) in text.chars().enumerate() {
        let Some(g) = glyph(ch) else { continue };
        for (r, row) in g.iter().enumerate() {
            for (k, bit) in row.bytes().enumerate() {
                if bit == b'1' {
                    px(ctx, x0 + i as f32 * 4.0 + k as f32, y + r as f32, 1.0, 1.0, c, 1.0);
                }
            }
        }
    }
}

impl Curtain {
    fn x_of(&self, i: usize) -> f32 {
        let base = self.at[i] + self.time * PACE - self.lag[i];
        base.rem_euclid(self.line) - 40.0
    }
    // 1 in the middle of the light, 0 at its edge
    fn own(&self, x: f32) -> f32 {
        let d = ((x - self.spot).abs() / REACH).min(1.0);
        (1.0 - d * d) * self.lit
    }
    fn train_span(&self) -> (f32, f32) {
        (self.train, 96.0)
    }
}

impl GameApp for Curtain {
    type Action = HeaderAction;

    fn internal_resolution() -> (u32, u32) {
        ((W * FINE) as u32, (H * FINE) as u32)
    }

    fn wasm_ready_event() -> Option<&'static str> {
        Some("curtain:first-frame")
    }

    fn init(ctx: &mut Context<HeaderAction>) -> Self {
        ctx.show_perf_hud = false;
        ctx.target_fps = 30; // as the header; the quarter-pixel steps keep it smooth
        ctx.bloom = BloomSettings { enabled: true, threshold: 0.8, intensity: 0.25, radius: 1.5 };
        let mut rng = ((js_sys::Math::random() * u32::MAX as f64) as u32) | 1;
        let mut at = Vec::new();
        let mut line = 0.0;
        // the first in the cast leads, so places are given out from the front of the line backwards
        for m in CAST {
            line += m.room;
        }
        let mut from = line;
        for m in CAST {
            from -= m.room;
            at.push(from);
        }
        let stars = (0..70).map(|_| (rand_range(&mut rng, 0.0, W), rand_range(&mut rng, 0.0, 62.0), rand_range(&mut rng, 0.0, 1.0))).collect();
        let mut towers = Vec::new();
        let mut x = -4.0;
        while x < W {
            let w = rand_range(&mut rng, 7.0, 17.0).round();
            // a skyline has a middle: taller towards two clusters
            let near = (-((x - 150.0) / 60.0).powi(2)).exp() + (-((x - 345.0) / 75.0).powi(2)).exp();
            let h = (rand_range(&mut rng, 8.0, 20.0) + near * rand_range(&mut rng, 6.0, 30.0)).round();
            towers.push((x.round(), w, h, rng));
            x += w + if rand_range(&mut rng, 0.0, 1.0) < 0.25 { 2.0 } else { 0.0 };
        }
        Curtain {
            lag: vec![0.0; CAST.len()],
            hop: vec![-1.0; CAST.len()],
            at,
            line,
            stars,
            towers,
            puffs: Vec::new(),
            puff_clock: 0.0,
            spot: W / 2.0,
            lit: 0.0,
            train: -140.0,
            line_two: false,
            pointed: None,
            time: rand_range(&mut rng, 0.0, 40.0),
            age: 0.0,
        }
    }

    fn update(&mut self, ctx: &mut Context<HeaderAction>) {
        if PAUSED.load(Ordering::Relaxed) {
            return;
        }
        let dt = ctx.delta_time.min(0.05);
        let still = REDUCED.load(Ordering::Relaxed);
        let pointer = POINTER.with(|p| *p.borrow());
        let id = pointer.map(|(x, y)| curtain_hit(x, y)).unwrap_or_default();
        self.pointed = CAST.iter().map(|m| m.id).chain(["lunaland", "harbour", "journey-original", "shadertrain"]).find(|i| *i == id);

        let goal = pointer.map_or(W / 2.0 + (self.time * 0.21).sin() * 120.0, |(x, _)| x);
        self.spot += (goal - self.spot) * (1.0 - (-dt * if pointer.is_some() { 9.0 } else { 1.5 }).exp());
        self.lit = (self.lit + dt * 0.9).min(1.0);
        if still {
            self.lit = 1.0;
            self.age = 60.0;
            if self.train < 0.0 {
                self.train = 210.0;
            }
            return;
        }
        self.time += dt;
        self.age += dt;
        for (i, m) in CAST.iter().enumerate() {
            if self.pointed == Some(m.id) {
                self.lag[i] += PACE * dt;
                self.hop[i] = if self.hop[i] < 0.0 { 0.0 } else { self.hop[i] + dt };
            } else {
                self.hop[i] = -1.0;
                self.lag[i] = (self.lag[i] - PACE * 0.9 * dt).max(0.0); // hurry back to its place
            }
        }

        let on_train = matches!(self.pointed, Some("journey-original" | "shadertrain"));
        self.train += dt * if on_train { 12.0 } else { 34.0 };
        if self.train > W + 170.0 {
            self.train = -150.0;
            self.line_two = !self.line_two;
        }
        self.puff_clock += dt;
        if !self.line_two && self.puff_clock > 0.07 {
            self.puff_clock = 0.0;
            let seed = (self.time * 91.7).sin() * 43758.5;
            self.puffs.push(Puff { seed: seed - seed.floor(), x: self.train + 89.5, y: DECK - 13.0, age: 0.0 });
        }
        for p in self.puffs.iter_mut() {
            p.age += dt;
            p.y -= dt * (6.5 - 2.4 * p.age).max(1.2) * (0.7 + 0.6 * p.seed);
            p.x += dt * (9.0 - 3.0 * p.age).max(2.0);
        }
        self.puffs.retain(|p| p.age < SMOKE);
    }

    fn render(&mut self, ctx: &mut Context<HeaderAction>) {
        let pal = palette();
        let tone = Tone::new(&pal);
        let still = REDUCED.load(Ordering::Relaxed);
        let mut hits = Vec::new();
        let night = mix(pal.background, tone.mid, 0.05);

        for &(x, y, p) in &self.stars {
            if (5.0..17.0).contains(&y) && (x - W / 2.0).abs() < 92.0 {
                continue; // the line is written here
            }
            let a = 0.25 + 0.45 * (0.5 + 0.5 * (self.time * (0.6 + p) + p * TAU).sin());
            px(ctx, x.round(), y.round(), 1.0, 1.0, mix(tone.mid, [1.0, 1.0, 1.0], 0.6), a);
        }

        // written in stars: each letter comes out in turn, twinkles, and brightens where the lamp's beam crosses it
        let line = format!("{} DESTINATIONS LOADED. JOURNEY ON.", GAMES.load(Ordering::Relaxed));
        let dot = 1.25; // small enough for the whole line on a phone
        let x0 = snap((W - text_width(&line, dot, 1.0)) / 2.0);
        for (i, ch) in line.chars().enumerate() {
            let Some(g) = glyph(ch) else { continue };
            let out = ((self.age - 0.8 - i as f32 * 0.07) * 1.6).clamp(0.0, 1.0);
            for (r, row) in g.iter().enumerate() {
                for (k, bit) in row.bytes().enumerate() {
                    if bit != b'1' {
                        continue;
                    }
                    let (x, y) = (x0 + (i as f32 * 4.0 + k as f32) * dot, 8.0 + r as f32 * dot);
                    let twinkle = 0.80 + 0.20 * (self.time * 1.4 + (i * 7 + r * 3 + k * 5) as f32).sin();
                    let hang = W / 2.0 + (self.spot - W / 2.0) * 0.82;
                    let near = (1.0 - ((x - hang) / 16.0).powi(2)).max(0.0) * self.lit;
                    let c = mix(mix(tone.mid, tone.light, 0.35), [1.0, 0.97, 0.9], near);
                    px(ctx, x, y, dot - 0.25, dot - 0.25, c, out * (twinkle * 0.78 + near * 0.22));
                }
            }
        }

        // the city, far off: a paler row behind, then the towers, whose windows go on and off through the night
        let back = mix(night, tone.mid, 0.045);
        for &(x, w, h, _) in &self.towers {
            px(ctx, (x * 1.07 + 23.0) % (W + 20.0) - 10.0, GROUND - 16.0 - h * 0.95, w + 5.0, h * 0.95 + 16.0, back, 1.0);
        }
        let far = mix(night, tone.mid, 0.10);
        let lamp = mix(tone.mid, rgb(0xFFD08A), 0.45);
        for &(x, w, h, seed) in &self.towers {
            let top = GROUND - 6.0 - h;
            px(ctx, x, top, w, h + 6.0, far, 1.0);
            px(ctx, x, top, w, 1.0, mix(far, tone.mid, 0.10), 1.0);
            let mut s = seed;
            let mut y = top + 3.0;
            while y < GROUND - 4.0 {
                let mut wx = x + 2.0;
                while wx < x + w - 1.0 {
                    let (r, phase) = (rand_range(&mut s, 0.0, 1.0), rand_range(&mut s, 0.0, TAU));
                    if r < 0.42 {
                        // each keeps its own slow hours; a few are a television, a few never sleep
                        let wave = (self.time * (0.10 + r * 0.7) + phase).sin();
                        let mut lit = ((wave + 0.1) * 5.0).clamp(0.0, 1.0);
                        let mut c = lamp;
                        if r < 0.02 && phase < 1.6 {
                            lit = 0.55 + 0.3 * (self.time * 7.0 + phase).sin() * (self.time * 2.9 + phase).sin();
                            c = mix(tone.light, rgb(0x9CC8FF), 0.6);
                        } else if r < 0.06 {
                            lit = 1.0;
                        }
                        if lit > 0.02 {
                            px(ctx, wx, y, 1.0, 1.0, mix(far, c, 0.62), lit);
                            if r < 0.10 {
                                glow(ctx, wx - 1.0, y - 1.0, 3.0, 3.0, c, 0.10 * lit);
                            }
                        }
                    }
                    wx += 2.0;
                }
                y += 3.0;
            }
            if h > 39.0 {
                // a mast with its warning light
                let on = ((self.time * 1.6 + x * 0.05).sin() * 3.0).clamp(0.0, 1.0);
                let mx = x + (w / 2.0).floor();
                px(ctx, mx, top - 4.0, 1.0, 4.0, far, 1.0);
                px(ctx, mx, top - 5.0, 1.0, 1.0, rgb(0xFF5A4A), 0.25 + 0.75 * on);
                halo(ctx, mx + 0.5, top - 5.0, 3.0, 1.0, rgb(0xFF5A4A), 0.07 * on);
            }
        }

        // the bridge: towers, cables, deck, piers down into the haze
        let iron = mix(night, tone.mid, 0.50);
        let bulb = mix(tone.light, rgb(0xFFDFA6), 0.4);
        let span = 84.0;
        let mut b = -24.0;
        while b < W + span {
            px(ctx, b, DECK - 20.0, 2.0, 20.0, iron, 1.0);
            px(ctx, b - 1.0, DECK - 21.0, 4.0, 1.0, mix(iron, tone.light, 0.3), 1.0);
            px(ctx, b, DECK - 20.0, 1.0, 20.0, mix(iron, tone.light, 0.22), 1.0);
            px(ctx, b, DECK - 22.0, 2.0, 1.0, bulb, 0.8);
            halo(ctx, b + 1.0, DECK - 22.0, 3.5, 1.0, bulb, 0.03);
            for k in 0..14 {
                px(ctx, b - 1.0, DECK + 3.0 + k as f32 * 2.0, 4.0, 2.0, iron, 1.0 - k as f32 / 14.0);
            }
            let mut x = 2.0;
            while x < span {
                let t = x / span * 2.0 - 1.0;
                let y = (DECK - 3.0 - 16.0 * t * t).round();
                px(ctx, b + x, y, 2.0, 1.0, iron, 0.9);
                if (x as i32) % 8 == 2 {
                    px(ctx, b + x, y, 1.0, DECK - y, iron, 0.45);
                    if (x as i32) % 24 == 18 {
                        // a few small bulbs, dim enough to leave the stage to the cast
                        px(ctx, b + x, y - 1.0, 1.0, 1.0, bulb, 0.5 + 0.12 * (self.time * 0.9 + b + x).sin());
                    }
                }
                x += 2.0;
            }
            b += span;
        }

        // the train on it: a steam engine one time (Journey), a lit night train the next (ShaderTrain)
        let (tx, tw) = self.train_span();
        let tx = snap(tx);
        let (train_id, train_name) = if self.line_two { ("shadertrain", "SHADERTRAIN") } else { ("journey-original", "JOURNEY, THE ORIGINAL") };
        if tx < W + 30.0 && tx + tw > -30.0 {
            let own = if self.pointed == Some(train_id) { 1.0 } else { 0.25 };
            let body = mix(mix(night, tone.mid, 0.55), if self.line_two { rgb(0x3B4A8C) } else { rgb(0x5A2F2A) }, own);
            let light = mix(tone.light, rgb(0xFFD27A), own);
            let cars = if self.line_two { 4 } else { 3 };
            for c in 0..cars {
                let cx = tx + c as f32 * 24.0;
                px(ctx, cx, DECK - 8.0, 22.0, 7.0, body, 1.0);
                px(ctx, cx + 22.0, DECK - 3.0, 2.0, 1.0, body, 1.0);
                for k in 0..5 {
                    px(ctx, cx + 2.0 + k as f32 * 4.0, DECK - 6.0, 2.0, 2.0, light, 1.0);
                    glow(ctx, cx + 1.0 + k as f32 * 4.0, DECK - 7.0, 4.0, 4.0, light, 0.10);
                }
            }
            if !self.line_two {
                let e = tx + 72.0;
                px(ctx, e, DECK - 10.0, 7.0, 9.0, body, 1.0);
                px(ctx, e + 7.0, DECK - 7.0, 14.0, 6.0, body, 1.0);
                px(ctx, e + 16.0, DECK - 12.0, 3.0, 5.0, body, 1.0);
                px(ctx, e + 2.0, DECK - 8.0, 3.0, 2.0, light, 1.0);
            }
            let nose = tx + if self.line_two { 94.0 } else { 93.0 };
            let white = mix(tone.light, rgb(0xFFF0CC), 0.6);
            beam(ctx, nose, DECK - 5.0, 1.0, 64.0, 0.10, white, 0.20);
            glow(ctx, nose, DECK - 1.0, 46.0, 1.0, white, 0.22);
            glow(ctx, nose, DECK - 1.0, 22.0, 1.0, white, 0.25);
            halo(ctx, nose, DECK - 5.0, 6.0, 1.0, white, 0.13);
            px(ctx, nose - 1.0, DECK - 6.0, 2.0, 2.0, white, 1.0);
            hits.push(Hit { id: train_id, x: tx, y: DECK - 11.0, w: tw, h: 11.0 });
        }
        // many soft round puffs that run into each other, thinning as they swell
        for p in &self.puffs {
            let k = p.age / SMOKE;
            let r = 1.2 + k.sqrt() * (3.5 + 2.0 * p.seed);
            let sway = (p.age * 1.7 + p.seed * TAU).sin() * k * 1.5;
            let a = 0.13 * (p.age * 6.0).min(1.0) * (1.0 - k).powf(1.3);
            let c = mix(night, tone.light, 0.55);
            for (r, a) in [(r, a), (r * 0.6, a * 0.7)] {
                let n = (r * 2.0).ceil() as i32; // rows of half a scene pixel
                for q in -n..n {
                    let y = (q as f32 + 0.5) * 0.5;
                    let half = snap((r * r - y * y).max(0.0).sqrt());
                    if half > 0.0 {
                        px(ctx, snap(p.x + sway) - half, snap(p.y) + q as f32 * 0.5, half * 2.0, 0.5, c, a);
                    }
                }
            }
        }
        px(ctx, 0.0, DECK - 1.0, W, 2.0, iron, 1.0);
        px(ctx, 0.0, DECK - 1.0, W, 1.0, mix(iron, tone.light, 0.28), 1.0);

        // Harbour's lighthouse
        let lx = 458.0;
        let own = self.own(lx + 5.0).max(if self.pointed == Some("harbour") { 1.0 } else { 0.0 });
        let stone = |c: u32, own: f32| mix(tone.say(rgb(c)), rgb(c), own);
        for k in 0..30 {
            let y = GROUND - 1.0 - k as f32;
            let w = 11.0 - (k as f32 / 6.0).floor();
            let red = (k / 6) % 2 == 1;
            px(ctx, lx + ((11.0 - w) / 2.0).floor(), y, w, 1.0, stone(if red { 0xC8483E } else { 0xE8E2D2 }, own), 1.0);
        }
        px(ctx, lx + 1.0, GROUND - 32.0, 9.0, 1.0, stone(0x6A6470, own), 1.0);
        px(ctx, lx + 3.0, GROUND - 36.0, 5.0, 4.0, stone(0xFFE08A, own), 1.0);
        px(ctx, lx + 2.0, GROUND - 37.0, 7.0, 1.0, stone(0x6A6470, own), 1.0);
        px(ctx, lx + 4.0, GROUND - 38.0, 3.0, 1.0, stone(0x6A6470, own), 1.0);
        let turn = (self.time * 0.55).sin();
        let shine = mix(tone.light, rgb(0xFFEFC4), 0.5);
        beam(ctx, (lx + 5.0).floor() + if turn < 0.0 { 0.0 } else { 1.0 }, GROUND - 34.0, turn, 170.0 * turn.abs(), 0.085, shine, 0.15);
        // swinging past the viewer it flares
        let flare = (1.0 - turn.abs()).powi(3);
        halo(ctx, lx + 5.5, GROUND - 34.0, 6.0 + 7.0 * flare, 1.0, shine, 0.09 + 0.08 * flare);
        hits.push(Hit { id: "harbour", x: lx, y: GROUND - 38.0, w: 11.0, h: 38.0 });

        // the spotlight, from above
        // a lamp hung a little behind the light it throws, so the beam leans; soft at the edges, dust drifting through it
        let hang = W / 2.0 + (self.spot - W / 2.0) * 0.82;
        let sun = mix(tone.light, rgb(0xFFF1D0), 0.5);
        for y in 3..GROUND as i32 {
            let k = (y - 3) as f32 / (GROUND - 3.0);
            let cx = hang + (self.spot - hang) * k;
            for (wide, a) in [(1.0, 0.016), (0.82, 0.020), (0.6, 0.024), (0.34, 0.020)] {
                let half = ((2.0 + 27.0 * k) * wide).round();
                glow(ctx, snap(cx) - half, y as f32, half * 2.0, 1.0, sun, a * (1.25 - 0.5 * k) * self.lit);
            }
        }
        let mut s = 91u32;
        for _ in 0..26 {
            let (a, b, c) = (rand_range(&mut s, -1.0, 1.0), rand_range(&mut s, 0.0, 1.0), rand_range(&mut s, 0.0, TAU));
            let k = (b - self.time * (0.012 + 0.02 * b)).rem_euclid(1.0);
            let cx = hang + (self.spot - hang) * k + (a + 0.12 * (self.time * 0.6 + c).sin()) * (1.0 + 22.0 * k);
            glow(ctx, snap(cx), snap(4.0 + k * (GROUND - 6.0)), 1.0, 1.0, sun, 0.38 * self.lit * (0.55 + 0.45 * (self.time * 1.1 + c).sin()) * (k * 6.0).min(1.0));
        }
        px(ctx, hang - 3.0, 0.0, 6.0, 2.0, iron, self.lit);
        px(ctx, hang - 2.0, 2.0, 4.0, 1.0, sun, self.lit);
        halo(ctx, hang, 3.0, 5.0, 1.0, sun, 0.12 * self.lit);

        // the ground
        px(ctx, 0.0, GROUND, W, H - GROUND, mix(night, tone.mid, 0.07), 1.0);
        px(ctx, 0.0, GROUND, W, 1.0, mix(night, tone.mid, 0.55), 1.0);
        let mut s = 7u32;
        for _ in 0..90 {
            let x = rand_range(&mut s, 0.0, W).round();
            let y = rand_range(&mut s, GROUND + 3.0, H - 1.0).round();
            // the ones under the beam catch it, the nearer the surface the more
            let d = ((x - self.spot) / 30.0).abs().min(1.0);
            let lit = (1.0 - d * d) * (1.0 - (y - GROUND) / (H - GROUND)) * self.lit;
            px(ctx, x, y, rand_range(&mut s, 1.0, 5.0).round(), 1.0, mix(mix(night, tone.mid, 0.2), sun, lit * 0.6), 1.0);
        }
        // the light lands on the ground's edge, not in it
        for k in -30..30 {
            let d = (k as f32 + 0.5) / 30.0;
            let a = (1.0 - d * d).powf(1.5) * self.lit;
            glow(ctx, snap(self.spot) + k as f32, GROUND, 1.0, 1.0, sun, 0.55 * a);
            glow(ctx, snap(self.spot) + k as f32, GROUND + 1.0, 1.0, 1.0, sun, 0.10 * a);
        }

        // Lunaland's lander, slowly, under the stars
        let ax = snap((self.time * 6.0 + 180.0).rem_euclid(W + 60.0) - 30.0);
        let fall = (self.time * 0.8).sin();
        let ay = snap(25.0 + fall * 4.0);
        let own = self.own(ax + 5.0).max(if self.pointed == Some("lunaland") { 1.0 } else { 0.0 });
        if (self.time * 0.8).cos() < 0.1 && !still {
            let len = 3.0 + (self.time * 22.0).sin().abs() * 3.0;
            px(ctx, ax + 4.0, ay + 7.0, 2.0, len.round(), mix(tone.light, rgb(0xFFB45E), own), 1.0);
            halo(ctx, ax + 5.0, ay + 9.0, 5.0, 1.0, mix(tone.mid, rgb(0xFFB45E), own), 0.10);
        }
        art(ctx, LANDER, &[], false, LANDER_INK, ax, ay, &tone, own, 1.0);
        hits.push(Hit { id: "lunaland", x: ax, y: ay, w: 10.0, h: 10.0 });

        // the cast
        for (i, m) in CAST.iter().enumerate() {
            let x = self.x_of(i);
            if x > W + 10.0 {
                continue;
            }
            let t = self.time + i as f32 * 0.37;
            let held = self.hop[i] >= 0.0;
            let leap = if held { snap((self.hop[i] * 5.2).sin().abs() * 6.0 * (1.0 - self.hop[i] / 1.4).max(0.0)) } else { 0.0 };
            let step = !held && !still && (t * 4.5) as i32 % 2 == 0;
            let bob = if step { 1.0 } else { 0.0 };
            let wide = m.rows.first().map_or(16.0, |r| r.len() as f32);
            let tall = m.rows.len() as f32;
            let own = self.own(x + wide / 2.0).max(if held { 1.0 } else { 0.0 });
            let ink = |c: u32| mix(tone.say(rgb(c)), rgb(c), own);
            let (mut top, mut w, mut h) = (GROUND - tall - leap, wide, tall);
            match m.kind {
                Kind::Walk => {
                    art(ctx, m.rows, m.legs, step, m.ink, x, top, &tone, own, 1.0);
                    if m.id == "lights-out" {
                        let f = 0.12 + 0.03 * (t * 9.0).sin();
                        halo(ctx, x + 10.0, top + 11.0, 10.0, 1.0, mix(tone.mid, rgb(0xFFC04A), own), f);
                    } else if m.id == "strike-a-note" && held {
                        // the fork rings
                        for r in 0..3 {
                            let k = (self.hop[i] * 0.9 + r as f32 / 3.0).fract();
                            let d = 3.0 + k * 12.0;
                            for q in 0..16 {
                                let an = q as f32 / 16.0 * TAU;
                                px(ctx, snap(x + 11.0 + an.cos() * d), snap(top + 2.0 + an.sin() * d), 1.0, 1.0, ink(0xFFE9B8), 1.0 - k);
                            }
                        }
                    }
                }
                Kind::Dino => {
                    // it blinks: gone for a moment, a little further on when it is back
                    let k = if held { (self.hop[i] * 1.6).fract() } else { (t * 0.23).fract() * 4.0 };
                    let away = k < 0.3 && !still;
                    let a = if away { if ((t * 24.0) as i32) % 2 == 0 { 0.5 } else { 0.08 } } else { 1.0 };
                    art(ctx, m.rows, m.legs, step, m.ink, x, GROUND - tall, &tone, own, a);
                    top = GROUND - tall;
                }
                Kind::Car => {
                    top = GROUND - tall - 4.0 - leap - bob;
                    let turn = ((t * 7.0) as i32) % 2 == 0 && !held;
                    for wx in [1.0, 12.0] {
                        let wheel: &[&str] = if turn { &[".www.", "w.w.w", "wwwww", "w.w.w", ".www."] } else { &[".www.", "ww.ww", "w.w.w", "ww.ww", ".www."] };
                        art(ctx, wheel, &[], false, &[('w', 0xDADDE0)], x + wx, GROUND - 5.0 - leap, &tone, own, 1.0);
                    }
                    art(ctx, m.rows, &[], false, m.ink, x, top - 1.0, &tone, own, 1.0);
                    h = tall + 5.0;
                }
                Kind::Metro => {
                    art(ctx, m.rows, &[], false, m.ink, x, top, &tone, own, 1.0);
                    // passengers wait on the roof: a square, a triangle, a circle
                    let shapes: [&[&str]; 3] = [&["wwww", "wwww", "wwww", "wwww"], &["..w..", ".www.", ".www.", "wwwww"], &[".ww.", "wwww", "wwww", ".ww."]];
                    for (n, s) in shapes.iter().enumerate() {
                        let up = if still { 0.0 } else { (t * 3.0 + n as f32).sin().max(0.0) * if held { 5.0 } else { 1.5 } };
                        art(ctx, s, &[], false, &[('w', 0xF4F1E8)], x + 3.0 + n as f32 * 7.0, top - 5.0 - up, &tone, own, 1.0);
                    }
                    top -= 6.0;
                    h += 6.0;
                }
                Kind::Hop => {
                    let k = (t * 1.3).fract();
                    let jump = if held { leap } else if still { 0.0 } else { ((k * 2.0).min(1.0) * TAU / 2.0).sin() * 6.0 };
                    top = GROUND - tall - jump;
                    art(ctx, m.rows, &[], false, m.ink, x, top, &tone, own, 1.0);
                }
                Kind::Blob => {
                    let bounce = if still { 0.0 } else { (t * 4.0).sin().abs() * 4.0 };
                    top = GROUND - tall - bounce - leap;
                    art(ctx, m.rows, &[], false, m.ink, x, top, &tone, own, 1.0);
                    px(ctx, snap(x) + 2.0, GROUND, wide - 4.0, 1.0, night, 0.6);
                }
                Kind::Cube => {
                    // a face of the cube; it turns a quarter every time it lands
                    let beat = if held { self.hop[i] * 3.0 } else { t * 1.1 };
                    let k = beat.fract();
                    let up = if still { 0.0 } else { ((k * 1.6).min(1.0) * TAU / 2.0).sin() * 5.0 };
                    let q = beat as usize % 4;
                    w = 16.0;
                    h = 16.0;
                    top = GROUND - 16.0 - snap(up);
                    let x = snap(x);
                    px(ctx, x, top, 16.0, 16.0, ink(0x3A3560), 1.0);
                    for r in 0..3usize {
                        for c in 0..3usize {
                            let (a, b) = match q { 0 => (r, c), 1 => (2 - c, r), 2 => (2 - r, 2 - c), _ => (c, 2 - r) };
                            px(ctx, x + 1.0 + c as f32 * 5.0, top + 1.0 + r as f32 * 5.0, 4.0, 4.0, ink(CUBE[a * 3 + b]), 1.0);
                        }
                    }
                }
                Kind::Orbit => {
                    let cy = GROUND - 17.0 + snap((t * 1.7).sin()) - leap;
                    let cx = snap(x) + 12.0;
                    px(ctx, cx - 5.0, cy - 5.0, 10.0, 10.0, ink(0x8D8D92), 0.45);
                    px(ctx, cx - 3.0, cy - 3.0, 6.0, 6.0, ink(0xFFFFFF), 1.0);
                    for q in 0..6 {
                        let an = q as f32 / 6.0 * TAU + t * if held { 5.0 } else { 1.6 };
                        let d = 11.0;
                        px(ctx, snap(cx + an.cos() * d - 1.0), snap(cy + an.sin() * d - 1.0), 2.0, 2.0, ink(0x5FE0A8), 1.0);
                    }
                    w = 24.0;
                    h = 24.0;
                    top = cy - 12.0;
                }
                Kind::Snake => {
                    let speed = if held { 11.0 } else { 5.0 };
                    for n in 0..11 {
                        let y = GROUND - 4.0 - ((t * speed - n as f32 * 0.7).sin() + 1.0) * 2.5 - leap * (n as f32 / 10.0);
                        let c = if n % 2 == 0 { 0x6FA348 } else { 0x4C7D35 };
                        px(ctx, snap(x + n as f32 * 3.0), snap(y), 4.0, 4.0, ink(c), 1.0);
                        if n == 10 {
                            let (hx, hy) = (snap(x + 32.0), snap(y) - 1.0);
                            px(ctx, hx, hy, 6.0, 5.0, ink(0x7FBA52), 1.0);
                            px(ctx, hx + 3.0, hy + 1.0, 1.0, 2.0, ink(0x14200E), 1.0);
                            if (t * 2.0) as i32 % 3 == 0 {
                                px(ctx, hx + 6.0, hy + 3.0, 3.0, 1.0, ink(0xE8473F), 1.0);
                            }
                        }
                    }
                    w = 40.0;
                    h = 12.0;
                    top = GROUND - 12.0;
                }
            }
            hits.push(Hit { id: m.id, x, y: top, w, h });
        }

        // the pointed one's name
        if let Some(id) = self.pointed {
            let name = CAST.iter().find(|m| m.id == id).map(|m| m.name).unwrap_or(match id {
                "lunaland" => "LUNALAND",
                "harbour" => "HARBOUR",
                _ => train_name,
            });
            if let Some(b) = hits.iter().find(|b| b.id == id) {
                let y = if b.y < 34.0 { b.y + b.h + 9.0 } else { (b.y - 14.0).min(GROUND - 32.0) };
                words(ctx, name, b.x + b.w / 2.0, y.round(), tone.light, night);
            }
        }
        HITS.with(|h| *h.borrow_mut() = hits);
    }

    fn scene(&mut self, _ctx: &mut Context<Self::Action>, sp: &mut engine::SceneParams) {
        let pal = palette();
        let tone = Tone::new(&pal);
        let night = mix(pal.background, tone.mid, 0.05);
        sp.background_color = lin(night);
        sp.sky = SkyParams {
            enabled: true,
            horizon_glow: 0.8,
            top_color: lin(mix(pal.background, tone.mid, 0.02)),
            horizon_color: lin(mix(night, tone.mid, 0.40)),
            bottom_color: lin(night),
            horizon_y: 0.78,
            horizon_width: 0.5,
        };
        sp.fog_density = 0.0;
        sp.fog_opacity = 0.0;
    }
}
