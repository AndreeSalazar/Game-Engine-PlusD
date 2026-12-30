mod ambient;
mod authored_camera;
mod cine_emission;
pub mod daylight;
mod glass;
mod grass;
mod inspection;
mod local_lights;
use local_lights::{AreaShape, ScenePointLight};
mod outbreak;
mod palms;
mod probe_bake;
mod streaming;
mod surfaces;
mod voxels;
mod world_life;
use crate::project::graphics::WorldLighting;
use plusd_vulkan::Present;
use plusd_window::Window;
use serde::Deserialize;
use std::{error::Error, fs::File, io::Read, path::Path};

const MAX_COAST_PROBES: usize = 16;

fn default_shape() -> [usize; 2] {
    [65, 65]
}

#[derive(Deserialize)]
pub struct Coast {
    origin: [f32; 2],
    step: [f32; 2],
    heights: Vec<f32>,
    water: [f32; 5],
    glass_pane: Option<glass::Recipe>,
    #[serde(default)]
    props: Option<Props>,
    #[serde(default)]
    prop_file: Option<String>,
    motion_file: Option<String>,
    #[serde(skip)]
    motion: Vec<u32>,
    #[serde(default)]
    pub actor_position: [f32; 3],
    #[serde(default)]
    pub world_walk: bool,
    pub outbreak: Option<outbreak::Mission>,
    daylight: Option<daylight::Daylight>,
    #[serde(default)]
    pub facing_water: bool,
    #[serde(default = "default_shape")]
    shape: [usize; 2],
    #[serde(default)]
    terrain_light: Vec<u16>,
    pub camera_target: Option<[f32; 3]>,
    authored_camera: Option<authored_camera::AuthoredCamera>,
    #[serde(default)]
    layers: Vec<Layer>,
    #[serde(default)]
    decks: Vec<[f32; 5]>,
    #[serde(default)]
    obstacles: Vec<[f32; 4]>,
    #[serde(default)]
    grass_patches: Vec<[f32; 4]>,
    #[serde(default)]
    palms: Vec<[f32; 4]>,
    #[serde(default)]
    irradiance_probes: Vec<SceneProbe>,
    #[serde(default)]
    irradiance_occluders: Vec<[[f32; 3]; 2]>,
    #[serde(skip, default)]
    local_lights: Vec<ScenePointLight>,
    #[serde(skip)]
    adaptive_lights: Option<local_lights::Adaptive>,
    #[serde(default)]
    world_life: Option<world_life::Recipe>,
    #[serde(skip)]
    life: Option<world_life::World>,
    #[serde(skip)]
    stream_cache: Option<streaming::Cache>,
    #[serde(skip)]
    loading_audit: bool,
    #[serde(skip)]
    ambient_seconds: f64,
    #[serde(skip)]
    cine_samples: Option<u32>,
    #[serde(skip)]
    world_lighting: WorldLighting,
    #[serde(skip)]
    cine_installed: bool,
}
#[derive(Clone, Deserialize)]
struct SceneProbe {
    position: [f32; 3],
    radius: f32,
    direction: [f32; 3],
    strength: f32,
    tint: Option<[f32; 3]>,
}

#[derive(Clone, Deserialize)]
struct Layer {
    file: String,
    material: u16,
    #[serde(skip)]
    path: std::path::PathBuf,
    bounds: [f32; 4],
    #[serde(skip)]
    resident: bool,
    #[serde(default)]
    irradiance_from_mesh: bool,
    #[serde(default)]
    ambient: Option<ambient::Clip>,
    #[serde(default)]
    cine_ray_group: bool,
}

#[derive(Deserialize)]
struct Props {
    source: String,
    vertices: Vec<[f32; 9]>,
    indices: Vec<u32>,
    placements: Vec<[f32; 3]>,
    #[serde(skip)]
    material_uv: Option<Vec<[f32; 3]>>,
    #[serde(skip)]
    color_atlas: Option<Vec<u8>>,
    #[serde(skip)]
    surface_atlas: Option<Vec<u8>>,
}

const CHARACTER_ATLAS_SIZE: usize = 2048;
const CHARACTER_ATLAS_LEVELS: usize = 6;

fn character_atlas_bytes() -> usize {
    (0..CHARACTER_ATLAS_LEVELS)
        .map(|level| (CHARACTER_ATLAS_SIZE >> level).pow(2) * 4)
        .sum()
}

