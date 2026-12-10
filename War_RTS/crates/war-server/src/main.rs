//! `war-server` — play war-rts in a browser. std::net only, no dependencies.
//!
//!   war-server [--seed N] [--port 7878] [--country N]
//!
//! Then open http://localhost:7878

mod http;
mod json;

use std::fmt::Write as _;
use std::net::TcpListener;

use http::{Request, Response};
use war_core::army::{eta_turns, find_path, Army, ArmyId, Arrival};
use war_core::ledger::{Cause, TurnReport};
use war_core::map::NO_SUB;
use war_core::orders::{Dest, Order, OrderSet, Policy, RegionOrder};
use war_core::render::country_color;
use war_core::supply::Snapshot;
use war_core::worldgen::{generate, GenParams};
use war_core::{ai, turn, CountryId, RegionId, Rules, SubId, Troops, World};

const INDEX: &str = include_str!("../web/index.html");

struct Game {
    w: World,
    player: Option<CountryId>,
    /// Let the AI command the player's country too; the player's own orders still go first.
    auto: bool,
    pending: Vec<Order>,
    last: Option<TurnReport>,
    /// Total dead after each turn, for the chart.
    history: Vec<u64>,
}

impl Game {
    fn new(seed: u64) -> Game {
        Game {
            w: generate(seed, &GenParams::default(), Rules::default()),
            player: None,
            auto: true,
            pending: Vec::new(),
            last: None,
            history: Vec::new(),
        }
    }

    fn end_turn(&mut self) {
        if self.w.winner().is_some() {
            return;
        }
        let mut orders = ai::plan_all(&self.w);
        if let Some(p) = self.player {
            let mine = std::mem::take(&mut self.pending);
            match orders.iter_mut().find(|o| o.country == p) {
                // AI orders first, then the player's: the player's orders win when both touch an army.
                Some(set) if self.auto => {
                    let touched: Vec<ArmyId> = mine.iter().filter_map(order_army).collect();
                    set.orders
                        .retain(|o| order_army(o).is_none_or(|a| !touched.contains(&a)));
                    set.orders.extend(mine);
                }
                _ => {
                    orders.retain(|o| o.country != p);
                    orders.push(OrderSet {
                        country: p,
                        orders: mine,
                    });
                }
            }
        }
        let r = turn::step(&mut self.w, &orders);
        self.history.push(self.w.ledger.total_dead());
        self.last = Some(r);
    }
}

fn order_army(o: &Order) -> Option<ArmyId> {
    match o {
        Order::Move { army, .. } | Order::Detach { army, .. } | Order::Halt { army } => Some(*army),
        _ => None,
    }
}

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port: u16 = arg(&args, "--port", 7878);
    let mut game = Game::new(arg(&args, "--seed", 1u64));
    let c: i64 = arg(&args, "--country", -1);
    if c >= 0 && (c as usize) < game.w.countries.len() {
        game.player = Some(CountryId(c as u16));
    }
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("can't listen on port {port}: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "war-rts: {} countries, {} regions, {} sub-regions",
        game.w.map.countries.len(),
        game.w.map.regions.len(),
        game.w.map.subs.len()
    );
    println!("open http://localhost:{port}");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let Some(req) = http::read_request(&mut stream) else {
            continue;
        };
        let resp = route(&mut game, &req);
        http::write_response(&mut stream, &resp);
    }
}

fn route(g: &mut Game, req: &Request) -> Response {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => Response::ok("text/html; charset=utf-8", INDEX),
        ("GET", "/api/meta") => Response::json(meta(&g.w)),
        ("GET", "/api/raster") => Response::ok("application/octet-stream", raster(&g.w)),
        ("GET", "/api/state") => Response::json(state(g)),
        ("GET", "/api/route") => route_preview(g, req),
        ("POST", "/api/order") => order(g, req),
        ("POST", "/api/end_turn") => {
            let n: u32 = req.num("turns").unwrap_or(1).clamp(1, 520);
            for _ in 0..n {
                g.end_turn();
            }
            Response::json(state(g))
        }
        ("POST", "/api/play_as") => {
            let c: i64 = req.num("country").unwrap_or(-1);
            g.player =
                (c >= 0 && (c as usize) < g.w.countries.len()).then_some(CountryId(c as u16));
            g.pending.clear();
            Response::json(state(g))
        }
        ("POST", "/api/auto") => {
            g.auto = req.get("on") == Some("1");
            Response::json(state(g))
        }
        ("POST", "/api/new") => {
            let seed: u64 = req.num("seed").unwrap_or(1);
            let player = g.player;
            *g = Game::new(seed);
            g.player = player.filter(|c| c.idx() < g.w.countries.len());
            Response::json("{\"ok\":true}".into())
        }
        _ => Response::error(404, "not found"),
    }
}

