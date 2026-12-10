//! Black Ledger: a narrative covert-ops sim.
//! Zero dependencies: the game runs in Rust and serves its UI to your browser on localhost.

mod data;
mod game;

use data::*;
use game::*;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const INDEX: &str = include_str!("../ui/index.html");

/// Quote and escape a string as JSON.
fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => { let _ = write!(o, "\\u{:04x}", c as u32); }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn arr<T>(items: &[T], f: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(f).collect::<Vec<_>>().join(","))
}

fn reports_json(r: &[Report]) -> String {
    arr(r, |r| format!("{{\"title\":{},\"good\":{},\"text\":{}}}", js(&r.title), r.good, js(&r.text)))
}

/// The whole view the UI needs, as JSON.
fn view(g: &Game, extra: &str) -> String {
    let mut o = String::new();
    let _ = write!(o, "{{\"setup\":{},\"difficulty\":{},\"agenda\":{},\"power\":{},\"files\":{},\"blackBudget\":{},\"moved\":{}",
        g.setup, js(DIFFICULTY[g.difficulty].0), js(AGENDAS[g.agenda].0), g.power, g.files, g.black_budget, g.moved == g.turn);
    let p = &g.president;
    let _ = write!(o, ",\"president\":{{\"name\":{},\"party\":{},\"favor\":{},\"approval\":{},\"insured\":{}}}",
        js(&p.name), js(p.party.name()), p.favor, p.approval, p.insured);
    let base = DIFFICULTY[g.difficulty].1;
    let checks: Vec<String> = (0..4).map(|c| format!("{{\"name\":{},\"desc\":{},\"strength\":{},\"base\":{}}}", js(CHECKS[c].0), js(CHECKS[c].1), g.checks[c], base[c])).collect();
    let _ = write!(o, ",\"checks\":[{}]", checks.join(","));
    let moves: Vec<String> = MOVES.iter().enumerate().map(|(i, m)| format!("{{\"label\":{},\"desc\":{},\"cost\":{},\"capital\":{},\"files\":{},\"favor\":{},\"risk\":{},\"block\":{}}}",
        js(m.label), js(m.desc), m.cost, m.capital, m.files, m.favor, m.risk, g.move_block(i).map_or("null".into(), |b| js(&b)))).collect();
    let _ = write!(o, ",\"moves\":[{}]", moves.join(","));
    let news = arr(&g.news, |n| format!("{{\"turn\":{},\"month\":{},\"outlet\":{},\"headline\":{},\"body\":{}}}", n.turn, js(&month_name(n.turn)), n.outlet, js(&n.headline), js(&n.body)));
    let deeds = arr(&g.deeds, |d| format!("{{\"good\":{},\"who\":{},\"what\":{},\"month\":{},\"used\":{}}}", d.good, js(&d.who), js(&d.what), js(&month_name(d.turn)), d.used));
    let _ = write!(o, ",\"deeds\":{},\"presDebt\":{}", deeds, g.pres_debt);
    let _ = write!(o, ",\"news\":{},\"outlets\":{}", news, arr(OUTLETS, |x| format!("{{\"name\":{},\"slant\":{}}}", js(x.0), js(x.1))));
    let _ = write!(o, ",\"difficulties\":{},\"agendas\":{}", arr(DIFFICULTY, |d| js(d.0)), arr(AGENDAS, |a| format!("{{\"name\":{},\"desc\":{}}}", js(a.0), js(a.1))));
    let _ = write!(o, ",\"turn\":{},\"term\":{},\"month\":{},\"budget\":{},\"capital\":{},\"exposure\":{},\"patience\":{},\"method\":{},\"safety\":{}",
        g.turn.min(TERM), TERM, js(&month_name(g.turn.min(TERM))), g.budget, g.capital, g.exposure, g.patience, g.method, g.safety);
    let nations = arr(&g.nations, |n| {
        let d = &NATIONS[n.def];
        let ops = g.active.iter().filter(|a| a.op.nation == n.def).count();
        let pup = g.puppets.iter().rev().find(|p| p.nation == n.def && !p.done).map_or("null".into(), |p| js(ARCHETYPES[p.arch].title));
        let target = g.plan.as_ref().map_or(false, |p| p.nation == n.def && p.ends.is_some());
        let rel = ["Ally", "Friendly", "Neutral", "Rival", "At war"][g.rel(n.def) as usize];
        let arcs = g.runs.iter().filter(|r| !r.done && (r.n == n.def || r.m == n.def)).count();
        format!("{{\"id\":{},\"name\":{},\"c\":{},\"r\":{},\"size\":{},\"stab\":{},\"align\":{},\"host\":{},\"threat\":{},\"note\":{},\"ops\":{},\"leader\":{},\"puppet\":{},\"target\":{},\"war\":{},\"rel\":{},\"arcs\":{}}}",
            js(d.id), js(d.name), d.c, d.r, d.size, n.stab, n.align, n.host, n.threat, js(d.note), ops, js(&g.leader_line(n.def)), pup, target, n.war, js(rel), arcs)
    });
    let _ = write!(o, ",\"nations\":{}", nations);
    let plan = match &g.plan {
        Some(p) if p.ends.is_some() => format!("{{\"nation\":{},\"rig\":{},\"pick\":{},\"returnsIn\":{}}}", js(NATIONS[p.nation].name), p.rig, js(&p.cands[p.pick]), p.ends.unwrap() - g.turn),
        _ => "null".into(),
    };
    let fall = arr(&g.fallguys, |f| format!("{{\"name\":{},\"role\":{},\"what\":{},\"fate\":{}}}", js(&f.name), js(&f.role), js(&f.what), js(&f.fate)));
    let pups = arr(&g.puppets, |p| format!("{{\"name\":{},\"nation\":{},\"kind\":{},\"month\":{},\"done\":{}}}", js(&p.name), js(NATIONS[p.nation].name), js(ARCHETYPES[p.arch].title), js(&month_name(p.turn)), p.done));
    let case = match &g.case {
        Some(c) => format!("{{\"ag\":{},\"evidence\":{},\"drift\":{},\"acted\":{},\"since\":{},\"exhibits\":{},\"untouchable\":{}}}",
            js(&c.ag), c.evidence, c.drift.max(0), c.acted == g.turn, js(&month_name(c.opened)),
            arr(&c.exhibits, |e| format!("{{\"month\":{},\"what\":{},\"pts\":{}}}", js(&month_name(e.0)), js(&e.1), e.2)),
            g.checks[IG] == 0 && g.checks[OVERSIGHT] == 0),
        None => "null".into(),
    };
    let cm: Vec<String> = CASE_MOVES.iter().enumerate().map(|(i, m)| format!("{{\"label\":{},\"desc\":{},\"cost\":{},\"files\":{},\"capital\":{},\"favor\":{},\"risk\":{},\"block\":{}}}",
        js(m.0), js(m.1), m.2, m.3, m.4, m.5, m.6, g.case_block(i).map_or("null".into(), |b| js(&b)))).collect();
    let mut runs: Vec<&Run> = g.runs.iter().collect();
    runs.sort_by_key(|r| (r.done, -r.started));
    let runs = arr(&runs, |r| format!("{{\"title\":{},\"places\":{},\"done\":{},\"nextIn\":{},\"since\":{},\"history\":{}}}",
        js(&g.run_title(r)), arr(&g.run_places(r), |p| js(p)), r.done, g.run_next(r).unwrap_or(-1), js(&month_name(r.started)),
        arr(&r.history, |h| format!("{{\"month\":{},\"text\":{}}}", js(&month_name(h.0)), js(&h.1)))));
    let _ = write!(o, ",\"runs\":{}", runs);
    let members: Vec<String> = g.congress.iter().enumerate().map(|(i, m)| {
        let blocks: Vec<String> = (0..CONGRESS_MOVES.len()).map(|k| g.congress_block(i, k).map_or("null".into(), |b| js(&b))).collect();
        let arcs = g.runs.iter().filter(|r| !r.done && (r.c == i || r.d == i)).count();
        format!("{{\"i\":{},\"name\":{},\"title\":{},\"senate\":{},\"party\":{},\"state\":{},\"role\":{},\"mood\":{},\"clout\":{},\"term\":{},\"termMonth\":{},\"donor\":{},\"dirt\":{},\"clean\":{},\"committee\":{},\"chair\":{},\"challenger\":{},\"backed\":{},\"owes\":{},\"blocks\":[{}],\"arcs\":{}}}",
            i, js(&m.name), js(&m.title()), m.senate, js(m.party.name()), js(&m.state), js(&m.role), m.mood, m.clout, m.term,
            js(&if m.term <= TERM { month_name(m.term) } else { String::new() }), js(&m.donor),
            if m.known { m.secret.as_ref().map_or("null".into(), |x| js(x)) } else { "null".into() }, m.known && m.secret.is_none(),
            m.committee, m.chair, js(&m.challenger), m.backed, m.owes, blocks.join(","), arcs)
    }).collect();
    let former = arr(&g.former, |f| format!("{{\"who\":{},\"why\":{},\"month\":{}}}", js(&f.0), js(&f.1), js(&month_name(f.2))));
    let _ = write!(o, ",\"congress\":[{}],\"former\":{},\"congressMoves\":{},\"cmoved\":{},\"committeeMood\":{}", members.join(","), former,
        arr(CONGRESS_MOVES, |m| format!("{{\"label\":{},\"desc\":{}}}", js(m.0), js(m.1))), g.cmoved == g.turn, g.committee_mood());
    let _ = write!(o, ",\"case\":{},\"caseMoves\":[{}],\"agName\":{},\"stands\":{}", case, cm.join(","), js(g.ag_name()), g.stands);
    let _ = write!(o, ",\"plan\":{},\"fallguys\":{},\"puppets\":{},\"planCost\":[{},{}],\"deputy\":{}", plan, fall, pups, REMOVE_COST, RIG_COST, js(g.deputy()));
    let teams: Vec<String> = g.teams.iter().enumerate().map(|(i, t)| {
        let d = t.d();
        let dep = g.active.iter().find(|a| a.team == i).map(|a| format!("{} in {}", OPS[a.op.tpl].name, NATIONS[a.op.nation].name));
        format!("{{\"i\":{},\"id\":{},\"name\":{},\"leader\":{},\"spec\":{},\"skill\":{},\"morale\":{},\"consc\":{},\"ready\":{},\"down\":{},\"deployed\":{}}}",
            i, js(d.id), js(d.name), js(&t.leader), js(spec_name(d.spec)), t.skill, t.morale, t.consc, g.team_ready(i), (t.down - g.turn).max(0),
            dep.map_or("null".into(), |s| js(&s)))
    }).collect();
    let _ = write!(o, ",\"teams\":[{}]", teams.join(","));
    let offers = arr(&g.offers, |op| {
        let d = &OPS[op.tpl];
        let odds: Vec<String> = (0..g.teams.len()).map(|t| format!("[{},{}]", g.odds(op, false, Some(t)), g.odds(op, true, Some(t)))).collect();
        format!("{{\"uid\":{},\"name\":{},\"nation\":{},\"nationId\":{},\"brief\":{},\"clean\":{},\"dirty\":{},\"cost\":{},\"dirtyCost\":{},\"dur\":{},\"exp\":{},\"spec\":{},\"pres\":{},\"expiresIn\":{},\"odds\":[{}]}}",
            op.uid, js(d.name), js(NATIONS[op.nation].name), js(NATIONS[op.nation].id), js(&d.brief.replace("{n}", NATIONS[op.nation].name)),
            js(d.clean), js(d.dirty), g.op_cost(op, false), g.op_cost(op, true), d.dur, d.exp, js(spec_name(d.spec)), op.pres, op.expires - g.turn, odds.join(","))
    });
    let _ = write!(o, ",\"offers\":{}", offers);
    let active = arr(&g.active, |a| format!("{{\"name\":{},\"nation\":{},\"team\":{},\"dirty\":{},\"returnsIn\":{}}}",
        js(OPS[a.op.tpl].name), js(NATIONS[a.op.nation].name), js(TEAMS[g.teams[a.team].def].name), a.dirty, a.ends - g.turn));
    let _ = write!(o, ",\"active\":{}", active);
    match &g.story {
        Some(s) => { let _ = write!(o, ",\"story\":{{\"reporter\":{},\"outlet\":{},\"headline\":{},\"op\":{},\"nation\":{},\"level\":{},\"progress\":{},\"locked\":{},\"open\":{},\"acted\":{},\"intel\":{}}}",
            js(&s.reporter), js(OUTLETS[s.outlet].0), js(&s.headline), js(&s.op), js(&s.nation), s.level, s.progress.max(0), s.locked, s.open, s.acted == g.turn, s.intel); }
        None => o.push_str(",\"story\":null"),
    }
    let rungs: Vec<String> = RUNGS.iter().enumerate().map(|(i, r)| format!("{{\"label\":{},\"desc\":{},\"odds\":{},\"cost\":{},\"capital\":{},\"team\":{}}}", js(r.label), js(r.desc), g.rung_odds(i), r.cost, r.capital, r.team)).collect();
    let rungs = format!("[{}]", rungs.join(","));
    let _ = write!(o, ",\"rungs\":{}", rungs);
    match g.scene_view() {
        Some(v) => { let _ = write!(o, ",\"scene\":{{\"title\":{},\"speaker\":{},\"role\":{},\"body\":{},\"choices\":{},\"enabled\":{}}}",
            js(&v.title), js(&v.speaker), js(&v.role), js(&v.body), arr(&v.choices, |c| js(c)), arr(&v.enabled, |b| b.to_string())); }
        None => o.push_str(",\"scene\":null"),
    }
    match g.ending() {
        Some((t, x, ep, met)) => { let _ = write!(o, ",\"ending\":{{\"title\":{},\"text\":{},\"ep\":{},\"agendaMet\":{},\"survived\":{}}}", js(&t), js(&x), arr(&ep, |e| js(e)), met, g.over == Some(Over::Term)); }
        None => o.push_str(",\"ending\":null"),
    }
    let log = arr(&g.log[..g.log.len().min(40)], |l| format!("{{\"turn\":{},\"month\":{},\"text\":{},\"tone\":{}}}", l.turn, js(&month_name(l.turn)), js(&l.text), js(l.tone)));
    let _ = write!(o, ",\"log\":{}{}}}", log, extra);
    o
}

