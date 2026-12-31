//! Packed inputs and bounded-memory reconstruction of multilinear evaluations.

use alloc::{vec, vec::Vec};
use core::alloc::Layout;
use kyet_field::{ExtensionField, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};

use crate::{Circuit, Error, RoundPolynomial, Table, cube_size, inputs::fold_bit, round::Round};

/// A Boolean input table packed eight consecutive vertices to a byte.
///
/// Vertex `i` occupies bit `i % 8` of byte `i / 8`, low bit first.
/// Unused high bits of the last byte must be zero. This is a storage
/// convention for one column and does not specify a protocol encoding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackedBits {
    num_vars: usize,
    bytes: Vec<u8>,
}

impl PackedBits {
    /// Packs a dense Boolean table into `ceil(2^n / 8)` new bytes.
    pub fn pack(table: &Mle<F2>) -> Self {
        let bytes = table
            .evaluations()
            .chunks(8)
            .map(|chunk| {
                chunk
                    .iter()
                    .enumerate()
                    .fold(0, |byte, (i, &bit)| byte | (u8::from(bool::from(bit)) << i))
            })
            .collect();
        Self {
            num_vars: table.num_vars(),
            bytes,
        }
    }

    /// Takes ownership of packed bytes without copying.
    ///
    /// Returns [`Error::ResourceLimit`] for an unrepresentable cube and
    /// [`Error::Dimension`] for a wrong byte count or nonzero padding.
    /// Even a zero-variable table needs one byte containing zero or one.
    pub fn from_bytes(num_vars: usize, bytes: Vec<u8>) -> Result<Self, Error> {
        let n = cube_size(num_vars)?;
        if bytes.len() != n.div_ceil(8) || (n < 8 && bytes[0] >> n != 0) {
            return Err(Error::Dimension);
        }
        Ok(Self { num_vars, bytes })
    }

    /// Borrows the packed bytes in vertex order.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the number of variables represented by the packed column.
    pub fn num_vars(&self) -> usize {
        self.num_vars
    }

    #[inline]
    fn bit(&self, i: usize) -> F2 {
        F2::from((self.bytes[i / 8] >> (i % 8)) & 1 != 0)
    }
}

/// A borrowed multilinear input for [`StreamingProver`].
#[derive(Clone, Copy, Debug)]
pub enum Source<'a> {
    /// A dense Boolean, base or extension column.
    Dense(Table<'a>),
    /// A Boolean column stored in packed form.
    Packed(&'a PackedBits),
}

impl Source<'_> {
    /// Returns the number of variables in this column.
    pub fn num_vars(&self) -> usize {
        match self {
            Self::Dense(t) => t.num_vars(),
            Self::Packed(t) => t.num_vars(),
        }
    }

    /// Returns the embedded value at one Boolean vertex without allocating.
    ///
    /// Panics if `index` lies outside the table, including in its padding.
    pub fn value(&self, index: usize) -> Q {
        match self {
            Self::Dense(t) => t.value(index),
            Self::Packed(t) => {
                assert!(index < 1 << t.num_vars);
                if bool::from(t.bit(index)) {
                    Q::ONE
                } else {
                    Q::ZERO
                }
            }
        }
    }

    // One contiguous low-coordinate tile. The same weights serve all columns.
    fn tile(self, start: usize, weights: &[Q]) -> Q {
        match weights {
            [_] => return self.value(start),
            &[_, r] => {
                return match self {
                    Self::Packed(t) => fold_bit(t.bit(start), t.bit(start + 1), r),
                    Self::Dense(Table::Bit(t)) => {
                        let v = t.evaluations();
                        fold_bit(v[start], v[start + 1], r)
                    }
                    Self::Dense(Table::Base(t)) => {
                        let v = t.evaluations();
                        Q::embed(v[start]) + r.mul_base(v[start + 1] - v[start])
                    }
                    Self::Dense(Table::Extension(t)) => {
                        let v = t.evaluations();
                        v[start] + r * (v[start + 1] - v[start])
                    }
                };
            }
            _ => {}
        }
        let end = start + weights.len();
        let mut sum = Q::ZERO;
        match self {
            Self::Packed(t) => {
                for (i, &w) in weights.iter().enumerate() {
                    if bool::from(t.bit(start + i)) {
                        sum += w;
                    }
                }
            }
            Self::Dense(Table::Bit(t)) => {
                for (&bit, &w) in t.evaluations()[start..end].iter().zip(weights) {
                    if bool::from(bit) {
                        sum += w;
                    }
                }
            }
            Self::Dense(Table::Base(t)) => {
                for (&x, &w) in t.evaluations()[start..end].iter().zip(weights) {
                    sum += w.mul_base(x);
                }
            }
            Self::Dense(Table::Extension(t)) => {
                for (&x, &w) in t.evaluations()[start..end].iter().zip(weights) {
                    sum += w * x;
                }
            }
        }
        sum
    }
}

