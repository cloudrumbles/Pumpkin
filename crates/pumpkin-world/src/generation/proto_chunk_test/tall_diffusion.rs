use crate::chunk_system::StagedChunkEnum;
use crate::generation::{
    generator::{VanillaGenerator, WorldGenerator},
    proto_chunk::ProtoChunk,
    terrain_diffusion::DiffusionTerrain,
};
use pumpkin_data::{biome::Biome, dimension::Dimension};
use pumpkin_util::{HeightMap, world_seed::Seed};

#[test]
fn tall_diffusion_heightmaps_and_biomes_use_the_actual_dimension() {
    let dir = tempfile::tempdir().unwrap();
    // TDR1 scale 6, followed by a zstd frame of 512*512 LE i16
    // first-air heights of 1000 and the same number of biome bytes (forest=4).
    let mut bytes = b"TDR1\x06".to_vec();
    bytes.extend_from_slice(&[
        0x28, 0xb5, 0x2f, 0xfd, 0x04, 0x58, 0x54, 0x00, 0x00, 0x10, 0xe8, 0x03, 0x01, 0x00, 0xfb,
        0xff, 0xe5, 0x0e, 0x0b, 0x4c, 0x00, 0x00, 0x08, 0xe8, 0x01, 0x00, 0xfc, 0xff, 0x39, 0x10,
        0x02, 0x4c, 0x00, 0x00, 0x08, 0xe8, 0x01, 0x00, 0xfc, 0xff, 0x39, 0x10, 0x02, 0x4c, 0x00,
        0x00, 0x08, 0xe8, 0x01, 0x00, 0xfc, 0xff, 0x39, 0x10, 0x02, 0x02, 0x00, 0x10, 0x04, 0x03,
        0x00, 0x10, 0x04, 0x60, 0xff, 0x5f, 0x2e,
    ]);
    std::fs::write(dir.path().join("r.0.0.tdr"), bytes).unwrap();
    let terrain = Box::leak(Box::new(DiffusionTerrain::new(dir.path().to_owned(), 6)));
    assert_eq!(terrain.top(16, 16), 1000);
    assert_eq!(terrain.biome(16, 16).id, Biome::FOREST.id);
    let mut dimension = Dimension::OVERWORLD;
    dimension.height = 2096;
    dimension.logical_height = 2096;
    let mut noise = VanillaGenerator::new_with_settings(Seed(42), dimension, None);
    noise.use_diffusion(terrain);
    let world = WorldGenerator::Noise(Box::new(noise));
    let WorldGenerator::Noise(generator) = &world else {
        unreachable!()
    };
    let mut chunk = ProtoChunk::new(1, 1, &world);
    chunk.step_to_biomes(generator);
    // Diffusion noise does not use structure references.
    chunk.stage = StagedChunkEnum::StructureReferences;
    chunk.step_to_noise(generator);
    chunk.prime_heightmaps();
    chunk.snapshot_wg_heightmaps();
    for z in 0..16 {
        for x in 0..16 {
            for map in [
                HeightMap::WorldSurface,
                HeightMap::OceanFloor,
                HeightMap::MotionBlocking,
                HeightMap::MotionBlockingNoLeaves,
                HeightMap::WorldSurfaceWg,
                HeightMap::OceanFloorWg,
            ] {
                assert_eq!(chunk.get_top_y(&map, x, z), 1000, "{map:?} at {x},{z}");
            }
        }
    }
    // Biome coordinates are quart coordinates. Sample high and low sections.
    for y in [-16, 80, 249, 500] {
        assert_eq!(chunk.get_biome_id(0, y, 0), Biome::FOREST.id);
    }
}
