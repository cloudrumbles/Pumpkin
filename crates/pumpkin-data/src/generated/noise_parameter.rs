/* This file is generated. Do not edit manually. */
pub struct DoublePerlinNoiseParameters {
    pub id: usize,
    pub first_octave: i32,
    pub amplitudes: &'static [f64],
    pub lo: u64,
    pub hi: u64,
    pub string_hash: i32,
}
impl DoublePerlinNoiseParameters {
    pub const COUNT: usize = 96usize;
    pub const fn new(
        id: usize,
        first_octave: i32,
        amplitudes: &'static [f64],
        lo: u64,
        hi: u64,
        string_hash: i32,
    ) -> Self {
        Self {
            id,
            first_octave,
            amplitudes,
            lo,
            hi,
            string_hash,
        }
    }
    pub fn id_to_parameters(id: &str) -> Option<&'static DoublePerlinNoiseParameters> {
        let id = id
            .strip_prefix("minecraft:")
            .unwrap_or(id)
            .replace("/", "_");
        Some(match id.as_str() {
            "aquifer_barrier" => &Self::AQUIFER_BARRIER,
            "aquifer_fluid_level_floodedness" => &Self::AQUIFER_FLUID_LEVEL_FLOODEDNESS,
            "aquifer_fluid_level_spread" => &Self::AQUIFER_FLUID_LEVEL_SPREAD,
            "aquifer_lava" => &Self::AQUIFER_LAVA,
            "badlands_pillar" => &Self::BADLANDS_PILLAR,
            "badlands_pillar_roof" => &Self::BADLANDS_PILLAR_ROOF,
            "badlands_surface" => &Self::BADLANDS_SURFACE,
            "calcite" => &Self::CALCITE,
            "cave_cheese" => &Self::CAVE_CHEESE,
            "cave_entrance" => &Self::CAVE_ENTRANCE,
            "cave_layer" => &Self::CAVE_LAYER,
            "clay_bands_offset" => &Self::CLAY_BANDS_OFFSET,
            "continentalness" => &Self::CONTINENTALNESS,
            "continentalness_large" => &Self::CONTINENTALNESS_LARGE,
            "erosion" => &Self::EROSION,
            "erosion_large" => &Self::EROSION_LARGE,
            "gravel" => &Self::GRAVEL,
            "gravel_layer" => &Self::GRAVEL_LAYER,
            "ice" => &Self::ICE,
            "iceberg_pillar" => &Self::ICEBERG_PILLAR,
            "iceberg_pillar_roof" => &Self::ICEBERG_PILLAR_ROOF,
            "iceberg_surface" => &Self::ICEBERG_SURFACE,
            "jagged" => &Self::JAGGED,
            "nether_temperature" => &Self::NETHER_TEMPERATURE,
            "nether_vegetation" => &Self::NETHER_VEGETATION,
            "nether_state_selector" => &Self::NETHER_STATE_SELECTOR,
            "nether_wart" => &Self::NETHER_WART,
            "netherrack" => &Self::NETHERRACK,
            "noodle" => &Self::NOODLE,
            "noodle_ridge_a" => &Self::NOODLE_RIDGE_A,
            "noodle_ridge_b" => &Self::NOODLE_RIDGE_B,
            "noodle_thickness" => &Self::NOODLE_THICKNESS,
            "offset" => &Self::OFFSET,
            "ore_gap" => &Self::ORE_GAP,
            "ore_vein_a" => &Self::ORE_VEIN_A,
            "ore_vein_b" => &Self::ORE_VEIN_B,
            "ore_veininess" => &Self::ORE_VEININESS,
            "packed_ice" => &Self::PACKED_ICE,
            "patch" => &Self::PATCH,
            "pillar" => &Self::PILLAR,
            "pillar_rareness" => &Self::PILLAR_RARENESS,
            "pillar_thickness" => &Self::PILLAR_THICKNESS,
            "powder_snow" => &Self::POWDER_SNOW,
            "ridge" => &Self::RIDGE,
            "small_patch" => &Self::SMALL_PATCH,
            "soul_sand_layer" => &Self::SOUL_SAND_LAYER,
            "spaghetti_2d" => &Self::SPAGHETTI_2D,
            "spaghetti_2d_elevation" => &Self::SPAGHETTI_2D_ELEVATION,
            "spaghetti_2d_modulator" => &Self::SPAGHETTI_2D_MODULATOR,
            "spaghetti_2d_thickness" => &Self::SPAGHETTI_2D_THICKNESS,
            "spaghetti_3d_1" => &Self::SPAGHETTI_3D_1,
            "spaghetti_3d_2" => &Self::SPAGHETTI_3D_2,
            "spaghetti_3d_rarity" => &Self::SPAGHETTI_3D_RARITY,
            "spaghetti_3d_thickness" => &Self::SPAGHETTI_3D_THICKNESS,
            "spaghetti_roughness" => &Self::SPAGHETTI_ROUGHNESS,
            "spaghetti_roughness_modulator" => &Self::SPAGHETTI_ROUGHNESS_MODULATOR,
            "sulfur_cave_gradient" => &Self::SULFUR_CAVE_GRADIENT,
            "surface" => &Self::SURFACE,
            "surface_secondary" => &Self::SURFACE_SECONDARY,
            "surface_swamp" => &Self::SURFACE_SWAMP,
            "temperature" => &Self::TEMPERATURE,
            "temperature_large" => &Self::TEMPERATURE_LARGE,
            "vegetation" => &Self::VEGETATION,
            "vegetation_large" => &Self::VEGETATION_LARGE,
            "tectonic_minecraft_continentalness" => &Self::TECTONIC_MINECRAFT_CONTINENTALNESS,
            "tectonic_minecraft_erosion" => &Self::TECTONIC_MINECRAFT_EROSION,
            "tectonic_minecraft_ridge" => &Self::TECTONIC_MINECRAFT_RIDGE,
            "tectonic_blend_alpha" => &Self::TECTONIC_BLEND_ALPHA,
            "tectonic_island_continents_a" => &Self::TECTONIC_ISLAND_CONTINENTS_A,
            "tectonic_island_continents_b" => &Self::TECTONIC_ISLAND_CONTINENTS_B,
            "tectonic_island_erosion" => &Self::TECTONIC_ISLAND_EROSION,
            "tectonic_island_ridge" => &Self::TECTONIC_ISLAND_RIDGE,
            "tectonic_lava_tunnel_offset" => &Self::TECTONIC_LAVA_TUNNEL_OFFSET,
            "tectonic_lava_tunnel_ridges" => &Self::TECTONIC_LAVA_TUNNEL_RIDGES,
            "tectonic_lava_tunnel_shift_x" => &Self::TECTONIC_LAVA_TUNNEL_SHIFT_X,
            "tectonic_lava_tunnel_shift_z" => &Self::TECTONIC_LAVA_TUNNEL_SHIFT_Z,
            "tectonic_mountain_ridges_base" => &Self::TECTONIC_MOUNTAIN_RIDGES_BASE,
            "tectonic_mountain_ridges_detailed" => &Self::TECTONIC_MOUNTAIN_RIDGES_DETAILED,
            "tectonic_mountain_ridges_weathering" => &Self::TECTONIC_MOUNTAIN_RIDGES_WEATHERING,
            "tectonic_ocean1" => &Self::TECTONIC_OCEAN1,
            "tectonic_ocean2" => &Self::TECTONIC_OCEAN2,
            "tectonic_region_club_badlands_ridge" => &Self::TECTONIC_REGION_CLUB_BADLANDS_RIDGE,
            "tectonic_region_diamond_dune_base" => &Self::TECTONIC_REGION_DIAMOND_DUNE_BASE,
            "tectonic_region_diamond_dune_offset" => &Self::TECTONIC_REGION_DIAMOND_DUNE_OFFSET,
            "tectonic_region_diamond_wetland" => &Self::TECTONIC_REGION_DIAMOND_WETLAND,
            "tectonic_region_heart_jungle_pillar" => &Self::TECTONIC_REGION_HEART_JUNGLE_PILLAR,
            "tectonic_region_heart_rolling_hills" => &Self::TECTONIC_REGION_HEART_ROLLING_HILLS,
            "tectonic_region_height_multiplier" => &Self::TECTONIC_REGION_HEIGHT_MULTIPLIER,
            "tectonic_region_selector" => &Self::TECTONIC_REGION_SELECTOR,
            "tectonic_region_spade_lower_tier" => &Self::TECTONIC_REGION_SPADE_LOWER_TIER,
            "tectonic_region_spade_upper_tier" => &Self::TECTONIC_REGION_SPADE_UPPER_TIER,
            "tectonic_river_lanterns" => &Self::TECTONIC_RIVER_LANTERNS,
            "tectonic_underground_river_density_additive" => {
                &Self::TECTONIC_UNDERGROUND_RIVER_DENSITY_ADDITIVE
            }
            "tectonic_underground_river_height" => &Self::TECTONIC_UNDERGROUND_RIVER_HEIGHT,
            "tectonic_underground_river_roof_sharpness" => {
                &Self::TECTONIC_UNDERGROUND_RIVER_ROOF_SHARPNESS
            }
            "tectonic_underground_river_y_offset" => &Self::TECTONIC_UNDERGROUND_RIVER_Y_OFFSET,
            _ => return None,
        })
    }
    pub const AQUIFER_BARRIER: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        0usize,
        -3i32,
        &[1f64],
        16244762748638791999u64,
        1391399305011792652u64,
        -1572739590i32,
    );
    pub const AQUIFER_FLUID_LEVEL_FLOODEDNESS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            1usize,
            -7i32,
            &[1f64],
            1971819648764795038u64,
            2506222294934710214u64,
            980029895i32,
        );
    pub const AQUIFER_FLUID_LEVEL_SPREAD: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            2usize,
            -5i32,
            &[1f64],
            644356645385251490u64,
            3919847117419490415u64,
            1957348544i32,
        );
    pub const AQUIFER_LAVA: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        3usize,
        -1i32,
        &[1f64],
        1031642243090684786u64,
        2820617609049802170u64,
        -658034819i32,
    );
    pub const BADLANDS_PILLAR: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        4usize,
        -2i32,
        &[1f64, 1f64, 1f64, 1f64],
        13493758258311752636u64,
        3411659937350140381u64,
        1224581145i32,
    );
    pub const BADLANDS_PILLAR_ROOF: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        5usize,
        -8i32,
        &[1f64],
        7795723110176986287u64,
        4566391624864518557u64,
        77578554i32,
    );
    pub const BADLANDS_SURFACE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        6usize,
        -6i32,
        &[1f64, 1f64, 1f64],
        18228034071625356340u64,
        8308134076163360455u64,
        -1976234594i32,
    );
    pub const CALCITE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        7usize,
        -9i32,
        &[1f64, 1f64, 1f64, 1f64],
        4904593190305397776u64,
        1211164448996192585u64,
        -665343656i32,
    );
    pub const CAVE_CHEESE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        8usize,
        -8i32,
        &[0.5f64, 1f64, 2f64, 1f64, 2f64, 1f64, 0f64, 2f64, 0f64],
        12779255569999112784u64,
        6029128391830109216u64,
        -1812270212i32,
    );
    pub const CAVE_ENTRANCE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        9usize,
        -7i32,
        &[0.4f64, 0.5f64, 1f64],
        17366031995758287461u64,
        13627013544070811296u64,
        -1468292069i32,
    );
    pub const CAVE_LAYER: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        10usize,
        -8i32,
        &[1f64],
        5620043451534219907u64,
        6506268541312725510u64,
        1750777356i32,
    );
    pub const CLAY_BANDS_OFFSET: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        11usize,
        -8i32,
        &[1f64],
        7256644037753960286u64,
        11158743614211970085u64,
        -1073349723i32,
    );
    pub const CONTINENTALNESS: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        12usize,
        -9i32,
        &[1f64, 1f64, 2f64, 2f64, 2f64, 1f64, 1f64, 1f64, 1f64],
        9477944837549565538u64,
        12656866088844454061u64,
        -48307223i32,
    );
    pub const CONTINENTALNESS_LARGE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        13usize,
        -11i32,
        &[1f64, 1f64, 2f64, 2f64, 2f64, 1f64, 1f64, 1f64, 1f64],
        11114692157640599772u64,
        17162581654990867885u64,
        586198885i32,
    );
    pub const EROSION: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        14usize,
        -9i32,
        &[1f64, 1f64, 0f64, 1f64, 1f64],
        14998273076172386264u64,
        5157273775208757888u64,
        1599606346i32,
    );
    pub const EROSION_LARGE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        15usize,
        -11i32,
        &[1f64, 1f64, 0f64, 1f64, 1f64],
        10130929960551098705u64,
        16922189808605746015u64,
        123653382i32,
    );
    pub const GRAVEL: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        16usize,
        -8i32,
        &[1f64, 1f64, 1f64, 1f64],
        1153479925840222391u64,
        7756889976470315235u64,
        -1138481804i32,
    );
    pub const GRAVEL_LAYER: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        17usize,
        -8i32,
        &[
            1f64,
            1f64,
            1f64,
            1f64,
            0f64,
            0f64,
            0f64,
            0f64,
            0.013333333333333334f64,
        ],
        3700753923770560088u64,
        5824949440647379577u64,
        -129796410i32,
    );
    pub const ICE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        18usize,
        -4i32,
        &[1f64, 1f64, 1f64, 1f64],
        7994092977778472105u64,
        16301997149661018038u64,
        1768640318i32,
    );
    pub const ICEBERG_PILLAR: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        19usize,
        -6i32,
        &[1f64, 1f64, 1f64, 1f64],
        15167922125944621777u64,
        9215064124946046309u64,
        1575291283i32,
    );
    pub const ICEBERG_PILLAR_ROOF: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        20usize,
        -3i32,
        &[1f64],
        6714001469876891169u64,
        17524238621251302951u64,
        -450808832i32,
    );
    pub const ICEBERG_SURFACE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        21usize,
        -6i32,
        &[1f64, 1f64, 1f64],
        13536647331807014343u64,
        8721275689436799325u64,
        305845092i32,
    );
    pub const JAGGED: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        22usize,
        -16i32,
        &[
            1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64, 1f64,
            1f64, 1f64,
        ],
        17943115692276099476u64,
        8209175272455791875u64,
        -1068129885i32,
    );
    pub const NETHER_TEMPERATURE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        23usize,
        -7i32,
        &[1f64, 1f64],
        4494007131265727292u64,
        3789417001435421350u64,
        -662671062i32,
    );
    pub const NETHER_VEGETATION: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        24usize,
        -7i32,
        &[1f64, 1f64],
        10190642735749408132u64,
        11065819044765107400u64,
        1393870488i32,
    );
    pub const NETHER_STATE_SELECTOR: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        25usize,
        -4i32,
        &[1f64],
        5940456273400029989u64,
        11258616162249557280u64,
        -1772810105i32,
    );
    pub const NETHER_WART: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        26usize,
        -3i32,
        &[1f64, 0f64, 0f64, 0.9f64],
        17703200590926175663u64,
        17214184263581656775u64,
        815165382i32,
    );
    pub const NETHERRACK: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        27usize,
        -3i32,
        &[1f64, 0f64, 0f64, 0.35f64],
        10355412640456601864u64,
        11182414268062555835u64,
        303935260i32,
    );
    pub const NOODLE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        28usize,
        -8i32,
        &[1f64],
        15149230821572338763u64,
        7399974921363027187u64,
        -940448324i32,
    );
    pub const NOODLE_RIDGE_A: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        29usize,
        -7i32,
        &[1f64],
        9662238534792077350u64,
        5361047657610944607u64,
        879940682i32,
    );
    pub const NOODLE_RIDGE_B: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        30usize,
        -7i32,
        &[1f64],
        16943433826535595665u64,
        224869257309605468u64,
        879940683i32,
    );
    pub const NOODLE_THICKNESS: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        31usize,
        -8i32,
        &[1f64],
        3433040058802586130u64,
        6882284535972731025u64,
        -1514283855i32,
    );
    pub const OFFSET: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        32usize,
        -3i32,
        &[1f64, 1f64, 1f64, 0f64],
        577895406318539652u64,
        4557074653038767061u64,
        -920384768i32,
    );
    pub const ORE_GAP: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        33usize,
        -5i32,
        &[1f64],
        11262595240165106875u64,
        13644046979728391006u64,
        1874875180i32,
    );
    pub const ORE_VEIN_A: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        34usize,
        -7i32,
        &[1f64],
        5537411705652647497u64,
        14832111794027820525u64,
        -1210165536i32,
    );
    pub const ORE_VEIN_B: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        35usize,
        -7i32,
        &[1f64],
        7720896042651600585u64,
        12540131182595714753u64,
        -1210165535i32,
    );
    pub const ORE_VEININESS: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        36usize,
        -8i32,
        &[1f64],
        7748099570268139889u64,
        15600382243457734180u64,
        -76277118i32,
    );
    pub const PACKED_ICE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        37usize,
        -7i32,
        &[1f64, 1f64, 1f64, 1f64],
        6678935034624176163u64,
        7587755929013049282u64,
        1636810289i32,
    );
    pub const PATCH: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        38usize,
        -5i32,
        &[1f64, 0f64, 0f64, 0f64, 0f64, 0.013333333333333334f64],
        17102750654369557799u64,
        2432978389120904123u64,
        -1137280965i32,
    );
    pub const PILLAR: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        39usize,
        -7i32,
        &[1f64, 1f64],
        15338975643228066631u64,
        14751109933046868508u64,
        -888813161i32,
    );
    pub const PILLAR_RARENESS: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        40usize,
        -8i32,
        &[1f64],
        10222445372526765264u64,
        325922074234395002u64,
        -1494157407i32,
    );
    pub const PILLAR_THICKNESS: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        41usize,
        -8i32,
        &[1f64],
        1884979804952342669u64,
        14176101322839234188u64,
        1463216844i32,
    );
    pub const POWDER_SNOW: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        42usize,
        -6i32,
        &[1f64, 1f64, 1f64, 1f64],
        8439957600881366575u64,
        7128508063779685469u64,
        42285308i32,
    );
    pub const RIDGE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        43usize,
        -7i32,
        &[1f64, 2f64, 1f64, 0f64, 0f64, 0f64],
        17278323085305457460u64,
        2012804684704589034u64,
        -1135210850i32,
    );
    pub const SMALL_PATCH: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        44usize,
        -3i32,
        &[3f64],
        6193992084354502257u64,
        13263080618768302221u64,
        -1399894845i32,
    );
    pub const SOUL_SAND_LAYER: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        45usize,
        -8i32,
        &[
            1f64,
            1f64,
            1f64,
            1f64,
            0f64,
            0f64,
            0f64,
            0f64,
            0.013333333333333334f64,
        ],
        12961541884992915651u64,
        3334122176816136683u64,
        880346069i32,
    );
    pub const SPAGHETTI_2D: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        46usize,
        -7i32,
        &[1f64],
        3779800575929599095u64,
        3026987529072654797u64,
        1684862133i32,
    );
    pub const SPAGHETTI_2D_ELEVATION: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            47usize,
            -8i32,
            &[1f64],
            3016672669024775629u64,
            6607299245856183467u64,
            -1266909357i32,
        );
    pub const SPAGHETTI_2D_MODULATOR: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            48usize,
            -11i32,
            &[1f64],
            10799755704108864802u64,
            158433782627262445u64,
            1480258277i32,
        );
    pub const SPAGHETTI_2D_THICKNESS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            49usize,
            -11i32,
            &[1f64],
            4027848931106223304u64,
            16564638782843236028u64,
            2024884330i32,
        );
    pub const SPAGHETTI_3D_1: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        50usize,
        -7i32,
        &[1f64],
        11890980020316756032u64,
        9461961156268492727u64,
        -50127994i32,
    );
    pub const SPAGHETTI_3D_2: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        51usize,
        -7i32,
        &[1f64],
        13377439611599507183u64,
        15428434919931579075u64,
        -50127993i32,
    );
    pub const SPAGHETTI_3D_RARITY: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        52usize,
        -11i32,
        &[1f64],
        17169833707525350457u64,
        13710596865147759916u64,
        416709494i32,
    );
    pub const SPAGHETTI_3D_THICKNESS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            53usize,
            -8i32,
            &[1f64],
            9907390455466502951u64,
            17587734509872338347u64,
            -2141000247i32,
        );
    pub const SPAGHETTI_ROUGHNESS: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        54usize,
        -5i32,
        &[1f64],
        8857832787093054865u64,
        15318329311263287229u64,
        -2051062035i32,
    );
    pub const SPAGHETTI_ROUGHNESS_MODULATOR: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            55usize,
            -8i32,
            &[1f64],
            16254484819590729386u64,
            14613561992896323587u64,
            1314250525i32,
        );
    pub const SULFUR_CAVE_GRADIENT: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        56usize,
        -5i32,
        &[1f64, 0f64, 1f64],
        18337577454901213776u64,
        11718438542783181498u64,
        13900937i32,
    );
    pub const SURFACE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        57usize,
        -6i32,
        &[1f64, 1f64, 1f64],
        5417997184927261100u64,
        17624099743590321640u64,
        1228018656i32,
    );
    pub const SURFACE_SECONDARY: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        58usize,
        -6i32,
        &[1f64, 1f64, 0f64, 1f64],
        2051559389371867033u64,
        2317317634050931280u64,
        -1432868907i32,
    );
    pub const SURFACE_SWAMP: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        59usize,
        -2i32,
        &[1f64],
        14388971182144335831u64,
        1415522856927288170u64,
        607399873i32,
    );
    pub const TEMPERATURE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        60usize,
        -10i32,
        &[1.5f64, 0f64, 1f64, 0f64, 0f64, 0f64],
        6664882324328353151u64,
        17859146487254174088u64,
        -549971161i32,
    );
    pub const TEMPERATURE_LARGE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        61usize,
        -12i32,
        &[1.5f64, 0f64, 1f64, 0f64, 0f64, 0f64],
        10685635038780148187u64,
        5761303799458311062u64,
        -1798897629i32,
    );
    pub const VEGETATION: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        62usize,
        -8i32,
        &[1f64, 1f64, 0f64, 0f64, 0f64, 0f64],
        9348150263868561038u64,
        17422373889327170509u64,
        -403609349i32,
    );
    pub const VEGETATION_LARGE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        63usize,
        -10i32,
        &[1f64, 1f64, 0f64, 0f64, 0f64, 0f64],
        8194488175179944705u64,
        13502879989887892011u64,
        2101059319i32,
    );
    pub const TECTONIC_MINECRAFT_CONTINENTALNESS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            64usize,
            -10i32,
            &[1.75f64, 1f64, 2f64, 3f64, 2f64, 2f64, 1f64],
            9477944837549565538u64,
            12656866088844454061u64,
            -48307223i32,
        );
    pub const TECTONIC_MINECRAFT_EROSION: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            65usize,
            -10i32,
            &[
                2f64, 1.75f64, 1.5f64, 1.5f64, 1.3f64, 1f64, 1f64, 1f64, 1f64,
            ],
            14998273076172386264u64,
            5157273775208757888u64,
            1599606346i32,
        );
    pub const TECTONIC_MINECRAFT_RIDGE: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            66usize,
            -8i32,
            &[1f64, 2f64, 1f64],
            17278323085305457460u64,
            2012804684704589034u64,
            -1135210850i32,
        );
    pub const TECTONIC_BLEND_ALPHA: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        67usize,
        -6i32,
        &[1f64, 2f64, 1.4f64, 0f64],
        16875714502818456517u64,
        15726598368792399580u64,
        909687761i32,
    );
    pub const TECTONIC_ISLAND_CONTINENTS_A: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            68usize,
            -8i32,
            &[2f64, 1f64, 2f64, 3f64, 2f64, 2f64, 1f64, 1f64, 1f64],
            10647050842458969497u64,
            3240312982260799257u64,
            -2031150596i32,
        );
    pub const TECTONIC_ISLAND_CONTINENTS_B: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            69usize,
            -8i32,
            &[2f64, 1f64, 2f64, 3f64, 2f64, 2f64, 1f64, 1f64, 1f64],
            8701989917839840181u64,
            7097943708307579475u64,
            -2031150595i32,
        );
    pub const TECTONIC_ISLAND_EROSION: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            70usize,
            -9i32,
            &[1f64, 1f64, 0f64, 1f64, 1f64],
            18417748298730390594u64,
            10990014696883992732u64,
            -456074852i32,
        );
    pub const TECTONIC_ISLAND_RIDGE: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        71usize,
        -7i32,
        &[1f64, 2f64, 1f64, 0f64, 0f64, 0f64],
        1127672171552852896u64,
        8821472813519381766u64,
        -1043495312i32,
    );
    pub const TECTONIC_LAVA_TUNNEL_OFFSET: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            72usize,
            -8i32,
            &[1f64, 1f64, 1f64],
            16773474482419109378u64,
            17351217729702104345u64,
            -63695366i32,
        );
    pub const TECTONIC_LAVA_TUNNEL_RIDGES: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            73usize,
            -9i32,
            &[1f64, 1f64],
            569630715691802561u64,
            15734793648781259903u64,
            24891535i32,
        );
    pub const TECTONIC_LAVA_TUNNEL_SHIFT_X: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            74usize,
            -4i32,
            &[1f64, 1f64],
            13482863741671188114u64,
            2418489388477916532u64,
            1635113844i32,
        );
    pub const TECTONIC_LAVA_TUNNEL_SHIFT_Z: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            75usize,
            -4i32,
            &[1f64, 1f64],
            6357418682606241458u64,
            7008749026738423993u64,
            1635113846i32,
        );
    pub const TECTONIC_MOUNTAIN_RIDGES_BASE: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            76usize,
            -8i32,
            &[1f64, 0.2f64],
            9051266731764913935u64,
            3420832919481761129u64,
            164856805i32,
        );
    pub const TECTONIC_MOUNTAIN_RIDGES_DETAILED: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            77usize,
            -7i32,
            &[0.2f64, 1f64],
            10960840820390467373u64,
            3928881042736095198u64,
            -805427260i32,
        );
    pub const TECTONIC_MOUNTAIN_RIDGES_WEATHERING: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            78usize,
            -4i32,
            &[1f64, 0f64],
            5102598446894413017u64,
            11763237482942437669u64,
            534071682i32,
        );
    pub const TECTONIC_OCEAN1: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        79usize,
        -6i32,
        &[1f64, 1f64, 1f64],
        12805311604682747330u64,
        13664628238637414224u64,
        -819267982i32,
    );
    pub const TECTONIC_OCEAN2: DoublePerlinNoiseParameters = DoublePerlinNoiseParameters::new(
        80usize,
        -6i32,
        &[1f64, 1f64, 0f64, 1f64],
        12947715082396847292u64,
        11693355585513082310u64,
        -819267981i32,
    );
    pub const TECTONIC_REGION_CLUB_BADLANDS_RIDGE: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            81usize,
            -8i32,
            &[1f64, 2f64, 1f64],
            10999848211736040318u64,
            16128559198199479561u64,
            -1372853428i32,
        );
    pub const TECTONIC_REGION_DIAMOND_DUNE_BASE: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            82usize,
            -7i32,
            &[0.5f64],
            3608065823741903632u64,
            18280651203642160241u64,
            784562961i32,
        );
    pub const TECTONIC_REGION_DIAMOND_DUNE_OFFSET: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            83usize,
            -11i32,
            &[1f64],
            5932308230402838144u64,
            1691819529600393078u64,
            -1572812589i32,
        );
    pub const TECTONIC_REGION_DIAMOND_WETLAND: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            84usize,
            -6i32,
            &[0.6f64, 1.7f64, 1.2f64, 1f64],
            13049922888171964466u64,
            7198008833885573726u64,
            -469356294i32,
        );
    pub const TECTONIC_REGION_HEART_JUNGLE_PILLAR: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            85usize,
            -8i32,
            &[1f64, 1f64],
            17645057206346344836u64,
            13870540075759317292u64,
            1511628103i32,
        );
    pub const TECTONIC_REGION_HEART_ROLLING_HILLS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            86usize,
            -6i32,
            &[1f64, 1.6f64, 1.2f64, 1f64, 2f64],
            4230988523959921732u64,
            2563611390914725240u64,
            -1343550413i32,
        );
    pub const TECTONIC_REGION_HEIGHT_MULTIPLIER: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            87usize,
            -8i32,
            &[1f64, 2f64, 1f64],
            3583298865225103449u64,
            12840743402123421897u64,
            -813664451i32,
        );
    pub const TECTONIC_REGION_SELECTOR: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            88usize,
            -11i32,
            &[1f64, 2.1f64, 1.5f64, 1.7f64, 1.4f64, 2f64, 2f64],
            7124853273490205044u64,
            15928671174180035408u64,
            827994107i32,
        );
    pub const TECTONIC_REGION_SPADE_LOWER_TIER: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            89usize,
            -8i32,
            &[1.4f64, 2f64, 1f64],
            5836958162955940360u64,
            15256464587108579758u64,
            -1530454106i32,
        );
    pub const TECTONIC_REGION_SPADE_UPPER_TIER: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            90usize,
            -8i32,
            &[1.4f64, 2f64, 1f64],
            77643557957998583u64,
            14298053359204823242u64,
            -126333275i32,
        );
    pub const TECTONIC_RIVER_LANTERNS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            91usize,
            -8i32,
            &[2f64],
            2960148941856010175u64,
            6823751584106034930u64,
            -145939201i32,
        );
    pub const TECTONIC_UNDERGROUND_RIVER_DENSITY_ADDITIVE: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            92usize,
            -5i32,
            &[1f64, 1.5f64, 1f64, 1f64],
            1657703539358650165u64,
            17351289495547175663u64,
            -249859131i32,
        );
    pub const TECTONIC_UNDERGROUND_RIVER_HEIGHT: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            93usize,
            -8i32,
            &[1f64, 1f64, 1f64, 1f64],
            9826049558285509015u64,
            3180208771315970551u64,
            1750237737i32,
        );
    pub const TECTONIC_UNDERGROUND_RIVER_ROOF_SHARPNESS: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            94usize,
            -8i32,
            &[1f64, 2f64, 1.5f64, 1f64, 1f64],
            13082456454081674996u64,
            9806616050667263435u64,
            259466904i32,
        );
    pub const TECTONIC_UNDERGROUND_RIVER_Y_OFFSET: DoublePerlinNoiseParameters =
        DoublePerlinNoiseParameters::new(
            95usize,
            -8i32,
            &[1f64, 1f64, 1f64, 1f64],
            9431100073928013990u64,
            16517241230292982943u64,
            1349996443i32,
        );
}