fn read_character_atlas(path: &Path, extension: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let atlas_path = path.with_extension(extension).canonicalize()?;
    if atlas_path.parent() != path.parent() {
        return Err("atlas fuera del directorio de la malla".into());
    }
    let mut file = File::open(&atlas_path)?;
    if file.metadata()?.len() != character_atlas_bytes() as u64 {
        return Err(format!("incomplete material atlas: {}", atlas_path.display()).into());
    }
    let mut bytes = vec![0; character_atlas_bytes()];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

// ASH1 stores position/normal/color; ASH2 adds atlas UV and a validity flag per vertex.
fn read_actor(path: &Path) -> Result<Props, Box<dyn Error>> {
    read_mesh(path, true)
}

fn read_mesh(path: &Path, with_atlas: bool) -> Result<Props, Box<dyn Error>> {
    let mut file = File::open(path)?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header)?;
    let count = |start| u32::from_le_bytes(header[start..start + 4].try_into().unwrap()) as usize;
    let nv = count(4);
    let ni = count(8);
    let ash2 = &header[..4] == b"ASH2";
    let stride = if ash2 { 48 } else { 36 };
    if (!ash2 && &header[..4] != b"ASH1")
        || nv == 0
        || nv > 1_000_000
        || ni == 0
        || ni > 3_000_000
        || !ni.is_multiple_of(3)
        || file.metadata()?.len() != (12 + nv * stride + ni * 4) as u64
    {
        return Err("invalid actor file size or dimensions".into());
    }
    let mut reader = std::io::BufReader::new(file);
    let mut vertices = Vec::with_capacity(nv);
    let mut material_uv = ash2.then(|| Vec::with_capacity(nv));
    for _ in 0..nv {
        let mut bytes = [0u8; 48];
        reader.read_exact(&mut bytes[..stride])?;
        let value = |i| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let vertex: [f32; 9] = core::array::from_fn(&value);
        if vertex.iter().any(|x| !x.is_finite()) {
            return Err("ASH: vértice no finito".into());
        }
        vertices.push(vertex);
        if let Some(uv) = &mut material_uv {
            let coords = [value(9), value(10), value(11)];
            if coords.iter().any(|x| !x.is_finite()) {
                return Err("ASH: UV no finita".into());
            }
            uv.push(coords);
        }
    }
    let mut indices = Vec::with_capacity(ni);
    for _ in 0..ni {
        let mut bytes = [0u8; 4];
        reader.read_exact(&mut bytes)?;
        let index = u32::from_le_bytes(bytes);
        if index as usize >= nv {
            return Err("ASH: índice fuera de malla".into());
        }
        indices.push(index);
    }
    let (color_atlas, surface_atlas) = if ash2 && with_atlas {
        (
            Some(read_character_atlas(path, "color.rgba")?),
            Some(read_character_atlas(path, "surface.rgba")?),
        )
    } else {
        (None, None)
    };
    Ok(Props {
        source: path.display().to_string(),
        vertices,
        indices,
        placements: vec![[0.0; 3]],
        material_uv,
        color_atlas,
        surface_atlas,
    })
}

impl Coast {
    pub(super) fn authored_view(&self) -> Option<plusd_vulkan::TerrainView> {
        self.authored_camera.as_ref().map(|c| c.view())
    }
    pub(super) fn authored_time(&self, elapsed: f32) -> Option<f32> {
        self.authored_camera.as_ref().map(|c| c.time(elapsed))
    }

    pub fn listen_world_life(&mut self, eye: [f32; 3], right: [f32; 3], replay: bool) {
        if let Some(life) = &mut self.life {
            life.listen(eye, right, replay);
        }
    }
    pub(super) fn advance_ambient(&mut self, dt: f32) {
        if dt.is_finite() && dt >= 0.0 {
            self.ambient_seconds += f64::from(dt);
        }
    }
    pub fn advance_world_life(&mut self, dt: f32) {
        if let Some(mut life) = self.life.take() {
            life.advance(dt, |p| Some(self.ground(p)));
            self.life = Some(life);
        }
    }

    pub fn fight(&mut self, dt: f32, player: [f32; 2], yaw: f32) {
        if let Some(mission) = &mut self.outbreak {
            mission.advance(dt, player, yaw, &self.obstacles);
        }
    }

