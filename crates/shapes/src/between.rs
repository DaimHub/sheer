//! Keeping a number inside its limits, when nobody can promise that the limits are in order.
//!
//! `clamp` of the standard library ends the program when the lower limit is above the upper one, or is not a number. Two
//! fixed limits never do that. Two that are worked out do sooner or later: with a panel that is as wide as its room the
//! two ends meet, and a rounding puts them the wrong way round by a hair.
pub trait Between: PartialOrd + Copy {
    /// The nearest number from `lo` to `hi`. Where there is none, because the limits are the wrong way round, it is `lo`.
    /// What is not a number gives `lo` as well, and a limit that is not a number holds nothing back.
    #[allow(clippy::eq_op)] // Only what is not a number differs from itself.
    fn between(self, lo: Self, hi: Self) -> Self {
        let v = if self > hi { hi } else { self };
        if v >= lo || lo != lo {
            v
        } else {
            lo
        }
    }
}
impl<T: PartialOrd + Copy> Between for T {}

#[cfg(test)]
mod tests {
    use super::*;
    const ODD: [f32; 16] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MIN, f32::MAX, f32::MIN_POSITIVE, 0.0, -0.0, 1.0, -1.0, 326.231, 326.23096, 326.2311, 1e-7, 1e20, -1e20];

    #[test]
    fn no_limits_end_the_program() {
        for v in ODD {
            for lo in ODD {
                for hi in ODD {
                    let x = v.between(lo, hi);
                    // It is a number as soon as there is one to go by.
                    assert!(!x.is_nan() || (v.is_nan() && lo.is_nan()), "{v} from {lo} to {hi} gave {x}");
                    if lo <= hi && !v.is_nan() {
                        assert_eq!(x, v.clamp(lo, hi));
                    }
                    if hi < lo {
                        assert_eq!(x, lo);
                    }
                }
            }
        }
    }
    #[test]
    fn whole_numbers_and_empty_lists_do_as_well() {
        // The last place in an empty list is the one before the first.
        assert_eq!(3isize.between(0, -1), 0);
        for v in -5i32..6 {
            for lo in -5..6 {
                for hi in -5..6 {
                    assert_eq!(v.between(lo, hi), if lo > hi { lo } else { v.clamp(lo, hi) });
                }
            }
        }
    }
}
