/// The normal quantile for a 95% interval.
const Z: f64 = 1.959_964;

/// A win rate above this share of unfinished games can't be trusted.
const MAX_UNFINISHED: f64 = 0.01;

/// An entrant's average result, with its 95% confidence interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WinRate {
    pub mean: f64,
    pub low: f64,
    pub high: f64,
    pub games: u64,
    /// The share of games that hit the limit on choices. Each counts as an equal share.
    pub unfinished: f64,
}

impl WinRate {
    /// Whether too many games were unfinished to rely on this rate.
    pub fn flagged(&self) -> bool {
        self.unfinished > MAX_UNFINISHED
    }
}

/// The 95% Wilson interval for a mean of results between 0 and 1. When results fall between the
/// two, as shared wins do, the interval is wider than it needs to be and never too narrow.
pub fn wilson(mean: f64, games: u64) -> (f64, f64) {
    let n = games as f64;
    let z2 = Z * Z;
    let centre = mean + z2 / (2.0 * n);
    let spread = Z * ((mean * (1.0 - mean) + z2 / (4.0 * n)) / n).sqrt();
    let scale = 1.0 + z2 / n;
    (
        ((centre - spread) / scale).max(0.0),
        ((centre + spread) / scale).min(1.0),
    )
}
