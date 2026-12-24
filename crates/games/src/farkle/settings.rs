/// The house rules in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarkleSettings {
    /// Dice rolled at the start of a turn, 1 to 6.
    pub dice: u8,
    /// Points needed in one turn to get on the board.
    pub entry: u32,
    /// The score that wins, which must be reached exactly.
    pub target: u32,
    /// Points for 1-2-3-4-5-6 in one roll, or 0 to leave the straight out.
    pub straight: u32,
}

impl Default for FarkleSettings {
    fn default() -> Self {
        Self {
            dice: 6,
            entry: 1_000,
            target: 10_000,
            straight: 1_500,
        }
    }
}
