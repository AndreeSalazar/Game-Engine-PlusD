//! Read the authored Nieves project, then build immutable CPU payloads for ash.
use plusd_animation::{Node, Transform};
use plusd_assets::{Texture, load_glb, load_glb_geometry, load_png};
use plusd_terrain::Terrace;
use serde::Deserialize;
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use crate::{atlas_workers::PageWorkers, nieves_fixture as fixture, paged_terrain::PageWindow};

pub(super) type AnyError = Box<dyn Error>;
use super::{look, props_pbr};

#[derive(Deserialize)]
struct Project {
    format_version: u32,
    start_scene: PathBuf,
    window_size: [u32; 2],
}

#[derive(Deserialize)]
struct Authored {
    mode: String,
    spawn: [f32; 2],
    seed: u32,
    terrain: bool,
    atlas_origin_m: [i64; 2],
    atlas_portal: Portal,
    terrain_surface: String,
    snow_textures: [PathBuf; 5],
    grading: Grading,
    snow_trail: Vec<[f32; 4]>,
    decorations: Vec<Decoration>,
    #[serde(default)]
    service_link: Option<super::service::Authored>,
}
#[derive(Deserialize)]
struct Portal {
    model: PathBuf,
    ends: [[f32; 2]; 2],
}
#[derive(Deserialize)]
struct Grading {
    min: [i32; 2],
    max: [i32; 2],
    feather: u32,
}
#[derive(Deserialize)]
struct Decoration {
    model: PathBuf,
    position: [f32; 2],
    #[serde(default)]
    lamps: Vec<Lamp>,
    #[serde(default)]
    contacts: Vec<AuthoredContact>,
    #[serde(default)]
    light_blockers: Vec<LightBlocker>,
}
#[derive(Deserialize)]
struct LightBlocker {
    min: [f32; 3],
    max: [f32; 3],
}
#[derive(Deserialize)]
struct AuthoredContact {
    offset: [f32; 3],
    radii: [f32; 2],
    height_fade: f32,
    strength: f32,
}
#[derive(Deserialize)]
struct Lamp {
    offset: [f32; 3],
    color: [f32; 3],
    intensity: f32,
    radius: f32,
}

pub(super) struct Art {
    pub(super) refuge: bool,
    pub(super) window_light: bool,
    pub(super) interior: bool,
    pub(super) finish: u8,
}

pub(super) struct Scene {
    pub(super) size: [u32; 2],
    pub(super) seed: u32,
    pub(super) targets: [[f64; 2]; 2],
    pub(super) midpoint: [f64; 2],
    pub(super) counts: [usize; 2],
    pub(super) lights: Vec<[[f32; 4]; 2]>,
    pub(super) light_blockers: Vec<[[f32; 4]; 2]>,
    pub(super) obstacles: Vec<super::walk::Obstacle>,
    pub(super) origins: [[f32; 2]; 2],
    pub(super) contacts: [Vec<plusd_vulkan::WinterContact>; 2],
    polished: bool,
    pub(super) snow_drifts: bool,
    pub(super) isolate_fab_rock: bool,
    pub(super) fab_contact: bool,
    pub(super) snow_mold: Option<u32>,
    pub(super) snow_mold_islands: bool,
    pub(super) snow_step_response: bool,
    pub(super) lee_snow_contact: std::sync::OnceLock<super::scan_snow::ContactGrid>,
    pub(super) drift_patches: Option<[super::deep_snow::Patch; 2]>,
    pub(super) spawn: [f32; 2],
    terrain: Terrace,
    vertex_maps: Option<[Texture; 2]>,
    pub(super) surface_maps: Option<[Vec<u8>; 4]>,
    pub(super) prop_maps: Option<[Vec<u8>; 2]>,
    pub(super) prop_tiles: usize,
    pub(super) local_props: usize,
    pub(super) prop_preparation_ms: f64,
    prop_slots: Option<props_pbr::Slots>,
    pub(super) refuge_art: bool,
    pub(super) refuge_wood: bool,
    pub(super) refuge_position: [f32; 2],
    pub(super) relay_position: [f32; 2],
    pub(super) service: Option<super::service::Layout>,
    trail: Vec<[f32; 4]>,
    groups: [Vec<Decoration>; 2],
}

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) vertices: Vec<[f32; 10]>,
    pub(super) indices: Vec<u32>,
    pub(super) uvs: Vec<[f32; 3]>,
}

pub(super) struct Ground {
    pub(super) mesh: Mesh,
    pub(super) eye: [f32; 3],
    pub(super) build_ms: f64,
    pub(super) pages: usize,
    pub(super) workers: usize,
}

pub(super) struct FabRockSource {
    pub(super) anchor: [f32; 2],
    pub(super) mesh: Mesh,
    pub(super) color_samples: Vec<[f32; 10]>,
}

pub(super) struct Props {
    pub(super) mesh: Mesh,
    pub(super) models: usize,
    pub(super) read_decode_ms: f64,
    pub(super) assemble_ms: f64,
}

