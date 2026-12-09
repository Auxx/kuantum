//! The arithmetic of levels: ranges, level ↔ value, steps and the All
//! monitors slider in both difference modes (REQ-MON-004, REQ-MON-005).
//! No I/O: everything that moves brightness goes through here.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A screen's range: level 0 sends `min`, level 100 sends `max`, both in
/// percent of what the screen accepts. `0 ≤ min < max ≤ 100`.
///
/// Serde reads and writes the settings file's form, `{min, max}`, and
/// refuses a range `Range::new` would. The state document's form is
/// [`Range::as_array`]. A range built by hand that breaks the rule acts as
/// [`Range::DEFAULT`] in [`level_to_value`] and [`value_to_level`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawRange")]
pub struct Range {
    pub min: u8,
    pub max: u8,
}

/// A range as read, before it is checked.
#[derive(Deserialize)]
struct RawRange {
    min: u8,
    max: u8,
}

impl TryFrom<RawRange> for Range {
    type Error = RangeError;

    fn try_from(raw: RawRange) -> Result<Self, Self::Error> {
        Range::new(raw.min, raw.max)
    }
}

/// Why a range was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
    MinNotBelowMax,
    MaxAbove100,
}

impl Range {
    /// The default range, 0–100.
    pub const DEFAULT: Range = Range { min: 0, max: 100 };

    /// `[min, max]`, the state document's form (`.range`).
    pub fn as_array(self) -> [u8; 2] {
        [self.min, self.max]
    }

    /// This range if it keeps the rule, otherwise the default.
    fn or_default(self) -> Range {
        Range::new(self.min, self.max).unwrap_or(Range::DEFAULT)
    }

    /// A range, if `min < max ≤ 100`.
    pub fn new(min: u8, max: u8) -> Result<Range, RangeError> {
        if max > 100 {
            Err(RangeError::MaxAbove100)
        } else if min >= max {
            Err(RangeError::MinNotBelowMax)
        } else {
            Ok(Range { min, max })
        }
    }
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RangeError::MinNotBelowMax => "Minimum must be less than maximum",
            RangeError::MaxAbove100 => "Maximum must be 100 or less",
        })
    }
}

impl std::error::Error for RangeError {}

/// What level `level` sends to a screen that accepts `0..=max_value`
/// (AC-MON-004.2, .3).
pub fn level_to_value(level: u8, range: Range, max_value: u16) -> u16 {
    let range = range.or_default();
    let level = u64::from(level.min(100));
    let (min, max) = (u64::from(range.min), u64::from(range.max));
    // Exactly: max_value × (100·min + level·(max − min)) / 10000, in whole
    // numbers so that a half is a half; it never exceeds max_value.
    let num = u64::from(max_value) * (100 * min + level * (max - min));
    round_div(num, 10_000) as u16
}

/// The level a brightness of `value` stands for, clamped to 0–100
/// (AC-MON-004.4).
pub fn value_to_level(value: u16, range: Range, max_value: u16) -> u8 {
    if max_value == 0 {
        return 0;
    }
    let range = range.or_default();
    let (min, max) = (u64::from(range.min), u64::from(range.max));
    // Exactly: (10000·value / max_value − 100·min) / (max − min).
    let scaled = 10_000 * u64::from(value);
    let floor = 100 * min * u64::from(max_value);
    if scaled <= floor {
        return 0;
    }
    round_div(scaled - floor, u64::from(max_value) * (max - min)).min(100) as u8
}

/// `num / den` rounded to the nearest whole number, halves up.
fn round_div(num: u64, den: u64) -> u64 {
    (2 * num + den) / (2 * den)
}

/// How the All monitors slider, keys and scrolling treat screens at
/// different levels (REQ-MON-005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DifferenceMode {
    /// Every screen moves by the same number of levels.
    #[default]
    KeepGap,
    /// Every screen is set to the lowest level among them.
    MatchDimmest,
}

