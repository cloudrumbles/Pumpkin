use crate::generation::noise::router::chunk_noise_router::{
    ChunkNoiseFunctionComponent, MutableChunkNoiseFunctionComponentImpl,
};
use crate::generation::noise::router::density_volume::DensityVolume;
pub use pumpkin_data::structures::TerrainAdaptation;
use pumpkin_util::math::{block_box::BlockBox, vector3::Vector3};
use std::{ops::Range, sync::OnceLock};

use super::{NoiseFunctionComponentRange, StaticIndependentChunkNoiseFunctionComponentImpl};

pub const BEARD_KERNEL_RADIUS: i32 = 12;
pub const BEARD_KERNEL_SIZE: i32 = 24;

static BEARD_KERNEL: OnceLock<[f32; 13824]> = OnceLock::new();

#[expect(clippy::large_stack_arrays)]
fn get_beard_kernel() -> &'static [f32; 13824] {
    BEARD_KERNEL.get_or_init(|| {
        let mut kernel = [0.0; 13824];
        for zi in 0..BEARD_KERNEL_SIZE {
            for xi in 0..BEARD_KERNEL_SIZE {
                for yi in 0..BEARD_KERNEL_SIZE {
                    kernel[(zi * 24 * 24 + xi * 24 + yi) as usize] =
                        compute_beard_contribution_kernel(
                            xi - BEARD_KERNEL_RADIUS,
                            yi - BEARD_KERNEL_RADIUS,
                            zi - BEARD_KERNEL_RADIUS,
                        ) as f32;
                }
            }
        }
        kernel
    })
}

fn compute_beard_contribution_kernel(dx: i32, dy: i32, dz: i32) -> f64 {
    compute_beard_contribution(dx, dy as f64 + 0.5, dz)
}

fn compute_beard_contribution(dx: i32, dy: f64, dz: i32) -> f64 {
    let dx = dx as f64;
    let dz = dz as f64;
    let distance_sqr = dx * dx + dy * dy + dz * dz;
    std::f64::consts::E.powf(-distance_sqr / 16.0)
}

fn get_bury_contribution(dx: f32, dy: f32, dz: f32) -> f32 {
    let distance_sq = dx * dx + dy * dy + dz * dz;
    if distance_sq >= 36.0 {
        0.0
    } else {
        1.0 - distance_sq.sqrt() / 6.0
    }
}

fn get_beard_contribution(dx: i32, dy: i32, dz: i32, y_to_ground: i32) -> f32 {
    let xi = dx + BEARD_KERNEL_RADIUS;
    let yi = dy + BEARD_KERNEL_RADIUS;
    let zi = dz + BEARD_KERNEL_RADIUS;

    if is_in_kernel_range(xi) && is_in_kernel_range(yi) && is_in_kernel_range(zi) {
        let dy_with_offset = y_to_ground as f32 + 0.5;
        let distance_sqr =
            (dx as f32) * (dx as f32) + dy_with_offset * dy_with_offset + (dz as f32) * (dz as f32);
        let value = -dy_with_offset
            * (pumpkin_util::math::fast_inv_sqrt((distance_sqr / 2.0) as f64) as f32)
            / 2.0;
        let kernel = get_beard_kernel();
        value * kernel[(zi * 24 * 24 + xi * 24 + yi) as usize]
    } else {
        0.0
    }
}

