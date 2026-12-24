use pumpkin_data::noise_router::WrapperType;
use rustc_hash::FxHashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::generation::biome_coords;

use super::{
    chunk_density_function::{Cache, ChunkSpecificNoiseFunctionComponent},
    chunk_noise_router::ChunkNoiseFunctionComponent,
    density_function::{NoiseFunctionComponentRange, PassThrough},
    density_volume::DensityVolume,
    proto_noise_router::{
        BEARDIFIER_ZERO_CONSTANT, ProtoNoiseFunctionComponent, ProtoSurfaceEstimator,
    },
};

const TILE_SIDE: usize = 4;
const TABLE_SIDE: i32 = 128;

type HeightTile = [i32; TILE_SIDE * TILE_SIDE];

struct StoredTile {
    section_x: i32,
    section_z: i32,
    heights: HeightTile,
}

pub struct SurfaceHeightTiles {
    slots: Box<[Mutex<Option<StoredTile>>]>,
}

impl Default for SurfaceHeightTiles {
    fn default() -> Self {
        Self {
            slots: (0..TABLE_SIDE * TABLE_SIDE)
                .map(|_| Mutex::new(None))
                .collect(),
        }
    }
}

impl SurfaceHeightTiles {
    fn lock(slot: &Mutex<Option<StoredTile>>) -> MutexGuard<'_, Option<StoredTile>> {
        slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get_or_compute(
        &self,
        section_x: i32,
        section_z: i32,
        compute: impl FnOnce() -> HeightTile,
    ) -> HeightTile {
        let row = section_z.rem_euclid(TABLE_SIDE) * TABLE_SIDE;
        let slot = &self.slots[(row + section_x.rem_euclid(TABLE_SIDE)) as usize];
        let stored = |tile: &Option<StoredTile>| {
            tile.as_ref()
                .filter(|tile| tile.section_x == section_x && tile.section_z == section_z)
                .map(|tile| tile.heights)
        };
        let known = stored(&Self::lock(slot));
        if let Some(heights) = known {
            return heights;
        }
        let heights = compute();
        *Self::lock(slot) = Some(StoredTile {
            section_x,
            section_z,
            heights,
        });
        heights
    }
}

pub struct SurfaceHeightEstimateSampler<'a> {
    base: &'a ProtoSurfaceEstimator,
    component_stack: Option<Box<[ChunkNoiseFunctionComponent<'a>]>>,
    tiles: FxHashMap<(i32, i32), HeightTile>,

    /// A terrain-diffusion world's heightmap, whose tops are the estimate.
    diffusion: Option<&'static crate::generation::terrain_diffusion::DiffusionTerrain>,
}

impl<'a> SurfaceHeightEstimateSampler<'a> {
    #[must_use]
    pub fn new(base: &'a ProtoSurfaceEstimator) -> Self {
        Self {
            base,
            component_stack: None,
            tiles: FxHashMap::default(),
            diffusion: None,
        }
    }

    /// Estimates from a terrain-diffusion heightmap instead of the noise.
    #[must_use]
    pub const fn with_diffusion(
        mut self,
        diffusion: Option<&'static crate::generation::terrain_diffusion::DiffusionTerrain>,
    ) -> Self {
        self.diffusion = diffusion;
        self
    }

    /// Releases quart-aligned surface samples retained by long-running,
    /// provisional distant-terrain workers; nearby repeated samples are
    /// amortized until the next bounded reset.
    pub fn clear_cached_heights(&mut self) {
        self.tiles.clear();
    }

    pub fn estimate_height(&mut self, block_x: i32, block_z: i32) -> i32 {
        let quart_x = biome_coords::from_block(block_x);
        let quart_z = biome_coords::from_block(block_z);
        if let Some(terrain) = self.diffusion {
            return terrain.top(
                biome_coords::to_block(quart_x),
                biome_coords::to_block(quart_z),
            );
        }

        let base = self.base;
        let component_stack = &mut self.component_stack;
        let section = (quart_x >> 2, quart_z >> 2);
        let tile = self.tiles.entry(section).or_insert_with(|| {
            base.tiles.get_or_compute(section.0, section.1, || {
                let stack =
                    component_stack.get_or_insert_with(|| Self::build_component_stack(base));
                Self::compute_tile(stack, section.0, section.1)
            })
        });
        tile[(quart_z & 3) as usize * TILE_SIDE + (quart_x & 3) as usize]
    }

