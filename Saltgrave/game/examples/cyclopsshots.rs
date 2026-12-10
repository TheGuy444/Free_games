//! Headless captures of the Cyclops: waking among its boulders, throwing them, the halves, tearing up
//! a tree and throwing that, a hit, breaking up a boulder, and the kill.
//! `cargo run --release --example cyclopsshots -- out_dir`
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::walk;
use saltgrave::Game;
use sg_engine::math::Vec2;
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

struct H {
    g: Game,
    cv: Canvas,
    inp: Input,
    dir: String,
}
impl H {
    fn frame(&mut self, keys: &[Key], dt: f32) {
        for k in keys {
            self.inp.set(*k, true);
        }
        self.g.frame(&self.inp, dt, &mut self.cv);
        self.inp.end_frame();
        for k in keys {
            self.inp.set(*k, false);
        }
    }
    fn tap(&mut self, k: Key) {
        self.frame(&[k], 1.0 / 30.0);
        self.frame(&[], 1.0 / 30.0);
    }
    fn idle(&mut self, secs: f32) {
        for _ in 0..(secs * 30.0) as i32 {
            self.frame(&[], 1.0 / 30.0);
        }
    }
    fn shot(&mut self, name: &str) {
        self.g.frame(&self.inp, 1.0 / 60.0, &mut self.cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &self.cv.px);
        fs::write(format!("{}/{}.png", self.dir, name), png).unwrap();
        println!("wrote {}", name);
    }
    fn here(&self) -> Vec2 {
        walk::tile_center(self.g.walker.as_ref().unwrap().tile)
    }
    /// Walk to each waypoint in turn by planned route; the camera swings to face the way.
    fn walk_to(&mut self, pts: &[Vec2], run: bool, max_secs: f32) {
        for &p in pts {
            if !self.g.walk_to(p, run) {
                println!("no route to {:?}", p);
                continue;
            }
            let mut t = 0.0;
            while self.g.walking() && t < max_secs {
                let d = p - self.here();
                if d.len() > 0.3 {
                    let want = d.x.atan2(-d.y);
                    let cur = self.g.renderer.walk_yaw;
                    let mut dy = (want - cur).rem_euclid(std::f32::consts::TAU);
                    if dy > std::f32::consts::PI {
                        dy -= std::f32::consts::TAU;
                    }
                    self.g.renderer.walk_yaw = cur + dy * 0.08;
                }
                self.frame(&[], 1.0 / 30.0);
                t += 1.0 / 30.0;
            }
        }
    }
}

fn anchorage(g: &Game, isl: usize, kind: saltgrave::ship::HullKind) -> Vec2 {
    let w = &g.world;
    let c = w.terrain.islands[isl].center;
    let r0 = w.terrain.islands[isl].radius;
    for j in 0..200 {
        for k in 0..64 {
            let p = c + sg_engine::math::angle_vec(k as f32 / 64.0 * 6.283) * (r0 * 0.6 + j as f32 * 0.15);
            if w.fits_at(kind, p, sg_engine::math::Dir8::N) && w.terrain.island_near(p, 3.0) == Some(isl) {
                return p;
            }
        }
    }
    panic!("no anchorage");
}

