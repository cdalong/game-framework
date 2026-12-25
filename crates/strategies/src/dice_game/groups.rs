use gf_components::dice::all_rolls;
use gf_games::dice_game::{DiceGameSettings, Keep, keeps};

/// Rolls that offer the same choices, taken together.
pub(super) struct Group {
    pub probability: f64,
    /// Empty when nothing scores.
    pub keeps: Vec<Keep>,
}

/// The groups for a roll of 1 die up to the full set. Index 0 is one die.
pub(super) fn groups(settings: &DiceGameSettings) -> Vec<Vec<Group>> {
    (1..=settings.dice)
        .map(|n| groups_for(settings, n))
        .collect()
}

fn groups_for(settings: &DiceGameSettings, dice: u8) -> Vec<Group> {
    let same = |a: &[Keep], b: &[Keep]| {
        let choices =
            |keeps: &[Keep]| -> Vec<_> { keeps.iter().map(|k| (k.points, k.next_dice)).collect() };
        choices(a) == choices(b)
    };
    let mut groups: Vec<Group> = Vec::new();
    for (roll, probability) in all_rolls(dice) {
        let keeps = keeps(settings, &roll);
        match groups.iter_mut().find(|g| same(&g.keeps, &keeps)) {
            Some(group) => group.probability += probability,
            None => groups.push(Group { probability, keeps }),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_counts() {
        let groups = groups(&DiceGameSettings::default());
        let counts: Vec<usize> = groups.iter().map(Vec::len).collect();
        assert_eq!(counts, [3, 6, 14, 31, 61, 115]);
        for group in groups {
            let total: f64 = group.iter().map(|g| g.probability).sum();
            assert!((total - 1.0).abs() < 1e-12);
        }
    }
}
