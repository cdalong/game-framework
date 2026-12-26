use std::fmt;

use serde::{Deserialize, Serialize};

/// How many camels race.
pub const CAMELS: usize = 5;

const NAMES: [&str; CAMELS] = ["blue", "green", "orange", "yellow", "white"];

/// One of the racing camels, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Camel(pub u8);

/// A set of camels, such as those whose dice are still in the pyramid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Camels(u8);

/// The side of a desert tile that faces up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    /// Sends camels one space further on.
    Oasis,
    /// Sends camels one space back, underneath any camels there.
    Mirage,
}

/// Where the camels and desert tiles are. Spaces are counted from 1, and 0 is off the track.
/// It is small and cheap to copy, because working out odds tries thousands of positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Track {
    /// The space each camel is on.
    positions: [u8; CAMELS],
    /// Every camel from last to first. Camels on one space run from the bottom of the stack up.
    order: [Camel; CAMELS],
    /// Spaces with a desert tile, one bit each.
    oases: u32,
    mirages: u32,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            positions: [0; CAMELS],
            order: [0, 1, 2, 3, 4].map(Camel),
            oases: 0,
            mirages: 0,
        }
    }
}

impl fmt::Display for Camel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(NAMES[usize::from(self.0)])
    }
}

impl Camel {
    pub fn all() -> impl Iterator<Item = Camel> {
        (0..CAMELS as u8).map(Camel)
    }
}

impl Camels {
    pub fn all() -> Self {
        Self((1 << CAMELS) - 1)
    }

    pub fn contains(self, camel: Camel) -> bool {
        self.0 & (1 << camel.0) != 0
    }

    pub fn remove(&mut self, camel: Camel) {
        self.0 &= !(1 << camel.0);
    }

    pub fn count(self) -> u8 {
        self.0.count_ones() as u8
    }

    pub fn iter(self) -> impl Iterator<Item = Camel> {
        Camel::all().filter(move |camel| self.contains(*camel))
    }
}

impl Track {
    /// The last space that can hold a desert tile.
    pub const MAX_SPACE: u8 = u32::BITS as u8 - 1;

    /// Puts one camel on a space by itself, on top of any already there.
    pub fn place(&mut self, camel: Camel, space: u8) {
        let index = self.index(camel);
        self.shift(index, index + 1, space, false);
    }

    /// Moves a camel forward with every camel above it. Returns the space of the desert tile they
    /// landed on, if any.
    pub fn advance(&mut self, camel: Camel, steps: u8) -> Option<u8> {
        let start = self.index(camel);
        let from = self.position(camel);
        let riders = self.order[start..].iter();
        let size = riders.take_while(|c| self.position(**c) == from).count();
        let to = from + steps;
        // Desert tiles are never next to each other, so one can't lead to another.
        let tile = self.tile(to);
        let (space, under) = match tile {
            None => (to, false),
            Some(Side::Oasis) => (to + 1, false),
            Some(Side::Mirage) => (to - 1, true),
        };
        self.shift(start, start + size, space, under);
        tile.map(|_| to)
    }

    pub fn position(&self, camel: Camel) -> u8 {
        self.positions[usize::from(camel.0)]
    }

    /// Every camel from first to last. In a stack, the higher camel is ahead.
    pub fn ranking(&self) -> [Camel; CAMELS] {
        let mut ranking = self.order;
        ranking.reverse();
        ranking
    }

    /// The space the leading camel is on.
    pub fn front(&self) -> u8 {
        self.position(self.order[CAMELS - 1])
    }

    pub fn tile(&self, space: u8) -> Option<Side> {
        // Camels that finish can pass the last space that has a bit.
        let bit = 1u32.checked_shl(u32::from(space)).unwrap_or(0);
        if self.oases & bit != 0 {
            Some(Side::Oasis)
        } else if self.mirages & bit != 0 {
            Some(Side::Mirage)
        } else {
            None
        }
    }

    pub fn set_tile(&mut self, space: u8, side: Option<Side>) {
        let bit = 1 << space;
        self.oases &= !bit;
        self.mirages &= !bit;
        match side {
            Some(Side::Oasis) => self.oases |= bit,
            Some(Side::Mirage) => self.mirages |= bit,
            None => {}
        }
    }

    pub fn clear_tiles(&mut self) {
        self.oases = 0;
        self.mirages = 0;
    }

    fn index(&self, camel: Camel) -> usize {
        let found = self.order.iter().position(|c| *c == camel);
        found.expect("every camel is in the order")
    }

    /// Moves the camels at `start..end` of the order to a space, above or under those there.
    fn shift(&mut self, start: usize, end: usize, space: u8, under: bool) {
        let unit = start..end;
        for index in unit.clone() {
            self.positions[usize::from(self.order[index].0)] = space;
        }
        let behind = |index: &usize| {
            let position = self.position(self.order[*index]);
            !unit.contains(index) && (position < space || (position == space && !under))
        };
        // The camels behind the unit keep their order, as do those ahead of it.
        let place = (0..CAMELS).filter(behind).count();
        if place > start {
            self.order[start..place + unit.len()].rotate_left(unit.len());
        } else {
            self.order[place..end].rotate_right(unit.len());
        }
    }
}
