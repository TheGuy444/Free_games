//! Headless captures of the inventory screen: the captain and their gear on the left, the
//! pack and the tools at hand in the middle, crafting on the right.
//! `cargo run --release --example invshots -- out_dir`
use saltgrave::forage::Thing;
use saltgrave::items::Item;
use saltgrave::render::{RENDER_H, RENDER_W};
use saltgrave::Game;
use sg_engine::{App, Canvas, Input, Key};
use std::fs;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("invshots".into());
    fs::create_dir_all(&dir).unwrap();
    let mut g = Game::new(7);
    let mut cv = Canvas::new(RENDER_W, RENDER_H);
    let mut inp = Input::default();
    let frame = |g: &mut Game, inp: &mut Input, cv: &mut Canvas, keys: &[Key]| {
        for k in keys {
            inp.set(*k, true);
        }
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
        for k in keys {
            inp.set(*k, false);
        }
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
    };
    let shot = |g: &mut Game, inp: &Input, cv: &mut Canvas, name: &str| {
        g.frame(inp, 1.0 / 60.0, cv);
        let png = sg_engine::png::encode_rgb(RENDER_W as u32, RENDER_H as u32, &cv.px);
        fs::write(format!("{}/{}.png", dir, name), png).unwrap();
        println!("wrote {}", name);
    };
    g.start_playing();
    for _ in 0..10 {
        frame(&mut g, &mut inp, &mut cv, &[]);
    }
    // a fresh captain: a few things picked up
    for t in [Thing::Branch, Thing::Branch, Thing::Grass, Thing::Stone] {
        g.world.captain.pack.put_back(t);
    }
    frame(&mut g, &mut inp, &mut cv, &[Key::K]);
    shot(&mut g, &inp, &mut cv, "i01_fresh_captain");
    frame(&mut g, &mut inp, &mut cv, &[Key::K]);

    // a well-found one: mail, a rucksack, the headdress on, a full kit
    let w = &mut g.world;
    w.captain.exp = saltgrave::skills::xp_for_level(9);
    let p = &mut w.captain.pack;
    p.bag = Some(saltgrave::gear::Bag::SailclothRucksack);
    p.armor = Some(saltgrave::crafting::Armor::Mail);
    p.headdress = true;
    p.headdress_on = true;
    p.glass = 2;
    p.quiver = 24;
    p.slots.clear();
    for t in [
        Thing::IronAxe,
        Thing::IronPick,
        Thing::Sword,
        Thing::Spear,
        Thing::Bow,
        Thing::Bolas,
        Thing::Meat,
        Thing::Meat,
        Thing::SaltedMeat,
        Thing::Hide,
        Thing::Hide,
        Thing::Leather,
        Thing::Fur,
        Thing::Berries,
        Thing::Apple,
        Thing::Grass,
        Thing::Grass,
        Thing::Branch,
        Thing::Stone,
        Thing::Goods(Item::Salt),
        Thing::Goods(Item::Iron),
    ] {
        p.slots.push(t);
    }
    p.wear.insert(Thing::IronAxe, 70);
    frame(&mut g, &mut inp, &mut cv, &[Key::K]);
    // point at a pack slot so its line shows
    inp.set_pointer(Some((215.0 / 640.0, 50.0 / 360.0)));
    shot(&mut g, &inp, &mut cv, "i02_geared_up");
    frame(&mut g, &mut inp, &mut cv, &[Key::K2]);
    inp.set_pointer(Some((30.0 / 640.0, 190.0 / 360.0)));
    shot(&mut g, &inp, &mut cv, "i03_by_hand_tab");
}
