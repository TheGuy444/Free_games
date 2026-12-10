//! The view from the helm: the booms ride over the crew's heads but under the deck camera's eye
//! at every distance setting, so from the wheel they cross the deck ahead instead of slicing along
//! the horizon (or through the lens).
use saltgrave::render::camera::{deck_rig, DECK_PITCH};
use saltgrave::render::models::{BOOM_R, BOOM_Z, PERSON_H};

/// The deck camera's eye above the deck at the helm for a distance setting `t` (as
/// `update_camera` places it: over the captain's head, lifted, then backed off along the tilt).
fn eye_above_deck(t: f32) -> f32 {
    let (dist, lift, tilt) = deck_rig(t);
    PERSON_H * 0.95 + lift + dist * (DECK_PITCH + tilt).sin()
}

#[test]
fn booms_clear_the_crews_heads() {
    // a bandana or a hat on a hand standing under the boom still clears it
    assert!(BOOM_Z - BOOM_R > PERSON_H * 1.05, "boom underside {} vs a head at {}", BOOM_Z - BOOM_R, PERSON_H * 1.05);
}

#[test]
fn booms_stay_under_the_deck_cameras_eye() {
    for k in 0..=10 {
        let t = k as f32 / 10.0;
        let eye = eye_above_deck(t);
        assert!(eye - (BOOM_Z + BOOM_R) > 0.12, "deck camera at {t:.1}: eye {eye:.3} is too close to the boom top {:.3}", BOOM_Z + BOOM_R);
    }
}
