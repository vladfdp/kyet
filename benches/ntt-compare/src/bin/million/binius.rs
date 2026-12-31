//! Same-domain Binius64 controls and an adapter for Cantor prefix sharing.

use super::{Binary128, LOG, Options, Runner};
use binius_field::{
    Ghash128b, PackedField, PackedGhash1x128b, PackedGhash2x128b, PackedGhash4x128b,
};
#[cfg(feature = "parallel")]
use binius_math::ntt::NeighborsLastMultiThread;
#[cfg(not(feature = "parallel"))]
use binius_math::ntt::NeighborsLastSingleThread;
use binius_math::{
    BinarySubspace, FieldBuffer,
    ntt::{AdditiveNTT, DomainContext, NeighborsLastReference, domain_context::GenericPreExpanded},
};

type Expanded = GenericPreExpanded<Ghash128b>;

/// One expanded row serves every layer of the same normalized Cantor chain.
struct Prefix {
    basis: Vec<Ghash128b>,
    twiddles: Vec<Ghash128b>,
}

impl DomainContext for Prefix {
    type Field = Ghash128b;
    fn log_domain_size(&self) -> usize {
        LOG
    }
    fn subspace(&self, i: usize) -> BinarySubspace<Ghash128b> {
        BinarySubspace::new_unchecked(self.basis[..i].to_vec())
    }
    fn twiddle(&self, _layer: usize, block: usize) -> Ghash128b {
        self.twiddles[block]
    }
    fn iter_twiddles(&self, layer: usize, log_step_by: usize) -> impl Iterator<Item = Ghash128b> {
        self.twiddles[..1 << layer]
            .iter()
            .step_by(1 << log_step_by)
            .copied()
    }
}

const LOW_BITS: usize = LOG / 2;
const LOW: usize = 1 << LOW_BITS;
const HIGH: usize = (1 << (LOG - 1)) / LOW;

/// Keep two small tables and reconstruct a twiddle with one XOR.
struct Split {
    basis: Vec<Ghash128b>,
    low: Box<[Ghash128b; LOW]>,
    high: Box<[Ghash128b; HIGH]>,
}

impl DomainContext for Split {
    type Field = Ghash128b;
    fn log_domain_size(&self) -> usize {
        LOG
    }
    fn subspace(&self, i: usize) -> BinarySubspace<Ghash128b> {
        BinarySubspace::new_unchecked(self.basis[..i].to_vec())
    }
    #[inline]
    fn twiddle(&self, layer: usize, block: usize) -> Ghash128b {
        debug_assert!(layer < LOG && block < (1 << layer));
        self.low[block & (LOW - 1)] + self.high[(block >> LOW_BITS) & (HIGH - 1)]
    }
}

/// Three twiddle storage options for the exact same ordered directions.
pub(super) struct Contexts {
    expanded: Expanded,
    prefix: Prefix,
    split: Split,
}

impl Contexts {
    /// Verifies all shared twiddle entries against the upstream explicit basis.
    pub(super) fn new(domain: &[Binary128]) -> Self {
        let basis: Vec<_> = domain.iter().map(|x| Ghash128b::new(x.to_bits())).collect();
        let subspace = BinarySubspace::new_unchecked(basis.clone());
        let expanded = Expanded::generate_from_subspace(&subspace);
        let twiddles = expanded.iter_twiddles(LOG - 1, 0).collect();
        let prefix = Prefix { basis, twiddles };
        let split = Split {
            basis: prefix.basis.clone(),
            low: Box::new(std::array::from_fn(|i| prefix.twiddles[i])),
            high: Box::new(std::array::from_fn(|j| prefix.twiddles[j * LOW])),
        };
        for layer in 0..LOG {
            assert!(
                expanded
                    .iter_twiddles(layer, 0)
                    .eq(prefix.iter_twiddles(layer, 0))
            );
            assert!(
                expanded
                    .iter_twiddles(layer, 0)
                    .eq(split.iter_twiddles(layer, 0))
            );
        }
        Self {
            expanded,
            prefix,
            split,
        }
    }

