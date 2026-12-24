use std::ptr;

use crate::chunk_system::StagedChunkEnum;
use crate::generation::{
    generator::{VanillaGenerator, WorldGenerator},
    proto_chunk::ProtoChunk,
};
use crate::world_info::{
    GeneratorSettings, LevelData, WorldInfoWriter, anvil::AnvilLevelInfo,
    data_files::read_world_gen_settings,
};
use pumpkin_data::{
    chunk::DoublePerlinNoiseParameters, dimension::Dimension, material_rule::MaterialRule,
    noise_router::BaseNoiseRouters, noise_settings::NoiseSettings,
};
use pumpkin_util::{HeightMap, world_seed::Seed};

const TECTONIC: &str = "tectonic:overworld";

fn overworld(settings: Option<&str>) -> WorldGenerator {
    WorldGenerator::Noise(Box::new(VanillaGenerator::new_with_settings(
        Seed(42),
        Dimension::OVERWORLD,
        settings,
    )))
}

fn columns_unlike_minecraft(world: &WorldGenerator, expected: &str) -> Vec<String> {
    let WorldGenerator::Noise(generator) = world else {
        unreachable!()
    };
    let expected: Vec<[i32; 4]> = serde_json::from_str(expected).unwrap();
    let mut unlike = Vec::new();
    for columns in expected.chunks(4) {
        let [x, z, ..] = columns[0];
        let mut chunk = ProtoChunk::new(x >> 4, z >> 4, world);
        chunk.step_to_biomes(generator);
        chunk.stage = StagedChunkEnum::StructureReferences;
        chunk.step_to_noise(generator);
        chunk.prime_heightmaps();
        for &[x, z, floor, surface] in columns {
            let built = [HeightMap::OceanFloor, HeightMap::WorldSurface]
                .map(|map| chunk.get_top_y(&map, x, z));
            if built != [floor, surface] {
                unlike.push(format!("{x} {z}: {built:?}, not {floor} {surface}"));
            }
        }
    }
    unlike
}

#[test]
fn tectonic_resolves_by_name() {
    assert_eq!(
        *NoiseSettings::from_name(TECTONIC).unwrap(),
        NoiseSettings::TECTONIC
    );
    assert!(MaterialRule::from_name(TECTONIC).is_some());
    let tectonic = BaseNoiseRouters::from_name(TECTONIC).unwrap();
    let vanilla = BaseNoiseRouters::from_name("minecraft:overworld").unwrap();
    assert!(!ptr::eq(tectonic, vanilla));
}

#[test]
fn overridden_noises_keep_their_seed_and_leave_vanilla_alone() {
    let vanilla = DoublePerlinNoiseParameters::EROSION;
    let tectonic = DoublePerlinNoiseParameters::TECTONIC_MINECRAFT_EROSION;
    assert_eq!((vanilla.lo, vanilla.hi), (tectonic.lo, tectonic.hi));
    assert_eq!(vanilla.string_hash, tectonic.string_hash);
    assert_eq!(vanilla.amplitudes, [1.0, 1.0, 0.0, 1.0, 1.0]);
    assert_eq!(
        tectonic.amplitudes,
        [2.0, 1.75, 1.5, 1.5, 1.3, 1.0, 1.0, 1.0, 1.0]
    );
    assert_eq!(tectonic.first_octave, -10);
    assert_ne!(vanilla.id, tectonic.id);
}

#[test]
fn vanilla_heights_match_minecraft() {
    let expected = include_str!("../../../../../assets/tests/overworld_heights_seed_42.json");
    let unlike = columns_unlike_minecraft(&overworld(None), expected);
    assert!(unlike.is_empty(), "{unlike:#?}");
}

#[test]
fn tectonic_heights_match_minecraft() {
    let expected = include_str!("../../../../../assets/tests/tectonic_heights_seed_42.json");
    let unlike = columns_unlike_minecraft(&overworld(Some(TECTONIC)), expected);
    assert!(unlike.is_empty(), "{unlike:#?}");
}

#[test]
fn a_new_world_remembers_the_settings_it_was_made_with() {
    for (settings, saved) in [
        (None, "minecraft:overworld"),
        (Some(TECTONIC), "tectonic:overworld"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let generator =
            VanillaGenerator::new_with_settings(Seed(42), Dimension::OVERWORLD, settings);
        let level = LevelData::from_world_generator(Seed(42), &generator);
        AnvilLevelInfo.write_world_info(&level, dir.path()).unwrap();

        let world = read_world_gen_settings(dir.path()).unwrap();
        assert_eq!(
            world.dimensions["minecraft:overworld"].generator.settings,
            Some(GeneratorSettings::Reference(saved.to_string()))
        );
        assert_eq!(
            world.dimensions["minecraft:the_nether"].generator.settings,
            Some(GeneratorSettings::Reference("minecraft:nether".to_string()))
        );
    }
}