const TILE_VARS: usize = 8;

// Keep at most 256 weights. A binary carry combines adjacent tiles at
// each higher coordinate, with one saved left value per level.
struct Prefix {
    weights: Vec<Q>,
    upper: Vec<Q>,
    left: Vec<Q>,
}

impl Prefix {
    fn new(max_vars: usize) -> Self {
        let mut weights = Vec::with_capacity(1 << max_vars.min(TILE_VARS));
        weights.push(Q::ONE);
        let levels = max_vars.saturating_sub(TILE_VARS);
        Self {
            weights,
            upper: Vec::with_capacity(levels),
            left: vec![Q::ZERO; levels],
        }
    }

    fn bind(&mut self, r: Q) {
        if self.weights.len() == 1 << TILE_VARS {
            self.upper.push(r);
        } else {
            // The new coordinate is the most significant low bit.
            for i in 0..self.weights.len() {
                let one = self.weights[i] * r;
                self.weights[i] -= one;
                self.weights.push(one);
            }
        }
    }

    fn read(&mut self, source: Source<'_>, index: usize) -> Q {
        let width = self.weights.len();
        let levels = self.upper.len();
        let base = (index << levels) * width;
        if levels == 0 {
            return source.tile(base, &self.weights);
        }
        for tile in 0usize..1 << levels {
            let mut value = source.tile(base + tile * width, &self.weights);
            // Each trailing one closes a previously started pair of subtrees.
            let merges = tile.trailing_ones() as usize;
            for level in 0..merges {
                let left = self.left[level];
                value = left + self.upper[level] * (value - left);
            }
            if merges == levels {
                return value;
            }
            self.left[merges] = value;
        }
        unreachable!("the final tile closes the entire block")
    }
}

enum Storage {
    Prefix(Prefix),
    Dense(Vec<Mle<Q>>),
    // Retain the last reconstructed pair per input and the final challenge.
    Last(Vec<(Q, Q)>, Q),
}

/// An interactive prover that trades extra source reads for smaller working tables.
///
/// A delay of `t` skips storing the first `t` folds. Until then each message
/// reconstructs adjacent pairs directly from the original columns. Bind
/// `t + 1` materializes the reduced tables if another round remains.
/// For `t >= n − 1`, reuse the final message's input pairs at [`Self::finish`]
/// instead of rereading the sources. Zero variables need no rounds.
/// The protocol, coefficient order and challenge order match [`crate::Prover`].
///
/// ```
/// use kyet_field::{Field, Quadratic128 as Q};
/// use kyet_sumcheck::{Circuit, Error, PackedBits, Source, StreamingProver};
///
/// # fn main() -> Result<(), Error> {
/// let x = PackedBits::from_bytes(1, vec![0b10])?;
/// let inputs = [Source::Packed(&x)];
/// let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0])])?;
/// let mut p = StreamingProver::new(&c, 1, &inputs, 1)?;
/// assert_eq!(p.initial_claim(), Q::ONE);
/// assert_eq!(p.round_polynomial()?.coefficients(), &[Q::ZERO, Q::ZERO, Q::ONE]);
/// p.bind(Q::ONE)?; // Deterministic for this example.
/// assert_eq!(p.finish()?, [Q::ONE]);
/// # Ok(()) }
/// ```
pub struct StreamingProver<'a> {
    circuit: &'a Circuit<Q>,
    sources: &'a [Source<'a>],
    n: usize,
    delay: usize,
    bound: usize,
    pending: bool,
    storage: Storage,
}

