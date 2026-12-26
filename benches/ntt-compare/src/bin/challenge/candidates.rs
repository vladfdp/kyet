//! Experimental adapters. Every plan and any reserved scratch outlive the timings.

use super::{Binary64, Binary128, Options, Runner, Shape};
use kyet_field::{Tower64, Tower128};

#[allow(dead_code)]
#[path = "../../../../../crates/polynomial/examples/ntt_alternatives/boolean.rs"]
mod boolean;
#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "neon"
))]
#[allow(dead_code)]
#[path = "../../../../../crates/polynomial/examples/ntt_bands/leaf.rs"]
mod leaf;
#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "neon"
))]
#[allow(dead_code)]
#[path = "../../../../../crates/polynomial/examples/ntt_bands/packed.rs"]
mod packed;
#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "neon"
))]
#[allow(dead_code)]
#[path = "../../../../../crates/polynomial/examples/ntt_bands/straight.rs"]
mod straight;
#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "neon"
))]
#[allow(dead_code)]
#[path = "../../../../../crates/polynomial/examples/ntt_subfield/kernel.rs"]
mod subfield;
#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "neon"
))]
use self::subfield as kernel;

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[allow(dead_code)]
#[path = "../../../../../crates/polynomial/examples/ntt_split/plan.rs"]
mod shared;

macro_rules! add {
    ($binary:ident, $tower:ident, $field:ty, $native:ty, $plan:ident, $forward:ident) => {
        /// Adds normalized polynomial-basis candidates including all coordinate changes.
        pub(super) fn $binary(runners: &mut Vec<Runner<'_, $field>>, shape: Shape, shift: $field) {
            #[cfg(all(
                target_arch = "aarch64",
                target_vendor = "apple",
                target_feature = "aes",
                target_feature = "neon"
            ))]
            {
                let mut plan = shared::$plan::new(shape.log_rows, shift);
                runners.push(Runner::local("shared", move |values| {
                    if shape.width == 1 {
                        plan.forward(values);
                    } else {
                        plan.forward_batch(values, shape.width);
                    }
                }));
            }
            let plan = boolean::Boolean::<$field>::new(shape.log_rows, shift);
            runners.push(Runner::local("boolean", move |values| {
                plan.forward_batch(values, shape.width);
            }));
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                target_feature = "neon"
            ))]
            {
                let mut plan = subfield::$plan::new(shape.log_rows, shift);
                plan.reserve(shape.width);
                runners.push(Runner::local("subfield", move |values| {
                    plan.forward_batch(values, shape.width);
                }));
            }
        }

        /// Adds candidates whose inputs and outputs are already in tower coordinates.
        pub(super) fn $tower(
            _runners: &mut Vec<Runner<'_, $native>>,
            _shape: Shape,
            _shift: $field,
            _options: &Options,
        ) {
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                target_feature = "neon"
            ))]
            {
                let mut plan = subfield::$plan::new(_shape.log_rows, _shift);
                _runners.push(Runner::local("subfield", move |values| {
                    plan.forward_tower(values)
                }));
                if _options.bands {
                    for (label, mode) in [
                        ("bands-direct", packed::Mode::Direct),
                        ("bands-cached", packed::Mode::Cached),
                        ("bands-shared", packed::Mode::Shared),
                    ] {
                        let plan = packed::Bands::new(_shape.log_rows, mode);
                        _runners.push(Runner::local(label, move |values| plan.$forward(values)));
                    }
                    if _shape.log_rows == 9 {
                        for (label, mode) in [
                            ("bands-tail", packed::Mode::Tail),
                            ("bands-triple", packed::Mode::Triple),
                        ] {
                            let plan = packed::Bands::new(9, mode);
                            _runners
                                .push(Runner::local(label, move |values| plan.$forward(values)));
                        }
                    }
                }
                if _options.bytes {
                    use kyet_field::Field as _;
                    assert!((2..=8).contains(&_shape.log_rows) && _shift.is_zero());
                    let short = leaf::$plan::new(_shape.log_rows, _shift);
                    _runners.push(Runner::local("leaf", move |values| {
                        short.forward_tower(values)
                    }));
                    if _shape.log_rows <= 5 {
                        let direct = straight::$plan::new(_shape.log_rows, _shift);
                        _runners.push(Runner::local("straight", move |values| {
                            direct.forward_tower(values)
                        }));
                        // Dispatch once while building the runner. The caller
                        // of each timed method knows the domain size statically.
                        let fixed = straight::$plan::new(_shape.log_rows, _shift);
                        macro_rules! known {
                            ($m:literal) => {
                                Runner::local("static", move |values| fixed.fixed::<$m>(values))
                            };
                        }
                        _runners.push(match _shape.log_rows {
                            2 => known!(2),
                            3 => known!(3),
                            4 => known!(4),
                            5 => known!(5),
                            _ => unreachable!(),
                        });
                    }
                }
            }
        }
    };
}

add!(binary64, tower64, Binary64, Tower64, Plan64, forward64);
add!(
    binary128, tower128, Binary128, Tower128, Plan128, forward128
);
