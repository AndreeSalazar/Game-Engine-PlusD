//! Runtime fracture asset operations, retaining the parent asset contract.
use super::*;

impl Asset {
    pub(in super::super) fn look(&self) -> Option<&WallLook> {
        self.look.as_ref()
    }

    /// Slice the actual hull in its rest coordinates; GPU translation is applied later.
    /// A shared axis plane keeps both physics boxes disjoint before they move.
    pub(in super::super) fn prepare_cut(
        &self,
        id: usize,
        local_hit: Point,
        profiles: Profiles,
        power: f32,
    ) -> Option<LiveCut> {
        let p = self.fragments.get(id)?;
        let material = profiles.for_material(self.material());
        if self.fragments.len() >= MAX_PIECES
            || material.cuts == 0
            || power < material.chip_at * self.material.chip_multiplier()
            || !local_hit.iter().all(|v| v.is_finite())
        {
            return None;
        }
        let width = p.max[0] - p.min[0];
        let height = p.max[1] - p.min[1];
        let axes: &[usize] = match self.material {
            Surface::Wood => &[1], // split parallel to X grain, never saw across it
            _ if width >= height => &[0, 1],
            _ => &[1, 0],
        };
        let base: Vec<_> = p
            .faces
            .iter()
            .map(|f| Face {
                points: f.points.clone(),
                normal: f.normal,
                interior: f.inside,
            })
            .collect();
        for &axis in axes {
            let size = p.max[axis] - p.min[axis];
            let min_size = if matches!(self.material, Surface::Wood) {
                0.22
            } else {
                0.38
            };
            if size < min_size {
                continue;
            }
            let fraction = ((local_hit[axis] - p.min[axis]) / size).clamp(0.24, 0.76);
            for shift in [0.0, 0.057, -0.071, 0.118] {
                let plane = p.min[axis] + size * (fraction + shift).clamp(0.24, 0.76);
                if base
                    .iter()
                    .flat_map(|f| &f.points)
                    .any(|v| (v[axis] - plane).abs() < 0.00022)
                {
                    continue;
                }
                let [mut lo, mut hi] = [base.clone(), base.clone()];
                range(&mut lo, axis, p.min[axis], plane);
                range(&mut hi, axis, plane, p.max[axis]);
                let mut pieces = Vec::with_capacity(2);
                if append_fragment(&mut pieces, lo, false).is_err()
                    || append_fragment(&mut pieces, hi, false).is_err()
                {
                    continue;
                }
                let Ok(mut fragments): Result<[Fragment; 2], _> = pieces.try_into() else {
                    continue;
                };
                let sum = fragments.iter().map(|f| f.volume).sum::<f32>();
                if (sum - p.volume).abs() > p.volume * 0.001
                    || fragments.iter().any(|f| {
                        f.volume < p.volume * 0.08
                            || !f.faces.iter().any(|face| {
                                face.inside
                                    && face
                                        .points
                                        .iter()
                                        .all(|v| (v[axis] - plane).abs() < 0.00002)
                            })
                    })
                {
                    continue;
                }
                for frag in &mut fragments {
                    frag.live_planes.clone_from(&p.live_planes);
                    frag.oblique_planes.clone_from(&p.oblique_planes);
                    frag.spatial_planes.clone_from(&p.spatial_planes);
                    frag.live_planes.push((axis, plane));
                }
                return Some(LiveCut {
                    id,
                    fragments,
                    axis,
                    plane,
                    before_volume: p.volume,
                });
            }
        }
        None
    }
    pub(in super::super) fn prepare_cells(
        &self,
        parent: usize,
        hit: Point,
        profiles: Profiles,
        power: f32,
    ) -> Option<CellCut> {
        let p = self.fragments.get(parent)?;
        let profile = profiles.for_material(self.material.material());
        if !p.oblique_planes.is_empty()
            || profile.cuts == 0
            || power < profile.chip_at * self.material.chip_multiplier()
            || hit.iter().any(|v| !v.is_finite())
        {
            return None;
        }
        let n = match self.material {
            Surface::Wood => 3,
            Surface::Stone => 5,
            _ => 4,
        };
        if self.fragments.len() + n - 1 > MAX_PIECES {
            return None;
        }
        let [w, h, _] = sub(p.max, p.min);
        if w < 0.24 || h < 0.23 {
            return None;
        }
        let reference: Vec<_> = p
            .faces
            .iter()
            .map(|f| Face {
                points: f.points.clone(),
                normal: f.normal,
                interior: f.inside,
            })
            .collect();
        let b = Bounds {
            min: p.min,
            max: p.max,
        };
        let c = b.center();
        let anchor = [
            c[0] + (hit[0] - c[0]).clamp(-0.23 * w, 0.23 * w) * 0.74,
            c[1] + (hit[1] - c[1]).clamp(-0.23 * h, 0.23 * h) * 0.74,
        ];
        let hash = self.seed
            ^ ((parent as u32).wrapping_mul(0x9e37_79b9))
            ^ ((hit[0] * 136.0).round() as i32 as u32).rotate_left(9)
            ^ ((hit[1] * 139.0).round() as i32 as u32);
        let random = |v: u32| (mix_seed(v) >> 8) as f32 / 16_777_216.0;
        for attempt in 0..10u32 {
            let key = mix_seed(hash ^ attempt.wrapping_mul(0x85eb_ca6b));
            let phase = random(key) * std::f32::consts::TAU;
            let mut seeds = vec![anchor];
            for ring in 0..n - 1 {
                let k = mix_seed(key.wrapping_add(ring as u32 + 1));
                let phi = phase
                    + std::f32::consts::TAU * ring as f32 / (n - 1) as f32
                    + mix(-0.27, 0.27, random(k ^ 17));
                let radius = mix(0.31, 0.52, random(k ^ 38));
                let (s, d) = phi.sin_cos();
                seeds.push([
                    (anchor[0] + w * d * radius).clamp(p.min[0] + w * 0.06, p.max[0] - w * 0.06),
                    (anchor[1] + h * s * radius).clamp(p.min[1] + h * 0.06, p.max[1] - h * 0.06),
                ]);
            }
            let mut fragments = Vec::with_capacity(n);
            let mut hulls = Vec::with_capacity(n);
            for (i, &a) in seeds.iter().enumerate() {
                let mut faces = reference.clone();
                let mut planes = Vec::new();
                for (j, &other) in seeds.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let stretch = if self.material.material() == Material::Timber {
                        0.23
                    } else {
                        1.0
                    };
                    let mut normal = [(other[0] - a[0]) * stretch, other[1] - a[1], 0.0];
                    let len = normal[0].hypot(normal[1]);
                    if len < 0.010 {
                        faces.clear();
                        break;
                    }
                    normal[0] /= len;
                    normal[1] /= len;
                    let offset = dot(
                        normal,
                        [(a[0] + other[0]) * 0.5, (a[1] + other[1]) * 0.5, 0.0],
                    );
                    clip_convex(&mut faces, normal, offset);
                    planes.push([normal[0], normal[1], offset]);
                }
                if append_fragment(&mut fragments, faces, false).is_err() {
                    break;
                }
                let f = fragments.last_mut().expect("pushed");
                if f.volume < p.volume * 0.035 {
                    break;
                }
                f.live_planes.clone_from(&p.live_planes);
                f.oblique_planes = planes;
                let b = Bounds {
                    min: f.min,
                    max: f.max,
                };
                let Some(hull) = plusd_destruction::PrismHull::from_mesh(
                    f.faces.iter().flat_map(|f| f.points.iter().copied()),
                    b,
                ) else {
                    break;
                };
                hulls.push(hull);
            }
            let after = fragments.iter().map(|f| f.volume).sum::<f32>();
            if hulls.len() == n && (after - p.volume).abs() <= p.volume * 0.001 {
                return Some(CellCut {
                    parent,
                    fragments,
                    hulls,
                    seeds,
                    before: p.volume,
                });
            }
        }
        None
    }

    pub(in super::super) fn commit_cells(
        &mut self,
        cut: CellCut,
        ids: &[usize],
    ) -> serde_json::Value {
        let volumes: Vec<_> = cut.fragments.iter().map(|f| f.volume).collect();
        let b: Vec<_> = cut
            .fragments
            .iter()
            .map(|f| Bounds {
                min: f.min,
                max: f.max,
            })
            .collect();
        let overlaps = b
            .iter()
            .enumerate()
            .map(|(i, a)| b[i + 1..].iter().filter(|&c| a.overlaps(*c)).count())
            .sum::<usize>();
        let surfaces = cut
            .fragments
            .iter()
            .flat_map(|f| &f.faces)
            .filter(|f| f.inside && f.normal[0].abs() > 0.07 && f.normal[1].abs() > 0.07)
            .count();
        for (id, child) in ids.iter().copied().zip(cut.fragments) {
            if id == cut.parent {
                self.fragments[id] = child;
            } else {
                debug_assert_eq!(id, self.fragments.len());
                self.fragments.push(child);
            }
        }
        serde_json::json!({"mode":"voronoi_xy","parent":cut.parent,"children":ids,
            "cell_sites_xy":cut.seeds,"source_volume_m3":cut.before,"child_volumes_m3":volumes,
            "overlapping_envelopes":overlaps,"oblique_cap_faces":surfaces})
    }

    pub(in super::super) fn commit_cut(
        &mut self,
        cut: LiveCut,
        new_id: usize,
    ) -> serde_json::Value {
        debug_assert_eq!(self.fragments.len(), new_id);
        let [lo, hi] = cut.fragments;
        let info = serde_json::json!({"parent":cut.id,"created":new_id,"axis":cut.axis,
            "plane_m":cut.plane,"source_volume_m3":cut.before_volume,
            "child_volumes_m3":[lo.volume,hi.volume]});
        self.fragments[cut.id] = lo;
        self.fragments.push(hi);
        info
    }

    #[cfg(test)]
    pub(super) fn generate_pair(
        project: &Path,
        world_seed: u32,
        seed_override: Option<u32>,
    ) -> Result<[Asset; 2], AnyError> {
        Self::generate_pair_for_material(project, world_seed, seed_override, None)
    }

    pub(in super::super) fn generate_pair_for_material(
        project: &Path,
        world_seed: u32,
        seed_override: Option<u32>,
        material: Option<Material>,
    ) -> Result<[Asset; 2], AnyError> {
        let (recipe, faces, exterior) = wall_source(project)?;
        let surface = material.map(Surface::from).unwrap_or(recipe.material);
        let exterior = surface.exterior(exterior);
        let base = seed_override.unwrap_or(world_seed ^ recipe.seed);
        let build = |index: u32| {
            let key = mix_seed(base ^ index.wrapping_mul(0xa24b_aed5));
            let cells = recipe.rows * recipe.columns;
            let budget = (cells + usize::try_from(key % 7).unwrap_or(0)).clamp(8, 48);
            procedural(&faces, exterior, surface, key, budget)
        };
        Ok([build(0)?, build(1)?])
    }

    pub(in super::super) fn material(&self) -> Material {
        self.material.material()
    }

    pub(in super::super) fn signature(&self) -> (u32, u64) {
        let mut digest = 0xcbf2_9ce4_8422_2325_u64;
        for f in &self.fragments {
            for x in f.min.into_iter().chain(f.max) {
                digest = (digest ^ u64::from(x.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        (self.seed, digest)
    }

    pub(in super::super) fn load(project: &Path) -> Result<Self, AnyError> {
        let root = project.canonicalize()?;
        let path = root
            .join("Assets/Fracture/Muro.baked.json")
            .canonicalize()?;
        if !path.starts_with(&root) {
            return Err("cooked fracture must stay inside the project".into());
        }
        let result: Self = serde_json::from_slice(&read(&path, LIMIT)?)?;
        result.validate()?;
        Ok(result)
    }
    pub(super) fn validate(&self) -> Result<(), AnyError> {
        if self.version != 1
            || !(2..=MAX_PIECES).contains(&self.fragments.len())
            || !self.exterior.iter().all(|v| (0.0..=1.0).contains(v))
            || self.joints.len() > self.fragments.len() * 8
            || self.joints.iter().any(|&[a, b]| {
                a >= b
                    || b >= self.fragments.len()
                    || !touches(&self.fragments[a], &self.fragments[b])
            })
            || self.interior_count() == 0
        {
            return Err("invalid cooked fracture header or joints".into());
        }
        for f in &self.fragments {
            if f.faces.is_empty()
                || f.faces.len() > MAX_SOURCE_FACES + 4
                || !(0..3).all(|i| {
                    (-16.001..=16.001).contains(&f.min[i])
                        && (-16.001..=16.001).contains(&f.max[i])
                        && f.min[i] < f.max[i]
                })
                || f.faces.iter().any(|p| {
                    !(3..=MAX_SOURCE_FACES).contains(&p.points.len())
                        || !(0.999..=1.001).contains(&dot(p.normal, p.normal))
                        || p.points.iter().any(|p| {
                            (0..3).any(|i| !(f.min[i] - 0.0001..=f.max[i] + 0.0001).contains(&p[i]))
                        })
                })
                || !welded_closed(f.faces.iter().map(|p| p.points.as_slice()))
            {
                return Err("invalid cooked fracture mesh".into());
            }
            let b = Bounds {
                min: f.min,
                max: f.max,
            };
            let mesh_bounds = bounds(f.faces.iter().flat_map(|p| &p.points));
            let volume = signed_volume(&f.faces, b.center());
            if b != mesh_bounds || volume <= 0.0 || (f.volume - volume).abs() > volume * 0.001 {
                return Err("cooked fracture bounds or volume disagree with the mesh".into());
            }
        }
        self.structure([0.0; 3], Profiles::default())?;
        Ok(())
    }
    pub(in super::super) fn restore_rigid(
        &mut self,
        base: &Self,
        saved: &plusd_destruction::RigidCheckpoint,
        origin: Point,
        profiles: Profiles,
    ) -> Option<Structure> {
        if self.version != base.version
            || self.seed != base.seed
            || self.material() != base.material()
            || self.joints != base.joints
            || self.exterior != base.exterior
            || !(base.fragments.len()..=MAX_PIECES).contains(&self.fragments.len())
        {
            return None;
        }
        let outer = base.intact_bounds([0.0; 3]);
        for f in &self.fragments {
            if f.faces.is_empty()
                || f.faces.len() > MAX_SOURCE_FACES + 4
                || f.spatial_planes.len() > MAX_SOURCE_FACES
                || f.spatial_planes.iter().any(|p| {
                    !(0.999..=1.001).contains(&p[..3].iter().map(|x| x * x).sum::<f32>())
                        || !(-32.0..=32.0).contains(&p[3])
                })
                || !(0..3).all(|i| {
                    f.min[i] >= outer.min[i] - 0.0002
                        && f.max[i] <= outer.max[i] + 0.0002
                        && f.min[i] < f.max[i]
                })
                || f.faces.iter().any(|p| {
                    !(3..=MAX_SOURCE_FACES).contains(&p.points.len())
                        || !(0.999..=1.001).contains(&dot(p.normal, p.normal))
                        || p.points.iter().any(|p| {
                            (0..3).any(|i| !(f.min[i] - 0.0001..=f.max[i] + 0.0001).contains(&p[i]))
                        })
                })
            {
                return None;
            }
            let b = Bounds {
                min: f.min,
                max: f.max,
            };
            if bounds(f.faces.iter().flat_map(|p| &p.points)) != b {
                return None;
            }
        }
        let parts = self
            .fragments
            .iter()
            .zip(self.rigid_hulls()?)
            .map(|(f, hull)| {
                (
                    CookedPiece {
                        bounds: Bounds {
                            min: f.min,
                            max: f.max,
                        }
                        .translated(origin),
                        volume: f.volume,
                        anchored: f.anchored,
                    },
                    hull,
                )
            })
            .collect();
        let state = Structure::from_rigid_checkpoint(
            saved,
            parts,
            &base.joints,
            base.material(),
            profiles,
            base.signature().0,
        )?;
        self.look.clone_from(&base.look);
        Some(state)
    }

    pub(in super::super) fn intact_bounds(&self, origin: Point) -> Bounds {
        Bounds {
            min: std::array::from_fn(|i| {
                origin[i]
                    + self
                        .fragments
                        .iter()
                        .map(|f| f.min[i])
                        .fold(f32::INFINITY, f32::min)
            }),
            max: std::array::from_fn(|i| {
                origin[i]
                    + self
                        .fragments
                        .iter()
                        .map(|f| f.max[i])
                        .fold(f32::NEG_INFINITY, f32::max)
            }),
        }
    }

    pub(in super::super) fn fragment_count(&self) -> usize {
        self.fragments.len()
    }

    pub(in super::super) fn interior_count(&self) -> usize {
        self.fragments
            .iter()
            .flat_map(|p| &p.faces)
            .filter(|p| p.inside)
            .count()
    }
    pub(in super::super) fn structure(
        &self,
        origin: Point,
        profiles: Profiles,
    ) -> Result<Structure, AnyError> {
        let parts: Vec<_> = self
            .fragments
            .iter()
            .map(|f| CookedPiece {
                bounds: Bounds {
                    min: f.min,
                    max: f.max,
                },
                volume: f.volume,
                anchored: f.anchored,
            })
            .collect();
        Structure::from_cooked(&parts, &self.joints, self.material(), profiles, origin)
            .ok_or_else(|| "invalid baked fracture support or collision proxies".into())
    }
    pub(in super::super) fn load_structure(
        &self,
        origin: Point,
        profiles: Profiles,
        strength: f64,
    ) -> Result<Structure, AnyError> {
        let parts: Vec<_> = self
            .fragments
            .iter()
            .map(|f| CookedPiece {
                bounds: Bounds {
                    min: f.min,
                    max: f.max,
                },
                volume: f.volume,
                anchored: f.anchored,
            })
            .collect();
        let (ids, areas): (Vec<_>, Vec<_>) = self
            .joints
            .iter()
            .filter_map(|&[a, b]| {
                let area = support_face_area(&self.fragments[a], &self.fragments[b]);
                (area > 1.0e-5).then_some(([a, b], area))
            })
            .unzip();
        Structure::from_cooked(&parts, &ids, self.material(), profiles, origin)
            .and_then(|s| s.with_support_areas(strength, Some(&areas)))
            .ok_or_else(|| "could not build a grounded structural graph from wall faces".into())
    }

    /// Horizontal projection of exterior faces carrying downward pressure.
    /// Excludes internal surfaces, so a roof is not counted once per layer.
    pub(in super::super) fn support_pressure_areas(
        &self,
    ) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.fragments
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.anchored)
            .map(|(i, f)| {
                let area = f
                    .faces
                    .iter()
                    .filter(|p| !p.inside && p.normal[1] > 0.0001)
                    .map(|p| {
                        p.points
                            .iter()
                            .zip(p.points.iter().cycle().skip(1))
                            .map(|(a, b)| {
                                f64::from(a[0]) * f64::from(b[2])
                                    - f64::from(a[2]) * f64::from(b[0])
                            })
                            .sum::<f64>()
                            .abs()
                            * 0.5
                    })
                    .sum();
                (i, area)
            })
    }

    pub(in super::super) fn detailed(&self, profiles: Profiles) -> bool {
        profiles.for_material(self.material()).cuts > 0
    }
    pub(super) fn break_faces(&self, id: usize, piece: &Fragment, profiles: Profiles) -> Vec<Face> {
        let mut faces: Vec<_> = piece
            .faces
            .iter()
            .map(|p| Face {
                points: p.points.clone(),
                normal: p.normal,
                interior: p.inside,
            })
            .collect();
        let profile = profiles.for_material(self.material());
        let center = Bounds {
            min: piece.min,
            max: piece.max,
        }
        .center();
        let half = std::array::from_fn::<_, 3, _>(|i| (piece.max[i] - piece.min[i]) * 0.5);
        let seed = self
            .seed
            .wrapping_add((id as u32).wrapping_mul(0x9e37_79b9));
        for step in 0..u32::from(profile.cuts.min(4)) {
            let hash = seed.rotate_left(step * 7).wrapping_mul(0x85eb_ca6b);
            let signs = (hash >> 21) ^ step;
            let direction = match self.material {
                Surface::Wood => [0.075, 1.0, 0.38],
                Surface::Stone => match step % 3 {
                    0 => [1.0, 0.52, 0.89],
                    1 => [0.55, 1.0, 0.71],
                    _ => [0.83, 0.87, 0.62],
                },
                _ => [1.0, 0.92, 0.67],
            };
            let n = std::array::from_fn(|i| {
                if signs & (1 << i) == 0 {
                    direction[i] / half[i]
                } else {
                    -direction[i] / half[i]
                }
            });
            let reach = direction.iter().sum::<f32>();
            let cut = reach * (1.0 - profile.depth * (0.82 - step as f32 * 0.10));
            clip_convex(&mut faces, n, dot(n, center) + cut);
        }
        faces
    }
    pub(in super::super) fn mesh(
        &self,
        origin: Point,
        profiles: Profiles,
        detail: bool,
    ) -> (Vec<[f32; 10]>, Vec<u32>) {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let inside = profiles.for_material(self.material()).interior;
        for (id, piece) in self.fragments.iter().enumerate() {
            let faces = if detail && piece.spatial_planes.is_empty() {
                self.break_faces(id, piece, profiles)
            } else {
                piece
                    .faces
                    .iter()
                    .map(|p| Face {
                        points: p.points.clone(),
                        normal: p.normal,
                        interior: p.inside,
                    })
                    .collect()
            };
            for face in &faces {
                let fresh = face.interior
                    && (piece.live_planes.iter().any(|&(axis, plane)| {
                        face.points
                            .iter()
                            .all(|p| (p[axis] - plane).abs() < 0.00002)
                    }) || piece.oblique_planes.iter().any(|&[a, b, offset]| {
                        face.points
                            .iter()
                            .all(|p| (p[0] * a + p[1] * b - offset).abs() < 0.00004)
                    }) || piece.spatial_planes.iter().any(|&[a, b, c, offset]| {
                        face.points
                            .iter()
                            .all(|p| (dot(*p, [a, b, c]) - offset).abs() < 0.00009)
                    }));
                let tint = if fresh {
                    inside.map(|v| (v * 1.24 + 0.025).min(1.0))
                } else if face.interior {
                    inside
                } else {
                    self.exterior
                };
                let tag = match (detail, face.interior) {
                    (false, false) => 40.0,
                    (false, true) => 168.0,
                    (true, false) => 104.0,
                    (true, true) => 232.0,
                };
                let tag = tag + id as f32 + self.material.finish();
                let finish = |p: Point| {
                    [
                        p[0] + origin[0],
                        p[1] + origin[1],
                        p[2] + origin[2],
                        face.normal[0],
                        face.normal[1],
                        face.normal[2],
                        tag,
                        tint[0],
                        tint[1],
                        tint[2],
                    ]
                };
                let first = vertices.len() as u32;
                let count = face.points.len() as u32;
                // A centroid fan preserves collinear boundary subdivisions in cut caps.
                let center = std::array::from_fn(|i| {
                    face.points.iter().map(|p| p[i]).sum::<f32>() / count as f32
                });
                vertices.push(finish(center));
                vertices.extend(face.points.iter().map(|&p| finish(p)));
                for i in 0..count {
                    indices.extend([first, first + 1 + i, first + 1 + (i + 1) % count]);
                }
            }
        }
        (vertices, indices)
    }
}