impl Scene {
    #[cfg(test)]
    pub(super) fn load(
        directory: &Path,
        per_pixel: bool,
        pbr_props: bool,
        fab_local: bool,
        polished: bool,
        refuge_art: bool,
        window_light: bool,
    ) -> Result<Self, AnyError> {
        Self::load_variant(
            directory,
            per_pixel,
            pbr_props,
            fab_local,
            polished,
            Art {
                refuge: refuge_art,
                window_light,
                interior: false,
                finish: 0,
            },
        )
    }

    pub(super) fn load_variant(
        directory: &Path,
        per_pixel: bool,
        pbr_props: bool,
        fab_local: bool,
        polished: bool,
        art: Art,
    ) -> Result<Self, AnyError> {
        let Art {
            refuge: refuge_art,
            window_light,
            interior,
            finish,
        } = art;
        let root = directory.canonicalize()?;
        let p: Project = read(&root, Path::new("ProjectSettings/Project.json"))?;
        let a: Authored = read(&root, &p.start_scene)?;
        if p.format_version != 1
            || p.window_size.iter().any(|x| !(1..=4096).contains(x))
            || a.mode != "explore"
            || !a.terrain
            || a.atlas_origin_m != [0, 0]
            || a.terrain_surface != "snow"
            || a.snow_trail.len() > 128
        {
            return Err("Nieves ash requires the paged snow project (format 1)".into());
        }
        let ends = a.atlas_portal.ends;
        if !ends
            .iter()
            .flatten()
            .all(|v| (-100_000.0..=100_000.0).contains(v))
        {
            return Err("Nieves has an invalid endpoint".into());
        }
        let shift = [ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]];
        if shift[0].hypot(shift[1]) < 960.0 {
            return Err("Nieves requires two endpoints at least 960 m apart".into());
        }
        let terrain = Terrace::new(a.seed, a.grading.min, a.grading.max, a.grading.feather)
            .ok_or("invalid authored grading")?;
        let portal = asset(&root, &a.atlas_portal.model)?;
        let folder = portal.parent().ok_or("portal has no parent")?;
        let mut groups: [Vec<Decoration>; 2] = Default::default();
        if a.decorations.len() > 128 {
            return Err("too many Nieves decorations".into());
        }
        for mut decoration in a.decorations {
            if decoration.model.parent() != a.atlas_portal.model.parent() {
                continue;
            }
            let Some(index) = decoration
                .model
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(fixture::home)
            else {
                continue;
            };
            if finish >= 3 && decoration.model.ends_with("AbetoDetalle.glb") {
                decoration.model.set_file_name("AbetoRefugioFino.glb");
            }
            if interior && decoration.model.ends_with("Refugio.glb") {
                decoration.model.set_file_name("RefugioHabitable.glb");
            }
            decoration.model = asset(&root, &decoration.model)?;
            if decoration.model.parent() != Some(folder) {
                return Err("Nieves model escaped its asset folder".into());
            }
            if index == 1 {
                for (p, offset) in decoration.position.iter_mut().zip(shift) {
                    *p += offset;
                }
            }
            groups[index].push(decoration);
        }
        // The detailed specimen already stands by the refuge. Do not multiply
        // its 28k triangles across both groves and all shadow cascades.
        let tree_styles = ["Abeto.glb", "AbetoJoven.glb", "AbetoViento.glb"].map(|n| {
            groups
                .iter()
                .flatten()
                .find(|d| d.model.ends_with(n))
                .map(|d| d.model.clone())
        });
        for (index, tree) in fixture::TREES.into_iter().enumerate() {
            let model = groups[index]
                .iter()
                .find(|d| d.model.ends_with(tree))
                .ok_or("missing Nieves benchmark tree")?
                .model
                .clone();
            let locations: Vec<_> = if polished {
                look::planted_trees(ends[index]).collect()
            } else {
                fixture::extra_trees(ends[index]).collect()
            };
            for (i, position) in locations.into_iter().enumerate() {
                let model = if polished {
                    tree_styles[(i + i / 8 + index * 2) % tree_styles.len()]
                        .clone()
                        .unwrap_or_else(|| model.clone())
                } else {
                    model.clone()
                };
                groups[index].push(Decoration {
                    model,
                    position,
                    lamps: Vec::new(),
                    contacts: Vec::new(),
                    light_blockers: Vec::new(),
                });
            }
        }
        let local_props = if fab_local {
            add_fab(&root, &mut groups)?
        } else {
            0
        };
        let counts = groups.each_ref().map(Vec::len);
        for (index, position) in ends.into_iter().enumerate() {
            groups[index].push(Decoration {
                model: portal.clone(),
                position,
                lamps: Vec::new(),
                contacts: Vec::new(),
                light_blockers: Vec::new(),
            });
        }
        let refuge_art = polished && refuge_art;
        let mut refuge_position = [-10.2, 2.6];
        let mut relay_position = ends[1];
        let mut lights = Vec::new();
        let mut light_blockers = Vec::new();
        let mut obstacles = Vec::new();
        let mut contacts: [Vec<_>; 2] = Default::default();
        for (sector, item) in groups
            .iter()
            .enumerate()
            .flat_map(|(i, g)| g.iter().map(move |d| (i, d)))
        {
            let [x, z] = item.position;
            // Exterior proxies follow the plinth and tower footing in make-winter-station.py.
            let footprint = if super::refuge_art::is_refuge(&item.model) {
                refuge_position = item.position;
                if refuge_art && window_light {
                    let y = terrain
                        .atlas_ground_at(x.into(), z.into())
                        .ok_or("invalid refuge floor")?;
                    for (i, [dx, dy, dz]) in super::refuge_art::WINDOWS.into_iter().enumerate() {
                        // Exterior proxy for the transmission through each opening, not a lamp inside the blocker.
                        lights.push([
                            [x + dx, y + dy, z + dz, 5.15],
                            [1.0, 0.58, 0.27, [155.0, 205.0][i]],
                        ]);
                    }
                }
                (!interior).then_some([4.2, 2.8])
            } else if item.model.ends_with("Rele.glb") {
                relay_position = item.position;
                Some([2.4, 2.4])
            } else if item.model.ends_with("EntradaRocaFab.glb") {
                // The larger rock blocks only its middle; the doorstep stays clear.
                Some([0.96, 0.91])
            } else {
                None
            };
            if let Some([dx, dz]) = footprint {
                obstacles.push(super::walk::Obstacle {
                    min: [x - dx, z - dz],
                    max: [x + dx, z + dz],
                });
            }
            if polished {
                let y = terrain
                    .atlas_ground_at(x.into(), z.into())
                    .ok_or("invalid contact height")?;
                let name = item
                    .model
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                let variation = look::variation(name, item.position, true);
                contacts[sector].extend(look::contact(name, item.position, y, variation));
                contacts[sector].extend(item.contacts.iter().map(|contact| {
                    let [dx, dy, dz] = contact.offset;
                    plusd_vulkan::WinterContact {
                        center: [x + dx, y + dy, z + dz],
                        radii: contact.radii,
                        height_fade: contact.height_fade.max(0.52),
                        strength: contact.strength,
                        drift: 0.66,
                    }
                }));
            }
            if item.lamps.is_empty() && item.light_blockers.is_empty() {
                continue;
            }
            let y = terrain
                .atlas_ground_at(x.into(), z.into())
                .ok_or("invalid Nieves light anchor")?;
            for blocker in &item.light_blockers {
                if !(0..3).all(|axis| {
                    blocker.min[axis].is_finite()
                        && blocker.max[axis].is_finite()
                        && blocker.min[axis] < blocker.max[axis]
                }) {
                    return Err("invalid authored Nieves local light blocker".into());
                }
                let rebase = |[dx, dy, dz]: [f32; 3]| [x + dx, y + dy, z + dz, 0.0];
                light_blockers.push([rebase(blocker.min), rebase(blocker.max)]);
            }
            for lamp in &item.lamps {
                let porch = finish >= 2 && super::refuge_art::is_refuge(&item.model);
                let [r, g, b] = lamp.color;
                let [dx, dy, dz] = lamp.offset;
                lights.push([
                    [
                        x + dx,
                        y + dy,
                        z + dz + if porch { 0.21 } else { 0.0 },
                        if porch {
                            lamp.radius * 1.28
                        } else if polished {
                            lamp.radius * 1.49
                        } else {
                            lamp.radius
                        },
                    ],
                    [
                        r,
                        if porch { g * 1.11 } else { g },
                        if porch { b * 1.15 } else { b },
                        lamp.intensity
                            * if porch {
                                7.8
                            } else if polished {
                                17.5
                            } else {
                                8.0
                            },
                    ],
                ]);
                if polished {
                    // Broad warm fill reaches the landing without leaking through the house.
                    lights.push([
                        [x + dx, y + 1.23, z + dz + 0.65, 6.8],
                        [
                            1.0,
                            0.57,
                            0.30,
                            lamp.intensity * if porch { 2.1 } else { 1.8 },
                        ],
                    ]);
                }
            }
        }
        let mut snow = load_png(&asset(&root, &a.snow_textures[0])?)?;
        let mut rock = load_png(&asset(&root, &a.snow_textures[3])?)?;
        snow.wrap = [plusd_assets::Wrap::Repeat; 2];
        rock.wrap = [plusd_assets::Wrap::Repeat; 2];
        let (vertex_maps, surface_maps) = if per_pixel {
            let snow_normal = load_png(&asset(&root, &a.snow_textures[1])?)?;
            let snow_surface = load_png(&asset(&root, &a.snow_textures[2])?)?;
            let rock_normal = load_png(&asset(&root, &a.snow_textures[4])?)?;
            let maps =
                super::materials::cook(&snow, &snow_normal, &snow_surface, &rock, &rock_normal)?;
            (None, Some(maps))
        } else {
            (Some([snow, rock]), None)
        };
        let start = Instant::now();
        let prop_atlas = pbr_props
            .then(|| {
                props_pbr::build(
                    groups.iter().flatten().map(|d| d.model.as_path()),
                    finish >= 1,
                )
            })
            .transpose()?;
        let prop_preparation_ms = if pbr_props { ms(start) } else { 0.0 };
        let (prop_slots, prop_maps, prop_tiles) = prop_atlas.map_or((None, None, 0), |atlas| {
            if fab_local && finish>=1 {
                println!("{}",serde_json::json!({"type":"nieves_refuge_atlas","hero_regions":atlas.wide,
                    "occupied_cells":atlas.tiles,"atlas_bytes":atlas.maps.iter().map(Vec::len).sum::<usize>()}));
            }
            (Some(atlas.slots), Some(atlas.maps), atlas.tiles)
        });
        let mut trail = a.snow_trail;
        if polished {
            trail.extend(look::REFUGE_TRAIL);
            trail.extend(look::TOWER_TRAIL.map(|[ax, az, bx, bz]| {
                [
                    ax + ends[1][0],
                    az + ends[1][1],
                    bx + ends[1][0],
                    bz + ends[1][1],
                ]
            }));
        }
        let mut scene = Self {
            service: None,
            origins: ends,
            contacts,
            polished,
            snow_drifts: false,
            isolate_fab_rock: false,
            fab_contact: false,
            snow_mold: None,
            snow_mold_islands: false,
            snow_step_response: false,
            lee_snow_contact: std::sync::OnceLock::new(),
            drift_patches: None,
            prop_maps,
            prop_slots,
            refuge_art,
            refuge_wood: refuge_art && polished && pbr_props,
            refuge_position,
            relay_position,
            prop_tiles,
            local_props,
            prop_preparation_ms,
            size: p.window_size,
            seed: a.seed,
            targets: fixture::targets(ends),
            midpoint: fixture::midpoint(ends).map(f64::from),
            counts,
            lights,
            light_blockers,
            obstacles,
            spawn: a.spawn,
            terrain,
            vertex_maps,
            surface_maps,
            trail,
            groups,
        };
        if interior && let Some(layout) = a.service_link {
            scene.service = Some(super::service::Layout::load(&scene, layout)?);
        }
        Ok(scene)
    }

    pub(super) fn packed_snow(&self, p: [f32; 2]) -> f32 {
        trail_weight(p, &self.trail)
    }

    pub(super) fn floor(&self, [x, z]: [f32; 2]) -> Option<f32> {
        self.terrain.atlas_ground_at(x.into(), z.into())
    }

    pub(super) fn ground(
        &self,
        world: [f64; 2],
        workers: &PageWorkers,
    ) -> Result<Ground, AnyError> {
        let start = Instant::now();
        let mut window = PageWindow::default();
        let (source, build) = window
            .update_with_workers(self.seed, world, Some(self.terrain), Some(workers))?
            .ok_or("missing Nieves paged terrain")?;
        let [ox, oz] = window.origin().map(|v| v as f32);
        let [x, z] = world.map(|v| v as f32);
        let build_ms = ms(start);
        let drifts = if self.snow_drifts {
            let drift_start = Instant::now();
            let mut lo = [f32::INFINITY; 2];
            let mut hi = [f32::NEG_INFINITY; 2];
            for chunk in &source.chunks {
                for (axis, j) in [0, 2].into_iter().enumerate() {
                    lo[axis] = lo[axis].min(chunk.min[j]);
                    hi[axis] = hi[axis].max(chunk.max[j]);
                }
            }
            let field = super::snow_drifts::Field::new(
                [lo[0] + ox, lo[1] + oz],
                [hi[0] + ox, hi[1] + oz],
                |p| self.floor(p),
            )?;
            println!(
                "{}",
                serde_json::json!({"type":"nieves_snow_drifts","origin":world,
                "lattice_m":4,"cells":field.len(),"field_ms":ms(drift_start),
                "vertices":source.vertices.len(),"additional_gpu_bytes":0})
            );
            Some(field)
        } else {
            None
        };
        let drift_packing = Instant::now();
        let vertices = source
            .vertices
            .into_iter()
            .map(|[vx, y, vz, nx, ny, nz]| {
                let [px, pz] = [vx + ox, vz + oz];
                let path = trail_weight([px, pz], &self.trail);
                if let Some([snow, rock]) = &self.vertex_maps {
                    let snow = sample(snow, [px / 3.0, pz / 3.0]);
                    let rock = sample(rock, [px / 4.0, pz / 4.0]);
                    let blend = ((0.93 - ny) * 3.0).clamp(0.0, 1.0).max(path * 0.68);
                    let tint: [f32; 3] =
                        std::array::from_fn(|i| snow[i] + (rock[i] - snow[i]) * blend);
                    [px, y, pz, nx, ny, nz, 15.0, tint[0], tint[1], tint[2]]
                } else {
                    // Reuse the two spare tint channels; zero denotes legacy material.
                    let [catch, scour] = drifts.as_ref().map_or([0.0; 2], |field| {
                        field.material(self, self.drift_patches, [px, y, pz], path)
                    });
                    [px, y, pz, nx, ny, nz, 16.0, path, catch, scour]
                }
            })
            .collect();
        if drifts.is_some() {
            println!(
                "{}",
                serde_json::json!({"type":"nieves_snow_drift_pack","pack_ms":ms(drift_packing)})
            );
        }
        let mut indices = Vec::new();
        for chunk in source.chunks {
            let distance = (0.5 * (chunk.min[0] + chunk.max[0]) + ox - x)
                .hypot(0.5 * (chunk.min[2] + chunk.max[2]) + oz - z);
            let range = if distance < 75.0 {
                chunk.indices
            } else if distance < 145.0 {
                chunk.lods[0].indices.clone()
            } else {
                chunk.lods[1].indices.clone()
            };
            indices.extend_from_slice(&source.indices[range.start as usize..range.end as usize]);
        }
        let y = self
            .terrain
            .atlas_ground_at(world[0], world[1])
            .ok_or("invalid Nieves camera anchor")?;
        Ok(Ground {
            mesh: Mesh {
                vertices,
                indices,
                uvs: Vec::new(),
            },
            eye: [x, y + 7.5, z],
            build_ms,
            pages: build.generated,
            workers: build.workers,
        })
    }

    pub(super) fn props(&self, sector: usize) -> Result<Props, AnyError> {
        let items = &self.groups[sector];
        let mut decoded = HashMap::new();
        let start = Instant::now();
        for item in items {
            if let Entry::Vacant(entry) = decoded.entry(&item.model) {
                let model = if self.prop_slots.is_some() {
                    load_glb_geometry(&item.model)?
                } else {
                    load_glb(&item.model)?
                };
                entry.insert(model);
            }
        }
        let read_decode_ms = ms(start);
        let start = Instant::now();
        let prepared = decoded
            .iter()
            .map(|(path, model)| {
                let slots = self
                    .prop_slots
                    .as_ref()
                    .map(|map| {
                        map.get(*path)
                            .map(Vec::as_slice)
                            .ok_or("Nieves GLB has no atlas slots")
                    })
                    .transpose()?;
                Ok((
                    *path,
                    flatten(
                        model,
                        slots,
                        self.refuge_art && super::refuge_art::is_refuge(path),
                        self.refuge_wood && super::refuge_art::is_refuge(path),
                    )?,
                ))
            })
            .collect::<Result<HashMap<_, _>, AnyError>>()?;
        let mut mesh = Mesh::default();
        let mut collars = 0;
        let collar_start = Instant::now();
        for item in items {
            if self.isolate_fab_rock && item.model.ends_with(super::fab_rock::NAME) {
                if self.fab_contact {
                    // The loose ground collar remains when the scan switches to fragments.
                    let mut scan = Mesh::default();
                    collars += self.append_prop(item, &prepared[&item.model], &mut scan, true)?;
                    super::scan_contact::copy_apron(&scan, &mut mesh);
                }
                continue;
            }
            collars += self.append_prop(item, &prepared[&item.model], &mut mesh, true)?;
        }
        if sector == 0
            && let Some(seed) = self.snow_mold
            && let Some((_, source)) = prepared
                .iter()
                .find(|(path, _)| path.ends_with(super::scan_snow::SOURCE))
        {
            super::scan_snow::append(self, source, &mut mesh, seed, self.snow_mold_islands);
        }
        if collars > 0 {
            println!(
                "{}",
                serde_json::json!({"type":"nieves_fab_contact","collar_triangles":collars,
                "texture_bytes_added":0,"prop_pack_with_collars_ms":ms(collar_start)})
            );
        }
        if sector == 0 && self.has_refuge_cup() {
            let [x, z] = self.refuge_position;
            let y = self
                .floor([x, z])
                .ok_or("missing workbench return ground")?;
            super::refuge_art::append_corner(&mut mesh, [x, y, z]);
        }
        if let Some(service) = &self.service {
            service.append(sector, &mut mesh);
        }
        Ok(Props {
            mesh,
            models: items.len() - 1,
            read_decode_ms,
            assemble_ms: ms(start),
        })
    }

    pub(super) fn has_refuge_cup(&self) -> bool {
        self.refuge_art
            && self
                .prop_slots
                .as_ref()
                .is_some_and(|slots| slots.keys().any(|p| p.ends_with("RefugioHabitable.glb")))
    }

    pub(super) fn snow_mold_camera(&self) -> Result<super::Walk, AnyError> {
        let [x, z] = self.refuge_position;
        let p = [x + 10.35, z + 8.8];
        let target = [x + 1.55, z + 2.25];
        let floor = self.floor(p).ok_or("missing mold camera ground")?;
        let mut walk = super::Walk::new(p, p, floor);
        walk.face(target);
        walk.set_photo_pose(3.0, 0.22);
        Ok(walk)
    }

    pub(super) fn refuge_finish_camera(&self) -> Result<super::Walk, AnyError> {
        let [x, z] = self.refuge_position;
        let p = [x - 0.08, z + 17.0];
        let floor = self
            .floor(p)
            .ok_or("invalid refuge comparison camera floor")?;
        let target = [x + 0.78, z + 2.62];
        let target_floor = self.floor(target).ok_or("invalid refuge exposure target")?;
        let mut walk = super::Walk::new(p, p, floor);
        walk.face(target);
        let d = (p[0] - target[0]).hypot(p[1] - target[1]);
        walk.set_photo_pose(2.46, ((floor + 2.46 - target_floor - 1.95) / d).atan());
        Ok(walk)
    }

    pub(super) fn fab_contact_camera(&self, entry: bool) -> Result<super::Walk, AnyError> {
        let name = if entry {
            super::fab_rock::NAME
        } else {
            "RockySnowPile.glb"
        };
        let &Decoration {
            position: [x, z], ..
        } = self.groups[0]
            .iter()
            .find(|d| d.model.ends_with(name))
            .ok_or("missing requested Fab contact scan")?;
        let (dx, dz) = if entry { (-2.75, 1.48) } else { (3.72, 3.05) };
        let p = [x + dx, z + dz];
        let floor = self.floor(p).ok_or("invalid contact camera floor")?;
        let target = self.floor([x, z]).ok_or("invalid contact camera target")?;
        let mut walk = super::Walk::new(p, p, floor);
        walk.face([x, z]);
        walk.set_photo_pose(1.62, ((floor + 1.62 - target - 0.23) / dx.hypot(dz)).atan());
        Ok(walk)
    }

    // The intact scan and the fracture source use the exact same scene transform and atlas.
    pub(super) fn fab_rock(&self) -> Result<FabRockSource, AnyError> {
        let item = self.groups[0]
            .iter()
            .find(|d| d.model.ends_with(super::fab_rock::NAME))
            .ok_or("prepare EntradaRocaFab.glb before using --fab-fracture")?;
        let slots = self
            .prop_slots
            .as_ref()
            .and_then(|map| map.get(&item.model))
            .ok_or("Fab fracture requires the PBR prop atlas")?;
        let model = load_glb(&item.model)?;
        let textured = flatten(&model, Some(slots), false, false)?;
        let sampled = flatten(&model, None, false, false)?;
        let mut world = Mesh::default();
        self.append_prop(item, &textured, &mut world, false)?;
        Ok(FabRockSource {
            anchor: item.position,
            mesh: world,
            color_samples: sampled.vertices,
        })
    }

    fn append_prop(
        &self,
        item: &Decoration,
        model: &Mesh,
        mesh: &mut Mesh,
        apron: bool,
    ) -> Result<usize, AnyError> {
        let [x, z] = item.position;
        let y = self
            .terrain
            .atlas_ground_at(x.into(), z.into())
            .ok_or("invalid Nieves prop height")?;
        // Geometry is shared by both the fixed and the breakable versions.
        let base = mesh.vertices.len() as u32;
        let first = mesh.indices.len();
        let name = item
            .model
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let style = look::variation(name, item.position, self.polished);
        let (sin, cos) = style.turn.sin_cos();
        let turn = |x: f32, z: f32| [cos * x - sin * z, sin * x + cos * z];
        mesh.vertices.extend(model.vertices.iter().map(|v| {
            let mut out = *v;
            let p = [v[0], v[1], v[2]];
            let n = [v[3], v[4], v[5]];
            let ([px, py, pz], [ax, ay, az]) = if self.refuge_art && style.pine {
                look::crown(p, n, item.position)
            } else {
                (p, n)
            };
            let [dx, dz] = turn(px * style.scale[0], pz * style.scale[2]);
            let [nx, nz] = turn(ax / style.scale[0], az / style.scale[2]);
            let ny = ay / style.scale[1];
            let len = nx.hypot(ny).hypot(nz).max(0.0001);
            out[..6].copy_from_slice(&[
                x + dx,
                y + py * style.scale[1] - style.sink,
                z + dz,
                nx / len,
                ny / len,
                nz / len,
            ]);
            for t in &mut out[7..] {
                *t *= style.tint;
            }
            out
        }));
        mesh.indices.extend(model.indices.iter().map(|v| v + base));
        mesh.uvs
            .extend(model.uvs.iter().zip(&model.vertices).map(|(uv, v)| {
                let mut a = *uv;
                if style.pine {
                    // Leave the integer material ID untouched; only the crown can sway.
                    a[2] += 0.19 * (v[1] * 0.11).clamp(0.0, 1.0).powi(2);
                }
                a
            }));
        if self.fab_contact && super::scan_contact::eligible(name) {
            Ok(super::scan_contact::finish(
                self,
                mesh,
                base as usize,
                first,
                item.position,
                apron,
            ))
        } else {
            Ok(0)
        }
    }
}