/// A difference mode name that is neither `keep-gap` nor `match-dimmest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownDifferenceMode(pub String);

impl fmt::Display for UnknownDifferenceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unknown difference mode: {}", self.0)
    }
}

impl std::error::Error for UnknownDifferenceMode {}

impl DifferenceMode {
    /// The mode's name in settings and on D-Bus.
    pub fn as_str(self) -> &'static str {
        match self {
            DifferenceMode::KeepGap => "keep-gap",
            DifferenceMode::MatchDimmest => "match-dimmest",
        }
    }
}

impl FromStr for DifferenceMode {
    type Err = UnknownDifferenceMode;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "keep-gap" => Ok(DifferenceMode::KeepGap),
            "match-dimmest" => Ok(DifferenceMode::MatchDimmest),
            _ => Err(UnknownDifferenceMode(s.to_string())),
        }
    }
}

/// The All monitors level (AC-MON-005.5); `None` with no screens.
pub fn all_level(levels: &[u8], mode: DifferenceMode) -> Option<u8> {
    match mode {
        DifferenceMode::KeepGap => {
            if levels.is_empty() {
                return None;
            }
            let sum: u64 = levels.iter().map(|&l| u64::from(l)).sum();
            let n = levels.len() as u64;
            // The mean, rounded half away from zero: ⌊(2·sum + n) / 2n⌋.
            let mean = (2 * sum + n) / (2 * n);
            Some(mean.min(100) as u8)
        }
        DifferenceMode::MatchDimmest => levels.iter().copied().min(),
    }
}

/// The levels after a step of `delta` levels (AC-MON-005.1 to .3).
pub fn step(levels: &[u8], delta: i16, mode: DifferenceMode) -> Vec<u8> {
    match mode {
        DifferenceMode::KeepGap => levels.iter().map(|&l| shift(l, delta.into())).collect(),
        DifferenceMode::MatchDimmest => match levels.iter().copied().min() {
            Some(lowest) => vec![shift(lowest, delta.into()); levels.len()],
            None => Vec::new(),
        },
    }
}

/// The levels while the All monitors slider is dragged from `start_all`,
/// with the screens at `start`, to `new_all` (AC-MON-005.6, .7).
pub fn drag(start: &[u8], start_all: u8, new_all: u8, mode: DifferenceMode) -> Vec<u8> {
    match mode {
        DifferenceMode::KeepGap => {
            let delta = i32::from(new_all) - i32::from(start_all);
            start.iter().map(|&l| shift(l, delta)).collect()
        }
        DifferenceMode::MatchDimmest => vec![new_all.min(100); start.len()],
    }
}

