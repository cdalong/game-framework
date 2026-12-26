//! Rectangular boards, and sets of squares on them.

/// The size of a board, up to [`MAX_SIDE`] squares each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    columns: u8,
    rows: u8,
}

/// The longest side a [`Grid`] can have.
pub const MAX_SIDE: u8 = 10;

/// A set of squares on a [`Grid`], such as those holding one player's pieces.
///
/// Each square is one bit, column by column. Every column has a spare bit at the top that is never
/// set, which stops a line from carrying on into the next column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Squares(u128);

impl Grid {
    /// `None` unless both sides are between 1 and [`MAX_SIDE`].
    pub fn new(columns: u8, rows: u8) -> Option<Self> {
        let valid = 1..=MAX_SIDE;
        (valid.contains(&columns) && valid.contains(&rows)).then_some(Self { columns, rows })
    }

    /// The set holding one square. Columns and rows count from 0.
    pub fn square(&self, column: u8, row: u8) -> Squares {
        debug_assert!(column < self.columns && row < self.rows);
        Squares(1 << (column * (self.rows + 1) + row))
    }

    /// Whether `length` of these squares are next to each other in a straight line: across, up or
    /// diagonally.
    pub fn has_line(&self, squares: Squares, length: u8) -> bool {
        let next_column = self.rows + 1;
        // Up, diagonally down, across, and diagonally up.
        [1, next_column - 1, next_column, next_column + 1]
            .into_iter()
            .any(|step| {
                // Each round keeps the squares that start a line one longer than before.
                let mut starts = squares.0;
                for _ in 1..length {
                    starts &= starts >> step;
                }
                starts != 0
            })
    }
}

impl Squares {
    /// Adds every square of the other set.
    pub fn insert(&mut self, other: Squares) {
        self.0 |= other.0;
    }

    /// Whether the two sets share a square.
    pub fn overlaps(&self, other: Squares) -> bool {
        self.0 & other.0 != 0
    }
}

#[cfg(test)]
mod tests {
    use gf_core::GameSeed;
    use rand::RngExt;

    use super::*;

    fn set(grid: &Grid, squares: &[(u8, u8)]) -> Squares {
        let mut set = Squares::default();
        for (column, row) in squares {
            set.insert(grid.square(*column, *row));
        }
        set
    }

    #[test]
    fn sides_are_limited() {
        for (columns, rows, valid) in [
            (1, 1, true),
            (7, 6, true),
            (10, 10, true),
            (0, 6, false),
            (7, 0, false),
            (11, 6, false),
            (7, 11, false),
        ] {
            let grid = Grid::new(columns, rows);
            assert_eq!(grid.is_some(), valid, "{columns} by {rows}");
        }
    }

    #[test]
    fn every_square_is_different() {
        let grid = Grid::new(10, 10).unwrap();
        let mut all = Squares::default();
        for column in 0..10 {
            for row in 0..10 {
                let square = grid.square(column, row);
                assert!(!all.overlaps(square), "column {column}, row {row}");
                all.insert(square);
                assert!(all.overlaps(square), "column {column}, row {row}");
            }
        }
    }

    #[test]
    fn lines_run_in_every_direction() {
        let grid = Grid::new(7, 6).unwrap();
        for line in [
            [(3, 0), (4, 0), (5, 0), (6, 0)],
            [(0, 2), (0, 3), (0, 4), (0, 5)],
            [(3, 2), (4, 3), (5, 4), (6, 5)],
            [(0, 3), (1, 2), (2, 1), (3, 0)],
        ] {
            assert!(grid.has_line(set(&grid, &line), 4), "{line:?}");
            assert!(!grid.has_line(set(&grid, &line), 5), "{line:?}");
            assert!(!grid.has_line(set(&grid, &line[1..]), 4), "{line:?}");
        }
    }

    #[test]
    fn lines_do_not_wrap_round_the_edges() {
        let grid = Grid::new(7, 6).unwrap();
        for squares in [
            [(0, 4), (0, 5), (1, 0), (1, 1)],
            [(0, 3), (1, 4), (2, 5), (4, 0)],
            [(0, 2), (1, 1), (2, 0), (2, 5)],
        ] {
            assert!(!grid.has_line(set(&grid, &squares), 4), "{squares:?}");
        }
    }

    /// Follows every line square by square, to check the quicker way against.
    fn has_line_slowly(taken: &[(u8, u8)], length: u8) -> bool {
        let holds = |column: i16, row: i16| {
            let same = |(c, r): &(u8, u8)| (i16::from(*c), i16::from(*r)) == (column, row);
            taken.iter().any(same)
        };
        taken.iter().any(|(column, row)| {
            [(1, 0), (0, 1), (1, 1), (1, -1)].iter().any(|(x, y)| {
                let mut along = 0..i16::from(length);
                along.all(|n| holds(i16::from(*column) + n * x, i16::from(*row) + n * y))
            })
        })
    }

    #[test]
    fn lines_on_random_boards_match_a_slow_search() {
        let mut rng = GameSeed { run: 1, game: 0 }.chance_rng();
        let mut found = 0;
        for _ in 0..5_000 {
            let (columns, rows) = (rng.random_range(1..=10), rng.random_range(1..=10));
            let grid = Grid::new(columns, rows).unwrap();
            let all = (0..columns).flat_map(|c| (0..rows).map(move |r| (c, r)));
            let taken: Vec<_> = all.filter(|_| rng.random_range(0..2) == 0).collect();
            let length = rng.random_range(1..=6);
            let expected = has_line_slowly(&taken, length);
            let got = grid.has_line(set(&grid, &taken), length);
            assert_eq!(got, expected, "{length} on {columns} by {rows}: {taken:?}");
            found += u32::from(expected);
        }
        assert!((1_000..4_000).contains(&found), "{found} had a line");
    }
}
