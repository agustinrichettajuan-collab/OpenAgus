//! The picture every house of the neighbourhood look shares: one sheet with fronts, shops
//! with their roller shutters, upper floors, blind party walls and roofs, each in a cell of
//! its own, and its night sister with what is lit. Drawn here from nothing, so it can go
//! with any map.

use image::{Rgba, RgbaImage};

/// The sheet's side in texels, and a cell's (a wide one takes two).
pub const SHEET: u32 = 2048;
pub const CELL: u32 = 256;
/// What a cell shows: metres across (a wide one twice that) and up.
pub const ACROSS: f64 = 4.0;
pub const UP: f64 = 3.2;
/// The part of a front left plain under its top, for the parapet over it (metres up).
pub const PLAIN: (f64, f64) = (2.78, 3.14);

type Rgb = [u8; 3];

/// How many colours fronts come in (each with its wide and narrow front and upper floor).
pub const COLOURS: usize = 8;
pub const WIDE_SHOPS: usize = 4;
pub const NARROW_SHOPS: usize = 8;

/// Where a picture is on the sheet: column and row of its cell, whether it is wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell(pub u32, pub u32, pub bool);

impl Cell {
    pub const SHEET_IRON: Cell = Cell(4, 6, false);
    pub const HOLLOW_BRICK: Cell = Cell(5, 6, false);
    pub const GREY_RENDER: Cell = Cell(6, 6, false);
    pub const WHITE_RENDER: Cell = Cell(7, 6, false);
    pub const MEMBRANE: Cell = Cell(0, 7, false);
    pub const TERRACE: Cell = Cell(1, 7, false);
    pub const SCREED: Cell = Cell(2, 7, false);
    pub const BACK: Cell = Cell(3, 7, false);
    pub const ENTRANCE: Cell = Cell(4, 7, false);
    pub const BALCONY: Cell = Cell(5, 7, false);
    pub const TANK: Cell = Cell(6, 7, false);
    pub const ZINC: Cell = Cell(7, 7, false);

    pub fn front(colour: usize, wide: bool) -> Cell {
        let i = (colour % COLOURS) as u32;
        if wide { Cell(i % 4 * 2, i / 4, true) } else { Cell(i, 2, false) }
    }

    pub fn upper(colour: usize) -> Cell {
        Cell((colour % COLOURS) as u32, 3, false)
    }

    pub fn shop(n: usize, wide: bool) -> Cell {
        if wide { Cell((n % WIDE_SHOPS) as u32 * 2, 4, true) } else { Cell((n % NARROW_SHOPS) as u32, 5, false) }
    }

    pub fn shed(n: usize) -> Cell {
        Cell((n % 2) as u32 * 2, 6, true)
    }

    /// Its corner and size on the sheet (0..1), a little inside its edges so that a
    /// neighbour's colours do not show along them from afar.
    pub fn uv(self) -> ([f32; 2], [f32; 2]) {
        const IN: f32 = 3.0;
        let s = SHEET as f32;
        let w = if self.2 { 2 * CELL } else { CELL } as f32;
        ([((self.0 * CELL) as f32 + IN) / s, ((self.1 * CELL) as f32 + IN) / s], [(w - 2.0 * IN) / s, (CELL as f32 - 2.0 * IN) / s])
    }
}

const WALLS: [Rgb; COLOURS] = [[233, 226, 208], [222, 196, 152], [198, 206, 200], [214, 164, 134], [240, 238, 230], [176, 98, 72], [204, 186, 164], [186, 200, 214]];
/// What the lower half metre is faced with.
const PLINTHS: [Rgb; COLOURS] = [[128, 118, 104], [132, 74, 56], [96, 100, 100], [120, 66, 50], [92, 92, 96], [70, 60, 56], [110, 92, 74], [84, 96, 112]];
const TRADES: [&str; NARROW_SHOPS] = ["KIOSCO", "ALMACEN", "VERDULERIA", "PANADERIA", "FERRETERIA", "CARNICERIA", "GOMERIA", "FARMACIA"];
const SIGNS: [(Rgb, Rgb); NARROW_SHOPS] = [([200, 40, 36], [255, 240, 120]), ([32, 70, 140], [250, 250, 250]), ([44, 122, 56], [255, 244, 170]), ([236, 196, 60], [110, 50, 20]), ([240, 120, 30], [30, 30, 30]), ([160, 24, 30], [250, 250, 250]), ([30, 30, 32], [250, 206, 40]), ([240, 246, 244], [20, 130, 70])];

