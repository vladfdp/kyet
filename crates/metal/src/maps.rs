//! Synchronous experimental equality expansion and basis conversions.

use crate::{Coordinate, Direction, Error, MetalContext, dispatch::Job, fold::coordinates};
use kyet_field::{Field, Quadratic128};

impl MetalContext {
    /// Returns equality weights in Boolean index order with coordinate zero low.
    ///
    /// The empty point yields one without dispatch. Otherwise one shared table
    /// grows in place over ordered levels before a single wait and readback.
    /// The shared and returned tables each hold `2^point.len()` elements.
    /// Rejects dimensions exceeding shader indices or device allocation limits.
    pub fn equality(&mut self, point: &[Quadratic128]) -> Result<Vec<Quadratic128>, Error> {
        if point.is_empty() {
            return Ok(vec![Quadratic128::ONE]);
        }
        if point.len() >= u32::BITS as usize {
            return Err(Error::Limit);
        }
        let count = 1usize << point.len();
        let mut table = self.alloc(count * 16, false)?;
        table.words_mut()[..2].copy_from_slice(&coordinates(Quadratic128::ONE));

        // p[0] is the coordinate, p[1].x is the high child's offset.
        let params: Vec<_> = point
            .iter()
            .enumerate()
            .map(|(level, &r)| {
                let [a, b] = coordinates(r);
                [a, b, 1u64 << level, 0]
            })
            .collect();
        let jobs: Vec<_> = params
            .iter()
            .enumerate()
            .map(|(level, p)| Job {
                name: "equality",
                buffers: [Some(&table), None, None],
                params: p,
                threads: 1 << level,
                group: 0,
            })
            .collect();
        self.submit(&jobs)?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(count)
            .map_err(|_| Error::Allocation)?;
        result.extend(table.words().chunks_exact(2).map(Quadratic128::decode));
        Ok(result)
    }

    /// Caches the requested conversion map in shared storage.
    ///
    /// A matching map is reused until another map is requested or [`Self::clear`]
    /// is called. Preparation briefly holds both the CPU and Metal copies of
    /// [`Direction::map`]. Only public inputs may use the byte-indexed variant.
    pub fn prepare_conversion(&mut self, direction: Direction, public: bool) -> Result<(), Error> {
        if matches!(&self.basis, Some((d,p,_)) if *d == direction && *p == public) {
            return Ok(());
        }
        self.basis = None;
        let words = direction.map(public);
        let mut map = self.alloc(words.len() * 8, false)?;
        map.words_mut().copy_from_slice(&words);
        self.basis = Some((direction, public, map));
        Ok(())
    }

    /// Returns converted elements in order, low word or constant coordinate first.
    ///
    /// The fixed scan makes no constant-time guarantee. Set `public` only for
    /// public inputs to allow input-indexed table reads. An incomplete element
    /// returns [`Error::Shape`]. Empty input needs no dispatch. Otherwise this
    /// caches one map and uses two shared buffers and one returned vector,
    /// each the size of the input. Fixed scans of at least 2^18 degree-128
    /// elements reuse both buffers and share columns over four outputs.
    pub fn convert(
        &mut self,
        direction: Direction,
        input: &[u64],
        public: bool,
    ) -> Result<Vec<u64>, Error> {
        if !public && direction.width() == 2 && input.len() >= 2 << 18 {
            return self.scan_variant(direction, input, 17);
        }
        self.convert_fresh(direction, input, public)
    }

    /// Converts words with fresh input and output buffers and a cached map.
    ///
    /// This uses the general shader with the same format, input visibility
    /// restrictions and error conditions as [`Self::convert`]. Neither shared
    /// payload remains in the context pool after the call.
    pub fn convert_fresh(
        &mut self,
        direction: Direction,
        input: &[u64],
        public: bool,
    ) -> Result<Vec<u64>, Error> {
        let width = direction.width();
        if input.len() % width != 0 {
            return Err(Error::Shape);
        }
        if input.is_empty() {
            return Ok(Vec::new());
        }
        if input.len() > u32::MAX as usize {
            return Err(Error::Limit);
        }
        self.prepare_conversion(direction, public)?;
        let bytes = std::mem::size_of_val(input);
        let mut src = self.alloc(bytes, false)?;
        let dst = self.alloc(bytes, false)?;
        src.words_mut().copy_from_slice(input);

        // Temporarily own the read-only map while submit borrows the context.
        // On this little-endian target p[0].x is width and p[0].y is public.
        let cached = self.basis.take().expect("map prepared above");
        let status = self.submit(&[Job {
            name: "convert",
            buffers: [Some(&src), Some(&dst), Some(&cached.2)],
            params: &[width as u64 | (u64::from(public) << 32), 0],
            threads: input.len() / width,
            group: 0,
        }]);
        self.basis = Some(cached);
        status?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(input.len())
            .map_err(|_| Error::Allocation)?;
        result.extend_from_slice(dst.words());
        Ok(result)
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn cache_keys_include_direction_and_access_mode() {
    use Direction::*;
    let mut gpu = MetalContext::new().unwrap();
    assert!(
        gpu.convert(BinaryToQuadratic, &[], false)
            .unwrap()
            .is_empty()
    );
    assert!(gpu.basis.is_none());
    for direction in [
        BinaryToTower,
        TowerToBinary,
        QuadraticToBinary,
        BinaryToQuadratic,
    ] {
        let w = direction.width();
        let input = &[2, 1 << 63][..w];
        let mut expected = vec![0; w];
        direction.cpu(input, &mut expected, false);
        for public in [false, true, false] {
            gpu.prepare_conversion(direction, public).unwrap();
            assert_eq!(gpu.convert(direction, input, public).unwrap(), expected);
            let (cached, indexed, map) = gpu.basis.as_ref().unwrap();
            assert_eq!((*cached, *indexed), (direction, public));
            assert_eq!(map.bytes(), w * w * if public { 16384 } else { 512 });
        }
    }
    gpu.clear();
    assert!(gpu.basis.is_none());
}