#[derive(Deserialize)]
struct LocalModels {
    decorations: Vec<Decoration>,
}

fn add_fab(root: &Path, groups: &mut [Vec<Decoration>; 2]) -> Result<usize, AnyError> {
    const IMPORTS: &str = "Assets/Imported/Fab";
    let listing: LocalModels = read(root, Path::new("ProjectSettings/LocalModels.json"))?;
    let folder = root.join(IMPORTS).canonicalize()?;
    if !folder.starts_with(root) {
        return Err("Fab import folder escapes Nieves".into());
    }
    let mut seen = std::collections::HashSet::new();
    for mut item in listing.decorations {
        let name = item.model.file_name().and_then(|s| s.to_str());
        if item.model.parent() != Some(Path::new(IMPORTS))
            || !matches!(
                name,
                Some(
                    "SnowEmbankment.glb"
                        | "SnowPile.glb"
                        | "RockySnowPile.glb"
                        | "EntradaRocaFab.glb"
                        | "EntradaNieveFab.glb"
                )
            )
        {
            continue;
        }
        if !item
            .position
            .into_iter()
            .all(|v| (-100.0..=100.0).contains(&v))
        {
            return Err("Nieves Fab sample is outside the refuge fixture".into());
        }
        item.model = asset(root, &item.model)?;
        if item.model.parent() != Some(folder.as_path()) || !seen.insert(item.model.clone()) {
            return Err("Nieves Fab sample escaped its folder or was duplicated".into());
        }
        groups[0].push(item);
    }
    if seen.is_empty() {
        return Err("No prepared local Fab snow scans in Nieves".into());
    }
    Ok(seen.len())
}

