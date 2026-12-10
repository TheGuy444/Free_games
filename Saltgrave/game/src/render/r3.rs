//! True 3D drawing for models: triangles clipped against the camera's near plane, lit, and
//! depth-buffered, so a ship can be seen from her own deck as well as from a mile off.

use sg_engine::gfx::{mix, shade, Color};
use sg_engine::math::{smoothstep, v2, v3, Camera, Vec2, Vec3};
use sg_engine::Canvas;

use super::weather::SUN;

/// Light on models: what every face gets from the sky, and what a face square to the sun adds.
const AMBIENT: f32 = 0.58;
const DIRECT: f32 = 0.56;
/// The sky's light is cool, the sun's warm (per channel, r g b).
const SKY_TINT: (f32, f32, f32) = (0.93, 0.98, 1.07);
const SUN_TINT: (f32, f32, f32) = (1.08, 1.0, 0.86);

pub struct R3<'a> {
    pub cv: &'a mut Canvas,
    pub cam: &'a Camera,
    /// 256 = solid; less draws see-through (sinking ships, ghosts).
    pub alpha: u32,
    /// Distance haze: (color, where it starts, where it's total).
    pub haze: (Color, f32, f32),
}

impl<'a> R3<'a> {
    pub fn new(cv: &'a mut Canvas, cam: &'a Camera, haze: (Color, f32, f32)) -> R3<'a> {
        R3 { cv, cam, alpha: 256, haze }
    }

    #[inline]
    fn fog(&self, c: Color, d: f32) -> Color {
        let k = smoothstep(self.haze.1, self.haze.2, d);
        if k <= 0.0 {
            c
        } else {
            mix(c, self.haze.0, k)
        }
    }

    /// How bright a face is in sunlight (two-sided: it is lit on the side facing the camera).
    #[inline]
    pub fn light(&self, a: Vec3, b: Vec3, c: Vec3) -> f32 {
        let (sun, under) = self.light_parts(a, b, c);
        AMBIENT + DIRECT * sun - 0.12 * under
    }

    /// A face's share of direct sun (0..1) and how much it faces the ground (0..1).
    #[inline]
    fn light_parts(&self, a: Vec3, b: Vec3, c: Vec3) -> (f32, f32) {
        let n = (b - a).cross(c - a);
        let len = n.len();
        if len < 1e-9 {
            return (0.55, 0.0);
        }
        let mut n = n * (1.0 / len);
        if n.dot(self.cam.eye - a) < 0.0 {
            n = -n;
        }
        (n.dot(SUN).max(0.0), (-n.z).max(0.0))
    }

    /// A color lit the way the light falls here: warm where the sun strikes, the cool of the
    /// sky in the shade (so forms model in temperature as well as in brightness).
    #[inline]
    fn sunlit(&self, col: Color, a: Vec3, b: Vec3, c: Vec3) -> Color {
        let (sun, under) = self.light_parts(a, b, c);
        let k = |amb: f32, dir: f32| AMBIENT * amb + DIRECT * sun * dir - 0.12 * under;
        let (r, g, bl) = (((col >> 16) & 0xff) as f32, ((col >> 8) & 0xff) as f32, (col & 0xff) as f32);
        let r = (r * k(SKY_TINT.0, SUN_TINT.0)).clamp(0.0, 255.0) as u32;
        let g = (g * k(SKY_TINT.1, SUN_TINT.1)).clamp(0.0, 255.0) as u32;
        let bl = (bl * k(SKY_TINT.2, SUN_TINT.2)).clamp(0.0, 255.0) as u32;
        (r << 16) | (g << 8) | bl
    }

    /// A lit triangle.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color) {
        let col = self.sunlit(col, a, b, c);
        self.tri_flat(a, b, c, col);
    }

    /// A lit quad (a b c d in order round the edge).
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Color) {
        let col = self.sunlit(col, a, b, c);
        self.tri_flat(a, b, c, col);
        self.tri_flat(a, c, d, col);
    }

    /// A lit convex polygon.
    pub fn poly(&mut self, pts: &[Vec3], col: Color) {
        if pts.len() < 3 {
            return;
        }
        let col = self.sunlit(col, pts[0], pts[1], pts[2]);
        for i in 1..pts.len() - 1 {
            self.tri_flat(pts[0], pts[i], pts[i + 1], col);
        }
    }

    /// An unlit triangle in exactly this color (fogged), clipped to the near plane.
    pub fn tri_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color) {
        let cam = self.cam;
        let v = [cam.view(a), cam.view(b), cam.view(c)];
        let near = cam.near;
        if v[0].z < near && v[1].z < near && v[2].z < near {
            return;
        }
        let far = v[0].z.min(v[1].z).min(v[2].z);
        if far > self.haze.2 {
            return;
        }
        // cheap reject: wholly off one side of the screen
        let col = self.fog(col, (v[0].z + v[1].z + v[2].z) / 3.0);
        let mut poly: [Vec3; 4] = [v[0]; 4];
        let mut n = 0;
        if v[0].z >= near && v[1].z >= near && v[2].z >= near {
            poly[..3].copy_from_slice(&v);
            n = 3;
        } else {
            // Sutherland-Hodgman against z = near
            for i in 0..3 {
                let p = v[i];
                let q = v[(i + 1) % 3];
                let pin = p.z >= near;
                let qin = q.z >= near;
                if pin {
                    poly[n] = p;
                    n += 1;
                }
                if pin != qin {
                    let t = (near - p.z) / (q.z - p.z);
                    poly[n] = p + (q - p) * t;
                    n += 1;
                }
            }
        }
        let proj = |p: Vec3| v2(cam.cx + cam.f * p.x / p.z, cam.cy - cam.f * p.y / p.z);
        let s: Vec<Vec2> = poly[..n].iter().map(|&p| proj(p)).collect();
        let (w, h) = (self.cv.w as f32, self.cv.h as f32);
        if s.iter().all(|p| p.x < 0.0) || s.iter().all(|p| p.y < 0.0) || s.iter().all(|p| p.x > w) || s.iter().all(|p| p.y > h) {
            return;
        }
        for i in 1..n.saturating_sub(1) {
            let p = [s[0], s[i], s[i + 1]];
            let z = [poly[0].z, poly[i].z, poly[i + 1].z];
            if self.alpha >= 256 {
                self.cv.tri_depth(p, z, col);
            } else {
                self.cv.tri_depth_blend(p, z, col, self.alpha);
            }
        }
    }

    /// An unlit triangle with a color at each corner, blended smoothly across it and fogged at
    /// each corner by its own distance, clipped to the near plane. For surfaces that should
    /// read as rounded (the swells, the islands' slopes) rather than faceted.
    pub fn tri_shaded(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [Color; 3]) {
        if self.alpha < 256 {
            let avg = mix(mix(col[0], col[1], 0.5), col[2], 0.333);
            self.tri_flat(a, b, c, avg);
            return;
        }
        let cam = self.cam;
        let v = [cam.view(a), cam.view(b), cam.view(c)];
        let near = cam.near;
        if v[0].z < near && v[1].z < near && v[2].z < near {
            return;
        }
        if v[0].z.min(v[1].z).min(v[2].z) > self.haze.2 {
            return;
        }
        let col = [self.fog(col[0], v[0].z), self.fog(col[1], v[1].z), self.fog(col[2], v[2].z)];
        let mut poly: [(Vec3, Color); 4] = [(v[0], col[0]); 4];
        let mut n = 0;
        for i in 0..3 {
            let (p, pc) = (v[i], col[i]);
            let (q, qc) = (v[(i + 1) % 3], col[(i + 1) % 3]);
            let pin = p.z >= near;
            let qin = q.z >= near;
            if pin {
                poly[n] = (p, pc);
                n += 1;
            }
            if pin != qin {
                let t = (near - p.z) / (q.z - p.z);
                poly[n] = (p + (q - p) * t, mix(pc, qc, t));
                n += 1;
            }
        }
        let proj = |p: Vec3| v2(cam.cx + cam.f * p.x / p.z, cam.cy - cam.f * p.y / p.z);
        let mut s = [Vec2::ZERO; 4];
        for i in 0..n {
            s[i] = proj(poly[i].0);
        }
        let s = &s[..n];
        let (w, h) = (self.cv.w as f32, self.cv.h as f32);
        if s.iter().all(|p| p.x < 0.0) || s.iter().all(|p| p.y < 0.0) || s.iter().all(|p| p.x > w) || s.iter().all(|p| p.y > h) {
            return;
        }
        for i in 1..n.saturating_sub(1) {
            self.cv.tri_depth_shaded([s[0], s[i], s[i + 1]], [poly[0].0.z, poly[i].0.z, poly[i + 1].0.z], [poly[0].1, poly[i].1, poly[i + 1].1]);
        }
    }

    /// A see-through triangle that never hides anything (shadows, foam, glow).
    pub fn tri_glass(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color, alpha: u32) {
        let keep = self.alpha;
        self.alpha = (alpha * keep / 256).min(255);
        self.tri_flat(a, b, c, col);
        self.alpha = keep;
    }

    /// A thin line, hidden by anything in front of it.
    pub fn line(&mut self, a: Vec3, b: Vec3, col: Color) {
        let cam = self.cam;
        let (mut p, mut q) = (cam.view(a), cam.view(b));
        let near = cam.near;
        if p.z < near && q.z < near {
            return;
        }
        if p.z < near {
            p = p + (q - p) * ((near - p.z) / (q.z - p.z));
        } else if q.z < near {
            q = q + (p - q) * ((near - q.z) / (p.z - q.z));
        }
        if p.z.min(q.z) > self.haze.2 {
            return;
        }
        let col = self.fog(col, (p.z + q.z) * 0.5);
        let sp = v2(cam.cx + cam.f * p.x / p.z, cam.cy - cam.f * p.y / p.z);
        let sq = v2(cam.cx + cam.f * q.x / q.z, cam.cy - cam.f * q.y / q.z);
        self.cv.line_depth(sp, sq, p.z, q.z, col, self.alpha);
    }

    /// A line lying on a surface (ground markers): drawn as `line`, but its depth is pulled a
    /// little toward the eye so the surface it lies on never covers it. The points move along
    /// their own view rays, so where the line lands on screen doesn't change.
    pub fn line_over(&mut self, a: Vec3, b: Vec3, col: Color) {
        let eye = self.cam.eye;
        let pull = |p: Vec3| {
            let d = eye - p;
            let l = d.len();
            if l < 1e-4 {
                p
            } else {
                p + d * (0.02f32.min(l * 0.25) / l)
            }
        };
        self.line(pull(a), pull(b), col);
    }

    /// Pixels per world unit at a point (0 if behind the camera).
    #[inline]
    pub fn ppu(&self, p: Vec3) -> f32 {
        let d = self.cam.depth(p);
        if d < self.cam.near {
            0.0
        } else {
            self.cam.f / d
        }
    }

    /// A round spar of radius `r` from `a` to `b`: a lit six-sided prism up close, a
    /// camera-facing ribbon further off, a line when it's thinner than a pixel.
    pub fn pole(&mut self, a: Vec3, b: Vec3, r: f32, col: Color) {
        let px = r * 2.0 * self.ppu(a).max(self.ppu(b));
        if px < 1.3 {
            self.line(a, b, col);
            return;
        }
        let axis = (b - a).norm();
        let side0 = if axis.z.abs() < 0.9 { axis.cross(v3(0.0, 0.0, 1.0)).norm() } else { axis.cross(v3(1.0, 0.0, 0.0)).norm() };
        if px < 5.0 {
            // ribbon facing the eye
            let mid = (a + b) * 0.5;
            let side = axis.cross(mid - self.cam.eye).norm() * r;
            let k = 0.72 + 0.3 * side0.dot(SUN).abs();
            self.tri_flat(a - side, a + side, b + side, shade(col, k));
            self.tri_flat(a - side, b + side, b - side, shade(col, k));
            return;
        }
        let side1 = axis.cross(side0);
        const N: usize = 6;
        let ring: Vec<Vec3> = (0..N)
            .map(|i| {
                let t = i as f32 / N as f32 * std::f32::consts::TAU;
                side0 * (t.cos() * r) + side1 * (t.sin() * r)
            })
            .collect();
        for i in 0..N {
            let (o0, o1) = (ring[i], ring[(i + 1) % N]);
            self.quad(a + o0, a + o1, b + o1, b + o0, col);
        }
    }

    /// A box from eight corners: bottom four then top four, each counter-clockwise.
    pub fn block(&mut self, c: [Vec3; 8], side: Color, top: Color) {
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(c[i], c[j], c[j + 4], c[i + 4], side);
        }
        self.quad(c[4], c[5], c[6], c[7], top);
        self.quad(c[0], c[1], c[2], c[3], shade(side, 0.6));
    }

    /// An upright box on the map's axes.
    pub fn aabb(&mut self, lo: Vec3, hi: Vec3, side: Color, top: Color) {
        let c = [
            v3(lo.x, lo.y, lo.z),
            v3(hi.x, lo.y, lo.z),
            v3(hi.x, hi.y, lo.z),
            v3(lo.x, hi.y, lo.z),
            v3(lo.x, lo.y, hi.z),
            v3(hi.x, lo.y, hi.z),
            v3(hi.x, hi.y, hi.z),
            v3(lo.x, hi.y, hi.z),
        ];
        self.block(c, side, top);
    }

    /// A round blob (heads, lamps, cannonballs): a shaded disc at the right depth.
    pub fn ball(&mut self, p: Vec3, r: f32, col: Color) {
        let v = self.cam.view(p);
        if v.z < self.cam.near + r || v.z > self.haze.2 {
            return;
        }
        let s = v2(self.cam.cx + self.cam.f * v.x / v.z, self.cam.cy - self.cam.f * v.y / v.z);
        let rp = (r * self.cam.f / v.z).max(0.6);
        let col = self.fog(col, v.z);
        let keep = self.cv.depth;
        self.cv.depth = Some(v.z - r);
        let a = self.alpha as f32 / 256.0;
        self.cv.circle(s.x, s.y, rp, col, a);
        if rp > 2.5 {
            self.cv.circle(s.x - rp * 0.3, s.y - rp * 0.3, rp * 0.45, shade(col, 1.18), a);
        }
        self.cv.depth = keep;
    }

    /// A soft glow that ignores depth beyond its own center (lamps, muzzle flashes).
    pub fn glow(&mut self, p: Vec3, r: f32, col: Color, alpha: f32) {
        let v = self.cam.view(p);
        if v.z < self.cam.near || v.z > self.haze.2 {
            return;
        }
        let s = v2(self.cam.cx + self.cam.f * v.x / v.z, self.cam.cy - self.cam.f * v.y / v.z);
        let keep = self.cv.depth;
        self.cv.depth = Some(v.z);
        self.cv.circle(s.x, s.y, (r * self.cam.f / v.z).max(0.8), col, alpha);
        self.cv.depth = keep;
    }

    /// A flat see-through disc lying on a horizontal plane (shadows, foam).
    pub fn disc(&mut self, c: Vec3, rx: f32, ry: f32, along: Vec2, col: Color, alpha: u32) {
        const N: usize = 10;
        let side = v2(-along.y, along.x);
        let pts: Vec<Vec3> = (0..N)
            .map(|i| {
                let t = i as f32 / N as f32 * std::f32::consts::TAU;
                let o = along * (t.cos() * rx) + side * (t.sin() * ry);
                v3(c.x + o.x, c.y + o.y, c.z)
            })
            .collect();
        for i in 1..N - 1 {
            self.tri_glass(pts[0], pts[i], pts[i + 1], col, alpha);
        }
    }
}
