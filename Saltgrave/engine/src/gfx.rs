use crate::font;
use crate::math::Vec2;

/// 0x00RRGGBB
pub type Color = u32;

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}
#[inline]
pub fn r_of(c: Color) -> u32 {
    (c >> 16) & 255
}
#[inline]
pub fn g_of(c: Color) -> u32 {
    (c >> 8) & 255
}
#[inline]
pub fn b_of(c: Color) -> u32 {
    c & 255
}

/// Linear mix, t in 0..1.
#[inline]
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
    mix256(a, b, t)
}

#[inline]
pub fn mix256(a: Color, b: Color, t: u32) -> Color {
    let it = 256 - t;
    let rb = (((a & 0xFF00FF) * it + (b & 0xFF00FF) * t) >> 8) & 0xFF00FF;
    let g = (((a & 0x00FF00) * it + (b & 0x00FF00) * t) >> 8) & 0x00FF00;
    rb | g
}

/// Multiply brightness (f may exceed 1, result saturates).
#[inline]
pub fn shade(c: Color, f: f32) -> Color {
    let f = f.max(0.0);
    let r = ((r_of(c) as f32 * f) as u32).min(255);
    let g = ((g_of(c) as f32 * f) as u32).min(255);
    let b = ((b_of(c) as f32 * f) as u32).min(255);
    (r << 16) | (g << 8) | b
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// Depth per pixel (camera distance); `INFINITY` where nothing solid has been drawn.
    pub zbuf: Vec<f32>,
    /// While set, every draw call only covers pixels whose stored depth is farther than this
    /// (it doesn't write depth). Used to tuck ships and props behind terrain.
    pub depth: Option<f32>,
    /// While set, text is only drawn inside this rectangle (x, y, w, h): a glyph that would
    /// cross its right or bottom edge is left out whole, so menus never spill text past their
    /// frames. Shapes and images aren't clipped.
    pub text_clip: Option<(i32, i32, i32, i32)>,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        Canvas { w, h, px: vec![0; (w * h) as usize], zbuf: vec![f32::INFINITY; (w * h) as usize], depth: None, text_clip: None }
    }

    pub fn clear_depth(&mut self) {
        self.zbuf.fill(f32::INFINITY);
        self.depth = None;
    }

    #[inline]
    fn zpass(&self, i: usize) -> bool {
        match self.depth {
            None => true,
            Some(d) => d <= self.zbuf[i],
        }
    }

    /// A triangle that tests and writes depth (perspective-correct). Used for solid geometry.
    pub fn tri_depth(&mut self, p: [Vec2; 3], z: [f32; 3], c: Color) {
        self.tri_z(p, z, c, 256, true);
    }

    /// A see-through triangle: tests depth but doesn't write it (alpha 0..=256).
    pub fn tri_depth_blend(&mut self, p: [Vec2; 3], z: [f32; 3], c: Color, a: u32) {
        self.tri_z(p, z, c, a, false);
    }

    fn tri_z(&mut self, p: [Vec2; 3], z: [f32; 3], c: Color, a: u32, write: bool) {
        let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
        if area.abs() < 1e-6 || !area.is_finite() {
            return;
        }
        let inv = 1.0 / area;
        let iz = [1.0 / z[0], 1.0 / z[1], 1.0 / z[2]];
        let x0 = (p[0].x.min(p[1].x).min(p[2].x).floor() as i32).max(0);
        let x1 = (p[0].x.max(p[1].x).max(p[2].x).ceil() as i32).min(self.w - 1);
        let y0 = (p[0].y.min(p[1].y).min(p[2].y).floor() as i32).max(0);
        let y1 = (p[0].y.max(p[1].y).max(p[2].y).ceil() as i32).min(self.h - 1);
        for y in y0..=y1 {
            let sy = y as f32 + 0.5;
            // each barycentric weight is linear along the row: w = k * sx + m
            let k0 = -(p[2].y - sy) * inv + (p[1].y - sy) * inv;
            let m0 = (p[1].x * (p[2].y - sy) - p[2].x * (p[1].y - sy)) * inv;
            let k1 = -(p[0].y - sy) * inv + (p[2].y - sy) * inv;
            let m1 = (p[2].x * (p[0].y - sy) - p[0].x * (p[2].y - sy)) * inv;
            let (k2, m2) = (-k0 - k1, 1.0 - m0 - m1);
            // the span of the row where all three are >= 0
            let (mut lo, mut hi) = (x0 as f32 + 0.5, x1 as f32 + 0.5);
            for (k, m) in [(k0, m0), (k1, m1), (k2, m2)] {
                if k.abs() < 1e-12 {
                    if m < -1e-4 {
                        hi = lo - 1.0;
                    }
                } else {
                    let r = (-1e-4 - m) / k;
                    if k > 0.0 {
                        lo = lo.max(r);
                    } else {
                        hi = hi.min(r);
                    }
                }
            }
            if hi < lo {
                continue;
            }
            let xa = ((lo - 0.5).ceil() as i32).max(x0);
            let xb = ((hi - 0.5).floor() as i32).min(x1);
            for x in xa..=xb {
                let sx = x as f32 + 0.5;
                let w0 = k0 * sx + m0;
                let w1 = k1 * sx + m1;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-3 || w1 < -1e-3 || w2 < -1e-3 {
                    continue;
                }
                let d = 1.0 / (w0 * iz[0] + w1 * iz[1] + w2 * iz[2]);
                let i = (y * self.w + x) as usize;
                if d < self.zbuf[i] {
                    if write {
                        self.zbuf[i] = d;
                    }
                    self.px[i] = if a >= 256 { c } else { mix256(self.px[i], c, a) };
                }
            }
        }
    }

    /// A smooth-shaded triangle that tests and writes depth: each corner has its own color,
    /// blended across the face, so a mesh of them reads as a rounded surface rather than flat
    /// facets. (Depth is perspective-correct; color is blended in screen space, which is
    /// indistinguishable on the small faces it's used for, and much cheaper.)
    pub fn tri_depth_shaded(&mut self, p: [Vec2; 3], z: [f32; 3], c: [Color; 3]) {
        let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
        if area.abs() < 1e-6 || !area.is_finite() {
            return;
        }
        let inv = 1.0 / area;
        let iz = [1.0 / z[0], 1.0 / z[1], 1.0 / z[2]];
        let chan = |k: usize| [r_of(c[k]) as f32, g_of(c[k]) as f32, b_of(c[k]) as f32];
        let cc = [chan(0), chan(1), chan(2)];
        let x0 = (p[0].x.min(p[1].x).min(p[2].x).floor() as i32).max(0);
        let x1 = (p[0].x.max(p[1].x).max(p[2].x).ceil() as i32).min(self.w - 1);
        let y0 = (p[0].y.min(p[1].y).min(p[2].y).floor() as i32).max(0);
        let y1 = (p[0].y.max(p[1].y).max(p[2].y).ceil() as i32).min(self.h - 1);
        for y in y0..=y1 {
            let sy = y as f32 + 0.5;
            let k0 = -(p[2].y - sy) * inv + (p[1].y - sy) * inv;
            let m0 = (p[1].x * (p[2].y - sy) - p[2].x * (p[1].y - sy)) * inv;
            let k1 = -(p[0].y - sy) * inv + (p[2].y - sy) * inv;
            let m1 = (p[2].x * (p[0].y - sy) - p[0].x * (p[2].y - sy)) * inv;
            let (k2, m2) = (-k0 - k1, 1.0 - m0 - m1);
            let (mut lo, mut hi) = (x0 as f32 + 0.5, x1 as f32 + 0.5);
            for (k, m) in [(k0, m0), (k1, m1), (k2, m2)] {
                if k.abs() < 1e-12 {
                    if m < -1e-4 {
                        hi = lo - 1.0;
                    }
                } else {
                    let r = (-1e-4 - m) / k;
                    if k > 0.0 {
                        lo = lo.max(r);
                    } else {
                        hi = hi.min(r);
                    }
                }
            }
            if hi < lo {
                continue;
            }
            let xa = ((lo - 0.5).ceil() as i32).max(x0);
            let xb = ((hi - 0.5).floor() as i32).min(x1);
            if xb < xa {
                continue;
            }
            // depth's reciprocal and each channel are linear along the row: start and step
            let lin = |a: f32, b: f32, c: f32| (k0 * a + k1 * b + k2 * c, m0 * a + m1 * b + m2 * c);
            let (kz, mz) = lin(iz[0], iz[1], iz[2]);
            let (kr, mr) = lin(cc[0][0], cc[1][0], cc[2][0]);
            let (kg, mg) = lin(cc[0][1], cc[1][1], cc[2][1]);
            let (kb, mb) = lin(cc[0][2], cc[1][2], cc[2][2]);
            let sx = xa as f32 + 0.5;
            let (mut wz, mut r, mut g, mut b) = (kz * sx + mz, kr * sx + mr, kg * sx + mg, kb * sx + mb);
            let row = (y * self.w) as usize;
            for x in xa..=xb {
                let i = row + x as usize;
                let d = 1.0 / wz;
                if d < self.zbuf[i] {
                    self.zbuf[i] = d;
                    let q = |v: f32| v.clamp(0.0, 255.0) as u32;
                    self.px[i] = (q(r) << 16) | (q(g) << 8) | q(b);
                }
                wz += kz;
                r += kr;
                g += kg;
                b += kb;
            }
        }
    }

    /// A depth-tested line that doesn't write depth; `z0`, `z1` are the ends' view depths.
    pub fn line_depth(&mut self, a: Vec2, b: Vec2, z0: f32, z1: f32, c: Color, alpha: u32) {
        let d = b - a;
        let n = d.x.abs().max(d.y.abs()).ceil().clamp(1.0, 4000.0) as i32;
        if !n.is_positive() || !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
            return;
        }
        let (i0, i1) = (1.0 / z0, 1.0 / z1);
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let x = (a.x + d.x * t) as i32;
            let y = (a.y + d.y * t) as i32;
            if x < 0 || y < 0 || x >= self.w || y >= self.h {
                continue;
            }
            let z = 1.0 / (i0 + (i1 - i0) * t);
            let i = (y * self.w + x) as usize;
            if z <= self.zbuf[i] {
                self.px[i] = if alpha >= 256 { c } else { mix256(self.px[i], c, alpha) };
            }
        }
    }

    pub fn clear(&mut self, c: Color) {
        self.px.fill(c);
    }

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: Color) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            if self.zpass(i) {
                self.px[i] = c;
            }
        }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Color {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    /// Alpha blend, a in 0..=256.
    #[inline]
    pub fn blend256(&mut self, x: i32, y: i32, c: Color, a: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            if self.zpass(i) {
                self.px[i] = mix256(self.px[i], c, a);
            }
        }
    }

    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Color, a: f32) {
        self.blend256(x, y, c, (a.clamp(0.0, 1.0) * 256.0) as u32);
    }

    #[inline]
    fn span(&mut self, y: i32, x0: i32, x1: i32, c: Color, a: u32) {
        if y < 0 || y >= self.h {
            return;
        }
        let x0 = x0.max(0);
        let x1 = x1.min(self.w);
        if x0 >= x1 {
            return;
        }
        let row = (y * self.w) as usize;
        if let Some(d) = self.depth {
            for i in row + x0 as usize..row + x1 as usize {
                if d <= self.zbuf[i] {
                    self.px[i] = if a >= 256 { c } else { mix256(self.px[i], c, a) };
                }
            }
            return;
        }
        let s = &mut self.px[row + x0 as usize..row + x1 as usize];
        if a >= 256 {
            s.fill(c);
        } else {
            for p in s {
                *p = mix256(*p, c, a);
            }
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for yy in y..y + h {
            self.span(yy, x, x + w, c, 256);
        }
    }

    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color, a: f32) {
        let a = (a.clamp(0.0, 1.0) * 256.0) as u32;
        for yy in y..y + h {
            self.span(yy, x, x + w, c, a);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        self.span(y, x, x + w, c, 256);
        self.span(y + h - 1, x, x + w, c, 256);
        for yy in y..y + h {
            self.put(x, yy, c);
            self.put(x + w - 1, yy, c);
        }
    }

    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Color) {
        self.line_a(x0, y0, x1, y1, c, 256);
    }

    pub fn line_a(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: Color, a: u32) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut guard = 0;
        loop {
            self.blend256(x0, y0, c, a);
            if x0 == x1 && y0 == y1 {
                break;
            }
            guard += 1;
            if guard > 4096 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn line_v(&mut self, a: Vec2, b: Vec2, c: Color) {
        self.line(a.x.round() as i32, a.y.round() as i32, b.x.round() as i32, b.y.round() as i32, c);
    }

    /// A line with thickness, drawn as a quad.
    pub fn thick_line(&mut self, a: Vec2, b: Vec2, width: f32, c: Color, alpha: f32) {
        let d = (b - a).norm().perp() * (width * 0.5);
        self.quad(a + d, b + d, b - d, a - d, c, alpha);
    }

    /// Filled triangle with optional alpha (1.0 = opaque).
    pub fn tri(&mut self, p0: Vec2, p1: Vec2, p2: Vec2, c: Color, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        if a == 0 {
            return;
        }
        let mut v = [p0, p1, p2];
        v.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(core::cmp::Ordering::Equal));
        let [a0, a1, a2] = v;
        if !(a0.y.is_finite() && a2.y.is_finite()) {
            return;
        }
        let y_start = (a0.y - 0.5).ceil() as i32;
        let y_end = (a2.y - 0.5).ceil() as i32;
        let y_start = y_start.max(0);
        let y_end = y_end.min(self.h);
        for y in y_start..y_end {
            let sy = y as f32 + 0.5;
            let xl = edge_x(a0, a2, sy);
            let xr = if sy < a1.y { edge_x(a0, a1, sy) } else { edge_x(a1, a2, sy) };
            let (l, r) = if xl < xr { (xl, xr) } else { (xr, xl) };
            let x0 = (l - 0.5).ceil() as i32;
            let x1 = (r - 0.5).ceil() as i32;
            self.span(y, x0, x1, c, a);
        }
    }

    pub fn quad(&mut self, a: Vec2, b: Vec2, c: Vec2, d: Vec2, col: Color, alpha: f32) {
        self.tri(a, b, c, col, alpha);
        self.tri(a, c, d, col, alpha);
    }

    /// Convex polygon fill (triangle fan).
    pub fn poly(&mut self, pts: &[Vec2], c: Color, alpha: f32) {
        if pts.len() < 3 {
            return;
        }
        for i in 1..pts.len() - 1 {
            self.tri(pts[0], pts[i], pts[i + 1], c, alpha);
        }
    }

    pub fn poly_outline(&mut self, pts: &[Vec2], c: Color) {
        for i in 0..pts.len() {
            self.line_v(pts[i], pts[(i + 1) % pts.len()], c);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Color, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let y0 = (cy - r).floor() as i32;
        let y1 = (cy + r).ceil() as i32;
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            let s = r * r - dy * dy;
            if s < 0.0 {
                continue;
            }
            let dx = s.sqrt();
            self.span(y, (cx - dx).round() as i32, (cx + dx).round() as i32, c, a);
        }
    }

    /// Ellipse (used for iso shadows and splashes).
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Color, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        if ry <= 0.0 || rx <= 0.0 {
            return;
        }
        let y0 = (cy - ry).floor() as i32;
        let y1 = (cy + ry).ceil() as i32;
        for y in y0..=y1 {
            let dy = (y as f32 + 0.5 - cy) / ry;
            let s = 1.0 - dy * dy;
            if s < 0.0 {
                continue;
            }
            let dx = s.sqrt() * rx;
            self.span(y, (cx - dx).round() as i32, (cx + dx).round() as i32, c, a);
        }
    }

    pub fn ellipse_outline(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Color, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let n = ((rx + ry) * 1.5).max(12.0) as i32;
        let mut prev = (cx + rx, cy);
        for i in 1..=n {
            let t = i as f32 / n as f32 * core::f32::consts::TAU;
            let p = (cx + t.cos() * rx, cy + t.sin() * ry);
            self.line_a(prev.0.round() as i32, prev.1.round() as i32, p.0.round() as i32, p.1.round() as i32, c, a);
            prev = p;
        }
    }

    // ---------------------------------------------------------------- text

    pub fn text(&mut self, x: i32, y: i32, s: &str, c: Color) -> i32 {
        self.text_scaled(x, y, s, c, 1)
    }

    pub fn text_scaled(&mut self, x: i32, y: i32, s: &str, c: Color, scale: i32) -> i32 {
        let mut cx = x;
        if let Some((_, cy, _, ch)) = self.text_clip {
            if y < cy || y + 7 * scale > cy + ch {
                return font::width(s) * scale;
            }
        }
        for ch in s.chars() {
            if ch == '\n' {
                continue;
            }
            if let Some((clx, _, clw, _)) = self.text_clip {
                if cx < clx || cx + 5 * scale > clx + clw {
                    cx += font::ADVANCE * scale;
                    continue;
                }
            }
            let g = font::glyph(ch);
            for (row, bits) in g.iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x10 >> col) != 0 {
                        if scale == 1 {
                            self.put(cx + col, y + row as i32, c);
                        } else {
                            self.fill_rect(cx + col * scale, y + row as i32 * scale, scale, scale, c);
                        }
                    }
                }
            }
            cx += font::ADVANCE * scale;
        }
        cx - x
    }

    /// Text with a 1px dark drop shadow — readable over the sea.
    pub fn text_sh(&mut self, x: i32, y: i32, s: &str, c: Color) -> i32 {
        self.text(x + 1, y + 1, s, 0x000000);
        self.text(x, y, s, c)
    }

    pub fn text_sh_scaled(&mut self, x: i32, y: i32, s: &str, c: Color, scale: i32) -> i32 {
        self.text_scaled(x + scale, y + scale, s, 0x000000, scale);
        self.text_scaled(x, y, s, c, scale)
    }

    pub fn text_center(&mut self, cx: i32, y: i32, s: &str, c: Color) {
        let w = font::width(s);
        self.text_sh(cx - w / 2, y, s, c);
    }
}

#[inline]
fn edge_x(a: Vec2, b: Vec2, y: f32) -> f32 {
    let dy = b.y - a.y;
    if dy.abs() < 1e-6 {
        a.x
    } else {
        a.x + (b.x - a.x) * (y - a.y) / dy
    }
}