fn trail_weight([px, pz]: [f32; 2], entries: &[[f32; 4]]) -> f32 {
    let mut nearest2: f32 = 1.75 * 1.75;
    for &[ax, az, bx, bz] in entries {
        if px < ax.min(bx) - 1.75
            || px > ax.max(bx) + 1.75
            || pz < az.min(bz) - 1.75
            || pz > az.max(bz) + 1.75
        {
            continue;
        }
        let [dx, dz] = [bx - ax, bz - az];
        let t =
            (((px - ax) * dx + (pz - az) * dz) / (dx * dx + dz * dz).max(0.001)).clamp(0.0, 1.0);
        let d2 = (px - ax - t * dx).powi(2) + (pz - az - t * dz).powi(2);
        nearest2 = nearest2.min(d2);
    }
    if nearest2 >= 1.75 * 1.75 {
        return 0.0;
    }
    let edge = ((nearest2.sqrt() - 0.72) / (1.75 - 0.72)).clamp(0.0, 1.0);
    1.0 - edge * edge * (3.0 - 2.0 * edge)
}

#[cfg(test)]
mod trail_tests {
    use super::*;

    #[test]
    fn trail_is_compacted_at_center_and_fades_at_both_edges() {
        let segments = [[0.0, 0.0, 0.0, 10.0]];
        assert_eq!(trail_weight([0.0, 5.0], &segments), 1.0);
        assert_eq!(trail_weight([1.8, 5.0], &segments), 0.0);
        let edge = trail_weight([1.1, 5.0], &segments);
        assert!(edge > 0.0 && edge < 1.0);
        assert_eq!(edge, trail_weight([-1.1, 5.0], &segments));
        assert_eq!(trail_weight([0.0, 5.0], &[]), 0.0);
    }
}

