//! How camels move and stack in Camel Up.

use gf_games::camel_up::{Camel, Camels, Side, Track};

const A: Camel = Camel(0);
const B: Camel = Camel(1);
const C: Camel = Camel(2);
const D: Camel = Camel(3);
const E: Camel = Camel(4);

/// Places each camel in turn, so later ones land on top.
fn track(places: [(Camel, u8); 5]) -> Track {
    let mut track = Track::default();
    for (camel, space) in places {
        track.place(camel, space);
    }
    track
}

/// A on 1; B under C under D on 3; E on 5.
fn stacked() -> Track {
    track([(A, 1), (B, 3), (C, 3), (D, 3), (E, 5)])
}

fn spaces(track: &Track) -> [u8; 5] {
    [A, B, C, D, E].map(|camel| track.position(camel))
}

#[test]
fn camels_placed_together_stack_with_the_latest_on_top() {
    let track = stacked();
    assert_eq!(spaces(&track), [1, 3, 3, 3, 5]);
    assert_eq!(track.ranking(), [E, D, C, B, A]);
    assert_eq!(track.front(), 5);
}

#[test]
fn a_camel_carries_only_those_above_it() {
    let mut track = stacked();
    assert_eq!(track.advance(C, 1), None);
    assert_eq!(spaces(&track), [1, 3, 4, 4, 5]);
    assert_eq!(track.ranking(), [E, D, C, B, A]);
}

#[test]
fn a_moving_stack_lands_on_top_in_the_same_order() {
    let mut track = stacked();
    track.advance(B, 2);
    assert_eq!(spaces(&track), [1, 5, 5, 5, 5]);
    assert_eq!(track.ranking(), [D, C, B, E, A]);
}

#[test]
fn a_camel_can_join_a_stack_from_behind_or_pass_it() {
    let mut joined = stacked();
    joined.advance(A, 2);
    assert_eq!(joined.ranking(), [E, A, D, C, B]);
    let mut passed = stacked();
    passed.advance(A, 3);
    assert_eq!(passed.ranking(), [E, A, D, C, B]);
    assert_eq!(passed.position(A), 4);
}

#[test]
fn an_oasis_sends_camels_on_top_of_the_next_space() {
    let mut track = stacked();
    track.set_tile(4, Some(Side::Oasis));
    assert_eq!(track.advance(C, 1), Some(4));
    assert_eq!(spaces(&track), [1, 3, 5, 5, 5]);
    assert_eq!(track.ranking(), [D, C, E, B, A]);
}

#[test]
fn a_mirage_sends_camels_underneath_the_space_before() {
    let mut track = stacked();
    track.set_tile(4, Some(Side::Mirage));
    assert_eq!(track.advance(A, 3), Some(4));
    assert_eq!(spaces(&track), [3, 3, 3, 3, 5]);
    assert_eq!(track.ranking(), [E, D, C, B, A]);
}

#[test]
fn a_mirage_can_send_camels_under_the_stack_they_just_left() {
    let mut track = stacked();
    track.set_tile(4, Some(Side::Mirage));
    assert_eq!(track.advance(C, 1), Some(4));
    assert_eq!(spaces(&track), [1, 3, 3, 3, 5]);
    assert_eq!(track.ranking(), [E, B, D, C, A]);
}

#[test]
fn tiles_can_be_read_and_cleared() {
    let mut track = stacked();
    track.set_tile(7, Some(Side::Oasis));
    track.set_tile(9, Some(Side::Mirage));
    let tiles = [6, 7, 8, 9].map(|space| track.tile(space));
    assert_eq!(tiles, [None, Some(Side::Oasis), None, Some(Side::Mirage)]);
    track.set_tile(7, None);
    assert_eq!(track.tile(7), None);
    track.clear_tiles();
    assert_eq!(track, stacked());
}

#[test]
fn a_set_of_camels() {
    let mut camels = Camels::all();
    assert_eq!(camels.count(), 5);
    camels.remove(B);
    camels.remove(E);
    assert_eq!(camels.iter().collect::<Vec<_>>(), [A, C, D]);
    assert!(!camels.contains(B));
    assert_eq!(Camels::default().count(), 0);
}
