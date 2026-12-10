//! How each saved type is written (see `save/mod.rs` for the macros and the rules).
//!
//! A new struct that's kept on the world needs one line here: `persist_struct!` with its
//! fields (or `patch_struct!` if the seed makes it). A new field on a struct listed here won't
//! compile until it's added to that struct's line, as saved or as `skip`ped.

use super::{patch_struct, persist_enum, persist_listed, persist_struct, In, Out, Persist, Res};
use crate::monsters::{cyclops, ghost_ship, kraken, megalodon, serpent};
use crate::{
    ai, blood, bounty, combat, crafting, crew, damage, diving, economy, factions, fishing, forage, freak, gear, gunnery, holdings, items, pirates, privateers,
    prizes, reef, respawn, sea, sealife, ship, shipyard, skills, terrain, voyage, weather, wildlife, world,
};
use sg_engine::math::{Dir8, Vec2, Vec3};
use sg_engine::Rng;

// ------------------------------------------------------------------------- engine types

persist_struct!(Vec2 { x, y } fallback Vec2::default());
persist_struct!(Vec3 { x, y, z } fallback Vec3::default());

impl Persist for Dir8 {
    fn put(&self, o: &mut Out) {
        o.u8(self.0);
    }
    fn get(i: &mut In) -> Res<Self> {
        Ok(Dir8(i.u8()? % 8))
    }
}

impl Persist for Rng {
    fn put(&self, o: &mut Out) {
        self.state().to_le_bytes().iter().for_each(|&b| o.u8(b));
    }
    fn get(i: &mut In) -> Res<Self> {
        Ok(Rng::from_state(u64::from_le_bytes(i.fixed()?)))
    }
}

// ------------------------------------------------------------------------- goods and skills

persist_listed!(items::Item, items::ALL_ITEMS);
persist_listed!(skills::Skill, skills::ALL_SKILLS);
persist_listed!(wildlife::Beast, wildlife::ALL_BEASTS);
persist_listed!(gear::Bag, gear::ALL_BAGS);
persist_listed!(holdings::Crop, holdings::ALL_CROPS);

/// A store of goods: the goods it holds, by name, with their spoilage.
impl Persist for items::Inv {
    fn put(&self, o: &mut Out) {
        let held: Vec<(items::Item, u32, f32)> =
            items::ALL_ITEMS.iter().map(|&it| (it, self.0[it as usize], self.1[it as usize])).filter(|&(_, n, r)| n > 0 || r != 0.0).collect();
        held.put(o);
    }
    fn get(i: &mut In) -> Res<Self> {
        let mut inv = items::Inv::new();
        for (it, n, r) in Vec::<(items::Item, u32, f32)>::get(i)? {
            inv.0[it as usize] = n;
            inv.1[it as usize] = r;
        }
        Ok(inv)
    }
    fn fallback() -> Option<Self> {
        Some(items::Inv::new())
    }
}

/// Experience in each skill, by name.
impl Persist for skills::Skills {
    fn put(&self, o: &mut Out) {
        let xp: Vec<(skills::Skill, u32)> = skills::ALL_SKILLS.iter().map(|&s| (s, self.xp[s as usize])).filter(|&(_, x)| x > 0).collect();
        xp.put(o);
    }
    fn get(i: &mut In) -> Res<Self> {
        let mut s = skills::Skills::default();
        for (k, x) in Vec::<(skills::Skill, u32)>::get(i)? {
            s.xp[k as usize] = x;
        }
        Ok(s)
    }
    fn fallback() -> Option<Self> {
        Some(skills::Skills::default())
    }
}

// ------------------------------------------------------------------------- ships at sea

persist_enum!(ship::HullKind { Longboat, Cutter, Lugger, Sloop, Schooner, Brigantine, Frigate, Galleon });
persist_enum!(ship::Faction { Player, Pirate, Merchant, Crown, Hunter });
persist_enum!(ship::Ammo { Round, Chain, Grape });

persist_struct!(ship::Ship {
    id,
    kind,
    faction,
    name,
    captain,
    pos,
    facing,
    prev_pos,
    prev_facing,
    sail,
    hull_hp,
    sails_hp,
    crew,
    hold,
    ammo,
    reload,
    move_acc,
    drift_acc,
    leeway_acc,
    turn_cd,
    way,
    swing_from,
    swing_len,
    swing_age,
    heading,
    free,
    rudder,
    ctl_helm,
    ctl_heading,
    sub,
    prev_exact,
    prev_step,
    prev_heading,
    prev_turn,
    speed_now,
    cover,
    lane_flag,
    sinking,
    boarding,
    last_hit_tick,
    last_hit_by,
    fed,
    alive,
    derelict,
    ttl,
    aground_cd,
    ctl_turn,
    ctl_fire,
    band,
    company,
    damage,
    ram_cd,
    heel,
    lift,
    refits,
    guns,
    plate,
});