fn main() {
    use saltgrave::forage::Thing;
    use saltgrave::monsters::cyclops::{Act, Held, Size, YOU_HP};
    use saltgrave::ship::{tile_of, Faction, HullKind};
    let dir = std::env::args().nth(1).unwrap_or("cyclopsshots".into());
    fs::create_dir_all(&dir).unwrap();
    let g = Game::new(7);
    let mut h = H { g, cv: Canvas::new(RENDER_W, RENDER_H), inp: Input::default(), dir };
    h.idle(0.3);
    h.tap(Key::Enter);
    h.idle(0.5);
    h.g.world.monsters.cyclops = false;
    h.g.world.undock();
    h.idle(0.2);
    for s in h.g.world.ships.iter_mut() {
        if s.faction == Faction::Pirate {
            s.alive = false;
        }
    }
    // a big wooded Isle near the middle of the map
    let wooded = |g: &Game, i: usize| g.world.terrain.props.iter().filter(|p| p.island == Some(i) && saltgrave::forage::timber(p.kind).is_some()).count();
    let big = (0..h.g.world.terrain.islands.len())
        .filter(|&i| h.g.world.terrain.islands[i].kind == saltgrave::terrain::IslandKind::Isle && wooded(&h.g, i) >= 30)
        .min_by(|&x, &y| {
            let c = h.g.world.terrain.center();
            h.g.world.terrain.islands[x].center.dist(c).partial_cmp(&h.g.world.terrain.islands[y].center.dist(c)).unwrap()
        })
        .unwrap();
    let p = anchorage(&h.g, big, HullKind::Cutter);
    let pid = h.g.world.player;
    {
        let s = h.g.world.ship_mut(pid).unwrap();
        s.pos = tile_of(p);
        s.prev_pos = s.pos;
        s.sail = 0;
    }
    h.idle(0.5);
    assert!(h.g.row_ashore(), "row ashore");
    h.idle(1.0);
    // walk inland into open ground with trees about
    let c = h.g.world.terrain.islands[big].center;
    let here = h.here();
    let mut goal = here + (c - here).norm() * 3.0;
    for k in 0..60 {
        let q = here + (c - here).norm() * (3.0 + k as f32 * 0.2);
        let clear = h.g.world.terrain.props.iter().all(|p| p.pos.dist(q) > 1.1);
        if clear && (0..16).all(|j| h.g.world.giant_ground(big, q + sg_engine::math::angle_vec(j as f32 * 0.39) * 2.8)) {
            goal = q;
            break;
        }
    }
    h.walk_to(&[goal], true, 90.0);
    h.idle(0.3);
    for t in [Thing::Sword, Thing::IronPick, Thing::Wheelbarrow] {
        h.g.world.captain.pack.slots.push(t);
    }
    h.g.world.captain.pack.armor = Some(saltgrave::crafting::Armor::Hide);
    assert!(h.g.world.raise_cyclops(), "the Cyclops wakes");
    // look up at it
    h.g.renderer.deck_pitch = std::env::var("CY_PITCH").ok().and_then(|v| v.parse().ok()).unwrap_or(-0.12);
    h.g.renderer.zoom_target = 0.6;
    h.g.renderer.zoom = 0.6;
    let face = |h: &mut H, at: Vec2| {
        let d = at - h.here();
        h.g.renderer.walk_yaw = d.x.atan2(-d.y);
        if let Some(wk) = h.g.walker.as_mut() {
            wk.facing = d.x.atan2(-d.y);
            wk.prev_facing = wk.facing;
        }
    };
    let mut taken: Vec<&str> = Vec::new();
    let want = |name: &'static str, taken: &mut Vec<&str>| -> bool {
        if taken.contains(&name) {
            false
        } else {
            taken.push(name);
            true
        }
    };
    let mut cleared = false;
    let mut side_view = false;
    let mut hit_shot = false;
    for _ in 0..(30 * 240) {
        let Some(cy) = h.g.world.giants.cyclops.clone() else { break };
        // when it turns on the trees, step round to watch it from the side
        if let Act::Uproot { prop, pump: 1, .. } = cy.act {
            if !side_view {
                let tree = h.g.world.terrain.props[prop].pos;
                let along = (tree - cy.pos).norm();
                let side = sg_engine::math::v2(-along.y, along.x);
                for s in [1.0f32, -1.0] {
                    let q = cy.pos + along * 0.3 + side * (2.0 * s) - along * 0.4;
                    if h.g.world.giant_ground(cy.island, q) {
                        let t = walk::tile_of(q);
                        let wk = h.g.walker.as_mut().unwrap();
                        wk.tile = t;
                        wk.prev = t;
                        h.g.world.land.walker_at = Some(walk::tile_center(t));
                        break;
                    }
                }
                side_view = true;
            }
        }
        face(&mut h, cy.pos);
        if !hit_shot {
            h.g.world.giants.you_hp = YOU_HP;
        }
        h.frame(&[], 1.0 / 30.0);
        let w = &h.g.world;
        let Some(cy) = w.giants.cyclops.clone() else { break };
        let m = w.giants.missiles.first().cloned();
        let shot = match (cy.act, cy.held, &m) {
            (Act::Waking(3), _, _) => Some("c01_it_wakes"),
            (Act::Lift(1), Some(Held::Rock(Size::Big)), _) => Some("c02_wrenches_up_a_boulder"),
            (Act::Windup(1), Some(Held::Rock(Size::Big)), _) => Some("c03_boulder_overhead"),
            (_, _, Some(m)) if matches!(m.what, Held::Rock(Size::Big)) && m.frac(0.0) >= 0.5 => Some("c04_boulder_incoming"),
            (Act::Windup(1), Some(Held::Rock(Size::Small)), _) => Some("c06_half_overhead"),
            (Act::Uproot { pump: 2, .. }, _, _) => Some("c07_heaves_at_a_tree"),
            (Act::Lift(1), Some(Held::Tree(_)), _) => Some("c08_tears_it_out"),
            (Act::Windup(1), Some(Held::Tree(_)), _) => Some("c09_tree_overhead"),
            (_, _, Some(m)) if matches!(m.what, Held::Tree(_)) && m.frac(0.0) >= 0.4 => Some("c10_tree_incoming"),
            _ => None,
        };
        if let Some(name) = shot {
            if want(name, &mut taken) {
                h.shot(name);
            }
        }
        // the halves a boulder burst into, lying where it came down
        let halves = h.g.world.giants.boulders.iter().filter(|b| b.size == Size::Small).count();
        if halves >= 2 && want("c05_boulder_burst_in_two", &mut taken) {
            h.idle(0.4);
            h.shot("c05_boulder_burst_in_two");
        }
        // once it's thrown a half or two, take the rest of its rocks away so it turns on the trees
        if !cleared && taken.contains(&"c06_half_overhead") && h.g.world.giants.missiles.is_empty() {
            h.g.world.giants.boulders.clear();
            cleared = true;
        }
        if taken.contains(&"c10_tree_incoming") && !hit_shot {
            hit_shot = true;
        }
        if hit_shot && h.g.world.giants.hurt > 6 && want("c11_struck", &mut taken) {
            h.shot("c11_struck");
            break;
        }
    }
    // a great boulder to break up with an iron pick
    let isl = big;
    h.g.world.banish_cyclops();
    h.idle(12.0);
    // back to the open ground we first stood on
    {
        let t = walk::tile_of(goal);
        let wk = h.g.walker.as_mut().unwrap();
        wk.tile = t;
        wk.prev = t;
    }
    h.g.renderer.deck_pitch = 0.2;
    h.idle(0.3);
    let here = h.here();
    h.g.world.giants.you_hp = YOU_HP;
    let at = here + sg_engine::math::v2(0.55, 0.0);
    h.g.world.giants.lay(at, Size::Big, isl);
    face(&mut h, at);
    h.idle(0.4);
    h.shot("c12_break_up_a_boulder");
    // and one brought down with a sword
    h.g.world.giants.boulders.clear();
    h.g.renderer.deck_pitch = -0.05;
    assert!(h.g.world.raise_cyclops());
    h.idle(6.0);
    loop {
        let Some(cy) = h.g.world.giants.cyclops.clone() else { break };
        if cy.dead() {
            // step back and watch it go over
            let back = cy.pos + (h.here() - cy.pos).norm() * 2.3;
            h.g.renderer.deck_pitch = 0.25;
            h.g.walker.as_mut().unwrap().tile = walk::tile_of(back);
            h.g.walker.as_mut().unwrap().prev = walk::tile_of(back);
            face(&mut h, cy.pos);
            h.idle(4.5);
            h.shot("c13_cyclops_slain");
            break;
        }
        let at = cy.pos + (h.here() - cy.pos).norm() * 0.38;
        h.g.walker.as_mut().unwrap().tile = walk::tile_of(at);
        h.g.walker.as_mut().unwrap().prev = walk::tile_of(at);
        h.g.world.land.walker_at = Some(walk::tile_center(walk::tile_of(at)));
        face(&mut h, cy.pos);
        h.g.world.giants.you_hp = YOU_HP;
        let me = h.here();
        let _ = h.g.world.strike_cyclops(me);
        h.frame(&[], 1.0 / 30.0);
    }
    println!("took {:?}", taken);
}
