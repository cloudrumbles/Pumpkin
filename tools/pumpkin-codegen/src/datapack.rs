use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

const VANILLA_DATA: &str = "../../assets/datapack/data";

struct Overlay {
    name: &'static str,
    data: &'static str,
}

impl Overlay {
    fn file(&self, registry: &str, id: &str) -> Option<PathBuf> {
        let path = worldgen_file(self.data, registry, id);
        path.is_file().then_some(path)
    }
}

pub struct Datapack {
    overlay: Option<Overlay>,
}

impl Datapack {
    pub const fn vanilla() -> Self {
        Self { overlay: None }
    }

    pub const fn tectonic() -> Self {
        Self {
            overlay: Some(Overlay {
                name: "tectonic",
                data: "../../assets/tectonic/data",
            }),
        }
    }

    pub fn read(&self, registry: &str, id: &str) -> Value {
        let path = self
            .overlay
            .as_ref()
            .and_then(|overlay| overlay.file(registry, id))
            .unwrap_or_else(|| worldgen_file(VANILLA_DATA, registry, id));
        read_json(&path)
    }

    pub fn noise_constant(&self, id: &str) -> String {
        let (namespace, path) = split_id(id);
        let path = path.replace('/', "_");
        match &self.overlay {
            Some(Overlay { name, .. }) if namespace == *name => format!("{name}_{path}"),
            Some(overlay) if overlay.file("noise", id).is_some() => {
                format!("{}_{namespace}_{path}", overlay.name)
            }
            _ => path,
        }
    }

    pub fn own_noises(&self) -> Vec<(String, Value)> {
        let data = self
            .overlay
            .as_ref()
            .map_or(VANILLA_DATA, |overlay| overlay.data);
        let mut noises = Vec::new();
        for namespace in entries(Path::new(data)) {
            let base = namespace.join("worldgen/noise");
            if base.is_dir() {
                let name = namespace.file_name().unwrap().to_string_lossy();
                collect_json(&base, &format!("{name}:"), &mut noises);
            }
        }
        noises.sort_by(|(left, _), (right, _)| left.cmp(right));
        noises
    }
}

fn split_id(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or(("minecraft", id))
}

fn worldgen_file(data: &str, registry: &str, id: &str) -> PathBuf {
    let (namespace, path) = split_id(id);
    Path::new(data).join(format!("{namespace}/worldgen/{registry}/{path}.json"))
}

fn read_json(path: &Path) -> Value {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("Failed to read {}: {err}", path.display()));
    serde_json::from_str(&content)
        .unwrap_or_else(|err| panic!("Failed to parse {}: {err}", path.display()))
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("Failed to list {}: {err}", dir.display()))
        .map(|entry| {
            entry
                .unwrap_or_else(|err| panic!("Failed to list {}: {err}", dir.display()))
                .path()
        })
        .collect()
}

fn collect_json(dir: &Path, prefix: &str, found: &mut Vec<(String, Value)>) {
    for path in entries(dir) {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_json(&path, &format!("{prefix}{stem}/"), found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            found.push((format!("{prefix}{stem}"), read_json(&path)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tectonic_overrides_vanilla_and_falls_back_to_it() {
        let vanilla = Datapack::vanilla();
        let tectonic = Datapack::tectonic();

        let continents = "minecraft:overworld/continents";
        assert_eq!(
            tectonic.read("density_function", continents)["left"],
            "tectonic:noise/full_continents"
        );
        assert_ne!(
            vanilla.read("density_function", continents),
            tectonic.read("density_function", continents)
        );

        let temperature = "minecraft:overworld/temperature";
        assert_eq!(
            vanilla.read("density_function", temperature),
            tectonic.read("density_function", temperature)
        );
    }

    #[test]
    fn overridden_noises_get_their_own_constant() {
        let vanilla = Datapack::vanilla();
        let tectonic = Datapack::tectonic();

        assert_eq!(vanilla.noise_constant("minecraft:erosion"), "erosion");
        assert_eq!(
            vanilla.noise_constant("minecraft:nether/temperature"),
            "nether_temperature"
        );
        assert_eq!(
            tectonic.noise_constant("minecraft:erosion"),
            "tectonic_minecraft_erosion"
        );
        assert_eq!(
            tectonic.noise_constant("tectonic:island/continents_a"),
            "tectonic_island_continents_a"
        );
        assert_eq!(
            tectonic.noise_constant("minecraft:temperature"),
            "temperature"
        );
    }

    #[test]
    fn a_pack_lists_only_the_noises_it_brings() {
        let ids: Vec<String> = Datapack::tectonic()
            .own_noises()
            .into_iter()
            .map(|(id, _)| id)
            .collect();

        assert_eq!(ids.len(), 32);
        assert!(ids.contains(&"minecraft:continentalness".to_string()));
        assert!(ids.contains(&"tectonic:region/spade/upper_tier".to_string()));
        assert!(!ids.contains(&"minecraft:temperature".to_string()));
        assert!(ids.is_sorted());
    }
}