fn query(q: &str, key: &str) -> Option<i64> {
    q.split('&').find_map(|kv| {
        let mut it = kv.splitn(2, '=');
        if it.next()? == key { it.next()?.parse().ok() } else { None }
    })
}

fn seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1
}

fn handle(g: &mut Game, path: &str, q: &str) -> (&'static str, String) {
    let err = |m: &str| format!(",\"error\":{}", js(m));
    let extra = match path {
        "/" | "/index.html" => return ("text/html; charset=utf-8", INDEX.to_string()),
        "/favicon.ico" => return ("image/x-icon", String::new()),
        "/api/state" => String::new(),
        "/api/new" => { *g = Game::new(seed(), query(q, "d").unwrap_or(1).max(0) as usize, query(q, "a").unwrap_or(0).max(0) as usize, false); String::new() }
        "/api/move" => match g.power_move(query(q, "i").unwrap_or(-1).max(0) as usize) {
            Ok(t) => format!(",\"result\":{{\"title\":\"Power move\",\"text\":{}}}", js(&t)), Err(e) => err(&e) },
        "/api/end" => match g.end_turn() { Ok(r) => format!(",\"reports\":{}", reports_json(&r)), Err(e) => err(&e) },
        "/api/launch" => {
            let (uid, dirty, team) = (query(q, "uid").unwrap_or(-1), query(q, "dirty").unwrap_or(0) == 1, query(q, "team").unwrap_or(-1));
            match g.launch(uid as u32, dirty, team.max(0) as usize) { Ok(()) => String::new(), Err(e) => err(&e) }
        }
        "/api/plan" => match g.start_plan(query(q, "n").unwrap_or(-1).max(0) as usize, query(q, "rig").unwrap_or(0) == 1) { Ok(()) => String::new(), Err(e) => err(&e) },
        "/api/case" => match g.case_move(query(q, "i").unwrap_or(-1).max(0) as usize) {
            Ok(t) => format!(",\"result\":{{\"title\":\"The case\",\"text\":{}}}", js(&t)), Err(e) => err(&e) },
        "/api/congress" => match g.congress_move(query(q, "m").unwrap_or(-1).max(0) as usize, query(q, "a").unwrap_or(-1).max(0) as usize) {
            Ok(t) => format!(",\"result\":{{\"title\":\"Congress\",\"text\":{}}}", js(&t)), Err(e) => err(&e) },
        "/api/cover" => match g.cover(query(q, "i").unwrap_or(-1).max(0) as usize) {
            Ok(t) => format!(",\"result\":{{\"title\":\"Press desk\",\"text\":{}}}", js(&t)), Err(e) => err(&e) },
        "/api/choose" => {
            let title = g.scene_view().map(|v| v.title).unwrap_or_default();
            match g.choose(query(q, "i").unwrap_or(-1).max(0) as usize) {
                Ok(Some(t)) => format!(",\"result\":{{\"title\":{},\"text\":{}}}", js(&title), js(&t)),
                Ok(None) => String::new(),
                Err(e) => err(&e),
            }
        }
        _ => return ("text/plain", "Not found".into()),
    };
    ("application/json", view(g, &extra))
}

