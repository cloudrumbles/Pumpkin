use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

use pumpkin_data::game_rules::{GameRule, GameRuleRegistry, GameRuleValue};
use pumpkin_nbt::{compound::NbtCompound, nbt_compress::read_gzip_compound_tag, tag::NbtTag};
use pumpkin_util::math::vector2::Vector2;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::world_info::{
    LevelData, MAXIMUM_SUPPORTED_WORLD_DATA_VERSION, WorldGenSettings, WorldInfoError,
};

// Vanilla ChunkMap.FORCED_TICKET_LEVEL is the entity-ticking level (31 in 26.3).
const FORCED_TICKET_LEVEL: i32 = 31;
const CHUNK_TICKETS_FILE: &str = "chunk_tickets.dat";
const RAIDS_FILE: &str = "raids.dat";

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct DataFileRoot<T> {
    #[serde(rename = "data")]
    pub data: T,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct WeatherData {
    #[serde(rename = "rain_time", default)]
    pub rain_time: i32,
    #[serde(rename = "raining", default)]
    pub raining: bool,
    #[serde(rename = "thundering", default)]
    pub thundering: bool,
    #[serde(rename = "thunder_time", default)]
    pub thunder_time: i32,
    #[serde(rename = "clear_weather_time", default)]
    pub clear_weather_time: i32,
    #[serde(rename = "DataVersion", default)]
    pub data_version: i32,
}

impl Default for WeatherData {
    fn default() -> Self {
        Self {
            rain_time: 0,
            raining: false,
            thundering: false,
            thunder_time: 0,
            clear_weather_time: -1,
            data_version: 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct WorldGenSettingsData {
    #[serde(flatten)]
    pub settings: WorldGenSettings,
    #[serde(rename = "DataVersion", default)]
    pub data_version: i32,
    #[serde(rename = "bonus_chest", default)]
    pub bonus_chest: bool,
    #[serde(rename = "generate_structures", default = "default_true")]
    pub generate_structures: bool,
}

const fn default_true() -> bool {
    true
}

impl WorldGenSettingsData {
    #[must_use]
    pub const fn new(settings: WorldGenSettings, data_version: i32) -> Self {
        Self {
            settings,
            data_version,
            bonus_chest: false,
            generate_structures: true,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct DimensionClock {
    pub total_ticks: i64,
    pub partial_tick: f32,
    pub rate: f32,
    pub paused: bool,
    /// Pumpkin's per-dimension age; absent in legacy/vanilla clock records.
    pub world_age: Option<i64>,
}

impl Default for DimensionClock {
    fn default() -> Self {
        Self {
            total_ticks: 0,
            partial_tick: 0.0,
            rate: 1.0,
            paused: false,
            world_age: None,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct WorldClocksData {
    pub clocks: std::collections::HashMap<String, DimensionClock>,
    pub data_version: i32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct WanderingTraderData {
    #[serde(rename = "spawn_delay", default = "default_wandering_trader_delay")]
    pub spawn_delay: i32,
    #[serde(rename = "spawn_chance", default = "default_wandering_trader_chance")]
    pub spawn_chance: i32,
    #[serde(rename = "DataVersion", default)]
    pub data_version: i32,
}

pub const DEFAULT_WANDERING_TRADER_SPAWN_DELAY: i32 = 24_000;
pub const DEFAULT_WANDERING_TRADER_SPAWN_CHANCE: i32 = 25;

#[must_use]
pub const fn default_wandering_trader_delay() -> i32 {
    DEFAULT_WANDERING_TRADER_SPAWN_DELAY
}
#[must_use]
pub const fn default_wandering_trader_chance() -> i32 {
    DEFAULT_WANDERING_TRADER_SPAWN_CHANCE
}

impl Default for WanderingTraderData {
    fn default() -> Self {
        Self {
            spawn_delay: default_wandering_trader_delay(),
            spawn_chance: default_wandering_trader_chance(),
            data_version: 0,
        }
    }
}

#[must_use]
pub fn minecraft_data_dir(level_folder: &Path) -> PathBuf {
    level_folder.join("data").join("minecraft")
}

/// Finds overworld data, keeping an existing root copy authoritative over Paper's layout.
pub(super) fn find_overworld_data_file(level_folder: &Path, name: &str) -> Option<PathBuf> {
    let root = minecraft_data_dir(level_folder).join(name);
    // An inspection error is not absence; let the reader report it rather than use stale data.
    match root.try_exists() {
        Ok(true) | Err(_) => return Some(root),
        Ok(false) => {}
    }

    let overworld = level_folder
        .join("dimensions")
        .join("minecraft")
        .join("overworld");
    let path = minecraft_data_dir(&overworld).join(name);
    match path.try_exists() {
        Ok(true) | Err(_) => Some(path),
        Ok(false) => None,
    }
}

/// Ensures the `<world>/data/minecraft/` directory exists.
pub fn ensure_minecraft_data_dir(level_folder: &Path) -> Result<PathBuf, WorldInfoError> {
    let dir = minecraft_data_dir(level_folder);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Reads weather from the root data directory, falling back to Paper's overworld directory.
///
/// Returns defaults if neither file exists or the selected file cannot be opened or decoded.
/// An unreadable root file remains authoritative; it does not trigger the Paper fallback.
pub fn read_weather(level_folder: &Path) -> WeatherData {
    let Some(path) = find_overworld_data_file(level_folder, "weather.dat") else {
        return WeatherData::default();
    };
    match File::open(&path) {
        Ok(f) => match read_gzip_compound_tag(f) {
            Ok(compound) => {
                let data_compound = compound.get_compound("data");
                let c = data_compound.as_ref().map_or(&compound, |v| v);
                WeatherData {
                    clear_weather_time: c.get_int("clear_weather_time").unwrap_or(0),
                    rain_time: c.get_int("rain_time").unwrap_or(0),
                    thunder_time: c.get_int("thunder_time").unwrap_or(0),
                    raining: c.get_bool("raining").unwrap_or(false),
                    thundering: c.get_bool("thundering").unwrap_or(false),
                    data_version: c.get_int("DataVersion").unwrap_or(0),
                }
            }
            Err(e) => {
                warn!("Failed to deserialize weather.dat, using defaults: {e}");
                WeatherData::default()
            }
        },
        Err(e) => {
            warn!("Failed to open weather.dat, using defaults: {e}");
            WeatherData::default()
        }
    }
}

pub fn write_weather(level_folder: &Path, data: &WeatherData) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("weather.dat");
    let file = File::create(&path)?;
    let mut data_comp = NbtCompound::new();
    data_comp.put_int("clear_weather_time", data.clear_weather_time);
    data_comp.put_int("rain_time", data.rain_time);
    data_comp.put_int("thunder_time", data.thunder_time);
    data_comp.put_bool("raining", data.raining);
    data_comp.put_bool("thundering", data.thundering);
    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data.data_version);
    root.put_compound("data", data_comp);
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, BufWriter::new(file))
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

/// Reads persistent `/forceload` chunks for one dimension.
pub fn read_forced_chunks(dimension_folder: &Path) -> Vec<Vector2<i32>> {
    let path = minecraft_data_dir(dimension_folder).join(CHUNK_TICKETS_FILE);
    match read_ticket_storage(&path) {
        Ok(Some(root)) => match root
            .get_compound("data")
            .ok_or_else(|| {
                WorldInfoError::DeserializationError(
                    "chunk_tickets.dat has no data compound".to_string(),
                )
            })
            .and_then(ticket_list)
        {
            Ok(tickets) => tickets
                .iter()
                .filter_map(|tag| match tag {
                    NbtTag::Compound(ticket) if is_forced_ticket(ticket) => {
                        match ticket.get_int_array("chunk_pos") {
                            Some([x, z]) => Some(Vector2::new(*x, *z)),
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .collect(),
            Err(error) => {
                warn!(
                    "Failed to read forced chunks from {}: {error}",
                    path.display()
                );
                Vec::new()
            }
        },
        Ok(None) => match migrate_legacy_forced_chunks(dimension_folder) {
            Ok(chunks) => chunks,
            Err(error) => {
                warn!("Failed to migrate forced chunks: {error}");
                Vec::new()
            }
        },
        Err(error) => {
            warn!(
                "Failed to read forced chunks from {}: {error}",
                path.display()
            );
            Vec::new()
        }
    }
}

fn read_ticket_storage(path: &Path) -> Result<Option<NbtCompound>, WorldInfoError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    read_gzip_compound_tag(file)
        .map(Some)
        .map_err(|error| WorldInfoError::DeserializationError(error.to_string()))
}

fn ticket_list(data: &NbtCompound) -> Result<&[NbtTag], WorldInfoError> {
    match data.get("tickets") {
        None => Ok(&[]),
        Some(NbtTag::List(tickets))
            if tickets.iter().all(|tag| matches!(tag, NbtTag::Compound(_))) =>
        {
            Ok(tickets)
        }
        _ => Err(WorldInfoError::DeserializationError(
            "chunk_tickets.dat has an invalid tickets list".to_string(),
        )),
    }
}

fn is_forced_ticket(ticket: &NbtCompound) -> bool {
    matches!(
        ticket.get_string("type"),
        Some("minecraft:forced" | "forced")
    )
}

fn migrate_legacy_forced_chunks(
    dimension_folder: &Path,
) -> Result<Vec<Vector2<i32>>, WorldInfoError> {
    let path = minecraft_data_dir(dimension_folder).join("forced_chunks.dat");
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let root = read_gzip_compound_tag(file)
        .map_err(|error| WorldInfoError::DeserializationError(error.to_string()))?;
    let chunks = root.get_list("chunks").ok_or_else(|| {
        WorldInfoError::DeserializationError("forced_chunks.dat has no chunks list".to_string())
    })?;
    let chunks: Vec<_> = chunks
        .iter()
        .map(|tag| match tag {
            NbtTag::IntArray(coords) if coords.len() == 2 => Ok(Vector2::new(coords[0], coords[1])),
            _ => Err(WorldInfoError::DeserializationError(
                "forced_chunks.dat has an invalid chunk position".to_string(),
            )),
        })
        .collect::<Result<_, _>>()?;

    write_forced_chunks(dimension_folder, chunks.iter().copied())?;
    if let Err(error) = fs::remove_file(&path) {
        warn!("Failed to remove migrated {}: {error}", path.display());
    }
    Ok(chunks)
}

/// Saves persistent `/forceload` chunks for one dimension.
pub fn write_forced_chunks(
    dimension_folder: &Path,
    chunks: impl IntoIterator<Item = Vector2<i32>>,
) -> Result<(), WorldInfoError> {
    let directory = ensure_minecraft_data_dir(dimension_folder)?;
    let path = directory.join(CHUNK_TICKETS_FILE);
    let temporary = directory.join("chunk_tickets.dat.tmp");
    let existing = read_ticket_storage(&path)?;
    let is_new = existing.is_none();
    let mut root = existing.unwrap_or_else(|| {
        let mut root = NbtCompound::new();
        root.put_int("DataVersion", MAXIMUM_SUPPORTED_WORLD_DATA_VERSION);
        root
    });
    let mut data = match root.get("data") {
        Some(NbtTag::Compound(data)) => data.clone(),
        None if is_new => NbtCompound::new(),
        _ => {
            return Err(WorldInfoError::DeserializationError(
                "chunk_tickets.dat has an invalid data compound".to_string(),
            ));
        }
    };
    let mut tickets = ticket_list(&data)?.to_vec();
    tickets.retain(|tag| !matches!(tag, NbtTag::Compound(ticket) if is_forced_ticket(ticket)));

    let mut forced_chunks: Vec<_> = chunks.into_iter().collect();
    forced_chunks.sort_unstable_by_key(|pos| (pos.x, pos.y));
    forced_chunks.dedup();
    for pos in forced_chunks {
        let mut ticket = NbtCompound::new();
        ticket.put("chunk_pos", NbtTag::IntArray(vec![pos.x, pos.y]));
        ticket.put_string("type", "minecraft:forced".to_string());
        ticket.put_int("level", FORCED_TICKET_LEVEL);
        tickets.push(NbtTag::Compound(ticket));
    }
    data.put_list("tickets", tickets);
    root.put_compound("data", data);

    let file = File::create(&temporary)?;
    let mut writer = BufWriter::new(file);
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, &mut writer)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    fs::rename(temporary, path)?;
    Ok(())
}

#[must_use]
pub fn json_to_nbt_tag(val: &serde_json::Value) -> NbtTag {
    match val {
        serde_json::Value::Null => NbtTag::End,
        serde_json::Value::Bool(b) => NbtTag::Byte(i8::from(*b)),
        serde_json::Value::Number(n) => n.as_i64().map_or_else(
            || n.as_f64().map_or(NbtTag::End, NbtTag::Double),
            |i| i32::try_from(i).map_or(NbtTag::Long(i), NbtTag::Int),
        ),
        serde_json::Value::String(s) => NbtTag::String(s.clone().into()),
        serde_json::Value::Array(arr) => NbtTag::List(arr.iter().map(json_to_nbt_tag).collect()),
        serde_json::Value::Object(map) => {
            let mut compound = NbtCompound::new();
            for (k, v) in map {
                compound.put(k, json_to_nbt_tag(v));
            }
            NbtTag::Compound(compound)
        }
    }
}

#[must_use]
pub fn nbt_tag_to_json(tag: &NbtTag) -> serde_json::Value {
    match tag {
        NbtTag::Byte(b) => serde_json::Value::Number((*b).into()),
        NbtTag::Short(s) => serde_json::Value::Number((*s).into()),
        NbtTag::Int(i) => serde_json::Value::Number((*i).into()),
        NbtTag::Long(l) => serde_json::Value::Number((*l).into()),
        NbtTag::Float(f) => serde_json::Number::from_f64(*f as f64)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        NbtTag::Double(d) => serde_json::Number::from_f64(*d)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        NbtTag::String(s) => serde_json::Value::String(s.to_string()),
        NbtTag::List(list) => serde_json::Value::Array(list.iter().map(nbt_tag_to_json).collect()),
        NbtTag::Compound(comp) => {
            let mut map = serde_json::Map::new();
            for (k, v) in &comp.child_tags {
                map.insert(k.to_string(), nbt_tag_to_json(v));
            }
            serde_json::Value::Object(map)
        }
        NbtTag::ByteArray(arr) => serde_json::Value::Array(
            arr.iter()
                .map(|b| serde_json::Value::Number((*b).into()))
                .collect(),
        ),
        NbtTag::IntArray(arr) => serde_json::Value::Array(
            arr.iter()
                .map(|i| serde_json::Value::Number((*i).into()))
                .collect(),
        ),
        NbtTag::LongArray(arr) => serde_json::Value::Array(
            arr.iter()
                .map(|l| serde_json::Value::Number((*l).into()))
                .collect(),
        ),
        NbtTag::End => serde_json::Value::Null,
    }
}

#[must_use]
pub fn read_world_gen_settings(level_folder: &Path) -> Option<WorldGenSettings> {
    // Support world generation settings locations used by vanilla and Paper-derived 26.x worlds.
    let paths = [
        minecraft_data_dir(level_folder).join("world_gen_settings.dat"),
        level_folder
            .join("dimensions")
            .join("minecraft")
            .join("overworld")
            .join("data")
            .join("minecraft")
            .join("world_gen_settings.dat"),
    ];

    for path in paths.iter().filter(|path| path.exists()) {
        if let Some(settings) = read_world_gen_settings_file(path) {
            return Some(settings);
        }
    }

    None
}

fn read_world_gen_settings_file(path: &Path) -> Option<WorldGenSettings> {
    match File::open(path) {
        Ok(f) => match read_gzip_compound_tag(f) {
            Ok(compound) => {
                let Some(c) = world_gen_settings_payload(&compound) else {
                    warn!("{} has no seed", path.display());
                    return None;
                };
                let seed = c.get_long("seed")?;
                let mut dimensions = std::collections::HashMap::new();
                if let Some(dims_comp) = c.get_compound("dimensions") {
                    for (dim_name, dim_tag) in &dims_comp.child_tags {
                        if let NbtTag::Compound(dim_c) = dim_tag {
                            let dim_type = dim_c.get_string("type").unwrap_or(dim_name).to_string();
                            if let Some(gen_c) = dim_c.get_compound("generator") {
                                let generator_type = gen_c
                                    .get_string("type")
                                    .unwrap_or("minecraft:noise")
                                    .to_string();
                                let settings = gen_c
                                    .get_string("settings")
                                    .map(|s| {
                                        crate::world_info::GeneratorSettings::Reference(
                                            s.to_string(),
                                        )
                                    })
                                    .or_else(|| {
                                        gen_c.get_compound("settings").map(|settings_c| {
                                            let json_val = nbt_tag_to_json(&NbtTag::Compound(
                                                settings_c.clone(),
                                            ));
                                            crate::world_info::GeneratorSettings::Compound(json_val)
                                        })
                                    });
                                let biome_source = gen_c.get_compound("biome_source").map(|bs_c| {
                                    let biome_type = bs_c
                                        .get_string("type")
                                        .unwrap_or("minecraft:multi_noise")
                                        .to_string();
                                    if let Some(preset) = bs_c.get_string("preset") {
                                        crate::world_info::BiomeSource::WithPreset {
                                            preset: preset.to_string(),
                                            biome_type,
                                        }
                                    } else if let Some(biome) = bs_c.get_string("biome") {
                                        crate::world_info::BiomeSource::Fixed {
                                            biome: biome.to_string(),
                                            biome_type,
                                        }
                                    } else {
                                        crate::world_info::BiomeSource::Simple { biome_type }
                                    }
                                });
                                dimensions.insert(
                                    dim_name.to_string(),
                                    crate::world_info::Dimension {
                                        generator: crate::world_info::Generator {
                                            settings,
                                            biome_source,
                                            generator_type,
                                        },
                                        dimension_type: dim_type,
                                    },
                                );
                            }
                        }
                    }
                }
                Some(WorldGenSettings { seed, dimensions })
            }
            Err(e) => {
                warn!("Failed to deserialize {}: {e}", path.display());
                None
            }
        },
        Err(e) => {
            warn!("Failed to open {}: {e}", path.display());
            None
        }
    }
}

fn world_gen_settings_payload(mut compound: &NbtCompound) -> Option<&NbtCompound> {
    loop {
        if compound.get_long("seed").is_some() {
            return Some(compound);
        }

        compound = compound
            .get_compound("data")
            .or_else(|| compound.get_compound("Data"))?;
    }
}

pub fn write_world_gen_settings(
    level_folder: &Path,
    settings: &WorldGenSettings,
    data_version: i32,
) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("world_gen_settings.dat");
    let file = File::create(&path)?;
    let mut inner = NbtCompound::new();
    inner.put_int("DataVersion", data_version);
    inner.put_long("seed", settings.seed);
    inner.put_bool("generate_structures", true);
    inner.put_bool("bonus_chest", false);

    let mut dims_comp = NbtCompound::new();
    for (dim_name, dim) in &settings.dimensions {
        let mut dim_comp = NbtCompound::new();
        dim_comp.put_string("type", dim.dimension_type.clone());

        let mut gen_comp = NbtCompound::new();
        gen_comp.put_string("type", dim.generator.generator_type.clone());
        if let Some(s) = &dim.generator.settings {
            match s {
                crate::world_info::GeneratorSettings::Reference(r) => {
                    gen_comp.put_string("settings", r.clone());
                }
                crate::world_info::GeneratorSettings::Compound(json_val) => {
                    gen_comp.put("settings", json_to_nbt_tag(json_val));
                }
            }
        }
        if let Some(bs) = &dim.generator.biome_source {
            let mut bs_comp = NbtCompound::new();
            match bs {
                crate::world_info::BiomeSource::WithPreset { preset, biome_type } => {
                    bs_comp.put_string("preset", preset.clone());
                    bs_comp.put_string("type", biome_type.clone());
                }
                crate::world_info::BiomeSource::Fixed { biome, biome_type } => {
                    bs_comp.put_string("biome", biome.clone());
                    bs_comp.put_string("type", biome_type.clone());
                }
                crate::world_info::BiomeSource::Simple { biome_type } => {
                    bs_comp.put_string("type", biome_type.clone());
                }
            }
            gen_comp.put_compound("biome_source", bs_comp);
        }
        dim_comp.put_compound("generator", gen_comp);
        dims_comp.put_compound(dim_name, dim_comp);
    }
    inner.put_compound("dimensions", dims_comp);

    let mut root = NbtCompound::new();
    root.put_compound("data", inner);
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, BufWriter::new(file))
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

#[must_use]
pub fn game_rules_to_nbt(level: &LevelData, data_version: i32) -> NbtCompound {
    let mut inner = NbtCompound::new();
    for rule in GameRule::all() {
        if !level.is_game_rule_enabled(rule) {
            continue;
        }
        let key = format!("minecraft:{rule}");
        match level.game_rules.get(rule) {
            GameRuleValue::Bool(b) => inner.put(&key, NbtTag::Byte(i8::from(*b))),
            GameRuleValue::Int(i) => inner.put(&key, NbtTag::Int(*i as i32)),
        }
    }
    inner.put_int("DataVersion", data_version);

    let mut root = NbtCompound::new();
    root.put_compound("data", inner);
    root
}

pub fn game_rules_from_nbt(root: &NbtCompound) -> GameRuleRegistry {
    let mut registry = GameRuleRegistry::default();

    let Some(inner) = root.get_compound("data") else {
        warn!("game_rules.dat missing 'data' compound, using defaults");
        return registry;
    };

    for rule in GameRule::all() {
        let key = format!("minecraft:{rule}");
        match registry.get_mut(rule) {
            GameRuleValue::Bool(b) => {
                if let Some(v) = inner.get_byte(&key) {
                    *b = v != 0;
                }
            }
            GameRuleValue::Int(i) => {
                let Some(v) = inner.get_int(&key) else {
                    continue;
                };
                // Vanilla `Codec.intRange`: an out of range value keeps the default.
                if rule
                    .int_bounds()
                    .is_some_and(|(min, max)| !(min..=max).contains(&v))
                {
                    warn!("Game rule {key} value {v} is out of range, using the default");
                } else {
                    *i = i64::from(v);
                }
            }
        }
    }

    registry
}

/// Reads gamerules from the root data directory, falling back to Paper's overworld directory.
///
/// Missing or invalid rules retain their defaults. File access or decoding failures also
/// return defaults rather than falling back from an unreadable root file to a Paper copy.
pub fn read_game_rules(level_folder: &Path) -> GameRuleRegistry {
    let Some(path) = find_overworld_data_file(level_folder, "game_rules.dat") else {
        return GameRuleRegistry::default();
    };

    match File::open(&path) {
        Ok(f) => match read_gzip_compound_tag(f) {
            Ok(compound) => game_rules_from_nbt(&compound),
            Err(e) => {
                warn!("Failed to parse game_rules.dat: {e}");
                GameRuleRegistry::default()
            }
        },
        Err(e) => {
            warn!("Failed to open game_rules.dat: {e}");
            GameRuleRegistry::default()
        }
    }
}

pub fn write_game_rules(
    level_folder: &Path,
    level: &LevelData,
    data_version: i32,
) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("game_rules.dat");

    let compound = game_rules_to_nbt(level, data_version);
    let file = File::create(&path)?;

    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(compound, file)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

/// Compatibility reader for callers that already tolerate missing/corrupt metadata.
/// Runtime clock restoration and saving must use the strict variant below.
#[must_use]
pub fn read_world_clocks(level_folder: &Path) -> WorldClocksData {
    read_world_clocks_strict(level_folder).unwrap_or_else(|error| {
        warn!("Failed to read world_clocks.dat: {error}");
        WorldClocksData::default()
    })
}

fn read_clock_root(path: &Path) -> Result<NbtCompound, WorldInfoError> {
    match File::open(path) {
        Ok(file) => read_gzip_compound_tag(file)
            .map_err(|error| WorldInfoError::DeserializationError(error.to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut root = NbtCompound::new();
            root.put_compound("data", NbtCompound::new());
            Ok(root)
        }
        Err(error) => Err(error.into()),
    }
}

/// Missing files are new-world defaults. Existing malformed files are errors.
pub fn read_world_clocks_strict(level_folder: &Path) -> Result<WorldClocksData, WorldInfoError> {
    let path = minecraft_data_dir(level_folder).join("world_clocks.dat");
    world_clocks_from_nbt(&read_clock_root(&path)?)
}

/// Parse only the requested dimension, so a malformed unloaded record does not
/// prevent an otherwise valid world from loading.
pub fn read_dimension_clock(
    level_folder: &Path,
    dimension: &str,
) -> Result<Option<DimensionClock>, WorldInfoError> {
    let path = minecraft_data_dir(level_folder).join("world_clocks.dat");
    let root = read_clock_root(&path)?;
    let inner = clock_data(&root)?;
    inner
        .get(dimension)
        .map(|tag| parse_dimension_clock(dimension, tag))
        .transpose()
}

fn clock_data(root: &NbtCompound) -> Result<&NbtCompound, WorldInfoError> {
    root.get_compound("data").ok_or_else(|| {
        WorldInfoError::DeserializationError("world_clocks.dat has no data compound".into())
    })
}

fn malformed_clock(dimension: &str) -> WorldInfoError {
    WorldInfoError::DeserializationError(format!("Malformed world clock {dimension}"))
}

fn validate_dimension_clock(dimension: &str, clock: &DimensionClock) -> Result<(), WorldInfoError> {
    if clock.partial_tick.is_finite() && clock.rate.is_finite() && clock.rate > 0.0 {
        Ok(())
    } else {
        Err(malformed_clock(dimension))
    }
}

fn parse_dimension_clock(dimension: &str, tag: &NbtTag) -> Result<DimensionClock, WorldInfoError> {
    let NbtTag::Compound(clock) = tag else {
        return Err(malformed_clock(dimension));
    };
    let malformed = || malformed_clock(dimension);
    let total_ticks = clock.get_long("total_ticks").ok_or_else(malformed)?;
    let partial_tick = if clock.has("partial_tick") {
        clock.get_float("partial_tick").ok_or_else(malformed)?
    } else {
        0.0
    };
    let rate = if clock.has("rate") {
        clock.get_float("rate").ok_or_else(malformed)?
    } else {
        1.0
    };
    let paused = if clock.has("paused") {
        clock.get_bool("paused").ok_or_else(malformed)?
    } else {
        false
    };
    let world_age = if clock.has("pumpkin:world_age") {
        Some(clock.get_long("pumpkin:world_age").ok_or_else(malformed)?)
    } else {
        None
    };
    let clock = DimensionClock {
        total_ticks,
        partial_tick,
        rate,
        paused,
        world_age,
    };
    validate_dimension_clock(dimension, &clock)?;
    Ok(clock)
}

fn world_clocks_from_nbt(root: &NbtCompound) -> Result<WorldClocksData, WorldInfoError> {
    let inner = clock_data(root)?;
    let mut result = WorldClocksData {
        data_version: root
            .get_int("DataVersion")
            .or_else(|| inner.get_int("DataVersion"))
            .unwrap_or(0),
        ..WorldClocksData::default()
    };

    for (key, tag) in &inner.child_tags {
        if let NbtTag::Compound(clock) = tag {
            // Preserve unrelated compounds without treating them as clock records.
            if !clock.has("total_ticks") {
                continue;
            }
            result
                .clocks
                .insert(key.to_string(), parse_dimension_clock(key, tag)?);
        }
    }
    Ok(result)
}

/// The caller serializes read/modify/write for all dimensions sharing this root.
/// Merge into the old NBT, preserving unknown root, data, and clock fields.
pub fn write_world_clocks(
    level_folder: &Path,
    clocks: &WorldClocksData,
) -> Result<(), WorldInfoError> {
    for (dimension, clock) in &clocks.clocks {
        validate_dimension_clock(dimension, clock)?;
    }
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("world_clocks.dat");
    let path_new = dir.join("world_clocks.dat_new");
    let mut root = read_clock_root(&path)?;
    // Refuse to replace a malformed file with defaults.
    world_clocks_from_nbt(&root)?;
    let mut inner = root.get_compound("data").cloned().unwrap_or_default();
    for (dim_name, clock) in &clocks.clocks {
        if inner.child_tags.contains_key(dim_name.as_str())
            && inner
                .get_compound(dim_name)
                .is_none_or(|saved| saved.get_long("total_ticks").is_none())
        {
            return Err(WorldInfoError::DeserializationError(format!(
                "Refusing to overwrite malformed world clock {dim_name}"
            )));
        }
        let mut dim_compound = inner.get_compound(dim_name).cloned().unwrap_or_default();
        dim_compound.put_long("total_ticks", clock.total_ticks);
        dim_compound.put_float("partial_tick", clock.partial_tick);
        dim_compound.put_float("rate", clock.rate);
        dim_compound.put_bool("paused", clock.paused);
        if let Some(world_age) = clock.world_age {
            dim_compound.put_long("pumpkin:world_age", world_age);
        }
        inner.put_compound(dim_name, dim_compound);
    }
    // SavedData stores DataVersion at the root. Normalize Pumpkin's older
    // inner placement when that legacy layout is encountered.
    inner.child_tags.remove("DataVersion");
    root.put_int("DataVersion", clocks.data_version);
    root.put_compound("data", inner);

    let mut file = File::create(&path_new)?;
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, &mut file)
        .map_err(|error| WorldInfoError::SerializationError(error.to_string()))?;
    file.sync_all()?;
    drop(file);
    fs::rename(path_new, path)?;
    Ok(())
}

/// Reads trader spawn settings, preferring root data over Paper's overworld copy.
///
/// Accepts current and legacy field names in wrapped or unwrapped payloads. Missing data
/// and file access or decoding failures use defaults without bypassing an existing root file.
pub fn read_wandering_trader(level_folder: &Path) -> WanderingTraderData {
    let Some(path) = find_overworld_data_file(level_folder, "wandering_trader.dat") else {
        return WanderingTraderData::default();
    };
    match File::open(&path) {
        Ok(f) => match read_gzip_compound_tag(f) {
            Ok(compound) => {
                let data_compound = compound.get_compound("data");
                let c = data_compound.as_ref().map_or(&compound, |v| v);
                let data_version = compound
                    .get_int("DataVersion")
                    .or_else(|| c.get_int("DataVersion"))
                    .unwrap_or(0);
                WanderingTraderData {
                    spawn_delay: c
                        .get_int("spawn_delay")
                        .or_else(|| c.get_int("WanderingTraderSpawnDelay"))
                        .unwrap_or(24_000),
                    spawn_chance: c
                        .get_int("spawn_chance")
                        .or_else(|| c.get_int("WanderingTraderSpawnChance"))
                        .unwrap_or(25),
                    data_version,
                }
            }
            Err(e) => {
                warn!("Failed to deserialize wandering_trader.dat, using defaults: {e}");
                WanderingTraderData::default()
            }
        },
        Err(e) => {
            warn!("Failed to open wandering_trader.dat, using defaults: {e}");
            WanderingTraderData::default()
        }
    }
}

pub fn write_wandering_trader(
    level_folder: &Path,
    data: &WanderingTraderData,
) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("wandering_trader.dat");
    let file = File::create(&path)?;
    let mut data_comp = NbtCompound::new();
    data_comp.put_int("spawn_delay", data.spawn_delay);
    data_comp.put_int("spawn_chance", data.spawn_chance);
    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data.data_version);
    root.put_compound("data", data_comp);
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, BufWriter::new(file))
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

pub fn write_custom_boss_events_stub(
    level_folder: &Path,
    data_version: i32,
) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("custom_boss_events.dat");
    if path.exists() {
        return Ok(());
    }

    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data_version);
    root.put_compound("data", NbtCompound::new());

    let file = File::create(&path)?;
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, file)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

/// Creates an empty root scheduled-events file only when neither supported layout has one.
///
/// Preserves imported events without loading or executing them. A path inspection error
/// also prevents stub creation so potentially existing events are not shadowed.
///
/// # Errors
/// Returns an error if directory creation, file creation, or NBT serialization fails.
pub fn write_scheduled_events_stub(
    level_folder: &Path,
    data_version: i32,
) -> Result<(), WorldInfoError> {
    // Until events can be loaded, do not shadow imported events with an empty root file.
    if find_overworld_data_file(level_folder, "scheduled_events.dat").is_some() {
        return Ok(());
    }
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("scheduled_events.dat");

    let mut inner = NbtCompound::new();
    inner.put("events", NbtTag::List(vec![]));
    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data_version);
    root.put_compound("data", inner);

    let file = File::create(&path)?;
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, file)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

pub fn write_random_sequences_stub(
    level_folder: &Path,
    data_version: i32,
) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("random_sequences.dat");
    if path.exists() {
        return Ok(());
    }

    let mut inner = NbtCompound::new();
    inner.put_int("salt", 0);
    inner.put_compound("sequences", NbtCompound::new());
    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data_version);
    root.put_compound("data", inner);

    let file = File::create(&path)?;
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, file)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

pub fn write_scoreboard_stub(level_folder: &Path, data_version: i32) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("scoreboard.dat");
    if path.exists() {
        return Ok(());
    }

    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data_version);
    root.put_compound("data", NbtCompound::new());

    let file = File::create(&path)?;
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, file)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

pub fn write_stopwatches_stub(
    level_folder: &Path,
    data_version: i32,
) -> Result<(), WorldInfoError> {
    let dir = ensure_minecraft_data_dir(level_folder)?;
    let path = dir.join("stopwatches.dat");
    if path.exists() {
        return Ok(());
    }

    let mut inner = NbtCompound::new();
    inner.put_compound("stopwatches", NbtCompound::new());
    let mut root = NbtCompound::new();
    root.put_int("DataVersion", data_version);
    root.put_compound("data", inner);

    let file = File::create(&path)?;
    pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, file)
        .map_err(|e| WorldInfoError::SerializationError(e.to_string()))
}

#[cfg(test)]
mod world_clock_tests {
    use super::*;
    use pumpkin_nbt::nbt_compress::{read_gzip_compound_tag, write_gzip_compound_tag};
    use tempfile::TempDir;

    fn clock_path(level_folder: &Path) -> PathBuf {
        minecraft_data_dir(level_folder).join("world_clocks.dat")
    }

    fn write_clock_root(level_folder: &Path, root: NbtCompound) {
        let data_dir = ensure_minecraft_data_dir(level_folder).unwrap();
        write_gzip_compound_tag(
            root,
            File::create(data_dir.join("world_clocks.dat")).unwrap(),
        )
        .unwrap();
    }

    fn read_clock_root(level_folder: &Path) -> NbtCompound {
        read_gzip_compound_tag(File::open(clock_path(level_folder)).unwrap()).unwrap()
    }

    fn complete_clock(total_ticks: i64) -> DimensionClock {
        DimensionClock {
            total_ticks,
            partial_tick: 0.75,
            rate: 0.5,
            paused: true,
            world_age: Some(98_765),
        }
    }

    #[test]
    fn world_clock_round_trip_preserves_runtime_and_unmanaged_nbt() {
        let temp_dir = TempDir::new().unwrap();
        let mut overworld = NbtCompound::new();
        overworld.put_long("total_ticks", 6_000);
        overworld.put_float("partial_tick", 0.25);
        overworld.put_float("rate", 2.0);
        overworld.put_bool("paused", false);
        overworld.put_long("pumpkin:world_age", 42_000);
        overworld.put_string("clock_sentinel", "keep-clock".to_string());

        let mut unloaded = NbtCompound::new();
        unloaded.put_long("total_ticks", 19_000);
        unloaded.put_string("unloaded_sentinel", "keep-unloaded".to_string());

        let mut data = NbtCompound::new();
        data.put_int("DataVersion", 4_902);
        data.put_string("data_sentinel", "keep-data".to_string());
        data.put_compound("minecraft:overworld", overworld);
        data.put_compound("example:unloaded", unloaded);

        let mut root = NbtCompound::new();
        root.put_int("DataVersion", 4_902);
        root.put_string("root_sentinel", "keep-root".to_string());
        root.put_compound("data", data);
        write_clock_root(temp_dir.path(), root);

        let mut clocks = read_world_clocks_strict(temp_dir.path()).unwrap();
        assert_eq!(
            clocks.clocks.get("minecraft:overworld"),
            Some(&DimensionClock {
                total_ticks: 6_000,
                partial_tick: 0.25,
                rate: 2.0,
                paused: false,
                world_age: Some(42_000),
            })
        );
        clocks.data_version = 4_903;
        clocks
            .clocks
            .insert("minecraft:overworld".to_string(), complete_clock(7_000));
        write_world_clocks(temp_dir.path(), &clocks).unwrap();

        let root = read_clock_root(temp_dir.path());
        assert_eq!(root.get_int("DataVersion"), Some(4_903));
        assert_eq!(root.get_string("root_sentinel"), Some("keep-root"));
        let data = root.get_compound("data").unwrap();
        assert_eq!(data.get_int("DataVersion"), None);
        assert_eq!(data.get_string("data_sentinel"), Some("keep-data"));
        let overworld = data.get_compound("minecraft:overworld").unwrap();
        assert_eq!(overworld.get_long("total_ticks"), Some(7_000));
        assert_eq!(overworld.get_float("partial_tick"), Some(0.75));
        assert_eq!(overworld.get_float("rate"), Some(0.5));
        assert_eq!(overworld.get_bool("paused"), Some(true));
        assert_eq!(overworld.get_long("pumpkin:world_age"), Some(98_765));
        assert_eq!(overworld.get_string("clock_sentinel"), Some("keep-clock"));
        assert_eq!(
            data.get_compound("example:unloaded")
                .unwrap()
                .get_string("unloaded_sentinel"),
            Some("keep-unloaded")
        );
        assert!(
            !minecraft_data_dir(temp_dir.path())
                .join("world_clocks.dat_new")
                .exists()
        );
    }

    #[test]
    fn legacy_clock_fields_receive_compatible_defaults() {
        let temp_dir = TempDir::new().unwrap();
        let mut legacy_clock = NbtCompound::new();
        legacy_clock.put_long("total_ticks", 12_345);
        let mut data = NbtCompound::new();
        data.put_compound("minecraft:overworld", legacy_clock);
        let mut root = NbtCompound::new();
        root.put_compound("data", data);
        write_clock_root(temp_dir.path(), root);

        assert_eq!(
            read_dimension_clock(temp_dir.path(), "minecraft:overworld").unwrap(),
            Some(DimensionClock {
                total_ticks: 12_345,
                partial_tick: 0.0,
                rate: 1.0,
                paused: false,
                world_age: None,
            })
        );
    }

    #[test]
    fn active_clock_read_does_not_parse_an_unloaded_malformed_clock() {
        let temp_dir = TempDir::new().unwrap();
        let mut overworld = NbtCompound::new();
        overworld.put_long("total_ticks", 1_000);
        let mut malformed_nether = NbtCompound::new();
        malformed_nether.put_long("total_ticks", 2_000);
        malformed_nether.put_string("rate", "invalid".to_string());
        let mut data = NbtCompound::new();
        data.put_compound("minecraft:overworld", overworld);
        data.put_compound("minecraft:the_nether", malformed_nether);
        let mut root = NbtCompound::new();
        root.put_compound("data", data);
        write_clock_root(temp_dir.path(), root);

        let overworld = read_dimension_clock(temp_dir.path(), "minecraft:overworld")
            .unwrap()
            .unwrap();
        assert_eq!(overworld.total_ticks, 1_000);
        assert!(read_dimension_clock(temp_dir.path(), "minecraft:the_nether").is_err());
    }

    #[test]
    fn invalid_runtime_clock_is_rejected_without_replacing_saved_data() {
        let temp_dir = TempDir::new().unwrap();
        let mut clocks = WorldClocksData::default();
        clocks
            .clocks
            .insert("minecraft:overworld".to_string(), complete_clock(6_000));
        write_world_clocks(temp_dir.path(), &clocks).unwrap();
        let original = fs::read(clock_path(temp_dir.path())).unwrap();

        for invalid_rate in [f32::INFINITY, f32::NAN, 0.0, -1.0] {
            clocks.clocks.get_mut("minecraft:overworld").unwrap().rate = invalid_rate;
            assert!(write_world_clocks(temp_dir.path(), &clocks).is_err());
            assert_eq!(fs::read(clock_path(temp_dir.path())).unwrap(), original);
        }
        let clock = clocks.clocks.get_mut("minecraft:overworld").unwrap();
        clock.rate = 1.0;
        clock.partial_tick = f32::NAN;
        assert!(write_world_clocks(temp_dir.path(), &clocks).is_err());
        assert_eq!(fs::read(clock_path(temp_dir.path())).unwrap(), original);
    }

    #[test]
    fn malformed_saved_clock_is_an_error_and_is_not_replaced() {
        let temp_dir = TempDir::new().unwrap();
        let mut malformed = NbtCompound::new();
        malformed.put_string("total_ticks", "invalid".to_string());
        let mut data = NbtCompound::new();
        data.put_compound("minecraft:overworld", malformed);
        let mut root = NbtCompound::new();
        root.put_compound("data", data);
        write_clock_root(temp_dir.path(), root);
        let original = fs::read(clock_path(temp_dir.path())).unwrap();

        assert!(read_dimension_clock(temp_dir.path(), "minecraft:overworld").is_err());
        let mut replacement = WorldClocksData::default();
        replacement
            .clocks
            .insert("minecraft:overworld".to_string(), complete_clock(6_000));
        assert!(write_world_clocks(temp_dir.path(), &replacement).is_err());
        assert_eq!(fs::read(clock_path(temp_dir.path())).unwrap(), original);
    }

    #[test]
    fn malformed_clock_file_is_not_replaced() {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = ensure_minecraft_data_dir(temp_dir.path()).unwrap();
        let path = data_dir.join("world_clocks.dat");
        fs::write(&path, b"not gzip nbt").unwrap();
        let original = fs::read(&path).unwrap();

        assert!(read_world_clocks_strict(temp_dir.path()).is_err());
        let mut replacement = WorldClocksData::default();
        replacement
            .clocks
            .insert("minecraft:overworld".to_string(), complete_clock(6_000));
        assert!(write_world_clocks(temp_dir.path(), &replacement).is_err());
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct RaidSaveEntry {
    pub id: i32,
    pub started: bool,
    pub active: bool,
    pub ticks_active: i64,
    pub raid_omen_level: i32,
    pub groups_spawned: i32,
    pub cooldown_ticks: i32,
    pub post_raid_ticks: i32,
    pub total_health: f32,
    pub group_count: i32,
    pub status: String,
    pub center: [i32; 3],
    pub heroes_of_the_village: Vec<uuid::Uuid>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct RaidsData {
    pub raids: Vec<RaidSaveEntry>,
    pub next_id: i32,
    pub tick: i32,
}

impl Default for RaidsData {
    fn default() -> Self {
        Self {
            raids: Vec::new(),
            next_id: 1,
            tick: 0,
        }
    }
}

const fn uuid_to_int_array(uuid: uuid::Uuid) -> [i32; 4] {
    let bits = uuid.as_u128();
    [
        (bits >> 96) as i32,
        (bits >> 64) as i32,
        (bits >> 32) as i32,
        bits as i32,
    ]
}

fn int_array_to_uuid(arr: &[i32]) -> Option<uuid::Uuid> {
    if arr.len() != 4 {
        return None;
    }
    let bits = (u128::from(arr[0] as u32) << 96)
        | (u128::from(arr[1] as u32) << 64)
        | (u128::from(arr[2] as u32) << 32)
        | u128::from(arr[3] as u32);
    Some(uuid::Uuid::from_u128(bits))
}

fn parse_raid_entry(compound: &NbtCompound) -> Option<RaidSaveEntry> {
    let center = match compound.get_int_array("center") {
        Some([x, y, z]) => [*x, *y, *z],
        _ => return None,
    };
    let heroes_of_the_village = compound
        .get_list("heroes_of_the_village")
        .map(|list| {
            list.iter()
                .filter_map(|tag| match tag {
                    NbtTag::IntArray(arr) => int_array_to_uuid(arr),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    Some(RaidSaveEntry {
        id: compound.get_int("id")?,
        started: compound.get_bool("started")?,
        active: compound.get_bool("active")?,
        ticks_active: compound.get_long("ticks_active")?,
        raid_omen_level: compound.get_int("raid_omen_level")?,
        groups_spawned: compound.get_int("groups_spawned")?,
        cooldown_ticks: compound.get_int("cooldown_ticks")?,
        post_raid_ticks: compound.get_int("post_raid_ticks")?,
        total_health: compound.get_float("total_health")?,
        group_count: compound.get_int("group_count")?,
        status: compound.get_string("status")?.to_string(),
        center,
        heroes_of_the_village,
    })
}

/// Reads persistent raids for one dimension from `data/minecraft/raids.dat` (vanilla `Raids.CODEC`).
#[must_use]
pub fn read_raids(dimension_folder: &Path) -> RaidsData {
    let path = minecraft_data_dir(dimension_folder).join(RAIDS_FILE);
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return RaidsData::default(),
        Err(error) => {
            warn!("Failed to open {}: {error}", path.display());
            return RaidsData::default();
        }
    };
    let root = match read_gzip_compound_tag(file) {
        Ok(root) => root,
        Err(error) => {
            warn!("Failed to parse {}: {error}", path.display());
            return RaidsData::default();
        }
    };
    let Some(data) = root.get_compound("data") else {
        warn!("{} missing 'data' compound, using defaults", path.display());
        return RaidsData::default();
    };
    let raids = data
        .get_list("raids")
        .map(|list| {
            list.iter()
                .filter_map(|tag| match tag {
                    NbtTag::Compound(compound) => parse_raid_entry(compound),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    RaidsData {
        raids,
        next_id: data.get_int("next_id").unwrap_or(1),
        tick: data.get_int("tick").unwrap_or(0),
    }
}

/// Saves persistent raids for one dimension to `data/minecraft/raids.dat` (vanilla `Raids.CODEC`).
pub fn write_raids(dimension_folder: &Path, data: &RaidsData) -> Result<(), WorldInfoError> {
    let directory = ensure_minecraft_data_dir(dimension_folder)?;
    let path = directory.join(RAIDS_FILE);
    let temporary = directory.join(format!("raids.dat.{}.tmp", uuid::Uuid::new_v4()));

    let mut raids_list = Vec::with_capacity(data.raids.len());
    for entry in &data.raids {
        let mut compound = NbtCompound::new();
        compound.put_int("id", entry.id);
        compound.put_bool("started", entry.started);
        compound.put_bool("active", entry.active);
        compound.put_long("ticks_active", entry.ticks_active);
        compound.put_int("raid_omen_level", entry.raid_omen_level);
        compound.put_int("groups_spawned", entry.groups_spawned);
        compound.put_int("cooldown_ticks", entry.cooldown_ticks);
        compound.put_int("post_raid_ticks", entry.post_raid_ticks);
        compound.put_float("total_health", entry.total_health);
        compound.put_int("group_count", entry.group_count);
        compound.put_string("status", entry.status.clone());
        compound.put("center", NbtTag::IntArray(entry.center.to_vec()));
        let heroes: Vec<NbtTag> = entry
            .heroes_of_the_village
            .iter()
            .map(|uuid| NbtTag::IntArray(uuid_to_int_array(*uuid).to_vec()))
            .collect();
        compound.put_list("heroes_of_the_village", heroes);
        raids_list.push(NbtTag::Compound(compound));
    }

    let mut inner = NbtCompound::new();
    inner.put_list("raids", raids_list);
    inner.put_int("next_id", data.next_id);
    inner.put_int("tick", data.tick);

    let mut root = NbtCompound::new();
    root.put_int("DataVersion", MAXIMUM_SUPPORTED_WORLD_DATA_VERSION);
    root.put_compound("data", inner);

    let write_result = (|| -> Result<(), WorldInfoError> {
        let file = File::create(&temporary)?;
        let mut writer = BufWriter::new(file);
        pumpkin_nbt::nbt_compress::write_gzip_compound_tag(root, &mut writer)
            .map_err(|e| WorldInfoError::SerializationError(e.to_string()))?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        fs::rename(&temporary, &path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    write_result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raids_dat_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        assert_eq!(read_raids(dir.path()), RaidsData::default());

        let hero = uuid::Uuid::from_u128(0x0123_4567_89ab_cdef_fedc_ba98_7654_3210);
        let saved = RaidsData {
            raids: vec![RaidSaveEntry {
                id: 3,
                started: true,
                active: true,
                ticks_active: 1234,
                raid_omen_level: 4,
                groups_spawned: 2,
                cooldown_ticks: 150,
                post_raid_ticks: 0,
                total_health: 96.5,
                group_count: 7,
                status: "ongoing".to_string(),
                center: [120, 65, -44],
                heroes_of_the_village: vec![hero],
            }],
            next_id: 4,
            tick: 9876,
        };
        write_raids(dir.path(), &saved)?;
        let loaded = read_raids(dir.path());
        assert_eq!(loaded, saved);
        Ok(())
    }
}