    /// Registers all requested packing, cache and parallelism options.
    pub(super) fn add<'a>(
        &'a self,
        opt: &Options,
        workers: usize,
        inverse: bool,
        runners: &mut Vec<Runner<'a, Binary128>>,
    ) {
        if opt.reference {
            // Both optimized inverse APIs are placeholders at this revision.
            // The upstream reference inverse was competitive in the screen.
            macro_rules! reference {
                ($context:expr, $name:literal, $packed:ty, $width:literal) => {{
                    let plan = NeighborsLastReference {
                        domain_context: $context,
                    };
                    let label = format!("binius-reference-{}-{}x", $name, $width);
                    register::<$packed>(runners, label, plan, inverse);
                }};
            }
            reference!(&self.expanded, "generic", PackedGhash1x128b, 1);
            reference!(&self.expanded, "generic", PackedGhash2x128b, 2);
            reference!(&self.expanded, "generic", PackedGhash4x128b, 4);
            reference!(&self.prefix, "prefix", PackedGhash1x128b, 1);
            reference!(&self.prefix, "prefix", PackedGhash2x128b, 2);
            reference!(&self.prefix, "prefix", PackedGhash4x128b, 4);
            reference!(&self.split, "split", PackedGhash1x128b, 1);
            reference!(&self.split, "split", PackedGhash2x128b, 2);
            reference!(&self.split, "split", PackedGhash4x128b, 4);
        }
        if inverse {
            return;
        }
        #[cfg(not(feature = "parallel"))]
        let levels = vec![0];
        #[cfg(feature = "parallel")]
        let levels = if opt.shares.is_empty() {
            let first = workers.next_power_of_two().ilog2() as usize;
            (first..=first + 2).collect()
        } else {
            opt.shares.clone()
        };
        let start = runners.len();
        for level in levels {
            for &cut in &opt.cuts {
                macro_rules! schedule {
                    ($context:expr,$name:literal,$packed:ty,$width:literal) => {{
                        let label = format!("binius-{}-{}x-c{cut}-s{level}", $name, $width);
                        let key = format!("{workers}\t{label}");
                        if opt
                            .leaders
                            .as_ref()
                            .is_none_or(|names| names.contains(&key))
                        {
                            #[cfg(feature = "parallel")]
                            let mut plan = NeighborsLastMultiThread::new($context, level);
                            #[cfg(not(feature = "parallel"))]
                            let mut plan = NeighborsLastSingleThread::new($context);
                            plan.log_base_len = cut;
                            register::<$packed>(runners, label, plan, false);
                        }
                    }};
                }
                schedule!(&self.expanded, "generic", PackedGhash1x128b, 1);
                schedule!(&self.expanded, "generic", PackedGhash2x128b, 2);
                schedule!(&self.expanded, "generic", PackedGhash4x128b, 4);
                schedule!(&self.prefix, "prefix", PackedGhash1x128b, 1);
                schedule!(&self.prefix, "prefix", PackedGhash2x128b, 2);
                schedule!(&self.prefix, "prefix", PackedGhash4x128b, 4);
                schedule!(&self.split, "split", PackedGhash1x128b, 1);
                schedule!(&self.split, "split", PackedGhash2x128b, 2);
                schedule!(&self.split, "split", PackedGhash4x128b, 4);
            }
        }
        assert!(runners.len() > start, "missing Binius64 candidates");
        if let Some(leaders) = &opt.leaders {
            let prefix = format!("{workers}\t");
            assert_eq!(
                runners.len() - start,
                leaders.iter().filter(|s| s.starts_with(&prefix)).count()
            );
        }
    }
}

fn register<'a, P: PackedField<Scalar = Ghash128b>>(
    runners: &mut Vec<Runner<'a, Binary128>>,
    label: String,
    plan: impl AdditiveNTT<Field = Ghash128b> + 'a,
    inverse: bool,
) {
    runners.push(Runner::new(
        "peer",
        label,
        |input: &[Binary128]| {
            let words = input
                .chunks_exact(P::WIDTH)
                .map(|x| P::from_fn(|i| Ghash128b::new(x[i].to_bits())))
                .collect::<Vec<_>>();
            FieldBuffer::<P>::new(LOG, words)
        },
        move |mut data| {
            if inverse {
                plan.inverse_transform(data.as_mut_view(), 0, 0)
            } else {
                plan.forward_transform(data.as_mut_view(), 0, 0)
            }
            data
        },
        |data, expected| {
            data.iter_scalars()
                .map(u128::from)
                .eq(expected.iter().map(|x| x.to_bits()))
        },
    ));
}
