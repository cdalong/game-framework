use std::sync::LazyLock;

use gf_games::cribbage::pips;

/// How many different sets of four ranks there are.
pub(super) const FOURS: usize = 1820;

struct Counts {
    /// The number of each set of four ranks, by the ranks in any order.
    index: Vec<u16>,
    /// Points for fifteens, pairs and runs, by set and starter.
    points: Vec<[u8; 13]>,
}

static COUNTS: LazyLock<Counts> = LazyLock::new(Counts::new);

/// Four ranks in any order, for counting many starters quickly. Flushes and nobs need suits, so
/// they are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FourRanks(u16);

impl FourRanks {
    pub fn new(ranks: [u8; 4]) -> Self {
        Self(COUNTS.index[place(ranks)])
    }

    pub fn points(self, starter: u8) -> u8 {
        COUNTS.points[self.index()][usize::from(starter)]
    }

    pub(super) fn index(self) -> usize {
        usize::from(self.0)
    }
}

fn place(ranks: [u8; 4]) -> usize {
    ranks
        .iter()
        .fold(0, |sum, rank| sum * 13 + usize::from(*rank))
}

/// Every set of four ranks, lowest rank first, in the order they are numbered.
pub(super) fn all_fours() -> impl Iterator<Item = [u8; 4]> {
    (0..13).flat_map(|a| {
        (a..13).flat_map(move |b| (b..13).flat_map(move |c| (c..13).map(move |d| [a, b, c, d])))
    })
}

impl Counts {
    fn new() -> Self {
        let mut numbers = vec![0; 13_usize.pow(4)];
        for (number, four) in (0..).zip(all_fours()) {
            numbers[place(four)] = number;
        }
        let index = (0..numbers.len())
            .map(|place| {
                let mut four = [2197, 169, 13, 1].map(|size| place / size % 13);
                four.sort_unstable();
                numbers[four.iter().fold(0, |sum, rank| sum * 13 + rank)]
            })
            .collect();
        let points = all_fours()
            .map(|[a, b, c, d]| std::array::from_fn(|starter| count([a, b, c, d, starter as u8])))
            .collect();
        Self { index, points }
    }
}

fn count(five: [u8; 5]) -> u8 {
    let fifteens = (1_u32..32)
        .filter(|set| {
            let cards = five.iter().enumerate().filter(|(i, _)| set & 1 << i != 0);
            cards.map(|(_, rank)| pips(*rank)).sum::<u8>() == 15
        })
        .count() as u8;
    let copies = |rank| five.iter().filter(|r| **r == rank).count() as u8;
    let pairs: u8 = five.iter().map(|rank| copies(*rank) - 1).sum();
    let mut runs = 0;
    for start in 0..11 {
        if start > 0 && copies(start - 1) > 0 {
            continue;
        }
        let lengths = (start..13).map(copies).take_while(|copies| *copies > 0);
        let (length, ways) = lengths.fold((0, 1), |(n, ways), copies| (n + 1, ways * copies));
        if length >= 3 {
            runs += length * ways;
        }
    }
    2 * fifteens + pairs + runs
}