/// Static map data: countries, regions, sub-regions.
fn meta(w: &World) -> String {
    let mut s = String::with_capacity(1 << 20);
    let _ = write!(
        s,
        "{{\"width\":{},\"height\":{},\"seed\":{},",
        w.map.width, w.map.height, w.seed
    );
    s.push_str("\"countries\":");
    let ids: Vec<usize> = (0..w.map.countries.len()).collect();
    s.push_str(&json::list(&ids, |&id| {
        let c = &w.map.countries[id];
        let col = country_color(w, CountryId(id as u16));
        format!(
            "{{\"name\":{},\"alliance\":{},\"color\":[{},{},{}],\"capital\":{}}}",
            json::string(&c.name),
            c.alliance.0,
            col[0],
            col[1],
            col[2],
            c.capital.0
        )
    }));
    s.push_str(",\"regions\":");
    s.push_str(&json::list(&w.map.regions, |r| {
        format!(
            "{{\"name\":{},\"core\":{},\"capital\":{},\"subs\":{}}}",
            json::string(&r.name),
            r.core.0,
            r.capital.0,
            json::nums(r.subs.iter().map(|x| x.0))
        )
    }));
    // Sub-regions as arrays to keep the payload small:
    // [name, x, y, region, terrain, population_k, industry, steel, oil, food, fort, fortress, core, area]
    s.push_str(",\"subs\":");
    s.push_str(&json::list(&w.map.subs, |r| {
        format!(
            "[{},{},{},{},{},{},{},{},{},{},{},{},{},{}]",
            json::string(&r.name),
            r.x,
            r.y,
            r.region.0,
            json::string(r.terrain.name()),
            r.population_k,
            r.industry,
            r.resources[0],
            r.resources[1],
            r.resources[2],
            r.fort,
            u8::from(r.fortress),
            r.core.0,
            r.area_px
        )
    }));
    s.push_str(",\"adj\":");
    let adj: Vec<String> = (0..w.map.subs.len())
        .map(|i| json::nums(w.map.neighbors(SubId(i as u32)).iter().map(|n| n.0)))
        .collect();
    s.push('[');
    s.push_str(&adj.join(","));
    s.push(']');
    s.push('}');
    s
}

/// The raster, run-length encoded: little-endian u32 pairs (sub id or 0xFFFFFFFF for sea, run length).
fn raster(w: &World) -> Vec<u8> {
    let px = &w.map.pixels;
    let mut out = Vec::with_capacity(px.len());
    let mut i = 0;
    while i < px.len() {
        let v = px[i];
        let mut j = i + 1;
        while j < px.len() && px[j] == v {
            j += 1;
        }
        out.extend_from_slice(&(if v == NO_SUB { u32::MAX } else { v }).to_le_bytes());
        out.extend_from_slice(&((j - i) as u32).to_le_bytes());
        i = j;
    }
    out
}

fn dest_json(d: Option<Dest>) -> String {
    match d {
        None => "null".into(),
        Some(Dest::Sub(s)) => format!("{{\"sub\":{}}}", s.0),
        Some(Dest::Region(r)) => format!("{{\"region\":{}}}", r.0),
    }
}

fn army_json(w: &World, snap: &Snapshot, a: &Army, with_route: bool) -> String {
    let mut s = format!(
        "[{},{},{},{},{},{},{},{}",
        a.id.0,
        a.country.0,
        a.sub.0,
        a.troops.0[0],
        a.troops.0[1],
        a.troops.0[2],
        u8::from(a.garrison),
        dest_json(a.goal)
    );
    if with_route && a.goal.is_some() {
        let al = w.alliance(a.country);
        let eta = eta_turns(&w.map, snap, al, a, w.rules.friendly_move_pct);
        let _ = write!(
            s,
            ",{},{},{}",
            json::nums(a.path.iter().rev().map(|x| x.0)),
            eta,
            u8::from(a.on_arrival == Arrival::Garrison)
        );
    }
    s.push(']');
    s
}