persist_struct!(damage::Damage { scars, fire, list, acc_hull, acc_sail, count });
persist_struct!(damage::Scar { kind, u, side, z, size, mast, seed });
persist_enum!(damage::ScarKind { Hole, Breach, Stove, Rail, Sucker, Sail, Scorch });

persist_struct!(ai::Ai {
    ship,
    role,
    target,
    ignore_player_until,
    provoked,
    leader,
    goal,
    path,
    path_i,
    wait,
    stage,
    stuck,
    lost_target,
    last_pos,
    hold_fire,
    hub
});
persist_enum!(ai::Role { Pirate, Merchant, Hauler, LaneEscort, Escort, Longboat, Rover, Consort, Hunter, Privateer });

persist_struct!(gunnery::Ball { id, volley, shooter, faction, target, ammo, guns, pos, vel, weight, bounces, through, scored, ghost, age, path, dead });
persist_struct!(combat::Volley { id, shooter, target, origin, dir, aim, balls, left, hits, short, over, wide, waterline, last });

persist_struct!(world::Boarding { a, b, ticks, a0, b0, fight });
persist_struct!(world::DeckFight { melee, names, hands_each, hands_per_cut });
persist_struct!(world::Wreck { pos, stash, ttl, name });
persist_struct!(world::Crate { pos, items, ttl, seed });
persist_struct!(weather::FogBank { pos, r, wave });
persist_struct!(weather::Storm { pos, vel, r });

// ------------------------------------------------------------------------- the sea and its weather

patch_struct!(sea::Sea {
    wind, force, force_target, swells, chop_h, chop, chop_blend, gust_off, prev_gust_off, storm, wind_timer, force_timer,
} patch { freaks } unsaved { wall, open, cur, seed });
persist_struct!(sea::Swell { angle, h, waves });
persist_struct!(sea::Chop { waves });
persist_struct!(sea::Wave { kdir, omega, frac, phase });

patch_struct!(freak::Freaks { whirlpools, rogues, squalls, now, rng, carry } unsaved { on, rarity, capsize });
persist_struct!(freak::Whirlpool { pos, r, depth, spin, born, life });
persist_struct!(freak::Rogue { origin, dir, h, half_len, born, life, struck });
persist_struct!(freak::Squall { origin, vel, r, peak, born, life, hit });

// ------------------------------------------------------------------------- the land

// Of the terrain only the islands' stock and owners and the props put up since change; the
// rest comes from the seed.
patch_struct!(terrain::Terrain { props } patch { islands } unsaved { atlas, h, crown_sd, lane, current, currents, hubs, harbors, biome, zone, towns });
patch_struct!(terrain::Island { stock, owner, battery_reload } unsaved {
    name, center, radius, kind, deposits, max_stock, dock, wave, region, crown, biome, shape, orient, landform, seed,
});
persist_enum!(terrain::Owner { Unclaimed, Crown, Player, Npc(a) });
persist_struct!(terrain::Prop { pos, kind, island });
persist_enum!(terrain::PropKind {
    Palm, Pine, Oak, Rock, Shrub, Reeds, Cactus,
    House { w, d, h, wall, roof, face },
    Store { w, d, face, roof },
    Lighthouse,
    Buoy { red },
    Pier { len, dir },
});

patch_struct!(forage::Land { trees, rocks, animals, plots, fruit, walker_at, dread, brawl, dropped, rng } patch { forage } unsaved { veins });
patch_struct!(forage::Forage { gone_until } unsaved { pos, thing, angle, size });
persist_struct!(forage::Animal { kind, island, pos, prev, heading, hp, home, dead_until, snared_until, fury_until, bite_cd, stuck, timer } skip { bristle = 0, defending = false });
persist_struct!(forage::Dropped { pos, thing, wear });
persist_struct!(forage::Plot { pos, island, compost, sown });
persist_struct!(forage::FruitTree { fruit, left, next });
persist_enum!(wildlife::Brawl { Turns { i, charge }, Bites { i, dmg }, Warns { i } });

persist_enum!(forage::Thing {
    Branch, Stone, Grass, StoneAxe, Berries, Meat, Produce, Wheelbarrow, Apple, Coconut, Limes, Hide, SaltedMeat, IronAxe, Sword, Bow, Spear,
    StonePick, IronPick, Fur, Bolas, SteelPick, Leather, Sealskin, ScaledHide, WoodAxe, WoodPick, Spyglass,
    Goods(item),
});

