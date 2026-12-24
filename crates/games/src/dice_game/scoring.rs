use gf_components::dice::DiceCounts;
use serde::{Deserialize, Serialize};

use super::DiceGameSettings;

/// A set of scoring dice that a player may keep from a roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keep {
    pub dice: DiceCounts,
    pub points: u32,
    /// Dice available for the next roll. Once every die has scored, that is the full set again.
    pub next_dice: u8,
}

/// Every choice of dice in which each one scores, ordered by points and then by dice kept.
/// Choices with the same points and number of dice play the same, so only one is listed.
/// Empty means nothing scores.
pub fn keeps(settings: &DiceGameSettings, roll: &DiceCounts) -> Vec<Keep> {
    let rolled = roll.total();
    let mut found: Vec<Keep> = scoring_subsets(settings, roll)
        .into_iter()
        .map(|(dice, points)| Keep {
            dice,
            points,
            next_dice: match rolled - dice.total() {
                0 => settings.dice,
                left => left,
            },
        })
        .collect();
    found.sort_by_key(|k| (k.points, k.dice.total()));
    found.dedup_by_key(|k| (k.points, k.dice.total()));
    found
}

fn scoring_subsets(settings: &DiceGameSettings, roll: &DiceCounts) -> Vec<(DiceCounts, u32)> {
    let mut subsets = vec![(DiceCounts::default(), 0)];
    for (face, rolled) in (1..=6).zip(roll.0) {
        // Extend every subset so far by each scoring number of this face.
        for index in 0..subsets.len() {
            let (dice, points) = subsets[index];
            for count in 1..=rolled {
                if let Some(extra) = same_face_points(face, count) {
                    let mut dice = dice;
                    dice.0[usize::from(face - 1)] = count;
                    subsets.push((dice, points + extra));
                }
            }
        }
    }
    subsets.remove(0); // keeping nothing is not allowed
    if settings.straight > 0 && roll.0 == [1; 6] {
        subsets.push((*roll, settings.straight));
    }
    subsets
}

/// Points for `count` dice all showing `face`, or `None` if they don't all score.
fn same_face_points(face: u8, count: u8) -> Option<u32> {
    let triple = if face == 1 {
        1_000
    } else {
        u32::from(face) * 100
    };
    match (count, face) {
        (1 | 2, 1) => Some(u32::from(count) * 100),
        (1 | 2, 5) => Some(u32::from(count) * 50),
        (3, _) => Some(triple),
        (4, _) => Some(triple * 2),
        (5, _) => Some(triple * 4),
        (6, _) => Some(triple * 6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use gf_components::dice::all_rolls;

    use super::*;

    /// Faces rolled, and the expected keeps as (points, dice kept).
    type Case = (&'static [u8], &'static [(u32, u8)]);

    /// The keeps for a roll, as (points, dice kept).
    fn listed(settings: &DiceGameSettings, faces: &[u8]) -> Vec<(u32, u8)> {
        keeps(settings, &DiceCounts::from_faces(faces))
            .iter()
            .map(|k| (k.points, k.dice.total()))
            .collect()
    }

    #[test]
    fn hand_checked_rolls() {
        let cases: [Case; 5] = [
            (
                &[1, 1, 1, 1, 1, 1],
                &[
                    (100, 1),
                    (200, 2),
                    (1000, 3),
                    (2000, 4),
                    (4000, 5),
                    (6000, 6),
                ],
            ),
            (&[2, 2, 2, 2, 3, 4], &[(200, 3), (400, 4)]),
            (
                &[1, 2, 3, 4, 5, 6],
                &[(50, 1), (100, 1), (150, 2), (1500, 6)],
            ),
            (
                &[1, 1, 1, 5, 5, 2],
                &[
                    (50, 1),
                    (100, 1),
                    (100, 2),
                    (150, 2),
                    (200, 2),
                    (200, 3),
                    (250, 3),
                    (300, 4),
                    (1000, 3),
                    (1050, 4),
                    (1100, 5),
                ],
            ),
            (&[2, 2, 3, 3, 4, 4], &[]),
        ];
        for (faces, expected) in cases {
            assert_eq!(
                listed(&DiceGameSettings::default(), faces),
                expected,
                "{faces:?}"
            );
        }
    }

    #[test]
    fn every_keep_fits_its_roll_and_is_listed_once() {
        for (roll, _) in all_rolls(6) {
            let keeps = keeps(&DiceGameSettings::default(), &roll);
            for keep in &keeps {
                assert!(keep.points > 0 && keep.dice.total() > 0, "{roll:?}");
                assert!((0..6).all(|i| keep.dice.0[i] <= roll.0[i]), "{roll:?}");
            }
            let order: Vec<_> = keeps.iter().map(|k| (k.points, k.dice.total())).collect();
            assert!(order.is_sorted_by(|a, b| a < b), "{roll:?}: {order:?}");
        }
    }

    #[test]
    fn bust_odds() {
        let expected = [
            2.0 / 3.0,
            4.0 / 9.0,
            5.0 / 18.0,
            17.0 / 108.0,
            25.0 / 324.0,
            5.0 / 162.0,
        ];
        for (n, expected) in (1..=6).zip(expected) {
            let bust: f64 = all_rolls(n)
                .iter()
                .filter(|(roll, _)| keeps(&DiceGameSettings::default(), roll).is_empty())
                .map(|(_, p)| p)
                .sum();
            assert!((bust - expected).abs() < 1e-12, "{n} dice: {bust}");
        }
    }

    #[test]
    fn keeping_everything_returns_all_dice() {
        let keeps = keeps(
            &DiceGameSettings::default(),
            &DiceCounts::from_faces(&[1, 1, 1]),
        );
        let next: Vec<_> = keeps.iter().map(|k| (k.points, k.next_dice)).collect();
        assert_eq!(next, [(100, 2), (200, 1), (1000, 6)]);
    }

    #[test]
    fn zero_leaves_the_straight_out() {
        let settings = DiceGameSettings {
            straight: 0,
            ..DiceGameSettings::default()
        };
        assert_eq!(
            listed(&settings, &[1, 2, 3, 4, 5, 6]),
            [(50, 1), (100, 1), (150, 2)]
        );
    }
}
