use core::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[inline]
pub const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub const ZERO: Vec2 = v2(0.0, 0.0);
    #[inline]
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    #[inline]
    pub fn len_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    #[inline]
    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    #[inline]
    pub fn cross(self, o: Vec2) -> f32 {
        self.x * o.y - self.y * o.x
    }
    pub fn norm(self) -> Vec2 {
        let l = self.len();
        if l > 1e-6 {
            v2(self.x / l, self.y / l)
        } else {
            Vec2::ZERO
        }
    }
    #[inline]
    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        v2(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
    #[inline]
    pub fn dist(self, o: Vec2) -> f32 {
        (self - o).len()
    }
    #[inline]
    pub fn perp(self) -> Vec2 {
        v2(-self.y, self.x)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    #[inline]
    fn add(self, o: Vec2) -> Vec2 {
        v2(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    #[inline]
    fn sub(self, o: Vec2) -> Vec2 {
        v2(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    #[inline]
    fn mul(self, s: f32) -> Vec2 {
        v2(self.x * s, self.y * s)
    }
}
impl Neg for Vec2 {
    type Output = Vec2;
    #[inline]
    fn neg(self) -> Vec2 {
        v2(-self.x, -self.y)
    }
}
impl AddAssign for Vec2 {
    #[inline]
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl SubAssign for Vec2 {
    #[inline]
    fn sub_assign(&mut self, o: Vec2) {
        self.x -= o.x;
        self.y -= o.y;
    }
}

/// A point or direction in world space: `x` east, `y` south (the tile plane), `z` up.
/// One unit is one tile horizontally and the same distance vertically (~10 m).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[inline]
pub const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    pub const ZERO: Vec3 = v3(0.0, 0.0, 0.0);
    #[inline]
    pub fn from2(p: Vec2, z: f32) -> Vec3 {
        v3(p.x, p.y, z)
    }
    /// The ground-plane part (drops `z`).
    #[inline]
    pub fn xy(self) -> Vec2 {
        v2(self.x, self.y)
    }
    #[inline]
    pub fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    #[inline]
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    #[inline]
    pub fn lerp(self, o: Vec3, t: f32) -> Vec3 {
        v3(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t, self.z + (o.z - self.z) * t)
    }
    #[inline]
    pub fn cross(self, o: Vec3) -> Vec3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    #[inline]
    pub fn norm(self) -> Vec3 {
        let l = self.len();
        if l < 1e-9 {
            self
        } else {
            self * (1.0 / l)
        }
    }
}

impl std::ops::Neg for Vec3 {
    type Output = Vec3;
    #[inline]
    fn neg(self) -> Vec3 {
        v3(-self.x, -self.y, -self.z)
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    #[inline]
    fn add(self, o: Vec3) -> Vec3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for Vec3 {
    type Output = Vec3;
    #[inline]
    fn sub(self, o: Vec3) -> Vec3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for Vec3 {
    type Output = Vec3;
    #[inline]
    fn mul(self, s: f32) -> Vec3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, o: Vec3) {
        self.x += o.x;
        self.y += o.y;
        self.z += o.z;
    }
}

/// Eight compass directions on the tile grid. World +x is east, +y is south.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dir8(pub u8);

impl Dir8 {
    pub const N: Dir8 = Dir8(0);
    pub const NE: Dir8 = Dir8(1);
    pub const E: Dir8 = Dir8(2);
    pub const SE: Dir8 = Dir8(3);
    pub const S: Dir8 = Dir8(4);
    pub const SW: Dir8 = Dir8(5);
    pub const W: Dir8 = Dir8(6);
    pub const NW: Dir8 = Dir8(7);

    const DELTAS: [(i32, i32); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
    const NAMES: [&'static str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

    #[inline]
    pub fn delta(self) -> (i32, i32) {
        Self::DELTAS[(self.0 & 7) as usize]
    }
    pub fn name(self) -> &'static str {
        Self::NAMES[(self.0 & 7) as usize]
    }
    #[inline]
    pub fn rot(self, steps: i32) -> Dir8 {
        Dir8(((self.0 as i32 + steps).rem_euclid(8)) as u8)
    }
    #[inline]
    pub fn is_diagonal(self) -> bool {
        self.0 & 1 == 1
    }
    /// Angle in radians, 0 = north, clockwise.
    #[inline]
    pub fn angle(self) -> f32 {
        self.0 as f32 * core::f32::consts::FRAC_PI_4
    }
    /// Unit vector in world space.
    pub fn vec(self) -> Vec2 {
        angle_vec(self.angle())
    }
    /// Smallest number of 45-degree steps between two directions (0..=4).
    pub fn steps_between(a: Dir8, b: Dir8) -> u8 {
        let d = (a.0 as i32 - b.0 as i32).rem_euclid(8) as u8;
        d.min(8 - d)
    }
    /// Signed shortest rotation from `self` to `to` in steps (-4..=4).
    pub fn signed_to(self, to: Dir8) -> i32 {
        let d = (to.0 as i32 - self.0 as i32).rem_euclid(8);
        if d > 4 {
            d - 8
        } else {
            d
        }
    }
    /// Closest of the 8 directions to an arbitrary world vector.
    pub fn from_vec(v: Vec2) -> Dir8 {
        let a = v.x.atan2(-v.y); // 0 = north, clockwise
        let s = (a / core::f32::consts::FRAC_PI_4).round() as i32;
        Dir8(s.rem_euclid(8) as u8)
    }
}

/// World-space unit vector for an angle (0 = north, clockwise).
#[inline]
pub fn angle_vec(a: f32) -> Vec2 {
    v2(a.sin(), -a.cos())
}

/// Interpolate between two angles along the shortest arc.
pub fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let tau = core::f32::consts::TAU;
    let mut d = (b - a) % tau;
    if d > core::f32::consts::PI {
        d -= tau;
    }
    if d < -core::f32::consts::PI {
        d += tau;
    }
    a + d * t
}

#[inline]
pub fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Isometric projection. Tiles are diamonds `tw` wide and `tw/2` tall.
#[derive(Clone, Copy, Debug)]
pub struct Iso {
    /// Half tile width in pixels.
    pub hw: f32,
    /// Half tile height in pixels.
    pub hh: f32,
    /// Pixels per world unit of height.
    pub zs: f32,
    /// Screen position of world origin.
    pub ox: f32,
    pub oy: f32,
}

impl Iso {
    pub fn new(tile_w: f32) -> Iso {
        Iso { hw: tile_w * 0.5, hh: tile_w * 0.25, zs: tile_w * 0.5, ox: 0.0, oy: 0.0 }
    }
    #[inline]
    pub fn to_screen(&self, w: Vec2, z: f32) -> Vec2 {
        v2((w.x - w.y) * self.hw + self.ox, (w.x + w.y) * self.hh - z * self.zs + self.oy)
    }
    #[inline]
    pub fn to_screen3(&self, p: Vec3) -> Vec2 {
        self.to_screen(p.xy(), p.z)
    }
    #[inline]
    pub fn to_world(&self, sx: f32, sy: f32) -> Vec2 {
        let a = (sx - self.ox) / self.hw;
        let b = (sy - self.oy) / self.hh;
        v2((a + b) * 0.5, (b - a) * 0.5)
    }
    /// Center the camera on a world point for a screen of size (w, h).
    pub fn center_on(&mut self, w: Vec2, sw: f32, sh: f32) {
        self.ox = 0.0;
        self.oy = 0.0;
        let s = self.to_screen(w, 0.0);
        self.ox = (sw * 0.5 - s.x).round();
        self.oy = (sh * 0.5 - s.y).round();
    }
}

/// A perspective camera over the world (x east, y south, z up), looking down at `pitch`
/// toward `yaw` (0 = north, clockwise). It offers the same projection calls as `Iso`, so the
/// same models draw under either.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    /// View direction, right and up (unit vectors).
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Focal length in pixels.
    pub f: f32,
    pub cx: f32,
    pub cy: f32,
    pub near: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// Local pixel scale for the object being drawn, like `Iso::hw` (set by `at`).
    pub hw: f32,
    /// Height added to every projected point (lifts props onto the ground they stand on).
    pub zoff: f32,
    /// How flat a horizontal circle looks on screen (ry / rx), from the pitch.
    pub flat: f32,
    /// How far the view is turned about its own axis (radians, + turns the picture clockwise:
    /// the camera's right side rises). `look` makes a level camera; see `rolled`.
    pub roll: f32,
}

impl Camera {
    /// Orbit `dist` back from `target` at the given yaw and pitch (radians).
    pub fn look(target: Vec3, yaw: f32, pitch: f32, dist: f32, fov_y: f32, sw: f32, sh: f32) -> Camera {
        let (fy, fx) = (-yaw.cos(), yaw.sin());
        let horiz = v3(fx, fy, 0.0);
        let right = v3(yaw.cos(), yaw.sin(), 0.0);
        let (sp, cp) = pitch.sin_cos();
        let fwd = v3(horiz.x * cp, horiz.y * cp, -sp);
        let up = v3(horiz.x * sp, horiz.y * sp, cp);
        let eye = target - fwd * dist;
        let f = (sh * 0.5) / (fov_y * 0.5).tan();
        let mut c =
            Camera { eye, fwd, right, up, f, cx: sw * 0.5, cy: sh * 0.5, near: 0.3, yaw, pitch, hw: 16.0, zoff: 0.0, flat: sp.clamp(0.15, 1.0), roll: 0.0 };
        c.hw = c.ppu(target) * 0.9;
        c
    }
    /// This camera turned `r` radians about its view axis (+ lifts its right side, so the
    /// picture turns clockwise), e.g. to ride a rolling deck.
    pub fn rolled(&self, r: f32) -> Camera {
        if r == 0.0 {
            return *self;
        }
        let (s, c) = r.sin_cos();
        let mut cam = *self;
        cam.right = self.right * c + self.up * s;
        cam.up = self.up * c - self.right * s;
        cam.roll += r;
        cam
    }
    /// The same camera with its roll taken out (horizon level).
    pub fn level(&self) -> Camera {
        self.rolled(-self.roll)
    }
    /// The same view on a screen `k` times the size (HUD layers drawn at a lower resolution).
    pub fn scaled(&self, k: f32) -> Camera {
        let mut c = *self;
        c.f *= k;
        c.cx *= k;
        c.cy *= k;
        c.hw *= k;
        c
    }
    /// Camera-space coordinates: (right, up, depth).
    #[inline]
    pub fn view(&self, p: Vec3) -> Vec3 {
        let v = p - self.eye;
        v3(v.dot(self.right), v.dot(self.up), v.dot(self.fwd))
    }
    #[inline]
    pub fn depth(&self, p: Vec3) -> f32 {
        (p - self.eye).dot(self.fwd)
    }
    #[inline]
    pub fn to_screen3(&self, p: Vec3) -> Vec2 {
        let v = self.view(v3(p.x, p.y, p.z + self.zoff));
        let z = v.z.max(self.near);
        v2(self.cx + self.f * v.x / z, self.cy - self.f * v.y / z)
    }
    #[inline]
    pub fn to_screen(&self, w: Vec2, z: f32) -> Vec2 {
        self.to_screen3(v3(w.x, w.y, z))
    }
    /// Pixels per world unit at a point.
    #[inline]
    pub fn ppu(&self, p: Vec3) -> f32 {
        self.f / self.depth(p).max(self.near)
    }
    /// This camera with its local scale (and ground height) set for an object at `p`.
    pub fn at(&self, p: Vec3) -> Camera {
        let mut c = *self;
        c.hw = self.ppu(p) * 0.9;
        c.zoff = 0.0;
        c
    }
    /// Like `at`, standing on ground of height `gz` (everything drawn is lifted by it).
    pub fn on_ground(&self, p: Vec2, gz: f32) -> Camera {
        let mut c = self.at(v3(p.x, p.y, gz));
        c.zoff = gz;
        c
    }
    /// Ray through a screen pixel, scaled so its component along `fwd` is 1.
    #[inline]
    pub fn ray(&self, sx: f32, sy: f32) -> Vec3 {
        let a = (sx - self.cx) / self.f;
        let b = -(sy - self.cy) / self.f;
        self.fwd + self.right * a + self.up * b
    }
    /// Where a pixel's ray meets sea level (None above the horizon).
    pub fn to_ground(&self, sx: f32, sy: f32) -> Option<Vec2> {
        let r = self.ray(sx, sy);
        if r.z >= -1e-4 {
            return None;
        }
        let t = -self.eye.z / r.z;
        Some((self.eye + r * t).xy())
    }
    /// Map direction as seen on a compass that turns with the camera (forward is up).
    pub fn compass_dir(&self, v: Vec2) -> Vec2 {
        let fwd = v2(self.yaw.sin(), -self.yaw.cos());
        let right = v2(self.yaw.cos(), self.yaw.sin());
        v2(v.dot(right), -v.dot(fwd)).norm()
    }
    /// Is a point in front of the camera and roughly on screen (`margin` in pixels)?
    pub fn visible(&self, p: Vec3, margin: f32, sw: f32, sh: f32) -> bool {
        let v = self.view(p);
        if v.z < self.near {
            return false;
        }
        let s = v2(self.cx + self.f * v.x / v.z, self.cy - self.f * v.y / v.z);
        s.x > -margin && s.y > -margin && s.x < sw + margin && s.y < sh + margin
    }
}

// ----------------------------------------------------------------------------
// Noise

#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ seed.wrapping_mul(0xcb1ab31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a2d39);
    h ^= h >> 15;
    h
}

#[inline]
pub fn hash01(x: i32, y: i32, seed: u32) -> f32 {
    (hash2(x, y, seed) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise in 0..1.
pub fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let (xi, yi) = (xi as i32, yi as i32);
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash01(xi, yi, seed);
    let b = hash01(xi + 1, yi, seed);
    let c = hash01(xi, yi + 1, seed);
    let d = hash01(xi + 1, yi + 1, seed);
    lerp(lerp(a, b, ux), lerp(c, d, ux), uy)
}

/// Fractal value noise, roughly 0..1.
pub fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    let mut norm = 0.0;
    for i in 0..octaves {
        sum += value_noise(x * f, y * f, seed.wrapping_add(i * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    sum / norm
}