/// Everything that changes turn to turn.
fn state(g: &Game) -> String {
    let w = &g.w;
    let snap = Snapshot::take(w);
    let mut s = String::with_capacity(1 << 20);
    let _ = write!(
        s,
        "{{\"turn\":{},\"player\":{},\"auto\":{},\"winner\":{},\"pending\":{},",
        w.turn,
        g.player.map(|c| c.0 as i64).unwrap_or(-1),
        g.auto,
        w.winner().map(|a| a.0 as i64).unwrap_or(-1),
        g.pending.len()
    );
    let p = w.war_pressure();
    let _ = write!(s, "\"pressure\":[{},{}],", p[0], p[1]);
    let _ = write!(
        s,
        "\"controller\":{},",
        json::nums(w.subs.iter().map(|x| x.controller.0))
    );
    let _ = write!(
        s,
        "\"damage\":{},",
        json::nums(w.subs.iter().map(|x| x.damage))
    );
    let _ = write!(
        s,
        "\"fought\":{},",
        json::nums(
            w.subs
                .iter()
                .enumerate()
                .filter(|(_, x)| x.fought)
                .map(|(i, _)| i)
        )
    );
    let _ = write!(
        s,
        "\"region_owner\":{},",
        json::nums(w.region_owner.iter().map(|c| c.0))
    );
    // Armies: [id, country, sub, inf, arm, at, garrison, goal, (path, eta, garrison_on_arrival)]
    s.push_str("\"armies\":[");
    for (i, a) in w.armies.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&army_json(
            w,
            &snap,
            a,
            Some(a.country) == g.player || a.goal.is_some(),
        ));
    }
    s.push_str("],");
    let troops = w.troops_by_country();
    s.push_str("\"countries\":[");
    for c in 0..w.countries.len() {
        if c > 0 {
            s.push(',');
        }
        let cs = &w.countries[c];
        let e = &cs.econ;
        let dead = w.ledger.dead_of(CountryId(c as u16));
        let _ = write!(
            s,
            "{{\"alive\":{},\"troops\":{},\"dead\":{},\"manpower\":{},\"stock\":{},\"income\":{},\"factory\":{},\"recruited\":{},\"food_short\":{},\"cut_off\":{},\"capital\":{},\"regions\":{},\"mix\":{}}}",
            cs.alive,
            json::nums(troops[c].0),
            dead,
            cs.manpower,
            json::nums(cs.stock),
            json::nums(e.income),
            e.factory,
            e.recruited,
            e.food_short,
            e.cut_off_subs,
            cs.capital.0,
            w.region_owner.iter().filter(|o| o.idx() == c).count(),
            json::nums(cs.mix)
        );
    }
    s.push_str("],");
    let l = &w.ledger;
    let _ = write!(
        s,
        "\"war\":{{\"dead\":{},\"battle\":{},\"encircled\":{},\"isolation\":{},\"starvation\":{},\"battles\":{},\"largest\":{},\"subs_captured\":{},\"regions_captured\":{}}},",
        l.total_dead(),
        l.dead_by_cause(Cause::Battle),
        l.dead_by_cause(Cause::Encircled),
        l.dead_by_cause(Cause::Isolation),
        l.dead_by_cause(Cause::Starvation),
        l.battles,
        l.largest_battle,
        l.subs_captured,
        l.regions_captured
    );
    match &g.last {
        Some(r) => {
            let _ = write!(
                s,
                "\"last\":{{\"battles\":{},\"dead\":{},\"recruited\":{},\"captured\":{},\"regions\":{},\"ms\":{},\"biggest\":{}}},",
                r.battles,
                r.dead,
                r.recruited,
                r.subs_captured,
                r.regions_captured,
                r.turn_micros / 1000,
                json::list(&r.biggest, |b| format!(
                    "{{\"sub\":{},\"units\":{},\"dead\":{},\"winner\":{},\"captured\":{}}}",
                    b.sub.0,
                    b.participants,
                    b.dead,
                    b.winner.map(|x| x as i64).unwrap_or(-1),
                    b.captured
                ))
            );
        }
        None => s.push_str("\"last\":null,"),
    }
    let _ = write!(s, "\"history\":{}", json::nums(g.history.iter().copied()));
    s.push('}');
    s
}

fn dest_from(req: &Request) -> Option<Dest> {
    if let Some(s) = req.num::<u32>("sub") {
        return Some(Dest::Sub(SubId(s)));
    }
    req.num::<u32>("region").map(|r| Dest::Region(RegionId(r)))
}

fn troops_from(req: &Request) -> Option<Troops> {
    Some(Troops::new(
        req.num("inf")?,
        req.num("arm")?,
        req.num("at")?,
    ))
}