const fn is_in_kernel_range(xi: i32) -> bool {
    xi >= 0 && xi < BEARD_KERNEL_SIZE
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeardifierJunction {
    pub x: i32,
    pub ground_y: i32,
    pub z: i32,
}

// Corresponds to Beardifier.Rigid in Java
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeardifierStructure {
    pub bounding_box: BlockBox,
    pub terrain_adaptation: TerrainAdaptation,
    pub ground_level_delta: i32,
}

pub type BeardifierRigid = BeardifierStructure;

impl BeardifierJunction {
    const fn reach(&self) -> BlockBox {
        BlockBox::new(
            self.x - BEARD_KERNEL_RADIUS,
            self.ground_y - BEARD_KERNEL_RADIUS,
            self.z - BEARD_KERNEL_RADIUS,
            self.x + BEARD_KERNEL_RADIUS,
            self.ground_y + BEARD_KERNEL_RADIUS,
            self.z + BEARD_KERNEL_RADIUS,
        )
    }

    fn contribution(&self, block_x: i32, block_y: i32, block_z: i32) -> f32 {
        let dy = block_y - self.ground_y;
        get_beard_contribution(block_x - self.x, dy, block_z - self.z, dy) * 0.4
    }
}

impl BeardifierStructure {
    const fn ground_y(&self) -> i32 {
        self.bounding_box.min.y + self.ground_level_delta
    }

    fn reach(&self) -> BlockBox {
        let bounds = &self.bounding_box;
        let ground_y = self.ground_y();
        BlockBox::new(
            bounds.min.x - BEARD_KERNEL_RADIUS,
            bounds.min.y.min(ground_y) - BEARD_KERNEL_RADIUS,
            bounds.min.z - BEARD_KERNEL_RADIUS,
            bounds.max.x + BEARD_KERNEL_RADIUS,
            bounds.max.y.max(ground_y) + BEARD_KERNEL_RADIUS,
            bounds.max.z + BEARD_KERNEL_RADIUS,
        )
    }

    fn contribution(&self, block_x: i32, block_y: i32, block_z: i32) -> f32 {
        let bounds = &self.bounding_box;
        let dx = 0.max((bounds.min.x - block_x).max(block_x - bounds.max.x));
        let dz = 0.max((bounds.min.z - block_z).max(block_z - bounds.max.z));
        let ground_y = self.ground_y();
        let dy_to_ground = block_y - ground_y;

        match self.terrain_adaptation {
            TerrainAdaptation::None => 0.0,
            TerrainAdaptation::Bury => {
                get_bury_contribution(dx as f32, dy_to_ground as f32 / 2.0, dz as f32)
            }
            TerrainAdaptation::BeardThin => {
                get_beard_contribution(dx, dy_to_ground, dz, dy_to_ground) * 0.8
            }
            TerrainAdaptation::BeardBox => {
                let dy = 0.max((ground_y - block_y).max(block_y - bounds.max.y));
                get_beard_contribution(dx, dy, dz, dy_to_ground) * 0.8
            }
            TerrainAdaptation::Encapsulate => {
                let dy = 0.max((bounds.min.y - block_y).max(block_y - bounds.max.y));
                get_bury_contribution(dx as f32 / 2.0, dy as f32 / 2.0, dz as f32 / 2.0) * 0.8
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Beardifier {
    pub structures: Vec<BeardifierStructure>,
    pub junctions: Vec<BeardifierJunction>,
    pub affected_box: Option<BlockBox>,
}

impl Beardifier {
    pub const EMPTY: Self = Self {
        structures: Vec::new(),
        junctions: Vec::new(),
        affected_box: None,
    };

    #[must_use]
    pub const fn new(
        structures: Vec<BeardifierStructure>,
        junctions: Vec<BeardifierJunction>,
        affected_box: Option<BlockBox>,
    ) -> Self {
        Self {
            structures,
            junctions,
            affected_box,
        }
    }

    #[must_use]
    pub const fn empty() -> Self {
        Self::EMPTY
    }

    #[must_use]
    pub fn reaches(&self, volume: &DensityVolume, min_y: i32, max_y: i32) -> bool {
        let slab = BlockBox::new(
            volume.min_block_x,
            min_y,
            volume.min_block_z,
            volume.max_block_x(),
            max_y,
            volume.max_block_z(),
        );
        self.affected_box
            .is_some_and(|affected| affected.intersects(&slab))
            && (self
                .structures
                .iter()
                .any(|structure| structure.reach().intersects(&slab))
                || self
                    .junctions
                    .iter()
                    .any(|junction| junction.reach().intersects(&slab)))
    }

    #[must_use]
    pub fn sample_value_unchecked(&self, block_x: i32, block_y: i32, block_z: i32) -> f32 {
        let mut noise_value = 0.0;
        for structure in &self.structures {
            noise_value += structure.contribution(block_x, block_y, block_z);
        }
        for junction in &self.junctions {
            noise_value += junction.contribution(block_x, block_y, block_z);
        }
        noise_value
    }
}

fn steps_inside(min: i32, max: i32, origin: i32, step: i32, size: usize) -> Range<usize> {
    let first = (min - origin)
        .max(0)
        .cast_unsigned()
        .div_ceil(step.cast_unsigned()) as usize;
    let end = ((max - origin).div_euclid(step) + 1).max(0) as usize;
    let end = end.min(size);
    first.min(end)..end
}

fn add_contributions(
    buffer: &mut [f32],
    volume: &DensityVolume,
    affected: &BlockBox,
    reach: &BlockBox,
    contribution: impl Fn(i32, i32, i32) -> f32,
) {
    let inside = |min: i32, max: i32, reach_min: i32, reach_max: i32, origin, step, size| {
        steps_inside(min.max(reach_min), max.min(reach_max), origin, step, size)
    };
    let xs = inside(
        affected.min.x,
        affected.max.x,
        reach.min.x,
        reach.max.x,
        volume.min_block_x,
        volume.step_block_x,
        volume.size_x,
    );
    let ys = inside(
        affected.min.y,
        affected.max.y,
        reach.min.y,
        reach.max.y,
        volume.min_block_y,
        volume.step_block_y,
        volume.size_y,
    );
    let zs = inside(
        affected.min.z,
        affected.max.z,
        reach.min.z,
        reach.max.z,
        volume.min_block_z,
        volume.step_block_z,
        volume.size_z,
    );
    for z in zs {
        let block_z = volume.block_z(z);
        for x in xs.clone() {
            let block_x = volume.block_x(x);
            for y in ys.clone() {
                buffer[volume.index_unchecked(x, y, z)] +=
                    contribution(block_x, volume.block_y(y), block_z);
            }
        }
    }
}

impl StaticIndependentChunkNoiseFunctionComponentImpl for Beardifier {
    fn sample(&self, pos: &Vector3<i32>) -> f32 {
        let Some(affected_box) = self.affected_box else {
            return 0.0;
        };

        let block_x = pos.x;
        let block_y = pos.y;
        let block_z = pos.z;

        if !affected_box.contains(block_x, block_y, block_z) {
            return 0.0;
        }

        self.sample_value_unchecked(block_x, block_y, block_z)
    }
}

impl MutableChunkNoiseFunctionComponentImpl for Beardifier {
    fn sample(
        &mut self,
        _component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        StaticIndependentChunkNoiseFunctionComponentImpl::sample(self, pos)
    }

    fn sample_volume(
        &mut self,
        _component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        buffer.fill(0.0);
        let Some(affected_box) = self.affected_box else {
            return;
        };
        for structure in &self.structures {
            add_contributions(
                buffer,
                volume,
                &affected_box,
                &structure.reach(),
                |x, y, z| structure.contribution(x, y, z),
            );
        }
        for junction in &self.junctions {
            add_contributions(
                buffer,
                volume,
                &affected_box,
                &junction.reach(),
                |x, y, z| junction.contribution(x, y, z),
            );
        }
    }
}

impl NoiseFunctionComponentRange for Beardifier {
    fn min(&self) -> f32 {
        f32::NEG_INFINITY
    }

    fn max(&self) -> f32 {
        f32::INFINITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn structure(
        corner: [i32; 3],
        size: [i32; 3],
        terrain_adaptation: TerrainAdaptation,
        ground_level_delta: i32,
    ) -> BeardifierStructure {
        let [x, y, z] = corner;
        BeardifierStructure {
            bounding_box: BlockBox::new(x, y, z, x + size[0], y + size[1], z + size[2]),
            terrain_adaptation,
            ground_level_delta,
        }
    }

    #[test]
    fn a_volume_holds_the_same_values_as_its_blocks() {
        let beardifier = Beardifier::new(
            vec![
                structure([-9, 60, 4], [6, 5, 7], TerrainAdaptation::BeardThin, 1),
                structure([5, 58, -3], [4, 9, 4], TerrainAdaptation::BeardBox, 14),
                structure([20, 40, 10], [8, 8, 8], TerrainAdaptation::Bury, -3),
                structure([2, 90, 2], [3, 3, 3], TerrainAdaptation::Encapsulate, 0),
                structure([0, 60, 0], [9, 9, 9], TerrainAdaptation::None, 0),
            ],
            vec![
                BeardifierJunction {
                    x: 3,
                    ground_y: 66,
                    z: 12,
                },
                BeardifierJunction {
                    x: 27,
                    ground_y: 47,
                    z: -4,
                },
            ],
            Some(BlockBox::new(-20, 30, -20, 27, 100, 27)),
        );
        for (volume, touched) in [
            (DensityVolume::with_block_step(16, 128, 16, 0, 0, 0), true),
            (
                DensityVolume::with_block_step(16, 128, 16, 16, 0, -16),
                true,
            ),
            (DensityVolume::new(5, 17, 5, -16, 0, 0, 4, 8, 4), true),
            (DensityVolume::with_block_step(16, 64, 16, 64, 0, 0), false),
        ] {
            let mut values = vec![1.0; volume.size()];
            let mut expected = values.clone();
            let mut by_volume = beardifier.clone();
            MutableChunkNoiseFunctionComponentImpl::sample_volume(
                &mut by_volume,
                &mut [],
                &mut values,
                &volume,
            );
            volume.fill_with(&mut expected, |pos| {
                StaticIndependentChunkNoiseFunctionComponentImpl::sample(&beardifier, pos)
            });
            assert_eq!(
                values.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                expected.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(expected.iter().any(|v| *v != 0.0), touched);
        }
    }
}
