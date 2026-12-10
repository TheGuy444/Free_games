//! Do NPC ships get around on the person-tile grid? Follows the lane galleon.
use saltgrave::ship::HullKind;
use saltgrave::world::World;
fn main() {
    let mut w = World::new(7);
    w.undock();
    for k in 0..3000 {
        w.step();
        if k % 150 == 0 {
            if let Some(g) = w.ships.iter().find(|s| s.kind == HullKind::Galleon) {
                let hub = w.terrain.nearest_hub(g.center());
                let (dx, dy) = w.terrain.hub_dock(hub);
                println!(
                    "tick {:5} galleon {:?} sail {} speed {:.2}  {:.1} from {} dock  sd {:.1}",
                    k,
                    g.center(),
                    g.sail,
                    g.speed_now,
                    g.center().dist(sg_engine::math::v2(dx as f32, dy as f32)),
                    w.terrain.hub_name(hub),
                    w.terrain.sd_at(g.center())
                );
            } else {
                println!("tick {:5} no galleon", k);
            }
        }
    }
}