/// Route and ETA for an army (or a detachment of it) to a destination, without ordering anything.
fn route_preview(g: &Game, req: &Request) -> Response {
    let w = &g.w;
    let Some(id) = req.num::<u32>("army") else {
        return Response::error(400, "army?");
    };
    let Some(a) = w.army(ArmyId(id)) else {
        return Response::error(404, "no such army");
    };
    let Some(to) = dest_from(req) else {
        return Response::error(400, "sub or region?");
    };
    let troops = troops_from(req).unwrap_or(a.troops);
    let snap = Snapshot::take(w);
    let al = w.alliance(a.country);
    let fp = w.rules.friendly_move_pct;
    match find_path(&w.map, &snap, al, &troops, a.sub, to, fp) {
        None => Response::json("{\"path\":null}".into()),
        Some(path) => {
            let mut sim = a.clone();
            sim.troops = troops;
            sim.path = path.clone();
            sim.progress = 0;
            let eta = eta_turns(&w.map, &snap, al, &sim, fp);
            Response::json(format!(
                "{{\"path\":{},\"eta\":{}}}",
                json::nums(path.iter().rev().map(|x| x.0)),
                eta
            ))
        }
    }
}

/// Queue an order for the player's country. It runs when the turn ends.
fn order(g: &mut Game, req: &Request) -> Response {
    let Some(_player) = g.player else {
        return Response::error(400, "pick a country first");
    };
    let arrival = if req.get("garrison") == Some("1") {
        Arrival::Garrison
    } else {
        Arrival::Hold
    };
    let army = req.num::<u32>("army").map(ArmyId);
    let o = match req.get("kind") {
        Some("move") => match (army, dest_from(req)) {
            (Some(army), Some(to)) => Order::Move {
                army,
                to,
                on_arrival: arrival,
            },
            _ => return Response::error(400, "army and destination needed"),
        },
        Some("detach") => match (army, dest_from(req), troops_from(req)) {
            (Some(army), Some(to), Some(troops)) => Order::Detach {
                army,
                troops,
                to,
                on_arrival: arrival,
            },
            _ => return Response::error(400, "army, troops and destination needed"),
        },
        Some("halt") => match army {
            Some(army) => Order::Halt { army },
            None => return Response::error(400, "army?"),
        },
        Some("region_order") => {
            let Some(r) = req.num::<u32>("region") else {
                return Response::error(400, "region?");
            };
            let policy = match req.get("policy") {
                Some("concentrate") => Policy::Concentrate,
                Some("counter") => Policy::Counter,
                Some("objectives") => Policy::Objectives,
                Some("hold") => Policy::Hold,
                _ => Policy::Even,
            };
            Order::SetRegionOrder {
                region: RegionId(r),
                order: RegionOrder {
                    policy,
                    pins: Vec::new(),
                },
            }
        }
        Some("clear") => {
            g.pending.clear();
            return Response::json("{\"pending\":0}".into());
        }
        _ => return Response::error(400, "kind?"),
    };
    // A newer order for the same army replaces the older one.
    let same_army = |x: &Order| match (x, &o) {
        (Order::Move { army: a, .. }, Order::Move { army: b, .. })
        | (Order::Halt { army: a }, Order::Move { army: b, .. })
        | (Order::Move { army: a, .. }, Order::Halt { army: b })
        | (Order::Halt { army: a }, Order::Halt { army: b }) => a == b,
        _ => false,
    };
    g.pending.retain(|x| !same_army(x));
    g.pending.push(o);
    Response::json(format!("{{\"pending\":{}}}", g.pending.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_round_trips() {
        let p = GenParams {
            width: 320,
            height: 160,
            countries: 4,
            min_landmass_px: 400,
            ..Default::default()
        };
        let w = generate(3, &p, Rules::default());
        let rle = raster(&w);
        let mut out = Vec::new();
        for pair in rle.chunks(8) {
            let v = u32::from_le_bytes(pair[0..4].try_into().unwrap());
            let n = u32::from_le_bytes(pair[4..8].try_into().unwrap());
            let v = if v == u32::MAX { NO_SUB } else { v };
            out.extend(std::iter::repeat_n(v, n as usize));
        }
        assert_eq!(out, w.map.pixels);
    }

    #[test]
    fn player_orders_reach_the_turn() {
        let mut g = Game::new(5);
        g.w = generate(
            5,
            &GenParams {
                width: 320,
                height: 160,
                countries: 4,
                min_landmass_px: 400,
                ..Default::default()
            },
            Rules::default(),
        );
        g.player = Some(CountryId(0));
        let army =
            g.w.armies
                .iter()
                .find(|a| a.country == CountryId(0))
                .unwrap()
                .id;
        let req = Request {
            method: "POST".into(),
            path: "/api/order".into(),
            query: vec![
                ("kind".into(), "halt".into()),
                ("army".into(), army.0.to_string()),
            ],
        };
        let r = route(&mut g, &req);
        assert_eq!(r.status, 200);
        assert_eq!(g.pending.len(), 1);
        g.end_turn();
        assert!(g.pending.is_empty());
        assert_eq!(g.w.turn, 1);
    }
}