persist_struct!(crafting::Workshops { sites });
persist_struct!(crafting::Site { station, island, pos, crown });
persist_enum!(crafting::Station { Hand, Smith, Tannery, Forge });
persist_enum!(crafting::Armor { Cloth, Hide, Fur, Scale, Bronze, Mail, Plate, DeepPlate });
persist_struct!(shipyard::Project { hub, kind, name, delivered });

// ------------------------------------------------------------------------- monsters and wild things

persist_struct!(kraken::Kraken { target, hp, phase, side, offset, last_volley, at, hold, repel });
persist_enum!(kraken::Phase { Rising(t), Gripping(t), Diving(t), Dying(t) });
persist_enum!(kraken::Hold { One(t), Reaching(t), Both(t) });

persist_struct!(serpent::Serpent { target, hp, phase, pos, prev, heading, prev_heading, orbit, spin, side, along, strikes, run, buck, ran, last_volley, at });
persist_enum!(serpent::Phase { Surfacing(t), Stalking(t), Rearing(t), Striking(t), Sounding(t), Running(t), Fleeing(t), Dying(t) });

persist_struct!(cyclops::Giants { cyclops, boulders, missiles, uprooted, you_hp, hurt, slain, knockouts, send_off, next_id, rng });
persist_struct!(cyclops::Cyclops { island, pos, prev, heading, hp, act, held, aim, struck_at, bored, stamped });
persist_enum!(cyclops::Act { Waking(t), Seek, Lift(t), Uproot { prop, pump, t }, Windup(t), Recover(t), Stomp(t), Leaving(t), Dying(t) });
persist_enum!(cyclops::Held { Rock(size), Tree(prop) });
persist_enum!(cyclops::Size { Big, Small });
persist_struct!(cyclops::Boulder { id, pos, size, island, left, seed });
persist_struct!(cyclops::Missile { what, from, to, t, dur });

persist_struct!(ghost_ship::Ghosts { ship, lull, sightings, rng });
persist_struct!(ghost_ship::GhostShip { phase, pos, prev, heading, turn, volleys_left, fired, idle, told_ghost, told_real });
persist_enum!(ghost_ship::Phase { Horns(t), Rising(t), Firing(t), Lingering(t), Fading(t) });

persist_struct!(megalodon::Megalodons { beast, called, lull, slain, ships_taken, rng });
persist_struct!(megalodon::Megalodon { pos, prev, heading, prev_heading, hp, phase, prey, goal, spin, orbit, kills, age, spurned, shy, last_volley, seed });
persist_enum!(megalodon::Phase { Rising(t), Roaming, Feeding(t), Stalking(t), Charging(t), Striking(t), Sounding(t), Leaving(t), Dying(t) });
persist_enum!(megalodon::Prey { Ship(id), Swimmer });

persist_struct!(blood::Blood { slicks, swimmer_bleed, next_seed });
persist_struct!(blood::Slick { pos, amount, born, seed });

persist_struct!(sealife::Creature { kind, pos, prev, heading, prev_heading, phase, seed, around, ring, slot, ttl });
persist_enum!(sealife::Kind { Whale, Dolphin, Shark });

persist_struct!(fishing::Fishery { spots, anchor, rod, hauled, landed, enabled, next_id, cd, rng });
persist_struct!(fishing::FishingSpot { id, pos, kind, stock, max_stock, ttl, born, scatter });
persist_struct!(fishing::Anchor { ship, spot, down, lines });
persist_enum!(fishing::Shoal { Mackerel, Tuna, Swordfish });
persist_enum!(fishing::Rod { Stowed, Cast(t), Bite(t) });

persist_struct!(diving::Diver { swimming, under, pos, breath, hurt, blackouts, pearls, drift });
persist_struct!(reef::Reef { rng, life, picked });
persist_struct!(reef::Swimmer { kind, pos, prev, heading, prev_heading, lift, hp, seed, home, fleeing, cooldown, phase });
persist_enum!(reef::Fauna { ReefFish, Grouper, Crab, Octopus, Eel, Ray, Turtle, Jellyfish, Shark });

// ------------------------------------------------------------------------- the captain

persist_struct!(world::Captain { name, skills, charms, storage, home, hangar, courier_ready, objectives, ships_sunk, ships_lost, pack, exp });
persist_enum!(world::Charm { SeaGlass, CompassRose });
persist_struct!(world::StoredShip { hub, kind, name, hold, hull_hp, sails_hp, refits, guns, plate });
persist_struct!(forage::Pack { slots, rot, bag, quiver, armor, headdress, headdress_on, glass, wear });
persist_struct!(world::Cove { island, warehouse });
persist_enum!(world::DockSite { Hub(h), Cove(i) });
persist_enum!(world::PlayerState { Sailing, Docked(site), Ashore(island), Captive { captor, ransom }, Captor { prisoner } });
persist_enum!(world::Work { Gather(i), Dive(i), Fish, Shoal(id) });