/// A letter in five by seven dots, a row a number.
fn letter(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        _ => [0; 7],
    }
}

fn shade(c: Rgb, by: f64) -> Rgb {
    c.map(|v| (v as f64 * by).round().clamp(0.0, 255.0) as u8)
}

/// The two sheets while they are drawn, one cell at a time, in metres from its lower left.
struct Sheet {
    day: RgbaImage,
    night: RgbaImage,
    at: (u32, u32),
    /// Texels a metre across and up.
    scale: (f64, f64),
    size: (u32, u32),
}

impl Sheet {
    fn cell(&mut self, c: Cell) {
        let w = if c.2 { 2 * CELL } else { CELL };
        self.at = (c.0 * CELL, c.1 * CELL);
        self.size = (w, CELL);
        self.scale = (CELL as f64 / ACROSS, CELL as f64 / UP);
    }

    fn px(&self, x: f64, z: f64) -> (u32, u32) {
        let u = (x * self.scale.0).round().clamp(0.0, self.size.0 as f64) as u32;
        let v = (CELL as f64 - z * self.scale.1).round().clamp(0.0, self.size.1 as f64) as u32;
        (self.at.0 + u, self.at.1 + v)
    }

    fn fill(img: &mut RgbaImage, a: (u32, u32), b: (u32, u32), c: Rgb) {
        for y in a.1..b.1 {
            for x in a.0..b.0 {
                img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
            }
        }
    }

    /// A rectangle from (x, z), `w` wide and `h` up.
    fn rect(&mut self, x: f64, z: f64, w: f64, h: f64, c: Rgb) {
        let (a, b) = (self.px(x, z + h), self.px(x + w, z));
        Self::fill(&mut self.day, a, (b.0.max(a.0 + 1).min(self.at.0 + self.size.0), b.1.max(a.1 + 1).min(self.at.1 + self.size.1)), c);
    }

    fn lit(&mut self, x: f64, z: f64, w: f64, h: f64, c: Rgb) {
        let (a, b) = (self.px(x, z + h), self.px(x + w, z));
        Self::fill(&mut self.night, a, b, c);
    }

    fn ground(&mut self, c: Rgb) {
        self.rect(0.0, 0.0, self.size.0 as f64 / self.scale.0, UP, c);
    }

    /// Courses of bricks `h` high and `l` long over a rectangle.
    fn bricks(&mut self, x: f64, z: f64, w: f64, h: f64, brick: (f64, f64), c: Rgb, joint: Rgb) {
        self.rect(x, z, w, h, joint);
        let (l, t) = brick;
        for r in 0..(h / t).ceil() as usize {
            let z0 = z + r as f64 * t;
            let from = if r % 2 == 0 { 0.0 } else { -l * 0.5 };
            let mut b = 0;
            while from + b as f64 * l < w {
                let x0 = (from + b as f64 * l).max(0.0);
                let x1 = (from + (b + 1) as f64 * l - 0.022).min(w);
                let tone = 0.9 + 0.2 * noise(r as u32 * 31 + 7, b as u32 * 17 + 3);
                if x1 > x0 {
                    self.rect(x + x0, z0, x1 - x0, (t - 0.018).min(z + h - z0).max(0.0), shade(c, tone));
                }
                b += 1;
            }
        }
    }

    /// A window with its frame, its slatted blind let down by `down` (0..1), bars over it.
    fn window(&mut self, x: f64, z: f64, w: f64, h: f64, down: f64, bars: bool, lit: bool) {
        self.rect(x - 0.07, z - 0.08, w + 0.14, 0.08, [196, 192, 184]);
        self.rect(x - 0.04, z, w + 0.08, h + 0.04, [236, 234, 228]);
        self.rect(x, z, w, h, [46, 58, 68]);
        self.rect(x + w * 0.5 - 0.03, z, 0.06, h, [226, 224, 218]);
        self.rect(x + 0.06, z + h * 0.45, w * 0.3, h * 0.4, [84, 102, 116]);
        let open = h * (1.0 - down);
        if lit && open > 0.1 {
            self.lit(x, z, w * 0.5 - 0.03, open, [214, 168, 92]);
            self.lit(x + w * 0.5 + 0.03, z, w * 0.5 - 0.03, open, [200, 152, 80]);
        }
        let mut s = 0.0;
        while s < h * down {
            self.rect(x, z + h - s - 0.05, w, 0.036, [214, 206, 188]);
            self.rect(x, z + h - s - 0.05, w, 0.014, [170, 162, 144]);
            s += 0.05;
        }
        if bars {
            for i in 0..=(w / 0.13) as usize {
                self.rect(x + i as f64 * 0.13, z - 0.02, 0.018, h + 0.04, [36, 36, 38]);
            }
            for k in [0.12, 0.88] {
                self.rect(x - 0.02, z + h * k, w + 0.04, 0.025, [36, 36, 38]);
            }
        }
    }