pub(super) fn flatten(
    model: &plusd_assets::Model,
    slots: Option<&[u16]>,
    refuge: bool,
    weathered_wood: bool,
) -> Result<Mesh, AnyError> {
    use super::refuge_art as art;
    if slots.is_some_and(|slots| slots.len() != model.parts.len()) {
        return Err("Nieves model changed after preparing its material atlas".into());
    }
    if model.skin.is_some() {
        return Err("Nieves expects unskinned static GLB models".into());
    }
    let nodes: Vec<_> = model
        .nodes
        .iter()
        .map(|n| Node {
            parent: n.parent,
            rest: Transform {
                translation: n.translation,
                rotation: n.rotation,
                scale: n.scale,
            },
        })
        .collect();
    let pose = plusd_animation::rest_pose(&nodes)?;
    let mut mesh = Mesh::default();
    for (part_index, part) in model.parts.iter().enumerate() {
        let slot = slots.map(|ids| ids[part_index]);
        let interior_kind = if refuge && slot.is_some() {
            art::interior_kind(part.material_name.as_deref())
        } else {
            None
        };
        if refuge && part.material_name.as_deref() == Some(art::ROOF_POWDER) {
            art::append_roof(&mut mesh, slot);
            continue;
        }
        let window = refuge && part.material_name.as_deref() == Some(art::GLAZING);
        let wood = if weathered_wood && slot.is_some() {
            art::wood_tone(part.material_name.as_deref())
        } else {
            None
        };
        let m = pose.get(part.node).ok_or("invalid Nieves GLB node")?;
        let first = part.indices.start as usize;
        let last = part.indices.end as usize;
        let mut remap = HashMap::new();
        let transform = |p: [f32; 3], w: f32| -> [f32; 3] {
            std::array::from_fn(|j| m[0][j] * p[0] + m[1][j] * p[1] + m[2][j] * p[2] + m[3][j] * w)
        };
        let enamel =
            slot.is_some() && refuge && part.material_name.as_deref() == Some("Forest enamel");
        let paper =
            slot.is_some() && refuge && part.material_name.as_deref() == Some("Weathered maps");
        let mut rebuilt_cup = false;
        let triangles = model
            .indices
            .get(first..last)
            .ok_or("invalid Nieves GLB part")?;
        let (triangles, remainder) = triangles.as_chunks::<3>();
        if !remainder.is_empty() {
            return Err("Nieves GLB part has incomplete triangles".into());
        }
        let corners = triangles.iter().flat_map(|triangle| {
            let cup = enamel
                && art::cup_triangle(std::array::from_fn(|j| {
                    let [x, y, z, ..] = model.vertices[triangle[j] as usize];
                    transform([x, y, z], 1.0)
                }));
            triangle.iter().map(move |&i| (i, cup))
        });
        for (index, cup) in corners {
            let i = index as usize;
            if cup {
                if !rebuilt_cup {
                    art::append_cup(
                        &mut mesh,
                        slot.expect("enamel atlas slot"),
                        model.uvs[i],
                        part.color,
                    );
                    rebuilt_cup = true;
                }
                continue;
            }
            let mapped = *remap.entry(i).or_insert_with(|| {
                let [x, y, z, nx, ny, nz] = model.vertices[i];
                let [x, y, z] = transform([x, y, z], 1.0);
                let [nx, ny, nz] = transform([nx, ny, nz], 0.0);
                let len = nx.hypot(ny).hypot(nz).max(0.0001);
                let tex = if slot.is_some() {
                    [1.0; 3]
                } else {
                    part.texture
                        .map_or([1.0; 3], |id| sample(&model.textures[id], model.uvs[i]))
                };
                let [r, g, b] = if window {
                    if x < 0.0 {
                        [0.65, 0.26, 0.073]
                    } else {
                        [0.82, 0.34, 0.115]
                    }
                } else if let Some(tone) = wood {
                    tone
                } else {
                    std::array::from_fn(|j| part.color[j] * tex[j] + part.emissive[j] * 0.35)
                };
                let next = mesh.vertices.len() as u32;
                let kind = if window {
                    if slot.is_some() {
                        let center = art::WINDOWS[usize::from(x >= 0.0)][0];
                        mesh.uvs
                            .push([(x - center) / 1.49 + 0.5, (y - 1.94) / 0.91 + 0.5, 0.0]);
                    }
                    art::WINDOW_KIND
                } else if wood.is_some() {
                    // Existing material payload, but in metres before the instance transform.
                    mesh.uvs.push([x, y, z]);
                    art::WOOD_KIND
                } else if let Some(slot) = slot {
                    let [u, v] = model.uvs[i];
                    mesh.uvs.push([u, v, f32::from(slot)]);
                    if paper
                        && (x - 1.96).abs() < 0.31
                        && (z + 1.01).abs() < 0.25
                        && (1.40..1.435).contains(&y)
                    {
                        434.0
                    } else if refuge && part.material_name.as_deref() == Some("Warm enamel lamp") {
                        38.0
                    } else {
                        interior_kind.unwrap_or(17.0)
                    }
                } else {
                    9.0
                };
                mesh.vertices
                    .push([x, y, z, nx / len, ny / len, nz / len, kind, r, g, b]);
                next
            });
            mesh.indices.push(mapped);
        }
    }
    Ok(mesh)
}