/// `level + delta`, stopped at 0 and 100.
fn shift(level: u8, delta: i32) -> u8 {
    (i32::from(level) + delta).clamp(0, 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(min: u8, max: u8) -> Range {
        Range::new(min, max).unwrap()
    }

    #[test]
    fn range_rejects_min_equal_max() {
        assert_eq!(Range::new(50, 50), Err(RangeError::MinNotBelowMax));
        assert_eq!(Range::new(60, 50), Err(RangeError::MinNotBelowMax));
        assert_eq!(RangeError::MinNotBelowMax.to_string(), "Minimum must be less than maximum");
    }

    #[test]
    fn range_rejects_max_over_100() {
        assert_eq!(Range::new(0, 101), Err(RangeError::MaxAbove100));
        assert_eq!(RangeError::MaxAbove100.to_string(), "Maximum must be 100 or less");
    }

    #[test]
    fn range_accepts_0_100() {
        assert_eq!(Range::new(0, 100), Ok(Range::DEFAULT));
        assert_eq!(Range::DEFAULT, Range { min: 0, max: 100 });
    }

    #[test]
    fn ac_mon_004_2_level_zero_sends_minimum() {
        assert_eq!(level_to_value(0, range(10, 80), 100), 10);
    }

    #[test]
    fn ac_mon_004_2_level_100_sends_maximum() {
        assert_eq!(level_to_value(100, range(10, 80), 100), 80);
    }

    #[test]
    fn ac_mon_004_2_middle_is_even() {
        assert_eq!(level_to_value(50, range(10, 80), 100), 45);
        // Neighbouring levels can send the same brightness (AC-MON-004.4).
        assert_eq!(level_to_value(1, range(10, 80), 100), 11);
        assert_eq!(level_to_value(2, range(10, 80), 100), 11);
    }

    #[test]
    fn ac_mon_004_2_ends_exact_for_odd_maximums() {
        for max_value in [1, 7, 10, 99, 200, 255, 1000, u16::MAX] {
            for (min, max) in [(0, 100), (10, 80), (33, 67), (1, 2)] {
                let r = range(min, max);
                let lo = (f64::from(max_value) * f64::from(min) / 100.0).round() as u16;
                let hi = (f64::from(max_value) * f64::from(max) / 100.0).round() as u16;
                assert_eq!(level_to_value(0, r, max_value), lo);
                assert_eq!(level_to_value(100, r, max_value), hi);
            }
            assert_eq!(level_to_value(100, Range::DEFAULT, max_value), max_value);
            assert_eq!(level_to_value(0, Range::DEFAULT, max_value), 0);
        }
    }

    #[test]
    fn ac_mon_004_3_percent_of_max_value() {
        assert_eq!(level_to_value(50, Range::DEFAULT, 200), 100);
        assert_eq!(level_to_value(100, Range::DEFAULT, 255), 255);
        assert_eq!(level_to_value(33, Range::DEFAULT, 10), 3);
    }

    #[test]
    fn rounds_half_away_from_zero() {
        // 50 % of 255 is 127.5.
        assert_eq!(level_to_value(50, Range::DEFAULT, 255), 128);
        // 5 % of 10 is 0.5.
        assert_eq!(level_to_value(5, Range::DEFAULT, 10), 1);
    }

    #[test]
    fn ac_mon_004_2_exact_halves_round_up() {
        // Each is exactly x.5; floating point used to land on x.4999….
        assert_eq!(level_to_value(95, range(0, 17), 1000), 162);
        assert_eq!(level_to_value(85, range(0, 19), 1000), 162);
        assert_eq!(level_to_value(93, range(0, 35), 1000), 326);
        assert_eq!(level_to_value(99, range(0, 65), 1000), 644);
    }

    #[test]
    fn ac_mon_004_2_nearest_value_everywhere() {
        // Exactly, value = max_value × (100·min + level·(max − min)) / 10000.
        for max_value in [10u16, 100, 255, 1000, 10_000, u16::MAX] {
            for min in 0..100u8 {
                for max in (min + 1)..=100 {
                    let r = range(min, max);
                    for level in 0..=100u8 {
                        let exact =
                            u64::from(max_value) * (100 * u64::from(min) + u64::from(level) * u64::from(max - min));
                        let sent = u64::from(level_to_value(level, r, max_value)) * 10_000;
                        // Within half a step, and a half rounds up.
                        assert!(
                            sent + 5_000 > exact && sent <= exact + 5_000,
                            "max_value {max_value}, range {min}–{max}, level {level}: sent {}",
                            sent / 10_000
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn value_to_level_rounds_halves_up() {
        // 1 of 200 is 0.5 %, level 0.5.
        assert_eq!(value_to_level(1, Range::DEFAULT, 200), 1);
        // Range 0–20, max 1000: 1 is 0.1 %, level 0.5.
        assert_eq!(value_to_level(1, range(0, 20), 1000), 1);
    }

    #[test]
    fn bad_range_acts_as_default() {
        let too_wide = Range { min: 0, max: 200 };
        let backwards = Range { min: 80, max: 10 };
        for bad in [too_wide, backwards, Range { min: 50, max: 50 }] {
            assert_eq!(level_to_value(100, bad, 100), 100);
            assert_eq!(level_to_value(0, bad, 100), 0);
            assert_eq!(level_to_value(30, bad, 255), 77);
            assert_eq!(value_to_level(100, bad, 100), 100);
            assert_eq!(value_to_level(30, bad, 100), 30);
        }
    }

    #[test]
    fn range_deserialize_checks() {
        let ok: Range = serde_json::from_str(r#"{"min":10,"max":80}"#).unwrap();
        assert_eq!(ok, range(10, 80));
        for bad in [r#"{"min":0,"max":200}"#, r#"{"min":80,"max":10}"#, r#"{"min":50,"max":50}"#] {
            assert!(serde_json::from_str::<Range>(bad).is_err(), "{bad} accepted");
        }
        // The settings file's form is fields, not a list.
        assert_eq!(serde_json::to_value(range(10, 80)).unwrap(), serde_json::json!({"min": 10, "max": 80}));
    }

    #[test]
    fn range_as_array_for_state_document() {
        assert_eq!(range(10, 80).as_array(), [10, 80]);
        assert_eq!(Range::DEFAULT.as_array(), [0, 100]);
    }

    #[test]
    fn ac_mon_004_4_value_below_range_is_zero() {
        assert_eq!(value_to_level(5, range(10, 80), 100), 0);
    }

    #[test]
    fn ac_mon_004_4_value_above_range_is_100() {
        assert_eq!(value_to_level(90, range(10, 80), 100), 100);
        assert_eq!(value_to_level(u16::MAX, range(10, 80), 100), 100);
    }

    #[test]
    fn value_to_level_inverts() {
        let r = range(10, 80);
        for level in 0..=100u8 {
            let back = value_to_level(level_to_value(level, r, 100), r, 100);
            assert!(back.abs_diff(level) <= 1, "level {level} came back as {back}");
        }
    }

    #[test]
    fn value_to_level_with_other_maximums() {
        assert_eq!(value_to_level(255, Range::DEFAULT, 255), 100);
        assert_eq!(value_to_level(128, Range::DEFAULT, 255), 50);
        assert_eq!(value_to_level(5, Range::DEFAULT, 10), 50);
        assert_eq!(value_to_level(10, Range::DEFAULT, 10), 100);
    }

    #[test]
    fn zero_max_value() {
        assert_eq!(level_to_value(0, Range::DEFAULT, 0), 0);
        assert_eq!(level_to_value(100, range(10, 80), 0), 0);
        assert_eq!(value_to_level(0, Range::DEFAULT, 0), 0);
        assert_eq!(value_to_level(50, range(10, 80), 0), 0);
    }

    use DifferenceMode::{KeepGap, MatchDimmest};

    #[test]
    fn ac_mon_005_1_keep_gap_step_up() {
        assert_eq!(step(&[30, 60], 5, KeepGap), [35, 65]);
    }

    #[test]
    fn ac_mon_005_2_keep_gap_clamps() {
        assert_eq!(step(&[98, 60], 5, KeepGap), [100, 65]);
        assert_eq!(step(&[2, 60], -5, KeepGap), [0, 55]);
    }

    #[test]
    fn ac_mon_005_2_gap_not_remembered() {
        assert_eq!(step(&[100, 65], -5, KeepGap), [95, 60]);
    }

    #[test]
    fn ac_mon_005_3_match_dimmest_up() {
        assert_eq!(step(&[30, 60], 5, MatchDimmest), [35, 35]);
    }

    #[test]
    fn ac_mon_005_3_match_dimmest_down() {
        assert_eq!(step(&[30, 60], -5, MatchDimmest), [25, 25]);
    }

    #[test]
    fn match_dimmest_clamps_at_zero() {
        assert_eq!(step(&[3, 60], -5, MatchDimmest), [0, 0]);
        assert_eq!(step(&[98, 99], 5, MatchDimmest), [100, 100]);
    }

    #[test]
    fn steps_clamp_whole_range_deltas() {
        assert_eq!(step(&[30, 60], 100, KeepGap), [100, 100]);
        assert_eq!(step(&[30, 60], -100, KeepGap), [0, 0]);
        assert_eq!(step(&[30, 60], i16::MAX, MatchDimmest), [100, 100]);
        assert_eq!(step(&[30, 60], i16::MIN, KeepGap), [0, 0]);
    }

    #[test]
    fn step_with_no_screens_is_empty() {
        assert!(step(&[], 5, KeepGap).is_empty());
        assert!(step(&[], 5, MatchDimmest).is_empty());
        assert!(drag(&[], 0, 50, KeepGap).is_empty());
        assert!(drag(&[], 0, 50, MatchDimmest).is_empty());
    }

    #[test]
    fn ac_mon_005_5_all_level_keep_gap_is_mean() {
        assert_eq!(all_level(&[30, 60], KeepGap), Some(45));
        assert_eq!(all_level(&[30, 61], KeepGap), Some(46));
        assert_eq!(all_level(&[100, 100, 100], KeepGap), Some(100));
    }

    #[test]
    fn ac_mon_005_5_all_level_match_is_lowest() {
        assert_eq!(all_level(&[30, 60], MatchDimmest), Some(30));
        assert_eq!(all_level(&[30, 61], MatchDimmest), Some(30));
    }

    #[test]
    fn all_level_empty_is_none() {
        assert_eq!(all_level(&[], KeepGap), None);
        assert_eq!(all_level(&[], MatchDimmest), None);
    }

    #[test]
    fn ac_mon_005_6_keep_gap_drag() {
        assert_eq!(drag(&[30, 60], 45, 55, KeepGap), [40, 70]);
        assert_eq!(drag(&[30, 60], 45, 100, KeepGap), [85, 100]);
        assert_eq!(drag(&[30, 60], 45, 0, KeepGap), [0, 15]);
    }

    #[test]
    fn ac_mon_005_6_drag_back_restores() {
        let start = [30, 60];
        assert_eq!(drag(&start, 45, 100, KeepGap), [85, 100]);
        assert_eq!(drag(&start, 45, 0, KeepGap), [0, 15]);
        assert_eq!(drag(&start, 45, 45, KeepGap), [30, 60]);
    }

    #[test]
    fn ac_mon_005_7_match_drag_sets_all() {
        assert_eq!(drag(&[30, 60], 30, 70, MatchDimmest), [70, 70]);
        assert_eq!(drag(&[30, 60], 30, 0, MatchDimmest), [0, 0]);
    }

    #[test]
    fn single_screen_both_modes() {
        for mode in [KeepGap, MatchDimmest] {
            assert_eq!(step(&[40], 5, mode), [45]);
            assert_eq!(all_level(&[40], mode), Some(40));
            assert_eq!(drag(&[40], 40, 70, mode), [70]);
        }
    }

    #[test]
    fn difference_mode_names() {
        for (mode, name) in [(KeepGap, "keep-gap"), (MatchDimmest, "match-dimmest")] {
            assert_eq!(mode.as_str(), name);
            assert_eq!(name.parse::<DifferenceMode>(), Ok(mode));
            assert_eq!(serde_json::to_value(mode).unwrap(), serde_json::json!(name));
            assert_eq!(serde_json::from_value::<DifferenceMode>(serde_json::json!(name)).unwrap(), mode);
        }
        assert_eq!(DifferenceMode::default(), KeepGap);
        for bad in ["", "KeepGap", "keep_gap", "Keep-Gap", "match"] {
            assert_eq!(bad.parse::<DifferenceMode>(), Err(UnknownDifferenceMode(bad.to_string())));
            assert!(serde_json::from_value::<DifferenceMode>(serde_json::json!(bad)).is_err());
        }
    }
}