persist_struct!(economy::Board { offers, history, next_id, crown_tax, local });
persist_struct!(economy::Offer { id, poster, give, give_lot, want, want_lot, lots, expires });
persist_struct!(economy::Trade { a, a_qty, b, b_qty, tick });
persist_enum!(economy::Poster { Npc(name), Player });

persist_struct!(crew::Crew { mates, discontent, order, mutiny, earned, haul, stones, landing, warned, next_name });
persist_struct!(crew::Mate { name, satiety, shirt, ashore });
persist_struct!(crew::Shore { island, pos, prev, heading, target, knap });
persist_enum!(crew::Order { StayAboard, MakeShot, Farm });
persist_struct!(crew::Mutiny { you_hp, men, swing_cd, guard, last, start, struck, thrown });
persist_struct!(crew::Mutineer { mate, dist, hp, cd, windup, stagger, shafts });

persist_struct!(voyage::Voyage { station, course, anchor });
persist_enum!(voyage::Station { Helm, Deck, Overboard });
persist_struct!(voyage::Course { dest, nav, fails });
persist_struct!(voyage::Destination { name, at, goal });

// ------------------------------------------------------------------------- holdings, pirates, the Crown

patch_struct!(holdings::Estate { holdings, raids, raid_cd, fleet, order } unsaved { cfg });
persist_struct!(holdings::Holding { island, fields, stockade, battery, claimed, raided });
persist_struct!(holdings::Field { pos, crop, sown });
persist_struct!(holdings::Raid { band, ship, island, started, landed });
persist_enum!(holdings::FleetOrder { Follow, Guard(island) });

persist_struct!(pirates::Band { id, name, color, hub, home, members, build, settled, hands });
persist_struct!(pirates::Member { ship, stage, best_d, stall });
persist_enum!(pirates::Stage { Mustering, Outbound, Patrol, Returning, Swapping, Recruiting, Refitting, Repairing });
persist_struct!(pirates::Build { for_ship, kind, name, site, angle, out, started, ticks });
persist_struct!(pirates::Muster { ship, walk, row, n, start, ticks });
persist_struct!(pirates::Swept { at, out, angle, kind, progress, start });

patch_struct!(prizes::Prizes { intents, log } unsaved { cfg });
persist_struct!(prizes::Intent { band, target, aim, since, grappled, seen });
persist_enum!(prizes::Aim { Sink, Take });
persist_struct!(prizes::PrizeLog { aimed_take, aimed_sink, gave_up, struck, repelled, kept, scuttled, pressed, drafted, recruited, laid_up });

patch_struct!(factions::Factions { alliances, wars, flares, next_id, rng, log } unsaved { cfg });
persist_struct!(factions::Alliance { id, name, color, bands });
persist_struct!(factions::Flare { band, alliance, pos, attacker, tick, answered });
persist_struct!(factions::FactionLog { alliances, joined, wars, flares, answered, mutinies, broke_away, left, dissolved, biggest });

patch_struct!(bounty::Outpost { logged, bounties, settled, finished, next_id, rng } unsaved { cfg });
persist_struct!(bounty::Bounty { id, band, band_name, island, hub, posted, purse, hunters });
persist_struct!(bounty::Settled { band_name, island, by_you, paid, tick });

patch_struct!(privateers::CrownSupply { stores, orders, companies, next_id, rng, log } unsaved { cfg });
persist_struct!(privateers::Order { id, hub, item, qty, filled, posted, runner });
persist_struct!(privateers::Company { id, name, color, hub, credit, fleet, build, wars, at_war_with_you, next_sortie });
persist_struct!(privateers::CompanyShip { kind, name, captain, ship, task });
persist_enum!(privateers::Task { Idle, Supply { order, item, source, carried, leg }, Hunt { band, until }, HuntYou { until } });
persist_enum!(privateers::Leg { Outbound, Loading(n), Homebound });
persist_struct!(privateers::Keel { kind, name, bill, slip_left });
persist_struct!(privateers::War { band, since, by_band });
persist_struct!(privateers::SupplyLog { orders, filled_by_you, runs, delivered, launched, lost, wars_declared, wars_by_bands, lapsed });

patch_struct!(respawn::Afterlife { contests, lost, log, rng, contest_cd } unsaved { cfg });
persist_struct!(respawn::Contest { island, opened, until, contenders, held });
persist_struct!(respawn::Contender { band, ship, since, landed });
persist_struct!(respawn::LostShip { id, name, taken_by, when });
persist_struct!(respawn::AfterlifeLog { deaths, contested, contenders, reclaimed, taken, abandoned, ships_lost, ships_retaken, ships_sunk });