    fn compute_tile(
        component_stack: &mut [ChunkNoiseFunctionComponent],
        section_x: i32,
        section_z: i32,
    ) -> HeightTile {
        let columns = DensityVolume::new(
            TILE_SIDE,
            1,
            TILE_SIDE,
            section_x << 4,
            0,
            section_z << 4,
            4,
            1,
            4,
        );
        let mut heights = [0.0; TILE_SIDE * TILE_SIDE];
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            component_stack,
            &mut heights,
            &columns,
        );
        heights.map(|height| height.floor() as i32)
    }

    fn build_component_stack(
        base: &'a ProtoSurfaceEstimator,
    ) -> Box<[ChunkNoiseFunctionComponent<'a>]> {
        let mut component_stack =
            Vec::<ChunkNoiseFunctionComponent>::with_capacity(base.full_component_stack.len());
        for base_component in &base.full_component_stack {
            let chunk_component = match base_component {
                ProtoNoiseFunctionComponent::Dependent(dependent) => {
                    ChunkNoiseFunctionComponent::Dependent(dependent)
                }
                ProtoNoiseFunctionComponent::Independent(independent) => {
                    ChunkNoiseFunctionComponent::Independent(independent)
                }
                ProtoNoiseFunctionComponent::PassThrough(pass_through) => {
                    ChunkNoiseFunctionComponent::PassThrough(pass_through.clone())
                }
                ProtoNoiseFunctionComponent::Beardifier(_) => {
                    ChunkNoiseFunctionComponent::Independent(&BEARDIFIER_ZERO_CONSTANT)
                }
                ProtoNoiseFunctionComponent::Wrapper(wrapper) => {
                    //NOTE: Due to our previous invariant with the proto-function, it is guaranteed
                    // that the wrapped function is already on the stack
                    let min_value = component_stack[wrapper.input_index].min();
                    let max_value = component_stack[wrapper.input_index].max();

                    match wrapper.wrapper_type {
                        WrapperType::Cache => ChunkNoiseFunctionComponent::Chunk(
                            ChunkSpecificNoiseFunctionComponent::Cache(Cache::new(
                                wrapper.input_index,
                                min_value,
                                max_value,
                            )),
                        ),
                        WrapperType::Interpolated { .. } => {
                            ChunkNoiseFunctionComponent::PassThrough(PassThrough::new(
                                wrapper.input_index,
                                min_value,
                                max_value,
                            ))
                        }
                    }
                }
            };
            component_stack.push(chunk_component);
        }

        component_stack.into_boxed_slice()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generation::{
        GlobalRandomConfig, noise::router::proto_noise_router::ProtoNoiseRouters,
    };
    use pumpkin_data::noise_router::{
        BaseNoiseRouters, OVERWORLD_BASE_NOISE_ROUTER, TECTONIC_BASE_NOISE_ROUTER,
    };
    use pumpkin_util::math::vector3::Vector3;

    fn routers(base: &BaseNoiseRouters) -> ProtoNoiseRouters {
        ProtoNoiseRouters::generate(base, &GlobalRandomConfig::new(3, false))
    }

    #[test]
    fn a_tile_holds_the_height_sampled_at_each_of_its_columns() {
        for base in [&OVERWORLD_BASE_NOISE_ROUTER, &TECTONIC_BASE_NOISE_ROUTER] {
            let routers = routers(base);
            let mut sampler = SurfaceHeightEstimateSampler::new(&routers.surface_estimator);
            let mut stack =
                SurfaceHeightEstimateSampler::build_component_stack(&routers.surface_estimator);
            for x in (-400..400).step_by(52) {
                for z in (-3000..3000).step_by(404) {
                    let single = ChunkNoiseFunctionComponent::sample_from_stack(
                        &mut stack,
                        &Vector3::new(x, 0, z),
                    );
                    assert_eq!(sampler.estimate_height(x + 3, z + 1), single.floor() as i32);
                }
            }
        }
    }

    #[test]
    fn samplers_of_one_world_share_their_tiles() {
        let routers = routers(&TECTONIC_BASE_NOISE_ROUTER);
        let mut first = SurfaceHeightEstimateSampler::new(&routers.surface_estimator);
        let mut second = SurfaceHeightEstimateSampler::new(&routers.surface_estimator);
        let height = first.estimate_height(-20, 900);
        assert_eq!(second.estimate_height(-20, 900), height);
        assert!(second.component_stack.is_none());
    }

    #[test]
    fn a_slot_answers_only_for_the_section_it_holds() {
        let tiles = SurfaceHeightTiles::default();
        assert_eq!(tiles.get_or_compute(1, 2, || [5; 16]), [5; 16]);
        assert_eq!(tiles.get_or_compute(1 + TABLE_SIDE, 2, || [9; 16]), [9; 16]);
        assert_eq!(tiles.get_or_compute(1, 2, || [6; 16]), [6; 16]);
        assert_eq!(tiles.get_or_compute(1, 2, || [7; 16]), [6; 16]);
    }
}
