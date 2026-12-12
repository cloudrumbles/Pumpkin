//! Experiment: coarse height samples from the final density function.
//!
//! This samples terrain solids and approximates the sea-level water plane;
//! it is not authoritative block, aquifer, feature or structure generation.

use crate::generation::generator::VanillaGenerator;
use crate::generation::noise::router::chunk_density_function::ChunkNoiseFunctionBuilderOptions;
use crate::generation::noise::router::chunk_noise_router::ChunkNoiseRouter;
use crate::generation::noise::router::surface_height_sampler::{
    SurfaceHeightEstimateSampler, SurfaceHeightSamplerBuilderOptions,
};
use pumpkin_util::math::vector3::Vector3;
use rustc_hash::FxHashMap;

use super::coarse_surface::HeightTile;
use super::distant_region;

/// Samples the same seeded final-density router used for chunk generation,
/// without instantiating a `ProtoChunk` or running biome, feature and light stages.
pub struct DensitySurfaceSampler<'a> {
    router: ChunkNoiseRouter<'a>,
    preliminary: SurfaceHeightEstimateSampler<'a>,
    min_y: i32,
    max_y: i32,
    sea_level: i32,
    vertical_step: i32,
    tiles_since_reset: usize,
    // Adjacent tiles share exact world-space knots. Never evaluate the same
    // final-density column twice in a bounded sampling epoch.
    sampled_heights: FxHashMap<(i32, i32), i16>,
}

const CACHE_RESET_TILES: usize = 2048;

impl<'a> DensitySurfaceSampler<'a> {
    pub fn new(generator: &'a VanillaGenerator, vertical_step: i32) -> Self {
        let options = ChunkNoiseFunctionBuilderOptions::new(Vec::new(), Vec::new(), None);
        let shape = &generator.settings.shape;
        Self {
            router: ChunkNoiseRouter::generate(&generator.base_router.noise, &options),
            preliminary: SurfaceHeightEstimateSampler::generate(
                &generator.base_router.surface_estimator,
                &SurfaceHeightSamplerBuilderOptions::new(
                    i32::from(shape.min_y),
                    i32::from(shape.max_y()),
                    shape.vertical_cell_block_count() as usize,
                ),
            ),
            min_y: i32::from(shape.min_y),
            max_y: i32::from(shape.max_y()),
            sea_level: generator.settings.sea_level,
            vertical_step: vertical_step.max(1),
            tiles_since_reset: 0,
            sampled_heights: FxHashMap::default(),
        }
    }

    /// An approximate inclusive Y of the highest non-air block.
    /// Fluid/ocean surface is approximated by the sea-level plane, ignoring
    /// aquifers and locally varying fluid levels.
    pub fn estimate_height(&mut self, x: i32, z: i32) -> i32 {
        // The preliminary estimate is cheaply derived from the same seed.
        // Begin above it, avoiding repeated final-density evaluation in
        // empty upper atmosphere. A conservative headroom avoids most
        // clipping, but this is a provisional visual representation only.
        let top = (self.preliminary.estimate_height(x, z) + 96).clamp(self.min_y, self.max_y - 1);
        self.scan_from(x, z, top)
    }

    /// Diagnostic reference search starting at the world height limit.
    pub fn estimate_height_exhaustive(&mut self, x: i32, z: i32) -> i32 {
        self.scan_from(x, z, self.max_y - 1)
    }

    fn scan_from(&mut self, x: i32, z: i32, top: i32) -> i32 {
        let mut y = top;
        while y >= self.min_y {
            let density = self.router.final_density(&Vector3::new(x, y, z));
            if density > 0.0 {
                let upper = (y + self.vertical_step - 1).min(top);
                for candidate in (y + 1..=upper).rev() {
                    if self.router.final_density(&Vector3::new(x, candidate, z)) > 0.0 {
                        return candidate.max(self.sea_level - 1);
                    }
                }
                return y.max(self.sea_level - 1);
            }
            y -= self.vertical_step;
        }
        self.sea_level - 1
    }