fn serve(mut s: TcpStream, g: &mut Game) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => { buf.extend_from_slice(&chunk[..n]); if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 16384 { break; } }
            Err(_) => return,
        }
    }
    let req = String::from_utf8_lossy(&buf);
    let target = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let (ctype, body) = handle(g, path, q);
    let status = if ctype == "text/plain" { "404 Not Found" } else { "200 OK" };
    let head = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", status, ctype, body.len());
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body.as_bytes());
}

fn open_browser(url: &str) {
    let cmd: Option<(&str, Vec<&str>)> = if cfg!(target_os = "windows") { Some(("cmd", vec!["/C", "start", "", url])) }
        else if cfg!(target_os = "macos") { Some(("open", vec![url])) }
        else { Some(("xdg-open", vec![url])) };
    if let Some((c, args)) = cmd { let _ = std::process::Command::new(c).args(args).spawn(); }
}

fn main() {
    let port = std::env::args().nth(1).and_then(|p| p.parse::<u16>().ok()).unwrap_or(7787);
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| { eprintln!("Could not open {}: {}", addr, e); std::process::exit(1) });
    let url = format!("http://{}", addr);
    println!("Black Ledger is running at {}", url);
    println!("Press Ctrl+C to quit.");
    if std::env::var_os("BLACK_LEDGER_NO_BROWSER").is_none() { open_browser(&url); }
    let mut g = Game::new(seed(), 1, 0, true);
    for s in listener.incoming().flatten() { serve(s, &mut g); }
}
