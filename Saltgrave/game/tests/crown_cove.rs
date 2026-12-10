//! Crown Cove's town and shipyard: laid out at every hub, in the way of walkers, cleared of
//! trees, reading the Cove's stock, and the same after a save and load. No houses but the
//! Crown store, and signs to the store, the dock, the market, the shipyard and the workshops.
use saltgrave::cove::{bay_fill, PieceKind, Place, Stock, ALL_STOCK, FINGER_ARMS};
use saltgrave::save;
use saltgrave::terrain::{Prop, PropKind};
use saltgrave::walk::Walker;
use saltgrave::world::World;

#[test]
fn every_hub_has_a_town_and_a_yard() {
    let w = World::new(7);
    assert_eq!(w.terrain.towns.len(), w.terrain.hubs.len());
    for (k, t) in w.terrain.towns.iter().enumerate() {
        for s in ALL_STOCK {
            assert!(t.pieces.iter().any(|p| p.kind == PieceKind::Bay(s)), "hub {k} has no {} bay", s.name());
        }
        assert!(t.pieces.iter().any(|p| matches!(p.kind, PieceKind::Warehouse { .. })), "hub {k} has no warehouse");
        assert!(t.pieces.iter().any(|p| matches!(p.kind, PieceKind::Slip(_))), "hub {k} has no privateer slip");
        assert!(t.pieces.iter().any(|p| matches!(p.kind, PieceKind::Stall { .. })), "hub {k} has no market");
        assert!(!t.folk.is_empty());
    }
}

#[test]
fn you_walk_round_the_yard_and_buildings() {
    let w = World::new(7);
    for k in 0..w.terrain.hubs.len() {
        let wk = Walker::new(&w, k, w.terrain.harbors[k].door);
        for p in &w.terrain.towns[k].pieces {
            match p.kind {
                PieceKind::Bay(_) | PieceKind::Stall { .. } | PieceKind::Well | PieceKind::Warehouse { .. } => {
                    assert!(wk.in_building(p.pos), "hub {k}: walked into {:?}", p.kind)
                }
                _ => {}
            }
        }
        // the store door stays clear
        assert!(!wk.in_building(w.terrain.harbors[k].door));
    }
}

#[test]
fn cleared_trees_cant_be_felled() {
    let w = World::new(7);
    let mut cleared = 0;
    for t in &w.terrain.towns {
        for &i in &t.cleared {
            cleared += 1;
            let at = w.terrain.props[i].pos;
            assert_ne!(w.land.tree_near(&w.terrain, at, 0.05), Some(i));
        }
    }
    assert!(cleared > 0, "the yards should have needed some clearing");
}

#[test]
fn bays_follow_the_coves_stock() {
    let mut w = World::new(7);
    let hub = 0;
    // the bays show the Crown store's real stock (`privateers.rs`)
    w.crown.stores[hub] = Default::default();
    let empty = w.cove_stock(hub);
    for s in ALL_STOCK {
        assert_eq!(bay_fill(&empty, s), 0.0, "{} should be bare", s.name());
    }
    for (item, _, target) in w.cove_stock(hub) {
        w.crown.stores[hub].add(item, target);
    }
    let full = w.cove_stock(hub);
    for s in ALL_STOCK {
        assert_eq!(bay_fill(&full, s), 1.0, "{} should be full", s.name());
    }
    // half the timber gone: the timber bay is half full, the rest untouched
    for (item, _, target) in w.cove_stock(hub) {
        if Stock::of(item) == Some(Stock::Timber) {
            w.crown.stores[hub].take(item, target / 2);
        }
    }
    let half = w.cove_stock(hub);
    assert!((bay_fill(&half, Stock::Timber) - 0.5).abs() < 0.05);
    assert_eq!(bay_fill(&half, Stock::Tar), 1.0);
}

#[test]
fn the_town_comes_back_the_same_after_loading() {
    let w = World::new(11);
    let bytes = save::encode(&w, None);
    let (back, _) = save::decode(&bytes).unwrap();
    assert_eq!(back.terrain.towns.len(), w.terrain.towns.len());
    for (a, b) in w.terrain.towns.iter().zip(&back.terrain.towns) {
        assert_eq!(a.pieces, b.pieces);
        assert_eq!(a.folk, b.folk);
        assert_eq!(a.cleared, b.cleared);
    }
}

#[test]
fn hubs_keep_only_the_store_and_the_market() {
    let w = World::new(7);
    for &hi in &w.terrain.hubs {
        let houses = w.terrain.props.iter().filter(|p| p.island == Some(hi) && matches!(p.kind, PropKind::House { .. })).count();
        assert_eq!(houses, 0, "houses still standing on {}", w.terrain.islands[hi].name);
        let stores = w.terrain.props.iter().filter(|p| p.island == Some(hi) && matches!(p.kind, PropKind::Store { .. })).count();
        assert_eq!(stores, 1);
    }
}

#[test]
fn houses_from_an_old_save_are_gone() {
    // a save from before the hubs were cleared still lists their houses: they're razed (not
    // drawn, nothing to walk into)
    let mut w = World::new(7);
    let k = 0;
    let hi = w.terrain.hubs[k];
    let h = w.terrain.harbors[k].clone();
    let at = h.door + (w.terrain.islands[hi].center - h.door).norm() * 2.0;
    let before = Walker::new(&w, k, h.door).in_building(at);
    w.terrain.props.push(Prop { pos: at, kind: PropKind::House { w: 0.9, d: 0.7, h: 0.5, wall: 0xd8cdb4, roof: 0x8e3b2e, face: 0 }, island: Some(hi) });
    let i = w.terrain.props.len() - 1;
    assert!(w.terrain.razed(i) && w.terrain.cleared(i));
    let wk = Walker::new(&w, k, h.door);
    assert_eq!(wk.in_building(at), before, "walked into a razed house");
}

#[test]
fn signs_say_where_everything_is() {
    let w = World::new(7);
    for (k, t) in w.terrain.towns.iter().enumerate() {
        for place in [Place::Store, Place::Dock, Place::Market, Place::Shipyard] {
            assert!(t.places.iter().any(|p| p.0 == place), "hub {k} doesn't know where its {} is", place.name());
            assert!(t.pieces.iter().any(|p| p.kind == PieceKind::Sign(place)), "hub {k} has no sign for its {}", place.name());
        }
        assert!(t.places.iter().any(|p| matches!(p.0, Place::Workshop(_))), "hub {k}'s workshops aren't marked");
        // the fingerpost's arms point the way to each place
        let post = t.pieces.iter().find(|p| matches!(p.kind, PieceKind::Fingerpost(_))).unwrap_or_else(|| panic!("hub {k} has no fingerpost"));
        let PieceKind::Fingerpost(arms) = post.kind else { unreachable!() };
        for (place, a) in FINGER_ARMS.iter().zip(arms) {
            let to = t.places.iter().find(|p| p.0 == *place).unwrap().1 - post.pos;
            let want = to.x.atan2(-to.y);
            let off = (a - want + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            assert!(off.abs() < 0.01, "hub {k}: the {} arm points the wrong way", place.name());
        }
        // signs stand on dry land
        for p in t.pieces.iter().filter(|p| matches!(p.kind, PieceKind::Sign(_) | PieceKind::Fingerpost(_))) {
            assert!(w.terrain.height_at(p.pos) > 0.0, "hub {k}: a sign in the water at {:?}", p.pos);
        }
    }
}