    pub(super) fn world_lighting_eligible_layers(&self) -> usize {
        self.layers
            .iter()
            .filter(|l| world_lighting_eligible(l))
            .count()
    }

    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        Self::load_with_surfaces(path, true, WorldLighting::Raster.diagnostics()?)
    }

    pub(super) fn load_with_surfaces(
        path: &Path,
        high: bool,
        world_lighting: WorldLighting,
    ) -> Result<Self, Box<dyn Error>> {
        let mut bytes = Vec::new();
        File::open(path)?.take(8388609).read_to_end(&mut bytes)?;
        if bytes.len() > 8388608 {
            return Err("sector demasiado grande".into());
        }
        let mut coast: Self = serde_json::from_slice(&bytes)?;
        coast.world_lighting = world_lighting;
        coast.cine_samples = std::env::var("PLUSD_CINE_EMISSION")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|s| matches!(s, 0 | 1 | 2 | 4 | 8))
            .map(
                |s| match (s, std::env::var("PLUSD_CINE_INDIRECT").as_deref()) {
                    (1 | 2 | 4 | 8, Ok("1")) => s | 16,
                    (1 | 2 | 4 | 8, Ok("2")) => s | 32,
                    (1 | 2 | 4 | 8, Ok("3")) => s | 48,
                    _ => s,
                },
            );
        coast.validate_cine_group()?;
        if coast.glass_pane.as_ref().is_some_and(|g| !g.pane().valid()) {
            return Err("invalid glass_pane recipe".into());
        }
        if coast.authored_camera.as_ref().is_some_and(|c| !c.valid())
            || (coast.authored_camera.is_some() && coast.world_walk)
        {
            return Err("invalid authored camera or world_walk conflict".into());
        }
        if let Some(sun) = &coast.daylight
            && !sun.valid()
        {
            return Err("iluminación del sector inválida".into());
        }
        (coast.local_lights, coast.adaptive_lights) =
            local_lights::load(path, coast.actor_position)?;
        if let Some(name) = &coast.prop_file {
            if coast.props.is_some()
                || std::path::Path::new(name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    != Some(name.as_str())
            {
                return Err("archivo de actor inválido".into());
            }
            let dir = path
                .canonicalize()?
                .parent()
                .ok_or("sector sin directorio")?
                .to_owned();
            let file = dir.join(name).canonicalize()?;
            if !file.starts_with(&dir) {
                return Err("actor fuera del sector".into());
            }
            if let Some(name) = &coast.motion_file {
                let motion = dir.join(name).canonicalize()?;
                if !motion.starts_with(&dir) {
                    return Err("clip fuera del sector".into());
                }
                let mut bytes = Vec::new();
                File::open(motion)?
                    .take(64_000_001)
                    .read_to_end(&mut bytes)?;
                if bytes.len() < 36 || bytes.len() > 64_000_000 || !bytes.len().is_multiple_of(4) {
                    return Err("clip inválido".into());
                }
                coast.motion = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .collect();
            }
            let mut props = read_actor(&file)?;
            props.placements[0] = coast.actor_position;
            coast.props = Some(props);
        }
        if coast.props.is_none() && coast.local_lights.iter().any(|l| l.shadow.is_some()) {
            return Err("el mapa de sombras local requiere una escena con objetos".into());
        }
        if !coast.layers.is_empty() {
            let root = path
                .canonicalize()?
                .parent()
                .ok_or("escena sin directorio")?
                .to_owned();
            let limit = if std::env::var_os("PLUSD_STREAM_ASYNC").is_some() {
                256
            } else {
                32
            };
            if coast.props.is_none() || coast.layers.len() > limit {
                return Err("capas inválidas".into());
            }
            for layer in &mut coast.layers {
                let file = root.join(&layer.file).canonicalize()?;
                if !file.starts_with(&root)
                    || !matches!(
                        layer.material,
                        8..=11 | surfaces::PBR | surfaces::EMISSIVE | surfaces::AUTHORED
                    )
                {
                    return Err("capa inválida".into());
                }
                let [x, z, xx, zz] = layer.bounds;
                if layer.bounds.iter().any(|n| !n.is_finite()) || xx < x || zz < z {
                    return Err("límites de capa inválidos".into());
                }
                if layer.ambient.as_ref().is_some_and(|c| {
                    !c.valid() || !matches!(layer.material, surfaces::AUTHORED | surfaces::EMISSIVE)
                }) {
                    return Err("invalid ambient clip".into());
                }
                layer.path = file;
                if voxels::is_volume(layer)
                    && (layer.irradiance_from_mesh || !matches!(layer.material, 9 | surfaces::PBR))
                {
                    return Err("capa voxel incompatible con el material o las sondas".into());
                }
            }
            ambient::check_budget(&coast.layers)?;
            surfaces::install(&mut coast, high)?;
        }
        eprintln!(
            "PlusD world lighting: requested={:?} eligible_layers={} (residency/BVH verified later)",
            world_lighting,
            coast.world_lighting_eligible_layers()
        );
        if coast
            .decks
            .iter()
            .any(|d| d.iter().any(|v| !v.is_finite()) || d[0] >= d[2] || d[1] >= d[3])
            || coast
                .obstacles
                .iter()
                .any(|d| d.iter().any(|v| !v.is_finite()) || d[0] >= d[2] || d[1] >= d[3])
        {
            return Err("colisión inválida".into());
        }
        if coast
            .camera_target
            .is_some_and(|t| t.iter().any(|v| !v.is_finite()))
        {
            return Err("objetivo de cámara inválido".into());
        }
        let [x, z, xx, zz, _] = coast.water;
        if coast.shape.iter().any(|&n| !(2..=2048).contains(&n))
            || coast.heights.len() != coast.shape[0] * coast.shape[1]
            || (!coast.terrain_light.is_empty() && coast.terrain_light.len() != coast.heights.len())
            || coast.step.iter().any(|s| !(0.1..=64.0).contains(s))
            || coast
                .heights
                .iter()
                .chain(&coast.water)
                .chain(&coast.origin)
                .any(|n| !n.is_finite())
            || x >= xx
            || z >= zz
            || !grass::valid(&coast.grass_patches)
            || !palms::valid(&coast.palms)
        {
            return Err("sector inválido".into());
        }
        if let Some(mut mission) = coast.outbreak.take() {
            mission.initialize(path, &coast)?;
            coast.outbreak = Some(mission);
        }
        if let Some(recipe) = &mut coast.world_life {
            recipe.set_root(path.parent().ok_or("scene without parent")?);
            coast.life = Some(recipe.build()?);
        }
        if std::env::var_os("PLUSD_STREAM_ASYNC").is_some() {
            coast.stream_cache = Some(streaming::Cache::start()?);
        }
        coast.loading_audit = std::env::var_os("PLUSD_LOADING_AUDIT").is_some();
        Ok(coast)
    }

    pub fn ground(&self, [x, z]: [f32; 2]) -> f32 {
        let [width, height] = self.shape;
        let coord = |v: f32, i: usize| {
            (v / self.step[i] + (self.shape[i] - 1) as f32 * 0.5)
                .clamp(0.0, (self.shape[i] - 1) as f32)
        };
        let x = coord(x, 0);
        let z = coord(z, 1);
        let col = (x as usize).min(width - 2);
        let row = (z as usize).min(height - 2);
        let (u, v) = (x - col as f32, z - row as f32);
        let i = row * width + col;
        let h = &self.heights;
        if u + v <= 1.0 {
            h[i] * (1.0 - u - v) + h[i + 1] * u + h[i + width] * v
        } else {
            h[i + width + 1] * (u + v - 1.0) + h[i + width] * (1.0 - u) + h[i + 1] * (1.0 - v)
        }
    }

    fn sample_probe_tint(&self, probe: &SceneProbe) -> [f32; 3] {
        let [x, y, z] = probe.position;
        let [dx, _, dz] = probe.direction;
        let horizontal = dx.hypot(dz).max(0.001);
        let offset = probe.radius.min(12.0) * 0.16;
        let [wx, wz, wxx, wzz, surface] = self.water;
        let mut color = [0.0; 3];
        for [along, across] in [[0.0, 0.0], [0.8, -0.7], [0.8, 0.7], [1.6, 0.0]] {
            let px = x + offset * (along * dx - across * dz) / horizontal;
            let pz = z + offset * (along * dz + across * dx) / horizontal;
            let height = self.ground([px, pz]);
            let deck = self.decks.iter().any(|[x0, z0, x1, z1, top]| {
                y > top + 0.1
                    && *top > height
                    && (*x0..=*x1).contains(&px)
                    && (*z0..=*z1).contains(&pz)
            });
            let submerged =
                height < surface && (wx..=wxx).contains(&px) && (wz..=wzz).contains(&pz);
            let tint = if deck {
                [0.37, 0.23, 0.11]
            } else if submerged {
                [0.08, 0.33, 0.28]
            } else {
                let slope = ((self.ground([px + 0.5, pz]) - height).abs()
                    + (self.ground([px, pz + 0.5]) - height).abs())
                    * 2.0;
                let stone = ((slope - 0.12) / 0.30).clamp(0.0, 1.0);
                [
                    0.22 + 0.12 * stone,
                    0.33 - 0.04 * stone,
                    0.095 + 0.14 * stone,
                ]
            };
            for (sum, sample) in color.iter_mut().zip(tint) {
                *sum += 0.25 * sample;
            }
        }
        color
    }

    pub fn walk_height(&self, pos: [f32; 2]) -> f32 {
        let base = self
            .decks
            .iter()
            .filter(|d| pos[0] >= d[0] && pos[0] <= d[2] && pos[1] >= d[1] && pos[1] <= d[3])
            .fold(self.ground(pos), |h, d| h.max(d[4]));
        self.life
            .as_ref()
            .map_or(base, |life| life.walk_surface(pos, base))
    }
    pub fn can_step(&self, from: [f32; 2], to: [f32; 2]) -> bool {
        if self.occupied(to, 0.18) {
            return false;
        }
        if self.decks.is_empty() {
            return true;
        }
        let height = self.walk_height(to);
        let [x, z, xx, zz, level] = self.water;
        let deep = to[0] >= x && to[0] <= xx && to[1] >= z && to[1] <= zz && level - height > 0.45;
        !deep && (height - self.walk_height(from)).abs() <= 0.32
    }
    pub fn occupied(&self, pos: [f32; 2], radius: f32) -> bool {
        self.life
            .as_ref()
            .is_some_and(|life| life.occupied(pos, self.walk_height(pos), radius))
            || self.obstacles.iter().any(|r| {
                pos[0] > r[0] - radius
                    && pos[0] < r[2] + radius
                    && pos[1] > r[1] - radius
                    && pos[1] < r[3] + radius
            })
    }
    pub fn eye_height(&self, xz: [f32; 2]) -> f32 {
        let [x, z, xx, zz, level] = self.water;
        let ground = self.ground(xz);
        if (x..=xx).contains(&xz[0]) && (z..=zz).contains(&xz[1]) {
            ground.max(level)
        } else {
            ground
        }
    }

    pub fn half_extent(&self, axis: usize) -> f32 {
        (self.shape[axis] - 1) as f32 * 0.5 * self.step[axis]
    }

    pub fn stream(
        &mut self,
        pos: [f32; 2],
        forecast: [f32; 2],
        present: &mut Present<Window>,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(cache) = &mut self.stream_cache {
            cache.poll(&self.layers, pos, forecast);
        }
        for (id, layer) in self.layers.iter_mut().enumerate() {
            let [x, z, xx, zz] = layer.bounds;
            let distance = (pos[0] - pos[0].clamp(x, xx)).hypot(pos[1] - pos[1].clamp(z, zz));
            let radius = layer.ambient.as_ref().map_or(64.0, |c| c.radius);
            if distance < radius && !layer.resident {
                let timing = self.loading_audit.then(std::time::Instant::now);
                let ready = self.stream_cache.as_mut().and_then(|cache| cache.take(id));
                let hit = ready.is_some();
                let mesh = match ready {
                    Some(mesh) => {
                        eprintln!("PlusD prefetch hit {id}");
                        mesh
                    }
                    None => {
                        if self.stream_cache.is_some() {
                            eprintln!("PlusD stream synchronous fallback {id}");
                        }
                        layer.prepare()?
                    }
                };
                let prepare_us = timing.map_or(0, |t| t.elapsed().as_micros());
                let upload = self.loading_audit.then(std::time::Instant::now);
                present.load_world_layer_with_uv(
                    id,
                    &mesh.vertices,
                    &mesh.indices,
                    mesh.uv.as_deref(),
                )?;
                if world_lighting_eligible(layer) {
                    match self.world_lighting {
                        WorldLighting::Classic => eprintln!("PlusD · iluminación clásica"),
                        WorldLighting::Raster | WorldLighting::Selective => {
                            if let Err(error) = present.light_world_layer(
                                id,
                                &mesh.vertices,
                                &mesh.indices,
                                self.world_lighting == WorldLighting::Selective,
                            ) {
                                eprintln!("PlusD · rayos desactivados, sigue raster · {error}");
                            }
                        }
                    }
                }
                if let Some(t) = upload {
                    eprintln!(
                        "C07_STREAM id={id} hit={hit} prepare_us={prepare_us} upload_us={} pos_x={} pos_z={}",
                        t.elapsed().as_micros(),
                        pos[0],
                        pos[1]
                    );
                }
                layer.resident = true;
                eprintln!(
                    "Paseo · cargar {} · {} triángulos",
                    layer.file,
                    mesh.indices.len() / 3
                );
            } else if distance > radius + 16.0 && layer.resident {
                present.release_world_layer(id)?;
                layer.resident = false;
                if let Some(c) = &mut layer.ambient {
                    c.last = None;
                }
                eprintln!("Paseo · descargar {}", layer.file);
            }
        }
        self.refresh_cine_group(present)?;
        for (id, layer) in self
            .layers
            .iter_mut()
            .enumerate()
            .filter(|(_, l)| l.resident)
        {
            if let Some(clip) = &mut layer.ambient {
                let (first, count) = clip.window(self.ambient_seconds);
                if clip.last != Some(first) {
                    present.set_world_layer_animated_window(id, first, count)?;
                    if clip.last.is_none() {
                        eprintln!(
                            "PlusD ambient active {} frames={} indices={count}",
                            layer.file, clip.frames
                        );
                    }
                    clip.last = Some(first);
                }
            }
        }
        if let Some(cache) = &mut self.stream_cache {
            cache.schedule(&self.layers, pos, forecast);
        }
        if let Some(mission) = &mut self.outbreak {
            mission.upload(present)?;
        }
        if let Some(mut life) = self.life.take() {
            let result = life.upload(pos, present, |p| self.ground(p));
            self.life = Some(life);
            result?;
        }
        Ok(())
    }
    pub fn upload(&self, present: &mut Present<Window>) -> Result<(), Box<dyn Error>> {
        present.configure_glass(self.glass_pane.is_some());
        if let Some(sun) = &self.daylight {
            present.set_daylight(sun.packed(true, true));
        }
        let [width, height] = self.shape;
        let mut vertices = Vec::with_capacity(width * height + 4);
        let mut indices = Vec::with_capacity((width - 1) * (height - 1) * 6 + 6);
        for row in 0..height {
            for col in 0..width {
                let x = (col as f32 - (width - 1) as f32 * 0.5) * self.step[0];
                let z = (row as f32 - (height - 1) as f32 * 0.5) * self.step[1];
                let h = |r, c| self.heights[r * width + c];
                let l = col.saturating_sub(1);
                let r = (col + 1).min(width - 1);
                let t = row.saturating_sub(1);
                let b = (row + 1).min(height - 1);
                let nx = (h(row, l) - h(row, r)) / ((r - l) as f32 * self.step[0]);
                let nz = (h(t, col) - h(b, col)) / ((b - t) as f32 * self.step[1]);
                vertices.push([x, h(row, col), z, nx, 1.0, nz, 0.0]);
                if row + 1 < height && col + 1 < width {
                    let i = (row * width + col) as u32;
                    let j = i + width as u32;
                    indices.extend([i, j, i + 1, i + 1, j, j + 1]);
                }
            }
        }
        let [x, z, xx, zz, y] = self.water;
        // Sample the recovered bed across the water rectangle, limiting upload size per sector.
        let columns = ((xx - x) / 2.0).ceil().clamp(1.0, 128.0) as u32;
        let rows = ((zz - z) / 2.0).ceil().clamp(1.0, 128.0) as u32;
        let first = vertices.len() as u32;
        for row in 0..=rows {
            for col in 0..=columns {
                let px = x + (xx - x) * (col as f32 / columns as f32);
                let pz = z + (zz - z) * (row as f32 / rows as f32);
                let depth = y - self.ground([px, pz]);
                // The surface payload is a normal on land and bed depth in Y on water.
                vertices.push([px, y, pz, 0.0, depth, 0.0, 1.0]);
                if row < rows && col < columns {
                    let i = first + row * (columns + 1) + col;
                    let j = i + columns + 1;
                    indices.extend([i, j, i + 1, i + 1, j, j + 1]);
                }
            }
        }
        let suppress_probes = std::env::var_os("PLUSD_VK_SIN_SONDAS").is_some();
        let mut probe_records = if suppress_probes {
            Vec::new()
        } else {
            self.irradiance_probes.clone()
        };
        let mut mesh_probe_count = 0;
        if !suppress_probes && std::env::var_os("PLUSD_VK_SIN_SONDAS_DERIVADAS").is_none() {
            let budget = MAX_COAST_PROBES.saturating_sub(probe_records.len());
            let (baked, candidates) = probe_bake::from_layers(&self.layers, budget)?;
            mesh_probe_count = baked.len();
            if candidates > 0 {
                eprintln!(
                    "Costa ash: horneado de irradiancia · {mesh_probe_count} sondas seleccionadas · {candidates} celdas candidatas"
                );
            }
            probe_records.extend(baked);
        }
        if probe_records.len() > MAX_COAST_PROBES {
            return Err("la escena supera el presupuesto de 16 sondas".into());
        }
        let probes: Vec<_> = probe_records
            .iter()
            .map(|probe| {
                let [x, y, z] = probe.position;
                let [dx, dy, dz] = probe.direction;
                let length = (dx * dx + dy * dy + dz * dz).sqrt();
                if !length.is_finite() || length < 0.0001 {
                    return Err("dirección de sonda inválida".into());
                }
                let [r, g, b] = probe.tint.unwrap_or_else(|| self.sample_probe_tint(probe));
                Ok([
                    [x, y, z, probe.radius],
                    [dx / length, dy / length, dz / length, probe.strength],
                    [r, g, b, 0.0],
                ])
            })
            .collect::<Result<_, Box<dyn Error>>>()?;
        let probe_occluders: Vec<_> =
            if std::env::var_os("PLUSD_VK_SIN_BLOQUEADORES_SONDAS").is_some() {
                Vec::new()
            } else {
                self.irradiance_occluders
                    .iter()
                    .map(|&[[x, y, z], [xx, yy, zz]]| [[x, y, z, 0.0], [xx, yy, zz, 0.0]])
                    .collect()
            };
        let local_lights: Vec<_> = self
            .local_lights
            .iter()
            .map(|light| {
                [
                    [
                        light.position[0],
                        light.position[1],
                        light.position[2],
                        light.radius,
                    ],
                    [light.color[0], light.color[1], light.color[2], light.lumens],
                ]
            })
            .collect();
        let water_triangles = rows * columns * 2;
        // Full-screen triangle at the far plane, drawn after opaque geometry.
        let sky = vertices.len() as u32;
        for [x, y] in [[-1.0, -1.0], [3.0, -1.0], [-1.0, 3.0]] {
            vertices.push([x, y, 0.0, 0.0, 1.0, 0.0, 2.0]);
        }
        indices.extend([sky, sky + 1, sky + 2]);
        if let Some(props) = &self.props {
            if props.indices.is_empty()
                || !props.indices.len().is_multiple_of(3)
                || props
                    .indices
                    .iter()
                    .any(|&i| i as usize >= props.vertices.len())
                || props.placements.len() > 32
                || props.vertices.len().saturating_mul(props.placements.len()) > 1_000_000
                || props.indices.len().saturating_mul(props.placements.len()) > 3_000_000
                || props.material_uv.as_ref().is_some_and(|uv| {
                    uv.len() != props.vertices.len() || uv.iter().flatten().any(|v| !v.is_finite())
                })
            {
                return Err("malla de objetos inválida".into());
            }
            let mut material_uvs = vec![[-1.0, -1.0, 0.0]; vertices.len()];
            let mut colored =
                Vec::with_capacity(vertices.len() + props.vertices.len() * props.placements.len());
            colored.extend(
                vertices
                    .into_iter()
                    .map(|[x, y, z, nx, ny, nz, m]| [x, y, z, nx, ny, nz, m, 1.0, 1.0, 1.0]),
            );
            for (vertex, light) in colored.iter_mut().zip(&self.terrain_light) {
                vertex[6] = 7.0;
                vertex[7] = f32::from(light & 255) / 255.0;
                vertex[8] = f32::from(light >> 8) / 255.0;
            }
            let actor_start = colored.len();
            for &[px, py, pz] in &props.placements {
                let base = colored.len() as u32;
                colored.extend(
                    props
                        .vertices
                        .iter()
                        .map(|&[x, y, z, nx, ny, nz, r, g, b]| {
                            [px + x, py + y, pz + z, nx, ny, nz, 3.0, r, g, b]
                        }),
                );
                if let Some(uv) = &props.material_uv {
                    material_uvs.extend_from_slice(uv);
                } else {
                    for _ in 0..props.vertices.len() {
                        material_uvs.push([-1.0, -1.0, 0.0]);
                    }
                }
                indices.extend(props.indices.iter().map(|i| base + i));
            }
            let uv_stream = props.material_uv.as_ref().map(|_| material_uvs.as_slice());
            let mut shadows =
                self.local_lights
                    .iter()
                    .enumerate()
                    .filter_map(|(light_index, light)| {
                        light
                            .shadow
                            .as_ref()
                            .map(|s| plusd_vulkan::LocalSpotShadow {
                                light_index,
                                direction: s.direction,
                                half_angle_degrees: s.half_angle_degrees,
                            })
                    });
            let shadow = shadows.next();
            if shadows.next().is_some() {
                return Err("solo una luz local admite mapa de sombras".into());
            }
            if self.motion.is_empty() {
                present.set_material_scene_with_shadow(
                    &colored,
                    &indices,
                    &[0; 9],
                    &probes,
                    &probe_occluders,
                    &local_lights,
                    uv_stream,
                    props.color_atlas.as_deref(),
                    props.surface_atlas.as_deref(),
                    shadow,
                )?;
            } else {
                let mut words = self.motion.clone();
                words[0] = actor_start as u32;
                for (slot, offset) in words[5..8].iter_mut().zip(self.actor_position) {
                    *slot = (f32::from_bits(*slot) + offset).to_bits();
                }
                present.set_material_scene_with_shadow(
                    &colored,
                    &indices,
                    &words,
                    &probes,
                    &probe_occluders,
                    &local_lights,
                    uv_stream,
                    props.color_atlas.as_deref(),
                    props.surface_atlas.as_deref(),
                    shadow,
                )?;
                eprintln!(
                    "Animación Vulkan: {} poses, {} huesos, {:.2} segundos",
                    words[3],
                    words[2],
                    f32::from_bits(words[4])
                );
            }
            eprintln!(
                "Costa ash: {} · {} colocaciones · {} triángulos por objeto",
                props.source,
                props.placements.len(),
                props.indices.len() / 3
            );
        } else {
            let colored: Vec<_> = vertices
                .iter()
                .map(|&[x, y, z, nx, ny, nz, material]| {
                    [x, y, z, nx, ny, nz, material, 1.0, 1.0, 1.0]
                })
                .collect();
            present.set_surface_with_local_lights(
                &colored,
                &indices,
                &[0; 9],
                &probes,
                &probe_occluders,
                &local_lights,
            )?;
        }
        if let Some(glass) = &self.glass_pane {
            present.set_glass_pane(Some(glass.pane()))?;
            eprintln!("GLASS_PANE authored");
        }
        if !probes.is_empty() {
            eprintln!(
                "Costa ash: {} sondas de irradiancia ({} derivadas de malla) · {} bloqueadores",
                probes.len(),
                mesh_probe_count,
                probe_occluders.len()
            );
        }
        if self.local_lights.iter().any(|l| l.area.is_some()) {
            let shapes: Vec<_> = self
                .local_lights
                .iter()
                .map(|l| l.area.as_ref().map_or([[0.; 4]; 2], AreaShape::packet))
                .collect();
            present.set_area_light_shapes(&shapes)?;
            eprintln!(
                "Costa ash: {} luces de area",
                self.local_lights
                    .iter()
                    .filter(|l| l.area.is_some())
                    .count()
            );
        }
        if !local_lights.is_empty() {
            eprintln!("Costa ash: {} luces puntuales locales", local_lights.len());
        }
        let (grass_vertices, grass_indices) = grass::mesh(self);
        if !grass_indices.is_empty() {
            present.load_world_layer(self.layers.len(), &grass_vertices, &grass_indices)?;
            eprintln!(
                "Costa ash: {} triángulos de hierba",
                grass_indices.len() / 3
            );
        }
        let crowns = palms::mesh(self);
        if !crowns.indices.is_empty() {
            present.load_world_layer(self.layers.len() + 1, &crowns.vertices, &crowns.indices)?;
            eprintln!(
                "Costa ash: {} palmeras · {} triángulos",
                self.palms.len(),
                crowns.indices.len() / 3
            );
        }
        eprintln!(
            "Costa ash: origen {:?}, {} triángulos PAMH y {water_triangles} de agua a {y} m",
            self.origin,
            2 * (width - 1) * (height - 1)
        );
        Ok(())
    }
}

fn world_lighting_eligible(layer: &Layer) -> bool {
    voxels::is_volume(layer) && layer.material == surfaces::PBR
}

#[cfg(test)]
mod world_transport_tests {
    use super::*;

    #[test]
    fn high_static_voxel_is_eligible_but_standard_or_authored_is_not() {
        let mut layer: Layer = serde_json::from_value(serde_json::json!({
            "file":"Surfaces.vxl","material":437,"bounds":[0,0,2,2]
        }))
        .unwrap();
        assert!(world_lighting_eligible(&layer));
        layer.material = 9;
        assert!(!world_lighting_eligible(&layer));
        layer.material = surfaces::AUTHORED;
        assert!(!world_lighting_eligible(&layer));
        layer.material = surfaces::PBR;
        layer.file = "surface.ashmesh".into();
        assert!(!world_lighting_eligible(&layer));
    }
}