    pub fn sample_tile(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        step: u8,
    ) -> Result<HeightTile, &'static str> {
        let side = match step {
            4 | 8 | 16 => 16 / usize::from(step) + 1,
            _ => return Err("invalid step"),
        };
        self.begin_tile();
        let x0 = chunk_x.checked_mul(16).ok_or("x coordinate overflow")?;
        let z0 = chunk_z.checked_mul(16).ok_or("z coordinate overflow")?;
        let mut heights = Vec::with_capacity(side * side);
        for z in 0..side {
            for x in 0..side {
                let bx = x0
                    .checked_add((x as i32) * i32::from(step))
                    .ok_or("x coordinate overflow")?;
                let bz = z0
                    .checked_add((z as i32) * i32::from(step))
                    .ok_or("z coordinate overflow")?;
                heights.push(self.cached_height(bx, bz)?);
            }
        }
        HeightTile::new(chunk_x, chunk_z, step, heights).map_err(|_| "invalid height tile")
    }

    fn begin_tile(&mut self) {
        if self.tiles_since_reset == CACHE_RESET_TILES {
            self.preliminary.clear_cached_heights();
            self.sampled_heights.clear();
            self.tiles_since_reset = 0;
        }
        self.tiles_since_reset += 1;
    }

    fn cached_height(&mut self, x: i32, z: i32) -> Result<i16, &'static str> {
        if let Some(&height) = self.sampled_heights.get(&(x, z)) {
            return Ok(height);
        }
        let height = i16::try_from(self.estimate_height(x, z)).map_err(|_| "height overflow")?;
        self.sampled_heights.insert((x, z), height);
        Ok(height)
    }

    pub fn sample_region(
        &mut self,
        spec: distant_region::RegionSpec,
    ) -> Result<distant_region::RegionTile, &'static str> {
        self.begin_tile();
        let mut heights = [0; distant_region::KNOTS];
        for (i, height) in heights.iter_mut().enumerate() {
            let (x, z) = spec.knot(i).ok_or("invalid region knot")?;
            *height = self.cached_height(x, z)?;
        }
        Ok(distant_region::RegionTile::new(spec, heights))
    }
}

/// A supported sampler's identity is derived from the exact server binary,
/// the seed, dimension bounds, noise-settings selector and sampler ABI.
/// This conservatively invalidates previews even after unrelated rebuilds.
/// An identity never authorizes canonical coverage or server-side edits.
pub fn preview_scope(
    generator: &super::generator::WorldGenerator,
    build: [u8; 32],
) -> Option<super::distant_batch::GeneratorScope> {
    use sha2::{Digest, Sha256};
    let generator = supported_noise(generator)?;
    let mut hash = Sha256::new();
    hash.update(b"ironore-height-preview-v2");
    hash.update(build);
    hash.update(generator.random_config.seed.to_be_bytes());
    hash.update(generator.dimension.min_y.to_be_bytes());
    hash.update(generator.dimension.height.to_be_bytes());
    hash.update(generator.settings.sea_level.to_be_bytes());
    match &generator.preview_settings_name {
        Some(name) => {
            hash.update([1]);
            hash.update(name.as_bytes());
        }
        None => hash.update([0]),
    }
    Some(hash.finalize().into())
}

fn supported_noise(generator: &super::generator::WorldGenerator) -> Option<&VanillaGenerator> {
    use super::generator::WorldGenerator;
    let WorldGenerator::Noise(generator) = generator else {
        return None;
    };
    // Currently only a vanilla-height overworld noise generator.
    (generator.dimension.minecraft_name == "minecraft:overworld"
        && generator.diffusion.is_none()
        && generator.dimension.min_y == -64
        && generator.dimension.height == 384
        && generator.settings.shape.min_y == -64
        && generator.settings.shape.height == 384)
        .then_some(generator.as_ref())
}

/// Samples one bounded pull batch using the same generator instance the
/// canonical world uses. Never opens a chunk or updates the journal.
pub fn sample_batch(
    generator: &super::generator::WorldGenerator,
    request: &super::distant_batch::Request,
    build: [u8; 32],
) -> super::distant_batch::Response {
    use super::distant_batch::{Response, Unavailable};
    let Some(scope) = preview_scope(generator, build) else {
        return Response::unavailable(request, Unavailable::Unsupported);
    };
    if request.scope() != scope {
        return Response::unavailable(request, Unavailable::Stale);
    }
    let Some(generator) = supported_noise(generator) else {
        return Response::unavailable(request, Unavailable::Unsupported);
    };
    let mut sampler = DensitySurfaceSampler::new(generator, 8);
    let tiles = request
        .tiles()
        .iter()
        .map(|spec| sampler.sample_tile(spec.x, spec.z, spec.step))
        .collect::<Result<Vec<_>, _>>();
    match tiles {
        Ok(tiles) => Response::ready(request, tiles)
            .unwrap_or_else(|_| Response::unavailable(request, Unavailable::Failed)),
        Err(_) => Response::unavailable(request, Unavailable::Failed),
    }
}

