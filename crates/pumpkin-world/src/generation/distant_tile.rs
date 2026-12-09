//! Prototype wire format for provisional, low-resolution distant terrain.
//!
//! A height tile conveys the seeded noise-router's estimated surface only.
//! It has no caves, features, structures, biome surface blocks or authoritative
//! block/light data, and MUST NOT satisfy the canonical chunk journal.
//!
//! Packet body (big-endian): version:u8, sample_step:u8, chunk_x:i32,
//! chunk_z:i32, then (16/sample_step+1)^2 signed i16 height samples in
//! row-major Z/X order. The shared edge is included for seamless tiles.

pub const CHANNEL: &str = "ironore:lod_height_tile";
pub const VERSION: u8 = 1;
const HEADER_BYTES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileError {
    Truncated,
    Version,
    InvalidStep,
    WrongLength,
    InvalidSamples,
    OutsideTile,
}

impl std::fmt::Display for TileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TileError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeightTile {
    chunk_x: i32,
    chunk_z: i32,
    step: u8,
    heights: Box<[i16]>,
}

impl HeightTile {
    pub fn new(chunk_x: i32, chunk_z: i32, step: u8, heights: Vec<i16>) -> Result<Self, TileError> {
        let side = side(step).ok_or(TileError::InvalidStep)?;
        if heights.len() != side * side {
            return Err(TileError::InvalidSamples);
        }
        Ok(Self {
            chunk_x,
            chunk_z,
            step,
            heights: heights.into_boxed_slice(),
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, TileError> {
        if bytes.len() < HEADER_BYTES {
            return Err(TileError::Truncated);
        }
        if bytes[0] != VERSION {
            return Err(TileError::Version);
        }
        let step = bytes[1];
        let side = side(step).ok_or(TileError::InvalidStep)?;
        if bytes.len() != HEADER_BYTES + side * side * 2 {
            return Err(TileError::WrongLength);
        }
        let chunk_x = i32::from_be_bytes(bytes[2..6].try_into().expect("validated length"));
        let chunk_z = i32::from_be_bytes(bytes[6..10].try_into().expect("validated length"));
        let heights = bytes[HEADER_BYTES..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|bytes| i16::from_be_bytes([bytes[0], bytes[1]]))
            .collect();
        Ok(Self {
            chunk_x,
            chunk_z,
            step,
            heights,
        })
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER_BYTES + 2 * self.heights.len());
        bytes.extend_from_slice(&[VERSION, self.step]);
        bytes.extend_from_slice(&self.chunk_x.to_be_bytes());
        bytes.extend_from_slice(&self.chunk_z.to_be_bytes());
        for &height in &self.heights {
            bytes.extend_from_slice(&height.to_be_bytes());
        }
        bytes
    }

    #[must_use]
    pub fn chunk(&self) -> (i32, i32) {
        (self.chunk_x, self.chunk_z)
    }

    #[must_use]
    pub fn step(&self) -> u8 {
        self.step
    }

    #[must_use]
    pub fn heights(&self) -> &[i16] {
        &self.heights
    }

    /// Bilinear coarse preview height at block coordinates within [0,16]^2.
    /// This is for drawing distant silhouettes, never physics or gameplay.
    pub fn height_at(&self, local_x: u8, local_z: u8) -> Result<i32, TileError> {
        if local_x > 16 || local_z > 16 {
            return Err(TileError::OutsideTile);
        }
        let stride = usize::from(self.step);
        let side = side(self.step).expect("validated step");
        let x = usize::from(local_x);
        let z = usize::from(local_z);
        let x0 = x / stride;
        let z0 = z / stride;
        let x1 = (x0 + 1).min(side - 1);
        let z1 = (z0 + 1).min(side - 1);
        let dx = (x % stride) as i32;
        let dz = (z % stride) as i32;
        let s = stride as i32;
        let h00 = i32::from(self.heights[z0 * side + x0]);
        let h10 = i32::from(self.heights[z0 * side + x1]);
        let h01 = i32::from(self.heights[z1 * side + x0]);
        let h11 = i32::from(self.heights[z1 * side + x1]);
        Ok(
            (h00 * (s - dx) * (s - dz) + h10 * dx * (s - dz) + h01 * (s - dx) * dz + h11 * dx * dz)
                / (s * s),
        )
    }
}

fn side(step: u8) -> Option<usize> {
    match step {
        4 | 8 | 16 => Some(16 / usize::from(step) + 1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pumpkin_fixture_decodes_and_encodes_exact_wire() {
        let fixture = [
            1, 8, 255, 255, 255, 225, 0, 0, 7, 208, 255, 206, 255, 209, 255, 212, 255, 215, 255,
            218, 255, 221, 255, 224, 255, 227, 255, 230,
        ];
        let tile = HeightTile::decode(&fixture).unwrap();
        assert_eq!(tile.chunk(), (-31, 2000));
        assert_eq!(tile.step(), 8);
        assert_eq!(
            tile.heights(),
            &[-50, -47, -44, -41, -38, -35, -32, -29, -26]
        );
        assert_eq!(tile.encode(), fixture);
    }

    #[test]
    fn length_version_and_step_are_strict() {
        let tile = HeightTile::new(0, 0, 4, vec![70; 25]).unwrap();
        let bytes = tile.encode();
        assert_eq!(bytes.len(), 60);
        assert_eq!(HeightTile::decode(&bytes), Ok(tile));
        assert_eq!(HeightTile::decode(&bytes[..8]), Err(TileError::Truncated));
        assert_eq!(
            HeightTile::decode(&bytes[..59]),
            Err(TileError::WrongLength)
        );
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(HeightTile::decode(&trailing), Err(TileError::WrongLength));
        let mut invalid = bytes.clone();
        invalid[1] = 1;
        assert_eq!(HeightTile::decode(&invalid), Err(TileError::InvalidStep));
        invalid = bytes;
        invalid[0] = 2;
        assert_eq!(HeightTile::decode(&invalid), Err(TileError::Version));
    }

    #[test]
    fn interpolation_keeps_shared_edges_and_negative_coordinates() {
        let west = HeightTile::new(-2, 7, 16, vec![0, 16, 10, 26]).unwrap();
        let east = HeightTile::new(-1, 7, 16, vec![16, 32, 26, 42]).unwrap();
        for z in 0..=16 {
            assert_eq!(
                west.height_at(16, z).unwrap(),
                east.height_at(0, z).unwrap()
            );
        }
        assert_eq!(west.height_at(8, 8), Ok(13));
        assert_eq!(west.height_at(17, 0), Err(TileError::OutsideTile));
    }
}