    fn door(&mut self, x: f64, w: f64, h: f64, c: Rgb) {
        self.rect(x - 0.06, 0.0, w + 0.12, h + 0.06, [222, 218, 208]);
        self.rect(x, 0.0, w, h, c);
        for k in 0..3 {
            self.rect(x + 0.1, 0.18 + k as f64 * h * 0.31, w - 0.2, h * 0.23, shade(c, 0.82));
        }
        self.rect(x + w - 0.12, h * 0.47, 0.05, 0.12, [210, 196, 140]);
        self.rect(x - 0.1, 0.0, w + 0.2, 0.07, [170, 164, 154]);
        // (the lamp by the door)
        self.rect(x + w + 0.16, 2.02, 0.12, 0.18, [240, 236, 220]);
        self.lit(x + w + 0.08, 1.9, 0.28, 0.4, [180, 150, 96]);
    }

    /// A gate of a garage: boards or bars, as portones are.
    fn gate(&mut self, x: f64, w: f64, h: f64, c: Rgb, bars: bool) {
        self.rect(x - 0.06, 0.0, w + 0.12, h + 0.08, shade(c, 0.6));
        self.rect(x, 0.02, w, h, if bars { [58, 56, 54] } else { c });
        let step = if bars { 0.11 } else { 0.2 };
        for i in 0..(w / step) as usize {
            self.rect(x + i as f64 * step, 0.02, if bars { 0.045 } else { 0.02 }, h, if bars { c } else { shade(c, 0.72) });
        }
        self.rect(x + w * 0.5 - 0.03, 0.02, 0.06, h, shade(c, 0.55));
        self.rect(x, h * 0.42, w, 0.05, shade(c, 0.7));
    }

    fn shutter(&mut self, x: f64, w: f64, h: f64, c: Rgb) {
        self.rect(x - 0.07, 0.0, w + 0.14, h + 0.22, shade(c, 0.62));
        self.rect(x - 0.05, h, w + 0.1, 0.2, shade(c, 0.86));
        let mut z = 0.0;
        while z < h {
            self.rect(x, z, w, 0.055, c);
            self.rect(x, z, w, 0.022, shade(c, 0.68));
            z += 0.08;
        }
        self.rect(x + w * 0.5 - 0.1, 0.08, 0.2, 0.06, shade(c, 0.4));
    }

    fn shop_window(&mut self, x: f64, w: f64, h: f64) {
        self.rect(x - 0.05, 0.35, w + 0.1, h - 0.3, [60, 62, 66]);
        self.rect(x, 0.42, w, h - 0.44, [58, 74, 84]);
        self.lit(x, 0.42, w, h - 0.44, [206, 200, 176]);
        // (what is on the shelves)
        let c: [Rgb; 6] = [[190, 60, 50], [230, 190, 70], [70, 130, 80], [220, 220, 210], [60, 90, 160], [210, 120, 50]];
        for r in 0..3 {
            for i in 0..(w / 0.17) as usize {
                let k = noise(i as u32 * 13 + r * 7, r + 40);
                self.rect(x + 0.04 + i as f64 * 0.17, 0.5 + r as f64 * 0.5, 0.12, 0.14 + 0.18 * k, shade(c[(k * 97.0) as usize % 6], 0.8));
            }
            self.rect(x, 0.47 + r as f64 * 0.5, w, 0.03, [150, 150, 146]);
        }
        self.rect(x + w * 0.12, 1.1, 0.1, h - 1.3, [120, 140, 150]);
    }