impl<'a> StreamingProver<'a> {
    /// Checks the input count, dimensions and working sizes before allocation.
    ///
    /// Rejects `delay > num_vars` with [`Error::Dimension`]. Reserves at most
    /// 256 low-coordinate weights and two scalars per higher coordinate.
    /// The caller must budget physical memory for the chosen delay.
    pub fn new(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        sources: &'a [Source<'a>],
        delay: usize,
    ) -> Result<Self, Error> {
        let len = cube_size(num_vars)?;
        if sources.len() != circuit.input_count() {
            return Err(Error::InputCount);
        }
        if delay > num_vars || sources.iter().any(|s| s.num_vars() != num_vars) {
            return Err(Error::Dimension);
        }
        let prefix_vars = (delay + 1).min(num_vars.saturating_sub(1));
        let entries = (len >> prefix_vars)
            .checked_mul(sources.len())
            .ok_or(Error::ResourceLimit)?;
        Layout::array::<Q>(entries).map_err(|_| Error::ResourceLimit)?;
        Ok(Self {
            circuit,
            sources,
            n: num_vars,
            delay,
            bound: 0,
            pending: false,
            storage: Storage::Prefix(Prefix::new(prefix_vars)),
        })
    }

    /// Computes the original Boolean sum, independently of any bindings.
    ///
    /// Makes one pass over the borrowed sources with one scalar per input
    /// and gate. Input-free constants cancel on a positive-dimensional cube.
    pub fn initial_claim(&self) -> Q {
        if self.sources.is_empty() && self.n != 0 {
            return Q::ZERO;
        }
        let mut row = vec![Q::ZERO; self.sources.len()];
        let mut gates = vec![Q::ZERO; self.circuit.gates().len()];
        let mut sum = Q::ZERO;
        for i in 0..1 << self.n {
            for (slot, source) in row.iter_mut().zip(self.sources) {
                *slot = source.value(i);
            }
            sum += self.circuit.evaluate_into(&row, &mut gates);
        }
        sum
    }

    /// Returns the next full polynomial using reference convolution.
    ///
    /// Allocates one pair per input, one scalar per gate coefficient and
    /// the root accumulator. If no dense tables were needed, retains the
    /// final pairs for opening. Returns [`Error::PendingRound`] before a bind
    /// or [`Error::Finished`] when no variables remain.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.bound == self.n {
            return Err(Error::Finished);
        }
        if self.pending {
            return Err(Error::PendingRound);
        }
        let len = 1usize << (self.n - self.bound);
        let mut round = Round::new(self.circuit);
        if !self.sources.is_empty() || len == 2 {
            let mut pairs = vec![(Q::ZERO, Q::ZERO); self.sources.len()];
            match &mut self.storage {
                Storage::Dense(columns) => {
                    for i in (0..len).step_by(2) {
                        for (pair, column) in pairs.iter_mut().zip(columns.iter()) {
                            let values = column.evaluations();
                            *pair = (values[i], values[i + 1]);
                        }
                        round.push(&pairs);
                    }
                }
                Storage::Prefix(prefix) => {
                    for i in (0..len).step_by(2) {
                        for (pair, &source) in pairs.iter_mut().zip(self.sources) {
                            *pair = (prefix.read(source, i), prefix.read(source, i + 1));
                        }
                        round.push(&pairs);
                    }
                    if len == 2 {
                        self.storage = Storage::Last(pairs, Q::ZERO);
                    }
                }
                Storage::Last(..) => unreachable!("final message already sent"),
            }
        }
        self.pending = true;
        Ok(round.finish())
    }

    /// Binds the next low coordinate after a message.
    ///
    /// At bind `delay + 1`, if another round remains, allocates
    /// `2^(n - delay - 1)` extension elements per input and drops the
    /// prefix. Later folds reuse those allocations. With no materialization
    /// the last bind only records the challenge. Returns [`Error::MissingRound`]
    /// or [`Error::Finished`] for a challenge out of order.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.bound == self.n {
            return Err(Error::Finished);
        }
        if !self.pending {
            return Err(Error::MissingRound);
        }
        self.pending = false;
        self.bound += 1;
        match &mut self.storage {
            Storage::Last(_, challenge) => *challenge = r,
            Storage::Dense(columns) => {
                for column in columns {
                    column.fold_in_place(r).expect("a remaining variable");
                }
            }
            Storage::Prefix(prefix) => {
                prefix.bind(r);
                if self.bound > self.delay {
                    let len = 1usize << (self.n - self.bound);
                    let mut columns = Vec::with_capacity(self.sources.len());
                    for &source in self.sources {
                        let values = (0..len).map(|i| prefix.read(source, i)).collect();
                        columns.push(Mle::from_evaluations(values).expect("power-of-two length"));
                    }
                    self.storage = Storage::Dense(columns);
                }
            }
        }
        Ok(())
    }

    /// Returns one evaluation per input, in the agreed order.
    ///
    /// Allocates the result vector. For positive dimension, uses either
    /// folded columns or one cached pair per input. Only the zero-variable
    /// case reads each source. Returns [`Error::Incomplete`] before all binds.
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if self.bound != self.n {
            return Err(Error::Incomplete);
        }
        Ok(match self.storage {
            Storage::Dense(columns) => columns.iter().map(|t| t.evaluations()[0]).collect(),
            Storage::Last(pairs, r) => pairs.into_iter().map(|(a, b)| a + r * (b - a)).collect(),
            Storage::Prefix(_) => self.sources.iter().map(|s| s.value(0)).collect(),
        })
    }
}
