//! The arithmetic of levels: ranges, level ↔ value, steps and the All
//! monitors slider in both difference modes (REQ-MON-004, REQ-MON-005).
//! No I/O: everything that moves brightness goes through here.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A screen's range: level 0 sends `min`, level 100 sends `max`, both in
/// percent of what the screen accepts. `0 ≤ min < max ≤ 100`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub min: u8,
    pub max: u8,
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
    let level = f64::from(level.min(100));
    let (min, max) = (f64::from(range.min), f64::from(range.max));
    let percent = min + level * (max - min) / 100.0;
    // `f64::round` rounds halves away from zero; the cast saturates.
    (f64::from(max_value) * percent / 100.0).round() as u16
}

/// The level a brightness of `value` stands for, clamped to 0–100
/// (AC-MON-004.4).
pub fn value_to_level(value: u16, range: Range, max_value: u16) -> u8 {
    if max_value == 0 || range.min >= range.max {
        return 0;
    }
    let (min, max) = (f64::from(range.min), f64::from(range.max));
    let percent = f64::from(value) * 100.0 / f64::from(max_value);
    let level = ((percent - min) * 100.0 / (max - min)).round();
    level.clamp(0.0, 100.0) as u8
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
}
