//! The AI's tables: every NPC captain's role is one row in `ai::ROLES` (her brain, how she
//! fights, whether she drifts off), and her gun captains' patience is her faction's row. These
//! hold the tables to their rules and pin what the old hand-written `match`es did, so moving
//! the AI into them changed nothing in play.

use saltgrave::ai::{Doctrine, Role, ROLES};
use saltgrave::ship::{Faction, FACTIONS};

#[test]
fn every_role_has_its_row_in_order() {
    assert_eq!(ROLES.len(), Role::ALL.len());
    for (i, r) in Role::ALL.into_iter().enumerate() {
        assert_eq!(r as usize, i, "{:?} is out of order", r);
        assert_eq!(r.def().role, r, "{:?}'s row is someone else's", r);
        assert!(!r.def().name.is_empty(), "{:?} has no name", r);
    }
}

#[test]
fn the_roles_fight_and_drift_off_as_they_always_did() {
    for r in Role::ALL {
        let d = r.def();
        // only the free sailors leave the world when you've left them far behind
        assert_eq!(d.drifts_off, matches!(r, Role::Pirate | Role::Merchant), "{:?}", r);
        let want = match r {
            Role::Pirate | Role::Rover | Role::Consort => Some(Doctrine::LINE),
            // the Crown's privateers sink pirates; they don't take prizes
            Role::Hunter | Role::Privateer => Some(Doctrine::SINK),
            _ => None,
        };
        assert_eq!(d.doctrine, want, "{:?}", r);
    }
    assert!(Doctrine::LINE.boards && !Doctrine::SINK.boards);
    let line = Doctrine::LINE;
    assert_eq!((line.flee_below, line.board_odds, line.board_close, line.chain_above), (0.25, 1.25, 4.0, 0.45));
    assert_eq!((line.close_in, line.stand_off, line.ease_inside), (6.5, (2.8, 5.0), 4.5));
    // with longer guns than her target (`upgrades`), she stands off out of its reach
    assert!(line.kites && Doctrine::SINK.kites);
}

#[test]
fn gun_captains_wait_for_the_roll_as_they_always_did() {
    for f in &FACTIONS {
        let want = if f.faction == Faction::Pirate { 0.025 } else { 0.06 };
        assert_eq!(f.lay_tolerance, want, "{}", f.label);
    }
}