    fn sign(&mut self, x: f64, w: f64, text: &str, (back, ink): (Rgb, Rgb)) {
        let (z, h) = (2.44, 0.62);
        self.rect(x, z, w, h, shade(back, 0.7));
        self.rect(x + 0.03, z + 0.03, w - 0.06, h - 0.06, back);
        self.lit(x + 0.03, z + 0.03, w - 0.06, h - 0.06, shade(back, 0.7));
        let n = text.chars().count() as f64;
        let dot = ((w - 0.3) / (n * 6.0 - 1.0)).min(0.06);
        let x0 = x + (w - dot * (n * 6.0 - 1.0)) * 0.5;
        let z0 = z + (h - dot * 7.0) * 0.5;
        for (i, c) in text.chars().enumerate() {
            for (r, bits) in letter(c).iter().enumerate() {
                for k in 0..5 {
                    if bits >> (4 - k) & 1 == 1 {
                        let (px, pz) = (x0 + (i * 6 + k) as f64 * dot, z0 + (6 - r) as f64 * dot);
                        self.rect(px, pz, dot, dot, ink);
                        self.lit(px, pz, dot, dot, ink);
                    }
                }
            }
        }
    }

    /// Weather over the cell drawn last: grain, and grime running up from the ground.
    fn weather(&mut self, grain: f64, grime: f64) {
        for y in 0..self.size.1 {
            let low = (y as f64 / CELL as f64 - 0.72).max(0.0) / 0.28;
            for x in 0..self.size.0 {
                let (px, py) = (self.at.0 + x, self.at.1 + y);
                let soft = noise(px / 23, py / 31) * 0.5 + noise(px / 9 + 500, py / 40) * 0.5;
                let k = 1.0 + grain * (noise(px, py) - 0.5) - grain * 0.8 * soft - grime * low * (0.5 + 0.5 * soft);
                let p = self.day.get_pixel_mut(px, py);
                for c in 0..3 {
                    p.0[c] = (p.0[c] as f64 * k).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// A number 0..1 for a place, always the same.
fn noise(x: u32, y: u32) -> f64 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h as f64 / u32::MAX as f64
}

fn wall(s: &mut Sheet, i: usize, w: f64) {
    s.ground(WALLS[i]);
    // (number 5 is all in facing brick)
    if i == 5 {
        s.bricks(0.0, 0.0, w, UP, (0.25, 0.075), WALLS[i], [176, 158, 140]);
    }
    match i {
        0 | 6 => s.bricks(0.0, 0.0, w, 0.75, (0.42, 0.16), PLINTHS[i], shade(PLINTHS[i], 0.7)),
        _ => s.rect(0.0, 0.0, w, 0.6, PLINTHS[i]),
    }
    s.rect(0.0, if i == 0 || i == 6 { 0.75 } else { 0.6 }, w, 0.03, shade(WALLS[i], 0.72));
}

/// The garage gate painted in the cell a place on the sheet (0..1) lies in: the cell, the
/// gate's left edge and width and the cell's own width (m). None: a cell with no gate.
pub fn gate_of(uv: glam::Vec2) -> Option<(Cell, f64, f64, f64)> {
    let inside = |c: Cell| { let (o, s) = c.uv(); uv.x >= o[0] && uv.y >= o[1] && uv.x <= o[0] + s[0] && uv.y <= o[1] + s[1] };
    if let Some(i) = (0..COLOURS).find(|i| inside(Cell::front(*i, true))) {
        let (x, w) = match i % 4 {
            0 => (4.9, 2.5),
            1 => (0.5, 2.6),
            2 => return None,
            _ => (5.2, 2.4),
        };
        return Some((Cell::front(i, true), x, w, 8.0));
    }
    (0..2).find(|n| inside(Cell::shed(*n))).map(|n| if n == 0 { (Cell::shed(0), 1.9, 4.2, 8.0) } else { (Cell::shed(1), 2.0, 4.0, 8.0) })
}

const DOORS: [Rgb; COLOURS] = [[108, 66, 40], [86, 48, 34], [52, 54, 58], [240, 238, 232], [116, 74, 44], [60, 44, 36], [40, 78, 58], [92, 56, 36]];
const GATES: [Rgb; COLOURS] = [[94, 58, 38], [232, 230, 222], [70, 74, 78], [92, 56, 40], [36, 38, 42], [240, 238, 230], [44, 84, 62], [58, 74, 96]];

/// The sheets: by day, by night.
pub fn sheets() -> (RgbaImage, RgbaImage) {
    let mut s = Sheet { day: RgbaImage::from_pixel(SHEET, SHEET, Rgba([128, 126, 120, 255])), night: RgbaImage::from_pixel(SHEET, SHEET, Rgba([0, 0, 0, 255])), at: (0, 0), scale: (1.0, 1.0), size: (CELL, CELL) };
    for i in 0..COLOURS {
        let lit = i % 3 != 1;
        s.cell(Cell::front(i, true));
        wall(&mut s, i, 8.0);
        match i % 4 {
            0 => {
                s.window(0.7, 0.95, 1.5, 1.25, 0.35, true, lit);
                s.door(3.1, 0.9, 2.1, DOORS[i]);
                s.gate(4.9, 2.5, 2.2, GATES[i], false);
            }
            1 => {
                s.gate(0.5, 2.6, 2.25, GATES[i], true);
                s.door(3.9, 0.9, 2.1, DOORS[i]);
                s.window(5.6, 0.9, 1.7, 1.3, 0.7, true, lit);
            }
            2 => {
                s.window(0.6, 0.9, 1.2, 1.3, 1.0, true, false);
                s.window(2.5, 0.9, 1.2, 1.3, 0.2, true, lit);
                s.door(4.5, 1.0, 2.15, DOORS[i]);
                s.window(6.3, 0.9, 1.2, 1.3, 0.5, true, lit);
            }
            _ => {
                s.door(0.7, 0.9, 2.1, DOORS[i]);
                s.window(2.4, 0.85, 1.9, 1.35, 0.45, true, lit);
                s.gate(5.2, 2.4, 2.2, GATES[i], true);
            }
        }
        // (a gas meter's little door, as every front has one)
        s.rect([2.62, 3.36, 3.95, 4.6][i % 4], 0.35, 0.3, 0.4, [206, 204, 198]);
        s.rect(0.0, 3.14, 8.0, 0.06, shade(WALLS[i], 0.8));
        s.weather(0.09, 0.22);
        s.cell(Cell::front(i, false));
        wall(&mut s, i, 4.0);
        if i % 2 == 0 {
            s.door(0.45, 0.85, 2.1, DOORS[i]);
            s.window(1.95, 0.9, 1.45, 1.3, 0.4, true, lit);
        } else {
            s.window(0.4, 0.9, 1.35, 1.3, 0.55, true, lit);
            s.door(2.45, 0.9, 2.1, DOORS[i]);
        }
        s.rect(0.0, 3.14, 4.0, 0.06, shade(WALLS[i], 0.8));
        s.weather(0.09, 0.22);
        s.cell(Cell::upper(i));
        s.ground(WALLS[i]);
        if i == 5 {
            s.bricks(0.0, 0.0, 4.0, UP, (0.25, 0.075), WALLS[i], [176, 158, 140]);
        }
        s.rect(0.0, 0.0, 4.0, 0.12, shade(WALLS[i], 0.82));
        s.window(1.2, 0.95, 1.6, 1.3, [0.3, 1.0, 0.5, 0.2, 0.8, 0.4, 0.6, 0.35][i], false, lit);
        s.weather(0.08, 0.06);
    }
    let shutters: [Rgb; 4] = [[176, 180, 182], [70, 96, 134], [150, 60, 50], [96, 124, 104]];
    for n in 0..NARROW_SHOPS {
        s.cell(Cell::shop(n, false));
        s.ground(shade(WALLS[(n * 3 + 2) % COLOURS], 0.95));
        if n % 3 == 2 {
            s.shop_window(1.25, 2.4, 2.25);
            s.door(0.25, 0.8, 2.1, [70, 72, 76]);
        } else {
            s.shutter(0.45, 3.1, 2.2, shutters[n % 4]);
        }
        s.sign(0.15, 3.7, TRADES[n], SIGNS[n]);
        s.weather(0.09, 0.25);
    }
    for n in 0..WIDE_SHOPS {
        s.cell(Cell::shop(n, true));
        s.ground(shade(WALLS[(n * 2 + 4) % COLOURS], 0.94));
        let (a, b) = (n * 2, n * 2 + 1);
        s.shop_window(1.3, 2.35, 2.25);
        s.door(0.3, 0.8, 2.1, [66, 68, 72]);
        s.shutter(4.4, 3.2, 2.2, shutters[(n + 1) % 4]);
        s.sign(0.15, 3.7, TRADES[a], SIGNS[a]);
        s.sign(4.15, 3.7, TRADES[b], SIGNS[b]);
        s.weather(0.09, 0.25);
    }
    // sheds: brick between posts, and sheet iron, each with its big gate
    s.cell(Cell::shed(0));
    s.bricks(0.0, 0.0, 8.0, UP, (0.3, 0.09), [170, 104, 78], [150, 138, 126]);
    for x in [0.0, 7.7] {
        s.rect(x, 0.0, 0.3, UP, [150, 146, 140]);
    }
    s.gate(1.9, 4.2, 2.75, [92, 108, 120], false);
    s.weather(0.12, 0.25);
    s.cell(Cell::shed(1));
    s.ground([146, 152, 156]);
    for i in 0..80 {
        s.rect(i as f64 * 0.1, 0.0, 0.045, UP, [118, 124, 130]);
    }
    s.gate(2.0, 4.0, 2.7, [140, 70, 50], false);
    s.weather(0.14, 0.3);
    s.cell(Cell::SHEET_IRON);
    s.ground([150, 154, 156]);
    for i in 0..40 {
        s.rect(i as f64 * 0.1, 0.0, 0.045, UP, [122, 126, 130]);
    }
    s.weather(0.16, 0.25);
    s.cell(Cell::HOLLOW_BRICK);
    s.bricks(0.0, 0.0, 4.0, UP, (0.33, 0.18), [188, 108, 74], [156, 150, 142]);
    s.weather(0.12, 0.2);
    for (c, tone) in [(Cell::GREY_RENDER, [158, 154, 146]), (Cell::WHITE_RENDER, [214, 210, 200])] {
        s.cell(c);
        s.ground(tone);
        s.weather(0.17, 0.25);
    }
    // roofs: the silver membrane with its seams, red terrace tiles, bare screed, zinc
    s.cell(Cell::MEMBRANE);
    s.ground([176, 180, 182]);
    for i in 0..8 {
        s.rect(i as f64 * 0.5, 0.0, 0.02, UP, [140, 144, 146]);
    }
    s.weather(0.2, 0.0);
    s.cell(Cell::TERRACE);
    s.bricks(0.0, 0.0, 4.0, UP, (0.13, 0.1), [164, 86, 62], [140, 110, 92]);
    s.weather(0.16, 0.0);
    s.cell(Cell::SCREED);
    s.ground([138, 136, 130]);
    s.weather(0.26, 0.0);
    s.cell(Cell::ZINC);
    s.ground([156, 160, 162]);
    for i in 0..40 {
        s.rect(i as f64 * 0.1, 0.0, 0.05, UP, [128, 132, 136]);
    }
    s.weather(0.18, 0.0);
    s.cell(Cell::BACK);
    s.ground([176, 170, 160]);
    s.window(0.6, 1.1, 1.0, 1.0, 0.3, false, true);
    s.door(2.4, 0.8, 2.05, [120, 118, 112]);
    s.weather(0.17, 0.25);
    s.cell(Cell::ENTRANCE);
    s.ground([196, 184, 164]);
    s.rect(0.0, 0.0, 4.0, 0.9, [112, 96, 84]);
    s.rect(1.0, 0.0, 2.0, 2.4, [70, 60, 52]);
    s.rect(1.1, 0.05, 1.8, 2.25, [62, 80, 90]);
    s.rect(1.97, 0.05, 0.06, 2.25, [70, 60, 52]);
    s.lit(1.1, 0.05, 1.8, 2.25, [150, 130, 90]);
    s.rect(3.25, 1.1, 0.25, 0.45, [190, 190, 186]);
    s.rect(0.6, 2.5, 2.8, 0.14, [150, 140, 126]);
    s.weather(0.08, 0.15);
    s.cell(Cell::BALCONY);
    s.ground([206, 196, 178]);
    s.window(0.7, 0.05, 2.6, 2.2, 0.35, false, true);
    s.rect(0.3, 0.0, 3.4, 0.14, [150, 144, 134]);
    for i in 0..32 {
        s.rect(0.35 + i as f64 * 0.105, 0.14, 0.025, 0.9, [50, 50, 54]);
    }
    s.rect(0.3, 1.02, 3.4, 0.05, [50, 50, 54]);
    s.weather(0.08, 0.05);
    s.cell(Cell::TANK);
    s.ground([64, 66, 70]);
    for i in 0..5 {
        s.rect(0.0, 0.3 + i as f64 * 0.6, 4.0, 0.08, [96, 98, 102]);
    }
    s.weather(0.1, 0.1);
    (s.day, s.night)
}
