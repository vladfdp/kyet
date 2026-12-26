//! Experimental basis conversions with the same roots as `kyet-field`.
//! Fixed scans make no constant-time guarantee. Indexed tables require public inputs.

use kyet_field::{Binary64, Binary128, Quadratic128, Tower64};

/// A change of basis at fixed field degree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Polynomial to tower coordinates at degree 64.
    BinaryToTower,
    /// Tower to polynomial coordinates at degree 64.
    TowerToBinary,
    /// Quadratic to polynomial coordinates at degree 128.
    QuadraticToBinary,
    /// Polynomial to quadratic coordinates at degree 128.
    BinaryToQuadratic,
}

impl Direction {
    /// Returns the number of 64-bit words per input or output element.
    pub fn width(self) -> usize {
        match self {
            Self::BinaryToTower | Self::TowerToBinary => 1,
            Self::QuadraticToBinary | Self::BinaryToQuadratic => 2,
        }
    }

    /// Builds the fixed columns or a public-input byte table, low words first.
    ///
    /// The fixed map occupies 512 B or 2 KiB at degree 64 or 128. For public
    /// inputs the 16 KiB or 64 KiB table is built alongside those columns.
    pub fn map(self, public: bool) -> Vec<u64> {
        let width = self.width();
        let mut columns = vec![0; 64 * width * width];
        for (i, dst) in columns.chunks_exact_mut(width).enumerate() {
            let mut input = [0; 2];
            input[i / 64] = 1 << (i % 64);
            self.cpu(&input[..width], dst, false);
        }
        if !public {
            return columns;
        }

        // Remove one set bit and XOR its image into a previously built entry.
        let mut table = vec![0; 8 * width * 256 * width];
        for (position, row) in table.chunks_exact_mut(256 * width).enumerate() {
            for byte in 1usize..256 {
                let bit = 8 * position + byte.trailing_zeros() as usize;
                let rest = byte & (byte - 1);
                for k in 0..width {
                    row[byte * width + k] = row[rest * width + k] ^ columns[bit * width + k];
                }
            }
        }
        table
    }

    /// Converts complete elements into a preallocated output using the CPU.
    ///
    /// Store the low word or constant coordinate first. Set `public` only for
    /// public inputs to allow byte-indexed reads. Empty slices are valid.
    ///
    /// # Panics
    ///
    /// Panics if lengths differ or include a partial element.
    pub fn cpu(self, input: &[u64], output: &mut [u64], public: bool) {
        let width = self.width();
        assert_eq!(input.len(), output.len());
        assert_eq!(input.len() % width, 0);
        for (src, dst) in input
            .chunks_exact(width)
            .zip(output.chunks_exact_mut(width))
        {
            match self {
                Self::BinaryToTower => {
                    let x = Binary64::from_bits(src[0]).unwrap();
                    dst[0] = if public {
                        x.to_tower_public()
                    } else {
                        x.to_tower()
                    }
                    .to_bits();
                }
                Self::TowerToBinary => {
                    let x = Tower64::from_bits(src[0]).unwrap();
                    dst[0] = if public {
                        x.to_binary_public()
                    } else {
                        x.to_binary()
                    }
                    .to_bits();
                }
                Self::QuadraticToBinary => {
                    let x = Quadratic128::new(
                        Binary64::from_bits(src[0]).unwrap(),
                        Binary64::from_bits(src[1]).unwrap(),
                    );
                    let bits = if public {
                        x.to_binary_public()
                    } else {
                        x.to_binary()
                    }
                    .to_bits();
                    dst[0] = bits as u64;
                    dst[1] = (bits >> 64) as u64;
                }
                Self::BinaryToQuadratic => {
                    let x = Binary128::from_bits(u128::from(src[0]) | (u128::from(src[1]) << 64))
                        .unwrap();
                    let (a, b) = if public {
                        x.to_quadratic_public()
                    } else {
                        x.to_quadratic()
                    }
                    .into_components();
                    dst[0] = a.to_bits();
                    dst[1] = b.to_bits();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Direction::*;

    #[test]
    fn one_hot_columns_and_byte_rows() {
        for direction in [
            BinaryToTower,
            TowerToBinary,
            QuadraticToBinary,
            BinaryToQuadratic,
        ] {
            let width = direction.width();
            let columns = direction.map(false);
            let table = direction.map(true);
            assert_eq!(columns.len(), 64 * width * width);
            assert_eq!(table.len(), 8 * width * 256 * width);

            // Exercise every column and every byte position including byte zero.
            for (i, expected) in table.chunks_exact(width).enumerate() {
                let mut input = [0; 2];
                let position = i / 256;
                let byte = (i % 256) as u64;
                input[position / 8] = byte << (8 * (position % 8));
                for public in [false, true] {
                    let mut out = [0; 2];
                    direction.cpu(&input[..width], &mut out[..width], public);
                    assert_eq!(&out[..width], expected, "{direction:?} entry {i}");
                }
                if byte.is_power_of_two() {
                    let bit = position * 8 + byte.trailing_zeros() as usize;
                    assert_eq!(&columns[bit * width..(bit + 1) * width], expected);
                }
            }
        }
    }
}
