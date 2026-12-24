//! Compare Noise and Surface stages before nondeterministic feature placement.
//! Run the same source in both revisions, then diff the CSV output.
//! Block/biome digests assume the same registry IDs in both revisions.
#![allow(clippy::print_stdout, clippy::panic, clippy::unwrap_used)]
use pumpkin_data::dimension::Dimension;
use pumpkin_data::{Block, BlockState, BlockStateId, Mirror, Rotation};
use pumpkin_util::HeightMap;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::world_seed::Seed;
use pumpkin_world::chunk_system::{Chunk, StagedChunkEnum, generate_single_chunk};
use pumpkin_world::generation::get_world_gen_with_settings;
use pumpkin_world::world::{BlockAccessor, WorldPortalExt};
use xxhash_rust::xxh64::Xxh64;

struct Registry;
impl WorldPortalExt for Registry {
    fn can_place_at(
        &self,
        _block: &Block,
        _state: &BlockState,
        _accessor: &dyn BlockAccessor,
        _position: &BlockPos,
    ) -> bool {
        true
    }
    fn mirror(&self, block: &Block, state: BlockStateId, mirror: Mirror) -> &'static BlockState {
        block.mirror(state, mirror)
    }
    fn rotate(
        &self,
        block: &Block,
        state: BlockStateId,
        rotation: Rotation,
    ) -> &'static BlockState {
        block.rotate(state, rotation)
    }
    fn spawn_mobs_for_chunk_generation(
        &self,
        _cache: &mut dyn pumpkin_world::generation::proto_chunk::GenerationCache,
        _biome: &'static pumpkin_data::chunk::Biome,
        _x: i32,
        _z: i32,
    ) {
    }
}

fn main() {
    // Identical seed and coordinates as the full-chunk worldgen_bench.
    // An optional side length permits a quick audit before all 1024 columns.
    let side: i32 = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(32);
    assert!((1..=32).contains(&side));
    let seed = 3_676_290_170_339_937_829u64;
    let registry = Registry;
    let settings = std::env::args().nth(2);
    let generator = get_world_gen_with_settings(
        Seed(seed),
        Dimension::OVERWORLD,
        false,
        Vec::new(),
        String::new(),
        settings.as_deref(),
    );
    println!("stage,x,z,blocks,biomes,surface,ocean_floor");
    for stage in [StagedChunkEnum::Noise, StagedChunkEnum::Surface] {
        for cx in 17 - side / 2..17 - side / 2 + side {
            for cz in 25 - side / 2..25 - side / 2 + side {
                let Chunk::Proto(chunk) =
                    generate_single_chunk(generator.as_ref(), &registry, cx, cz, stage)
                else {
                    panic!("expected a pre-feature proto chunk");
                };
                let mut blocks = Xxh64::new(0);
                let mut biomes = Xxh64::new(0);
                let mut surface = Xxh64::new(0);
                let mut ocean = Xxh64::new(0);
                for y in 0..i32::from(chunk.height()) {
                    for z in 0..16 {
                        for x in 0..16 {
                            blocks
                                .update(&chunk.get_block_state_raw(x, y, z).as_u16().to_le_bytes());
                        }
                    }
                }
                let bottom = i32::from(chunk.bottom_y()).div_euclid(4);
                for y in bottom..bottom + i32::from(chunk.height()) / 4 {
                    for z in 0..4 {
                        for x in 0..4 {
                            biomes.update(&[chunk.get_biome_id(x, y, z)]);
                        }
                    }
                }
                for z in 0..16 {
                    for x in 0..16 {
                        surface.update(
                            &chunk
                                .get_top_y(&HeightMap::WorldSurface, x, z)
                                .to_le_bytes(),
                        );
                        ocean.update(&chunk.get_top_y(&HeightMap::OceanFloor, x, z).to_le_bytes());
                    }
                }
                println!(
                    "{stage:?},{cx},{cz},{:016x},{:016x},{:016x},{:016x}",
                    blocks.digest(),
                    biomes.digest(),
                    surface.digest(),
                    ocean.digest()
                );
            }
        }
    }
}
