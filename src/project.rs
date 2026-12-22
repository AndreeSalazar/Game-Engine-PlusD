use std::{
    error::Error,
    fs::{self, File},
    io::{ErrorKind, Read},
    path::{Component, Path, PathBuf},
};

use plusd_game::{DayConfig, TrialLayout};
use plusd_render::{Atmosphere, TerrainSurface, WaterBody};
use plusd_vegetation::Patch;
use serde::Deserialize;

const MAX_JSON_BYTES: u64 = 64 * 1024;
const DEFAULT_MOUSE_SENSITIVITY: f32 = 0.0025;
const DEFAULT_AUDIO_GAIN: f32 = 0.65;
const DEFAULT_TERRAIN_LOD_PIXELS: f32 = 1.5;
/// Morning sun used by the valley before a scene overrides it.
const DEFAULT_SUN: [f32; 3] = [-0.70, 0.55, -0.40];
/// View distances covered by the three directional shadow cascades.
const DEFAULT_SHADOW_SPLITS: [f32; 3] = [12.0, 32.0, 80.0];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    format_version: u32,
    name: String,
    start_scene: PathBuf,
    window_size: [u32; 2],
    mouse_sensitivity: Option<f32>,
    audio_gain: Option<f32>,
    terrain_lod_pixels: Option<f32>,
    shadow_resolution: Option<u32>,
    shadow_splits: Option<[f32; 3]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scene {
    atlas_origin_m: Option<[i64; 2]>,
    atlas_portal: Option<AtlasPortal>,
    service_link: Option<crate::scene_service::ServiceLinkData>,
    level_name: Option<String>,
    seed: u32,
    spawn: [f32; 2],
    #[serde(default)]
    mode: SceneMode,
    terrain: Option<bool>,
    grading: Option<Grading>,
    atmosphere: Option<SceneAtmosphere>,
    sun: Option<[f32; 3]>,
    terrain_surface: Option<SceneTerrainSurface>,
    snow_textures: Option<[PathBuf; 5]>,
    #[serde(default)]
    snow_trail: Vec<[f32; 4]>,
    food: Option<[f32; 2]>,
    pup: Option<[f32; 2]>,
    prop: Option<[f32; 2]>,
    pup_model: Option<PathBuf>,
    prop_model: Option<PathBuf>,
    food_model: Option<PathBuf>,
    feed_sound: Option<PathBuf>,
    step_sounds: Option<Vec<PathBuf>>,
    day: Option<SceneDay>,
    tree: Option<SceneTree>,
    water: Option<SceneWater>,
    vegetation: Option<SceneVegetation>,
    #[serde(default)]
    decorations: Vec<Decoration>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AtlasPortal {
    pub model: PathBuf,
    pub ends: [[f32; 2]; 2],
    #[serde(default = "portal_preload_radius")]
    pub preload_radius_m: f32,
}

fn portal_preload_radius() -> f32 {
    24.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneAtmosphere {
    color: [f32; 3],
    distance: [f32; 2],
    opacity: f32,
    base_height: f32,
    height_falloff: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneTerrainSurface {
    Temperate,
    Snow,
}

#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum SceneMode {
    #[default]
    FamilyTime,
    Explore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decoration {
    pub model: PathBuf,
    pub position: [f32; 2],
    pub clearance: Option<[f32; 2]>,
    #[serde(default)]
    pub lamps: Vec<crate::local_lighting::Lamp>,
    #[serde(default)]
    pub contacts: Vec<crate::local_lighting::Footprint>,
    #[serde(default)]
    pub light_blockers: Vec<crate::local_lighting::Blocker>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grading {
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub feather: u32,
    #[serde(default)]
    pub paths: Vec<PathRect>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathRect {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

impl PathRect {
    pub fn contains(self, x: f32, z: f32) -> bool {
        [x, z]
            .into_iter()
            .enumerate()
            .all(|(i, v)| (self.min[i] as f32..=self.max[i] as f32).contains(&v))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneVegetation {
    trees: Option<ScenePatch>,
    grass: Option<ScenePatch>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenePatch {
    min: [f32; 2],
    max: [f32; 2],
    grid: [u16; 2],
    scale: [f32; 2],
}

impl ScenePatch {
    fn resolve(self) -> Result<Patch, &'static str> {
        let patch = Patch {
            min: self.min,
            max: self.max,
            grid: self.grid,
            scale: self.scale,
        };
        let half = plusd_terrain::WORLD_SIZE as f32 * 0.5;
        if !patch.is_valid()
            || patch.scale[1] > 3.0
            || !patch
                .min
                .into_iter()
                .chain(patch.max)
                .all(|v| (-half..=half).contains(&v))
        {
            return Err("invalid vegetation patch bounds, grid or scale");
        }
        Ok(patch)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneWater {
    min: [f32; 2],
    max: [f32; 2],
    level: f32,
    #[serde(default)]
    planar_reflections: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTree {
    position: [f32; 2],
    lod_pixels: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneDay {
    bed: [f32; 2],
    duration_seconds: f32,
    bed_surface_height: f32,
    bed_model: Option<PathBuf>,
    bed_wood_required: Option<u8>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalModels {
    pup_model: Option<PathBuf>,
    prop_model: Option<PathBuf>,
    food_model: Option<PathBuf>,
    hud_atlas: Option<PathBuf>,
    bed_model: Option<PathBuf>,
    tree_models: Option<[PathBuf; 2]>,
    #[serde(default)]
    decorations: Vec<Decoration>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalAudio {
    feed_sound: Option<PathBuf>,
    step_sounds: Option<Vec<PathBuf>>,
}

pub struct ProjectDay {
    pub config: DayConfig,
    pub bed_surface_height: f32,
    pub bed_model: Option<PathBuf>,
    pub bed_wood_required: Option<u8>,
}

pub struct ProjectTree {
    pub position: [f32; 2],
    pub lod_pixels: f32,
    pub near: PathBuf,
    pub far: PathBuf,
}

pub struct Project {
    pub atlas_origin_m: Option<[i64; 2]>,
    pub atlas_portal: Option<AtlasPortal>,
    pub name: String,
    pub level_name: Option<String>,
    pub window_size: [u32; 2],
    pub mouse_sensitivity: f32,
    pub audio_gain: f32,
    pub terrain_lod_pixels: f32,
    pub shadow_resolution: Option<u32>,
    pub shadow_splits: [f32; 3],
    pub seed: u32,
    pub spawn: [f32; 2],
    pub terrain: bool,
    pub grading: Option<Grading>,
    pub atmosphere: Option<Atmosphere>,
    pub sun: [f32; 3],
    pub terrain_surface: TerrainSurface,
    pub snow_textures: Option<[PathBuf; 5]>,
    pub snow_trail: Vec<[f32; 4]>,
    pub trial: Option<(TrialLayout, [f32; 2])>,
    pub pup_model: Option<PathBuf>,
    pub prop_model: Option<PathBuf>,
    pub food_model: Option<PathBuf>,
    pub hud_atlas: Option<PathBuf>,
    pub feed_sound: Option<PathBuf>,
    pub step_sounds: Option<Vec<PathBuf>>,
    pub day: Option<ProjectDay>,
    pub tree: Option<ProjectTree>,
    pub water: Option<WaterBody>,
    pub trees: Option<Patch>,
    pub grass: Option<Patch>,
    pub decorations: Vec<Decoration>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            atlas_origin_m: None,
            atlas_portal: None,
            name: "Game PlusD".into(),
            level_name: None,
            window_size: [1280, 720],
            mouse_sensitivity: DEFAULT_MOUSE_SENSITIVITY,
            audio_gain: DEFAULT_AUDIO_GAIN,
            terrain_lod_pixels: DEFAULT_TERRAIN_LOD_PIXELS,
            shadow_resolution: None,
            shadow_splits: DEFAULT_SHADOW_SPLITS,
            seed: 8941,
            spawn: [0.0, 9.0],
            terrain: true,
            grading: None,
            atmosphere: None,
            sun: DEFAULT_SUN,
            terrain_surface: TerrainSurface::default(),
            snow_textures: None,
            snow_trail: Vec::new(),
            trial: Some((
                TrialLayout {
                    spawn: [0.0, 9.0],
                    food: [0.0, 3.0],
                    pup: [0.0, -5.0],
                },
                [-1.05, 4.9],
            )),
            pup_model: None,
            prop_model: None,
            food_model: None,
            hud_atlas: None,
            feed_sound: None,
            step_sounds: None,
            day: None,
            tree: None,
            water: None,
            trees: None,
            grass: None,
            decorations: Vec::new(),
        }
    }
}

impl Project {
    pub fn load(directory: &Path) -> Result<Self, Box<dyn Error>> {
        let root = fs::canonicalize(directory)
            .map_err(|error| format!("{}: {error}", directory.display()))?;
        let settings_path = root.join("ProjectSettings/Project.json");
        let settings: Settings = read_json(&settings_path)?;
        let mouse_sensitivity = settings
            .mouse_sensitivity
            .unwrap_or(DEFAULT_MOUSE_SENSITIVITY);
        let audio_gain = settings.audio_gain.unwrap_or(DEFAULT_AUDIO_GAIN);
        let terrain_lod_pixels = settings
            .terrain_lod_pixels
            .unwrap_or(DEFAULT_TERRAIN_LOD_PIXELS);
        let shadow_resolution = settings
            .shadow_resolution
            .filter(|&resolution| resolution > 0);
        if shadow_resolution
            .is_some_and(|resolution| !matches!(resolution, 512 | 1024 | 2048 | 4096))
        {
            return Err(format!("{}: invalid shadow_resolution", settings_path.display()).into());
        }
        let shadow_splits = settings.shadow_splits.unwrap_or(DEFAULT_SHADOW_SPLITS);
        if !shadow_splits
            .iter()
            .all(|split| split.is_finite() && (4.0..=200.0).contains(split))
            || !(shadow_splits[0] < shadow_splits[1] && shadow_splits[1] < shadow_splits[2])
        {
            return Err(format!(
                "{}: shadow_splits must be three increasing distances in 4..200 m",
                settings_path.display()
            )
            .into());
        }
        if settings.format_version != 1
            || settings.name.trim().is_empty()
            || settings.window_size.contains(&0)
        {
            return Err(format!(
                "{}: expected format_version 1, a name and a nonzero window size",
                settings_path.display()
            )
            .into());
        }
        if !mouse_sensitivity.is_finite() || mouse_sensitivity <= 0.0 {
            return Err(format!(
                "{}: mouse_sensitivity must be finite and positive",
                settings_path.display()
            )
            .into());
        }
        if !(0.0..=1.0).contains(&audio_gain) {
            return Err(format!(
                "{}: audio_gain must be between 0 and 1",
                settings_path.display()
            )
            .into());
        }
        if !valid_terrain_lod(terrain_lod_pixels) {
            return Err(format!(
                "{}: terrain_lod_pixels must be finite and nonnegative",
                settings_path.display()
            )
            .into());
        }
        let scene_path = asset_path(&root, &settings.start_scene)?;
        let scene: Scene = read_json(&scene_path)?;
        if let Some(link) = &scene.service_link {
            link.validate()?;
            // The WGPU benchmark reads this metadata, but the interactive service
            // is implemented only by the native Nieves app.
            eprintln!("PlusD WGPU: service_link valid; interaction requires Vulkan native Nieves");
        }
        if scene.level_name.as_ref().is_some_and(|name| {
            name.trim().is_empty() || name.len() > 96 || name.chars().any(char::is_control)
        }) {
            return Err("level name must contain 1 to 96 bytes of text".into());
        }
        let (trees, grass) = match scene.vegetation {
            Some(vegetation) => (
                vegetation.trees.map(ScenePatch::resolve).transpose()?,
                vegetation.grass.map(ScenePatch::resolve).transpose()?,
            ),
            None => (None, None),
        };
        let water = scene.water.map(|water| WaterBody {
            min: water.min,
            max: water.max,
            level: water.level,
            planar_reflections: water.planar_reflections,
        });
        let half = if scene.atlas_origin_m.is_some() {
            crate::paged_terrain::HALF_EXTENT as f32
        } else {
            plusd_terrain::WORLD_SIZE as f32 / 2.0
        };
        if water.is_some_and(|body| {
            !body.is_valid()
                || !body
                    .min
                    .into_iter()
                    .chain(body.max)
                    .all(|v| (-half..=half).contains(&v))
        }) {
            return Err(format!("{}: invalid water bounds or level", scene_path.display()).into());
        }
        let local: LocalModels =
            read_optional_json(&root.join("ProjectSettings/LocalModels.json"))?;
        let audio: LocalAudio = read_optional_json(&root.join("ProjectSettings/LocalAudio.json"))?;
        let terrain = scene.terrain.unwrap_or(scene.mode == SceneMode::FamilyTime);
        if let Some(origin) = scene.atlas_origin_m {
            let extent = crate::paged_terrain::HALF_EXTENT;
            if !terrain
                || scene.mode != SceneMode::Explore
                || trees.is_some()
                || grass.is_some()
                || scene.tree.is_some()
                || (scene.grading.is_some() && origin != [0, 0])
                || scene
                    .grading
                    .as_ref()
                    .is_some_and(|grading| !grading.paths.is_empty())
                || (scene.grading.is_none()
                    && (!scene.decorations.is_empty() || !local.decorations.is_empty()))
                || !origin.into_iter().zip(scene.spawn).all(|(origin, spawn)| {
                    (-extent as f64..=extent as f64).contains(&(origin as f64 + f64::from(spawn)))
                })
            {
                return Err(
                    "atlas requires explore terrain with an in-bounds spawn and procedural content"
                        .into(),
                );
            }
        }
        let atlas_portal = scene
            .atlas_portal
            .map(|mut portal| -> Result<_, Box<dyn Error>> {
                if scene.atlas_origin_m.is_none()
                    || !(6.0..=128.0).contains(&portal.preload_radius_m)
                    || !portal
                        .ends
                        .iter()
                        .flatten()
                        .all(|&v| (-100_000.0..=100_000.0).contains(&v))
                    || (portal.ends[0][0] - portal.ends[1][0])
                        .hypot(portal.ends[0][1] - portal.ends[1][1])
                        < 10.0
                {
                    return Err("invalid atlas portal endpoints".into());
                }
                portal.model = asset_path(&root, &portal.model)?;
                Ok(portal)
            })
            .transpose()?;
        let terrain_surface = match scene.terrain_surface {
            Some(_) if !terrain => return Err("terrain_surface requires a landscape".into()),
            Some(SceneTerrainSurface::Snow) => TerrainSurface::Snow,
            Some(SceneTerrainSurface::Temperate) | None => TerrainSurface::Temperate,
        };
        let snow_textures = if let Some([snow, normal, surface, rock, rock_normal]) =
            scene.snow_textures
        {
            if !matches!(terrain_surface, TerrainSurface::Snow) || scene.mode != SceneMode::Explore
            {
                return Err("snow_textures requires snow terrain in explore mode".into());
            }
            Some([
                asset_path(&root, &snow)?,
                asset_path(&root, &normal)?,
                asset_path(&root, &surface)?,
                asset_path(&root, &rock)?,
                asset_path(&root, &rock_normal)?,
            ])
        } else {
            None
        };
        let atmosphere = scene
            .atmosphere
            .map(|profile| {
                if !terrain {
                    return Err("atmosphere requires a landscape");
                }
                Atmosphere::new(
                    profile.color,
                    profile.distance,
                    profile.opacity,
                    profile.base_height,
                    profile.height_falloff,
                )
            })
            .transpose()
            .map_err(|error| format!("{}: {error}", scene_path.display()))?;
        let sun = scene.sun.unwrap_or(DEFAULT_SUN);
        let sun_length_squared: f32 = sun.iter().map(|value| value * value).sum();
        if !sun.iter().all(|value| value.is_finite()) || !(0.01..=4.0).contains(&sun_length_squared)
        {
            return Err(format!(
                "{}: sun must be a finite non-zero direction",
                scene_path.display()
            )
            .into());
        }
        if !scene.snow_trail.is_empty() && snow_textures.is_none() {
            return Err("snow_trail requires snow_textures".into());
        }
        if scene.grading.is_some() && (!terrain || scene.mode != SceneMode::Explore) {
            return Err("grading requires explore with terrain enabled".into());
        }
        let trial = match scene.mode {
            SceneMode::FamilyTime => {
                let (Some(food), Some(pup), Some(prop)) = (scene.food, scene.pup, scene.prop)
                else {
                    return Err("family_time requires food, pup and prop positions".into());
                };
                if !terrain {
                    return Err("family_time requires terrain".into());
                }
                Some((
                    TrialLayout {
                        spawn: scene.spawn,
                        food,
                        pup,
                    },
                    prop,
                ))
            }
            SceneMode::Explore => {
                if scene.food.is_some()
                    || scene.pup.is_some()
                    || scene.prop.is_some()
                    || scene.day.is_some()
                    || scene.food_model.is_some()
                    || local.food_model.is_some()
                    || scene.pup_model.is_some()
                    || local.pup_model.is_some()
                    || scene.prop_model.is_some()
                    || local.prop_model.is_some()
                    || local.bed_model.is_some()
                    || local.hud_atlas.is_some()
                    || scene.feed_sound.is_some()
                    || audio.feed_sound.is_some()
                    || scene.step_sounds.is_some()
                    || audio.step_sounds.is_some()
                {
                    return Err(
                        "explore does not accept Family Time actors, HUD, audio or day rules"
                            .into(),
                    );
                }
                None
            }
        };
        let mut decorations = scene.decorations;
        decorations.extend(local.decorations);
        if !terrain
            && (water.is_some()
                || grass.is_some()
                || trees.is_some()
                || scene.tree.is_some()
                || !decorations.is_empty())
        {
            return Err("terrain-free scenes currently support an empty viewport only".into());
        }
        if decorations.len() > 32 {
            return Err("a scene supports at most 32 decorations".into());
        }
        for decoration in &mut decorations {
            if !decoration.position.iter().all(|value| value.is_finite()) {
                return Err("decoration position must be finite".into());
            }
            if decoration
                .clearance
                .is_some_and(|size| size.into_iter().any(|v| !(0.0..=64.0).contains(&v)))
            {
                return Err("decoration clearance must be between 0 and 64 meters".into());
            }
            decoration.model = asset_path(&root, &decoration.model)?;
        }
        let day = scene
            .day
            .map(|day| -> Result<_, Box<dyn Error>> {
                if !day.duration_seconds.is_finite()
                    || day.duration_seconds <= 0.0
                    || !day.bed_surface_height.is_finite()
                    || day.bed_surface_height < 0.0
                {
                    return Err(format!(
                        "{}: expected a positive day duration and nonnegative bed surface height",
                        scene_path.display()
                    )
                    .into());
                }
                if day
                    .bed_wood_required
                    .is_some_and(|wood| !(1..=16).contains(&wood))
                {
                    return Err(format!(
                        "{}: bed_wood_required must be between 1 and 16",
                        scene_path.display()
                    )
                    .into());
                }
                Ok(ProjectDay {
                    config: DayConfig {
                        bed: day.bed,
                        duration_seconds: day.duration_seconds,
                    },
                    bed_surface_height: day.bed_surface_height,
                    bed_wood_required: day.bed_wood_required,
                    bed_model: day
                        .bed_model
                        .or(local.bed_model)
                        .map(|path| asset_path(&root, &path))
                        .transpose()?,
                })
            })
            .transpose()?;
        let tree = scene
            .tree
            .map(|tree| -> Result<_, Box<dyn Error>> {
                if !valid_terrain_lod(tree.lod_pixels) {
                    return Err("tree lod_pixels must be finite and nonnegative".into());
                }
                local
                    .tree_models
                    .map(|[near, far]| -> Result<_, Box<dyn Error>> {
                        Ok(ProjectTree {
                            position: tree.position,
                            lod_pixels: tree.lod_pixels,
                            near: asset_path(&root, &near)?,
                            far: asset_path(&root, &far)?,
                        })
                    })
                    .transpose()
            })
            .transpose()?
            .flatten();
        Ok(Self {
            atlas_origin_m: scene.atlas_origin_m,
            atlas_portal,
            name: settings.name,
            level_name: scene.level_name,
            window_size: settings.window_size,
            mouse_sensitivity,
            audio_gain,
            terrain_lod_pixels,
            shadow_resolution,
            shadow_splits,
            seed: scene.seed,
            spawn: scene.spawn,
            terrain,
            grading: scene.grading,
            atmosphere,
            sun,
            terrain_surface,
            snow_textures,
            snow_trail: scene.snow_trail,
            trial,
            pup_model: scene
                .pup_model
                .or(local.pup_model)
                .map(|path| asset_path(&root, &path))
                .transpose()?,
            prop_model: scene
                .prop_model
                .or(local.prop_model)
                .map(|path| asset_path(&root, &path))
                .transpose()?,
            food_model: scene
                .food_model
                .or(local.food_model)
                .map(|path| asset_path(&root, &path))
                .transpose()?,
            hud_atlas: local
                .hud_atlas
                .map(|path| asset_path(&root, &path))
                .transpose()?,
            feed_sound: scene
                .feed_sound
                .or(audio.feed_sound)
                .map(|path| asset_path(&root, &path))
                .transpose()?,
            step_sounds: scene
                .step_sounds
                .or(audio.step_sounds)
                .map(|paths| paths.iter().map(|path| asset_path(&root, path)).collect())
                .transpose()?,
            day,
            tree,
            water,
            trees,
            grass,
            decorations,
        })
    }
}

pub fn valid_terrain_lod(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Box<dyn Error>> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse_json(file, path)
}

fn read_optional_json<T: serde::de::DeserializeOwned + Default>(
    path: &Path,
) -> Result<T, Box<dyn Error>> {
    match File::open(path) {
        Ok(file) => parse_json(file, path),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(format!("{}: {error}", path.display()).into()),
    }
}

fn parse_json<T: serde::de::DeserializeOwned>(
    file: File,
    path: &Path,
) -> Result<T, Box<dyn Error>> {
    let mut bytes = Vec::new();
    file.take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.len() as u64 > MAX_JSON_BYTES {
        return Err(format!("{}: JSON exceeds 64 KiB", path.display()).into());
    }
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn asset_path(root: &Path, relative: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if !relative.starts_with("Assets")
        || relative == Path::new("Assets")
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!(
            "{}: expected a project-relative path inside Assets",
            relative.display()
        )
        .into());
    }
    let path = root.join(relative);
    let resolved =
        fs::canonicalize(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !resolved.starts_with(root.join("Assets")) || !resolved.is_file() {
        return Err(format!("{}: expected a file inside project Assets", path.display()).into());
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestProject(PathBuf);

    impl Drop for TestProject {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn loads_a_project_with_spaces_and_keeps_asset_paths_inside_it() {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // This is an isolated Cargo test fixture, not a user project.
        // Use the build directory rather than a possibly policy-blocked TEMP.
        let executable = std::env::current_exe().expect("locate Cargo test binary");
        let directory = executable
            .parent()
            .expect("Cargo test binary has a parent")
            .join(format!("PlusD test {} {timestamp}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        let test = TestProject(directory);
        let root = test.0.canonicalize().unwrap();
        fs::create_dir(root.join("ProjectSettings")).unwrap();
        fs::create_dir_all(root.join("Assets/Scenes")).unwrap();
        fs::write(
            root.join("ProjectSettings/Project.json"),
            br#"{
            "format_version": 1, "name": "Test Valley", "window_size": [960, 540], "mouse_sensitivity": 0.004,
            "audio_gain": 0.4, "terrain_lod_pixels": 0.75, "shadow_splits": [10, 30, 70],
            "start_scene": "Assets/Scenes/Play test.json"
        }"#,
        )
        .unwrap();
        fs::write(
            root.join("Assets/Scenes/Play test.json"),
            br#"{
            "seed": 4321, "spawn": [1, 9], "food": [1, 3], "pup": [1, -5],
            "prop": [-1, 4], "prop_model": "Assets/Test log.glb",
            "sun": [-0.2, 0.9, 0.3],
            "tree": { "position": [-2, -7], "lod_pixels": 90 },
            "water": { "min": [-40, -60], "max": [12, -10], "level": 8.45 },
            "day": { "bed": [1, -6], "duration_seconds": 25, "bed_surface_height": 0.24 }
        }"#,
        )
        .unwrap();
        let model = root.join("Assets/Test log.glb");
        fs::write(&model, []).unwrap();
        let bed = root.join("Assets/Test bed.glb");
        fs::write(&bed, []).unwrap();

        let project = Project::load(&test.0).unwrap();
        assert_eq!(project.name, "Test Valley");
        assert_eq!(project.window_size, [960, 540]);
        assert_eq!(project.mouse_sensitivity, 0.004);
        assert_eq!(project.audio_gain, 0.4);
        assert_eq!(project.terrain_lod_pixels, 0.75);
        assert_eq!(project.seed, 4321);
        assert_eq!(project.sun, [-0.2, 0.9, 0.3]);
        assert_eq!(project.shadow_splits, [10.0, 30.0, 70.0]);
        let (layout, prop) = project.trial.unwrap();
        assert_eq!(layout.spawn, [1.0, 9.0]);
        assert_eq!(prop, [-1.0, 4.0]);
        assert_eq!(project.prop_model, Some(model.clone()));
        assert!(project.tree.is_none());
        let water = project.water.unwrap();
        assert_eq!(water.min, [-40.0, -60.0]);
        assert_eq!(water.max, [12.0, -10.0]);
        assert_eq!(water.level, 8.45);
        let day = project.day.unwrap();
        assert_eq!(day.config.bed, [1.0, -6.0]);
        assert_eq!(day.config.duration_seconds, 25.0);
        assert_eq!(day.bed_surface_height, 0.24);
        assert_eq!(day.bed_model, None);
        assert_eq!(project.feed_sound, None);

        fs::write(
            root.join("ProjectSettings/LocalModels.json"),
            br#"{
                "bed_model": "Assets/Test bed.glb", "prop_model": "Assets/Test bed.glb",
                "food_model": "Assets/Test log.glb",
                "tree_models": ["Assets/Test log.glb", "Assets/Test bed.glb"]
            }"#,
        )
        .unwrap();
        let with_local_models = Project::load(&test.0).unwrap();
        assert_eq!(with_local_models.day.unwrap().bed_model, Some(bed.clone()));
        assert_eq!(with_local_models.prop_model, Some(model.clone()));
        assert_eq!(with_local_models.food_model, Some(model.clone()));
        let tree = with_local_models.tree.unwrap();
        assert_eq!(tree.position, [-2.0, -7.0]);
        assert_eq!(tree.lod_pixels, 90.0);
        assert_eq!(tree.near, model);
        assert_eq!(tree.far, bed);
        let feed = root.join("Assets/Test sound.wav");
        fs::write(&feed, []).unwrap();
        fs::write(
            root.join("ProjectSettings/LocalAudio.json"),
            br#"{"feed_sound": "Assets/Test sound.wav", "step_sounds": ["Assets/Test sound.wav"]}"#,
        )
        .unwrap();
        let with_local_audio = Project::load(&test.0).unwrap();
        assert_eq!(with_local_audio.feed_sound, Some(feed.clone()));
        assert_eq!(with_local_audio.step_sounds, Some(vec![feed]));
        assert!(asset_path(&root, &model).is_err());
        assert!(asset_path(&root, Path::new("Assets/../ProjectSettings/Project.json")).is_err());
    }
}