fn sample(image: &Texture, uv: [f32; 2]) -> [f32; 3] {
    let [w, h] = image.size;
    let wrap = |v: f32, mode: plusd_assets::Wrap| match mode {
        plusd_assets::Wrap::Clamp => v.clamp(0.0, 1.0),
        plusd_assets::Wrap::Repeat => v.rem_euclid(1.0),
        plusd_assets::Wrap::Mirror => 1.0 - (v.rem_euclid(2.0) - 1.0).abs(),
    };
    let x = ((wrap(uv[0], image.wrap[0]) * w as f32) as u32).min(w - 1);
    let y = ((wrap(uv[1], image.wrap[1]) * h as f32) as u32).min(h - 1);
    static SRGB: std::sync::LazyLock<[f32; 256]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|v| srgb(v as u8)));
    let table = &*SRGB;
    std::array::from_fn(|c| table[usize::from(image.rgba8[((y * w + x) * 4) as usize + c])])
}

fn srgb(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn asset(root: &Path, path: &Path) -> Result<PathBuf, AnyError> {
    let file = root.join(path).canonicalize()?;
    if file.starts_with(root) && file.is_file() {
        Ok(file)
    } else {
        Err("Nieves asset must be a file inside the project".into())
    }
}

fn read<T: serde::de::DeserializeOwned>(root: &Path, path: &Path) -> Result<T, AnyError> {
    let file = asset(root, path)?;
    if fs::metadata(&file)?.len() > 1_048_576 {
        return Err("Nieves JSON too large".into());
    }
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}
