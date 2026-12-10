//! The slipway at each Crown hub: the shipwright lays a keel for you, and the hull grows as you
//! bring him the materials (keel, then ribs, planking, deck and masts) until she's launched.

use crate::forage::Thing;
use crate::items::Item;
use crate::ship::HullKind;
use crate::terrain::IslandKind;
use crate::world::{build_cost, yard_hulls, StoredShip, World};

/// A hull on the slip.
#[derive(Clone, Debug)]
pub struct Project {
    pub hub: usize,
    pub kind: HullKind,
    pub name: String,
    /// Materials delivered so far, in `build_cost` order.
    pub delivered: Vec<(Item, u32)>,
}

impl Project {
    /// (item, needed, delivered) for each material.
    pub fn bill(&self) -> Vec<(Item, u32, u32)> {
        build_cost(self.kind).into_iter().map(|(i, n)| (i, n, self.delivered.iter().find(|d| d.0 == i).map(|d| d.1).unwrap_or(0))).collect()
    }
    /// How far along she is, 0..=1: the share of all materials delivered.
    pub fn progress(&self) -> f32 {
        let b = self.bill();
        let need: u32 = b.iter().map(|x| x.1).sum();
        let got: u32 = b.iter().map(|x| x.2.min(x.1)).sum();
        if need == 0 {
            1.0
        } else {
            got as f32 / need as f32
        }
    }
    pub fn complete(&self) -> bool {
        self.bill().iter().all(|x| x.2 >= x.1)
    }
    /// What she looks like at this point, for the shipwright to say.
    pub fn stage(&self) -> &'static str {
        stage_name(self.progress())
    }
}

pub fn stage_name(p: f32) -> &'static str {
    match p {
        p if p < 0.12 => "the keel is being laid",
        p if p < 0.55 => "her ribs are going up",
        p if p < 0.85 => "she's being planked",
        p if p < 1.0 => "decked; masts going in",
        _ => "ready to launch",
    }
}

/// What a hub's shipwright can build.
pub fn hub_hulls() -> &'static [HullKind] {
    yard_hulls(IslandKind::Hub)
}

impl World {
    /// The hull on this hub's slip, if any.
    pub fn project(&self, hub: usize) -> Option<&Project> {
        self.projects.iter().find(|p| p.hub == hub)
    }

    /// Ask the shipwright to lay a keel.
    pub fn lay_keel(&mut self, hub: usize, kind: HullKind) -> Result<String, String> {
        if self.project(hub).is_some() {
            return Err("There's already a hull on the slip".into());
        }
        if !hub_hulls().contains(&kind) {
            return Err(format!("This yard can't build a {}", kind.spec().name));
        }
        let name = self.random_ship_name();
        self.projects.push(Project { hub, kind, name: name.clone(), delivered: Vec::new() });
        Ok(format!("The shipwright lays the keel of a {}: the {}", kind.spec().name, name))
    }

    /// Hand over whatever you have toward the hull on the slip: first what's in your pack, then
    /// hub storage, then the hold of your moored ship. Returns what went in, and whether she's
    /// finished (and launched into your hangar).
    pub fn feed_project(&mut self, hub: usize) -> Result<(String, bool), String> {
        let i = self.projects.iter().position(|p| p.hub == hub).ok_or("Nothing on the slip")?;
        let bill = self.projects[i].bill();
        let moored = self.moored(hub).map(|s| s.id);
        let mut given: Vec<(Item, u32)> = Vec::new();
        for (item, need, got) in bill {
            let mut want = need.saturating_sub(got);
            let mut n = 0;
            while want > 0 && self.captain.pack.take(Thing::Goods(item), 1) {
                want -= 1;
                n += 1;
            }
            let t = self.captain.storage[hub].take(item, want);
            want -= t;
            n += t;
            if want > 0 {
                if let Some(id) = moored {
                    let t = self.ship_mut(id).map(|s| s.hold.take(item, want)).unwrap_or(0);
                    n += t;
                }
            }
            if n > 0 {
                let p = &mut self.projects[i];
                match p.delivered.iter_mut().find(|d| d.0 == item) {
                    Some(d) => d.1 += n,
                    None => p.delivered.push((item, n)),
                }
                given.push((item, n));
            }
        }
        if given.is_empty() {
            return Err("You've nothing she still needs: bring timber, rope and sailcloth".into());
        }
        let list: Vec<String> = given.iter().map(|(i, n)| format!("{} {}", n, i.name().to_lowercase())).collect();
        if self.projects[i].complete() {
            let p = self.projects.remove(i);
            let sp = p.kind.spec();
            // a ship of your own: hands will sign on at the dock when you take her out
            self.crew.earned = true;
            self.captain.hangar.push(StoredShip {
                hub,
                kind: p.kind,
                name: p.name.clone(),
                hold: crate::items::Inv::new(),
                hull_hp: sp.hull,
                sails_hp: sp.sails,
                refits: [0; crate::holdings::REFIT_COUNT],
                guns: 0,
                plate: 0,
            });
            return Ok((
                format!("You hand over {}. The {} {} slides down the ways! She's in your hangar: take her out at the store.", list.join(", "), sp.name, p.name),
                true,
            ));
        }
        let p = &self.projects[i];
        Ok((format!("You hand over {}: {} ({}%)", list.join(", "), p.stage(), (p.progress() * 100.0) as i32), false))
    }
}