pub fn sample_regions(
    generator: &super::generator::WorldGenerator,
    request: &distant_region::Request,
    build: [u8; 32],
) -> distant_region::Response {
    use distant_region::{Response, Unavailable};
    let Some(scope) = preview_scope(generator, build) else {
        return Response::unavailable(request, Unavailable::Unsupported);
    };
    if request.scope() != scope {
        return Response::unavailable(request, Unavailable::Stale);
    }
    let Some(generator) = supported_noise(generator) else {
        return Response::unavailable(request, Unavailable::Unsupported);
    };
    let mut sampler = DensitySurfaceSampler::new(generator, 8);
    let tiles = request
        .regions()
        .iter()
        .map(|&spec| sampler.sample_region(spec))
        .collect::<Result<Vec<_>, _>>();
    match tiles {
        Ok(tiles) => Response::ready(request, tiles)
            .unwrap_or_else(|_| Response::unavailable(request, Unavailable::Failed)),
        Err(_) => Response::unavailable(request, Unavailable::Failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generation::generator::VanillaGenerator;
    use pumpkin_data::dimension::Dimension;
    use pumpkin_util::world_seed::Seed;

    #[test]
    fn spatial_regions_match_native_density_at_exact_knots() {
        use crate::generation::generator::WorldGenerator;
        use distant_region::{RegionSpec, Request, Response, Unavailable};
        let world = WorldGenerator::Noise(Box::new(VanillaGenerator::new_with_settings(
            Seed(42),
            Dimension::OVERWORLD,
            None,
        )));
        let request = Request::new(
            1,
            1,
            preview_scope(&world, [1; 32]).unwrap(),
            vec![
                RegionSpec::new(-32, 0, 32).unwrap(),
                RegionSpec::new(0, 0, 16).unwrap(),
                RegionSpec::new(16, 0, 1).unwrap(),
            ],
        )
        .unwrap();
        let response = sample_regions(&world, &request, [1; 32]);
        assert!(response.validate_for(&request).is_ok());
        let tiles = response.result().as_ref().unwrap();
        let WorldGenerator::Noise(native) = &world else {
            unreachable!()
        };
        let mut reference = DensitySurfaceSampler::new(native, 8);
        for tile in tiles {
            for (i, &height) in tile.heights().iter().enumerate() {
                let (x, z) = tile.spec.knot(i).unwrap();
                assert_eq!(i32::from(height), reference.estimate_height(x, z));
            }
        }
        assert_eq!(tiles[0].heights()[4], tiles[1].heights()[0]);
        assert_eq!(tiles[0].heights()[9], tiles[1].heights()[10]);
        assert_eq!(
            tiles[2].heights().as_slice(),
            reference.sample_tile(16, 0, 4).unwrap().heights()
        );
        assert_eq!(
            sample_regions(&world, &request, [2; 32]),
            Response::unavailable(&request, Unavailable::Stale)
        );
        let nether = WorldGenerator::Noise(Box::new(VanillaGenerator::new_with_settings(
            Seed(42),
            Dimension::THE_NETHER,
            None,
        )));
        assert_eq!(
            sample_regions(&nether, &request, [1; 32]),
            Response::unavailable(&request, Unavailable::Unsupported)
        );
    }

    #[test]
    fn pull_batch_samples_native_density_and_rejects_other_dimensions() {
        use crate::generation::distant_batch::{
            Request, Response, ResultTiles, TileSpec, Unavailable,
        };
        use crate::generation::generator::WorldGenerator;
        let world = WorldGenerator::Noise(Box::new(VanillaGenerator::new_with_settings(
            Seed(42),
            Dimension::OVERWORLD,
            None,
        )));
        let request = Request::new(
            7,
            1,
            preview_scope(&world, [1; 32]).unwrap(),
            vec![
                TileSpec::new(-3, 5, 4).unwrap(),
                TileSpec::new(-2, 5, 16).unwrap(),
            ],
        )
        .unwrap();
        let response = sample_batch(&world, &request, [1; 32]);
        assert!(response.validate_for(&request).is_ok());
        let ResultTiles::Ready(tiles) = response.result() else {
            panic!("expected samples");
        };
        let WorldGenerator::Noise(native) = &world else {
            unreachable!()
        };
        let mut sampler = DensitySurfaceSampler::new(native, 8);
        for (tile, spec) in tiles.iter().zip(request.tiles()) {
            assert_eq!(
                *tile,
                sampler.sample_tile(spec.x, spec.z, spec.step).unwrap()
            );
        }
        let nether = WorldGenerator::Noise(Box::new(VanillaGenerator::new_with_settings(
            Seed(42),
            Dimension::THE_NETHER,
            None,
        )));
        assert_eq!(
            sample_batch(&nether, &request, [1; 32]),
            Response::unavailable(&request, Unavailable::Unsupported)
        );
    }

    #[test]
    fn scope_changes_with_seed_settings_and_build() {
        use crate::generation::generator::WorldGenerator;
        let world = |seed, settings| {
            WorldGenerator::Noise(Box::new(VanillaGenerator::new_with_settings(
                Seed(seed),
                Dimension::OVERWORLD,
                settings,
            )))
        };
        let base = world(42, None);
        let scope = preview_scope(&base, [1; 32]).unwrap();
        assert_eq!(preview_scope(&world(42, None), [1; 32]), Some(scope));
        assert_ne!(preview_scope(&world(43, None), [1; 32]), Some(scope));
        assert_ne!(
            preview_scope(&world(42, Some("minecraft:amplified")), [1; 32]),
            Some(scope)
        );
        assert_ne!(preview_scope(&base, [2; 32]), Some(scope));
        let request = super::super::distant_batch::Request::new(
            1,
            1,
            scope,
            vec![super::super::distant_batch::TileSpec::new(0, 0, 16).unwrap()],
        )
        .unwrap();
        assert_eq!(
            sample_batch(&base, &request, [2; 32]),
            super::super::distant_batch::Response::unavailable(
                &request,
                super::super::distant_batch::Unavailable::Stale
            )
        );
    }

    #[test]
    fn shared_knots_are_evaluated_once_and_match_uncached_density() {
        let generator = VanillaGenerator::new_with_settings(Seed(42), Dimension::OVERWORLD, None);
        let mut sampler = DensitySurfaceSampler::new(&generator, 8);
        let mut reference = DensitySurfaceSampler::new(&generator, 8);
        for (x, z, step) in [(0, 0, 16), (1, 0, 16), (0, 1, 16), (1, 1, 16), (0, 0, 4)] {
            let tile = sampler.sample_tile(x, z, step).unwrap();
            let side = 16 / usize::from(step) + 1;
            for iz in 0..side {
                for ix in 0..side {
                    let bx = x * 16 + ix as i32 * i32::from(step);
                    let bz = z * 16 + iz as i32 * i32::from(step);
                    assert_eq!(
                        i32::from(tile.heights()[iz * side + ix]),
                        reference.estimate_height(bx, bz)
                    );
                }
            }
        }
        // 2x2 coarse tiles have 9 unique knots, the fine tile adds 21.
        assert_eq!(sampler.sampled_heights.len(), 30);
        sampler.tiles_since_reset = CACHE_RESET_TILES;
        sampler.sample_tile(8, 8, 16).unwrap();
        assert_eq!(sampler.sampled_heights.len(), 4);
    }

    #[test]
    fn tiles_are_deterministic_and_share_exact_edges() {
        let generator = VanillaGenerator::new_with_settings(Seed(42), Dimension::OVERWORLD, None);
        let mut sampler = DensitySurfaceSampler::new(&generator, 8);
        let mut repeated = DensitySurfaceSampler::new(&generator, 8);
        for step in [4u8, 8, 16] {
            let a = sampler.sample_tile(-2, 3, step).unwrap();
            let b = sampler.sample_tile(-1, 3, step).unwrap();
            assert_eq!(a, repeated.sample_tile(-2, 3, step).unwrap());
            assert_eq!(HeightTile::decode(&a.encode()), Ok(a.clone()));
            let side = 16 / usize::from(step) + 1;
            for z in 0..side {
                assert_eq!(a.heights()[z * side + side - 1], b.heights()[z * side]);
            }
        }
    }

    #[test]
    fn no_invalid_coordinates_or_resolution_are_accepted() {
        let generator = VanillaGenerator::new_with_settings(Seed(42), Dimension::OVERWORLD, None);
        let mut sampler = DensitySurfaceSampler::new(&generator, 8);
        assert!(sampler.sample_tile(0, 0, 0).is_err());
        assert!(sampler.sample_tile(0, 0, 2).is_err());
        assert!(sampler.sample_tile(i32::MAX, 0, 4).is_err());
        assert!(sampler.sample_tile(0, i32::MIN, 16).is_err());
    }
}
