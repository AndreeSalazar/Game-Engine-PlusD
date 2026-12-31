//! Optional CPU selection of imported local lights. Renderer owns all active slots.
use super::Coast;
use plusd_vulkan::Present;
use plusd_window::Window;
use serde::Deserialize;
use std::{error::Error, fs::File, io::Read, path::Path};

mod spatial;
use spatial::Grid;

#[derive(Clone, Deserialize)]
pub(super) struct ScenePointLight {
    pub(super) position: [f32; 3],
    pub(super) radius: f32,
    pub(super) color: [f32; 3],
    pub(super) lumens: f32,
    pub(super) shadow: Option<LightShadow>,
    pub(super) area: Option<AreaShape>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AreaShape {
    #[serde(default)]
    shape: AreaKind,
    pub(super) direction: [f32; 3],
    pub(super) right: [f32; 3],
    pub(super) size: [f32; 2],
}
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AreaKind {
    #[default]
    Rectangle,
    Disk,
    Ellipse,
}
impl AreaShape {
    pub(super) fn packet(&self) -> [[f32; 4]; 2] {
        let [x, y, z] = self.direction;
        let [rx, ry, rz] = self.right;
        let sign = if matches!(self.shape, AreaKind::Rectangle) {
            1.0
        } else {
            -1.0
        };
        [
            [x, y, z, self.size[0] * 0.5 * sign],
            [rx, ry, rz, self.size[1] * 0.5],
        ]
    }
    fn valid(&self) -> bool {
        let dot = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        self.direction
            .iter()
            .chain(&self.right)
            .all(|v| v.is_finite())
            && self.size.iter().all(|v| (0.01..=128.0).contains(v))
            && (!matches!(self.shape, AreaKind::Disk)
                || (self.size[0] - self.size[1]).abs() < 0.0001)
            && (0.99..=1.01).contains(&dot(self.direction, self.direction))
            && (0.99..=1.01).contains(&dot(self.right, self.right))
            && dot(self.direction, self.right).abs() <= 0.005
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct LightShadow {
    pub(super) direction: [f32; 3],
    pub(super) half_angle_degrees: f32,
}

const MAX_POOL: usize = 256;
const MAX_ACTIVE: usize = 8;
const MAX_BYTES: u64 = 256 * 1024;
type Vec3 = [f32; 3];

#[derive(Deserialize)]
#[serde(untagged)]
enum Recipe {
    Legacy(Vec<ScenePointLight>),
    Adaptive(Pool),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pool {
    version: u32,
    selection: Selection,
    lights: Vec<ScenePointLight>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Selection {
    Adaptive,
    Spatial,
}

impl ScenePointLight {
    fn valid(&self, adaptive: bool) -> bool {
        self.radius.is_finite()
            && self.radius > 0.0
            && self.lumens.is_finite()
            && self.lumens >= 0.0
            && self
                .area
                .as_ref()
                .is_none_or(|a| a.valid() && self.shadow.is_none())
            && self.position.iter().all(|v| v.is_finite())
            && self.color.iter().all(|v| v.is_finite() && *v >= 0.0)
            && (!adaptive
                || (self.shadow.is_none()
                    && (0.15..=64.0).contains(&self.radius)
                    && self.lumens <= 50_000.0
                    && self.color.iter().all(|v| *v <= 1.0)
                    && self.position.iter().all(|v| v.abs() <= 1_000_000.0)))
    }
    fn packet(&self) -> [[f32; 4]; 2] {
        let [x, y, z] = self.position;
        let [r, g, b] = self.color;
        [[x, y, z, self.radius], [r, g, b, self.lumens]]
    }
    fn shape(&self) -> [[f32; 4]; 2] {
        self.area.as_ref().map_or([[0.; 4]; 2], AreaShape::packet)
    }
    fn score(&self, p: Vec3) -> f32 {
        // Approximate the shader's distance/radius term and finite one-sided
        // emitter geometry. No receiver normal or geometry visibility is known.
        let mut offset = sub(p, self.position);
        let mut variance = 0.;
        let mut factor = 1.;
        if let Some(a) = &self.area {
            let up = cross(a.direction, a.right);
            let half = [a.size[0] * 0.5, a.size[1] * 0.5];
            let mut local = [dot(offset, a.right), dot(offset, up)];
            if matches!(a.shape, AreaKind::Rectangle) {
                for i in 0..2 {
                    local[i] = local[i].clamp(-half[i], half[i]);
                }
                variance = (half[0] * half[0] + half[1] * half[1]) / 3.;
            } else {
                let scale = (local[0] / half[0]).hypot(local[1] / half[1]).max(1.);
                local = local.map(|v| v / scale);
                variance = (half[0] * half[0] + half[1] * half[1]) / 4.;
            }
            offset = std::array::from_fn(|i| offset[i] - a.right[i] * local[0] - up[i] * local[1]);
            factor = 4. * (dot(a.direction, offset) / dot(offset, offset).max(0.04).sqrt()).max(0.);
        }
        let d2 = dot(offset, offset);
        let edge = (1. - d2 / (self.radius * self.radius)).max(0.);
        let luma = dot(self.color, [0.2126, 0.7152, 0.0722]);
        let score = self.lumens * luma * edge * edge * factor / (d2 + variance).max(0.25);
        if score.is_finite() { score } else { 0. }
    }
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Vec3, b: Vec3) -> f32 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[derive(Clone, Copy)]
struct ViewHint {
    basis: [[f32; 3]; 4],
    focal: f32,
    aspect: f32,
    water: Option<f32>,
}
impl ViewHint {
    fn valid(self) -> bool {
        self.basis.iter().flatten().all(|v| v.is_finite())
            && (0.2..=12.).contains(&self.focal)
            && (0.5..=4.).contains(&self.aspect)
            && self.water.is_none_or(f32::is_finite)
    }
    fn similar(self, old: Self) -> bool {
        dot(
            sub(self.basis[0], old.basis[0]),
            sub(self.basis[0], old.basis[0]),
        ) < 0.64
            && (1..4).all(|i| dot(self.basis[i], old.basis[i]) > 0.98)
            && (self.focal - old.focal).abs() < 0.02 * old.focal
            && (self.aspect - old.aspect).abs() < 0.01
            && self.water == old.water
    }
    fn point(self, d: f32, x: f32, y: f32) -> Vec3 {
        std::array::from_fn(|i| {
            self.basis[0][i]
                + self.basis[3][i] * d
                + self.basis[1][i] * x * d * self.aspect / self.focal
                + self.basis[2][i] * y * d / self.focal
        })
    }
    fn samples(self) -> Vec<(Vec3, f32, bool)> {
        let mut samples = Vec::with_capacity(24);
        let [x, y, z] = self.basis[0];
        samples.extend([
            (self.basis[0], 1., true),
            ([x, y - 1.25, z], 1., true),
            (self.point(4., 0., 0.), 1., true),
            (self.point(8., 0., 0.), 1., true),
        ]);
        for (d, w) in [(12., 0.85), (26., 0.55)] {
            for (x, y) in [(0., 0.), (-0.72, 0.), (0.72, 0.), (0., 0.55), (0., -0.55)] {
                samples.push((self.point(d, x, y), w, false));
            }
        }
        // A mirror observer is a demand hint; never allocate a second set.
        if let Some(level) = self.water {
            let mut mirror = self;
            mirror.basis[0][1] = 2. * level - mirror.basis[0][1];
            for a in &mut mirror.basis[1..] {
                a[1] = -a[1];
            }
            for d in [12., 26.] {
                for x in [-0.72, 0., 0.72] {
                    let p = mirror.point(d, x, 0.);
                    if p[1] >= level {
                        samples.push((p, 0.65, false));
                    }
                }
            }
        }
        samples
    }
}

pub(super) struct Adaptive {
    pool: Vec<ScenePointLight>,
    active: Vec<usize>,
    last: Option<(Vec3, Vec3)>,
    last_view: Option<ViewHint>,
    spatial: Option<Grid>,
}
impl Adaptive {
    fn selected(&self) -> Vec<ScenePointLight> {
        self.active
            .iter()
            .map(|&id| self.pool[id].clone())
            .collect()
    }
    fn candidate_flags(&self, samples: impl Iterator<Item = Vec3>) -> Option<Vec<bool>> {
        self.spatial.as_ref().map(|grid| grid.candidates(samples))
    }
    // No competition for slots: a receiver, not the camera, determines
    // whether the light contributes. Keep even out-of-frustum sources
    // resident; they may light the floor, a wall or a reflection.
    fn retain_all_if_fits(&mut self) -> Option<bool> {
        if self.pool.len() > MAX_ACTIVE {
            return None;
        }
        let changed = self.active.iter().copied().ne(0..self.pool.len());
        if changed {
            self.active = (0..self.pool.len()).collect();
        }
        Some(changed)
    }
    fn rank(&mut self, samples: &[Vec3]) -> bool {
        if let Some(changed) = self.retain_all_if_fits() {
            return changed;
        }
        let flags = self.candidate_flags(samples.iter().copied());
        let mut scored: Vec<_> = self
            .pool
            .iter()
            .enumerate()
            .filter_map(|(id, light)| {
                if flags.as_ref().is_some_and(|f| !f[id]) {
                    return None;
                }
                let score = samples.iter().map(|&p| light.score(p)).fold(0., f32::max);
                (score > 0.)
                    .then_some((id, score * if self.active.contains(&id) { 1.2 } else { 1. }))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut next: Vec<_> = scored.iter().take(MAX_ACTIVE).map(|v| v.0).collect();
        // Stable index order, so ranking changes alone never reorder GPU slots.
        next.sort_unstable();
        if next == self.active {
            return false;
        }
        self.active = next;
        true
    }
    fn update(&mut self, eye: Vec3, forward: Vec3) -> bool {
        if let Some(changed) = self.retain_all_if_fits() {
            return changed;
        }
        if eye.iter().chain(&forward).any(|v| !v.is_finite()) {
            return false;
        }
        if self
            .last
            .is_some_and(|(p, f)| dot(sub(eye, p), sub(eye, p)) < 0.64 && dot(f, forward) > 0.98)
        {
            return false;
        }
        self.last = Some((eye, forward));
        let ahead = |d: f32| std::array::from_fn(|i| eye[i] + forward[i] * d);
        let [x, y, z] = eye;
        let [ax, ay, az] = ahead(5.);
        self.rank(&[
            eye,
            [x, y - 1.25, z],
            ahead(5.),
            [ax, ay - 1.25, az],
            ahead(10.),
        ])
    }
    /// Bounded heuristic for the eight resident slots. Near lights reserve
    /// at most two seats; other seats admit lateral, upper and reflected demand.
    fn update_view(&mut self, hint: ViewHint) -> bool {
        if let Some(changed) = self.retain_all_if_fits() {
            return changed;
        }
        if !hint.valid() {
            self.last_view = None;
            return self.update(hint.basis[0], hint.basis[3]);
        }
        if self.last_view.is_some_and(|old| hint.similar(old)) {
            return false;
        }
        self.last_view = Some(hint);
        let samples = hint.samples();
        let flags = self.candidate_flags(samples.iter().map(|v| v.0));
        let mut scores: Vec<_> = self
            .pool
            .iter()
            .enumerate()
            .filter_map(|(id, light)| {
                if flags.as_ref().is_some_and(|f| !f[id]) {
                    return None;
                }
                let mut best = 0.0f32;
                let mut near = 0.0f32;
                for &(p, weight, critical) in &samples {
                    let s = light.score(p);
                    best = best.max(s * weight);
                    if critical {
                        near = near.max(s);
                    }
                }
                let stable = if self.active.contains(&id) { 1.2 } else { 1. };
                (best > 0.).then_some((id, best * stable, near * stable))
            })
            .collect();
        scores.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        let mut next: Vec<_> = scores
            .iter()
            .filter(|v| v.2 > 0.)
            .take(2)
            .map(|v| v.0)
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for &(id, _, _) in &scores {
            if next.len() == MAX_ACTIVE {
                break;
            }
            if !next.contains(&id) {
                next.push(id);
            }
        }
        next.sort_unstable();
        if next == self.active {
            return false;
        }
        self.active = next;
        true
    }
    pub(super) fn spatial_report(&self) -> Option<serde_json::Value> {
        self.spatial.as_ref().map(Grid::report)
    }
    pub(super) fn count(&self) -> usize {
        self.pool.len()
    }
}

fn parse(
    bytes: &[u8],
    origin: Vec3,
) -> Result<(Vec<ScenePointLight>, Option<Adaptive>), Box<dyn Error>> {
    match serde_json::from_slice::<Recipe>(bytes)? {
        Recipe::Legacy(lights) => {
            if bytes.len() > 65_536
                || lights.len() > MAX_ACTIVE
                || lights.iter().any(|l| !l.valid(false))
            {
                return Err("luces locales invalidas".into());
            }
            Ok((lights, None))
        }
        Recipe::Adaptive(pool) => {
            let spatial = matches!(pool.selection, Selection::Spatial);
            if pool.version != 1
                || pool.lights.len() > MAX_POOL
                || pool.lights.iter().any(|l| !l.valid(true))
            {
                return Err(
                    "pool adaptive invalido; version 1, maximo 256, sin sombras locales por luz"
                        .into(),
                );
            }
            let grid = spatial.then(|| Grid::build(&pool.lights, origin));
            let mut state = Adaptive {
                pool: pool.lights,
                active: Vec::new(),
                last: None,
                last_view: None,
                spatial: grid,
            };
            let [x, y, z] = origin;
            state.rank(&[[x, y, z], [x, y + 1.3, z]]);
            Ok((state.selected(), Some(state)))
        }
    }
}
pub(super) fn load(
    scene: &Path,
    origin: Vec3,
) -> Result<(Vec<ScenePointLight>, Option<Adaptive>), Box<dyn Error>> {
    let path = scene.with_extension("lights.json");
    if !path.exists() {
        return Ok((Vec::new(), None));
    }
    let directory = scene
        .canonicalize()?
        .parent()
        .ok_or("escena sin directorio")?
        .to_owned();
    let file = path.canonicalize()?;
    if !file.starts_with(directory) {
        return Err("archivo de luces fuera del sector".into());
    }
    let mut bytes = Vec::new();
    File::open(file)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("archivo de luces demasiado grande".into());
    }
    parse(&bytes, origin)
}
impl Coast {
    pub(super) fn install_clustered_lights(
        &self,
        present: &mut Present<Window>,
    ) -> Result<(), Box<dyn Error>> {
        if std::env::var_os("PLUSD_CLUSTERED_LIGHTS").is_none_or(|v| v != "1") {
            return Ok(());
        }
        let Some(state) = &self.adaptive_lights else {
            return Ok(());
        };
        let Some((origin, masks)) = state.spatial.as_ref().and_then(Grid::gpu_window) else {
            return Ok(());
        };
        if state.pool.is_empty() {
            return Ok(());
        }
        let lights: Vec<_> = state.pool.iter().map(ScenePointLight::packet).collect();
        let shapes: Vec<_> = state.pool.iter().map(ScenePointLight::shape).collect();
        present.set_clustered_local_lights(origin, &lights, &shapes, &masks)?;
        eprintln!(
            "CLUSTERED_LIGHTS direct surface: {} sources, 256 cells, fixed window origin={origin:?}",
            lights.len()
        );
        Ok(())
    }
    pub(crate) fn update_lights(
        &mut self,
        basis: [[f32; 3]; 4],
        focal: f32,
        present: &mut Present<Window>,
    ) -> Result<(), Box<dyn Error>> {
        let use_view = std::env::var_os("PLUSD_LIGHT_VIEW").is_some_and(|v| v == "1");
        let hint = if use_view {
            let [w, h] = present.extent();
            Some(ViewHint {
                basis,
                focal,
                aspect: w as f32 / h.max(1) as f32,
                water: present.planar_water_level(),
            })
        } else {
            None
        };
        if let Some(state) = &mut self.adaptive_lights
            && match hint {
                Some(h) => state.update_view(h),
                None => state.update(basis[0], basis[3]),
            }
        {
            let next = state.selected();
            let packets: Vec<_> = next.iter().map(ScenePointLight::packet).collect();
            let shapes: Vec<_> = next.iter().map(ScenePointLight::shape).collect();
            present.set_adaptive_local_lights(&packets, &shapes)?;
            self.local_lights = next;
            eprintln!(
                "PlusD adaptive lights: active={}/{} ids={:?}",
                self.local_lights.len(),
                state.pool.len(),
                state.active
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn point(x: f32) -> ScenePointLight {
        ScenePointLight {
            position: [x, 3., 0.],
            radius: 12.,
            color: [1.; 3],
            lumens: 400.,
            area: None,
            shadow: None,
        }
    }
    #[test]
    fn spatial_opt_in_preserves_director_selection_across_camera_path() {
        let lights=(0..48).map(|i|serde_json::json!({"position":[(i%8) as f32*2.-8.,3.,(i/8) as f32*6.-30.],"radius":9.,"color":[1,0.7,0.6],"lumens":100+i})).collect::<Vec<_>>();
        let state = |selection| {
            parse(
                &serde_json::to_vec(
                    &serde_json::json!({"version":1,"selection":selection,"lights":lights}),
                )
                .unwrap(),
                [0.; 3],
            )
            .unwrap()
            .1
            .unwrap()
        };
        let mut normal = state("adaptive");
        let mut grouped = state("spatial");
        assert!(normal.spatial_report().is_none());
        let info = grouped.spatial_report().unwrap();
        assert_eq!(info["gpu_clustered"], false);
        assert!(info["window"]["cells_over_eight"].as_u64().unwrap() > 0);
        for x in -10..10 {
            let hint = ViewHint {
                basis: [
                    [x as f32 * 3., 2., 0.],
                    [1., 0., 0.],
                    [0., 1., 0.],
                    [0., 0., -1.],
                ],
                focal: 1.,
                aspect: 16. / 9.,
                water: Some(0.),
            };
            assert_eq!(normal.update_view(hint), grouped.update_view(hint));
            assert_eq!(normal.active, grouped.active);
        }
    }
    #[test]
    fn eight_authored_lights_remain_resident_through_turns_and_travel() {
        // Patio-style layout, two rows and practicals. The entire authored
        // bank fits in the renderer: no camera sample can justify eviction.
        let positions = [
            [-9., 3., 15.],
            [-9., 3., 0.],
            [-9., 3., -15.],
            [9., 3., 15.],
            [9., 3., 0.],
            [9., 3., -15.],
            [-3., 3., 12.],
            [3., 3., 7.],
        ];
        let lights = positions
            .iter()
            .map(|p| {
                serde_json::json!({
                    "position":p, "radius":9., "color":[0.1,0.8,1.0], "lumens":950.
                })
            })
            .collect::<Vec<_>>();
        for selection in ["adaptive", "spatial"] {
            let (_, mut state) = parse(
                &serde_json::to_vec(&serde_json::json!({
                    "version":1,"selection":selection,"lights":lights
                }))
                .unwrap(),
                [0.; 3],
            )
            .unwrap();
            let a = state.as_mut().unwrap();
            let expected = (0..8).collect::<Vec<_>>();
            assert_eq!(a.active, expected, "initial residency");
            for eye in [[0., 2., 0.], [2., 2., 8.], [0., 2., 60.]] {
                for deg in 0..360 {
                    let (sin, cos) = (deg as f32).to_radians().sin_cos();
                    let f = [sin, 0., -cos];
                    let r = [cos, 0., sin];
                    assert!(!a.update(eye, f));
                    assert_eq!(a.active, expected);
                    assert!(!a.update_view(ViewHint {
                        basis: [eye, r, [0., 1., 0.], f],
                        focal: 1.4,
                        aspect: 16. / 9.,
                        water: Some(0.)
                    }));
                    assert_eq!(a.active, expected);
                }
            }
        }
    }
    #[test]
    fn selects_eight_relevant_stable_then_changes_on_travel() {
        let mut a = Adaptive {
            pool: (0..18).map(|n| point(n as f32 * 2.)).collect(),
            active: vec![],
            last: None,
            last_view: None,
            spatial: None,
        };
        assert!(a.update([2., 1., 0.], [1., 0., 0.]));
        assert!(a.active.len() <= 8);
        let first = a.active.clone();
        assert!(!a.update([2.1, 1., 0.], [1., 0., 0.]));
        assert_eq!(a.active, first);
        assert!(a.update([32., 1., 0.], [-1., 0., 0.]));
        assert_ne!(a.active, first);
        assert!(a.active.windows(2).all(|p| p[0] < p[1]));
        assert!(a.update([100., 1., 0.], [1., 0., 0.]));
        assert!(a.active.is_empty());
    }
    #[test]
    fn view_director_keeps_near_and_admits_lateral_lights() {
        let make = |p: Vec3, r: f32| ScenePointLight {
            position: p,
            radius: r,
            color: [1.; 3],
            lumens: 400.,
            area: None,
            shadow: None,
        };
        let pool = vec![
            make([0., 3., -2.], 6.),
            make([0., 3., -5.], 6.),
            make([-15., 2., -12.], 4.),
            make([15., 2., -12.], 4.),
            make([80., 2., -12.], 2.),
            make([90., 2., -12.], 2.),
            make([100., 2., -12.], 2.),
            make([110., 2., -12.], 2.),
            make([120., 2., -12.], 2.),
        ];
        let mut legacy = Adaptive {
            pool: pool.clone(),
            active: vec![],
            last: None,
            last_view: None,
            spatial: None,
        };
        let mut view = Adaptive {
            pool,
            active: vec![],
            last: None,
            last_view: None,
            spatial: None,
        };
        let hint = ViewHint {
            basis: [[0., 2., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            focal: 1.,
            aspect: 16. / 9.,
            water: None,
        };
        assert!(legacy.update(hint.basis[0], hint.basis[3]));
        assert_eq!(legacy.active, vec![0, 1]);
        assert!(view.update_view(hint));
        assert_eq!(view.active, vec![0, 1, 2, 3]);
        assert!(!view.update_view(hint));
        let zoom = ViewHint { focal: 4., ..hint };
        assert!(view.update_view(zoom));
        assert_eq!(view.active, vec![0, 1]);
    }
    #[test]
    fn reflected_hint_adds_above_plane_samples_only() {
        let hint = ViewHint {
            basis: [
                [0., 2., 0.],
                [1., 0., 0.],
                [0., 0.8, -0.6],
                [0., -0.6, -0.8],
            ],
            focal: 1.,
            aspect: 16. / 9.,
            water: Some(0.),
        };
        let plain = ViewHint {
            water: None,
            ..hint
        };
        let a = plain.samples();
        let b = hint.samples();
        assert!(b.len() > a.len() && b.len() <= 24);
        assert!(b[a.len()..].iter().all(|v| v.0[1] >= 0. && !v.2));
    }
    #[test]
    fn area_direction_footprint_and_shape_packet_are_preserved() {
        let mut l = point(0.);
        l.area = Some(AreaShape {
            shape: AreaKind::Rectangle,
            direction: [0., -1., 0.],
            right: [1., 0., 0.],
            size: [4., 2.],
        });
        let below = l.score([0., 0., 0.]);
        assert!(below > 0.);
        assert_eq!(l.score([0., 8., 0.]), 0.);
        assert_eq!(l.shape(), [[0., -1., 0., 2.], [1., 0., 0., 1.]]);
        let mut distant = l.clone();
        distant.area = None;
        assert!(l.score([8., 2., 0.]) > 0.);
        assert!(distant.score([8., 2., 0.]) > 0.);
    }
    #[test]
    fn validates_pool_only_on_opt_in_and_refuses_moving_shadow_slots() {
        let light = serde_json::json!({"position":[0,3,0],"radius":8,"color":[1,1,1],"lumens":100});
        let mut pool =
            serde_json::json!({"version":1,"selection":"adaptive","lights":vec![light.clone();12]});
        assert!(
            parse(&serde_json::to_vec(&pool).unwrap(), [0.; 3])
                .unwrap()
                .1
                .is_some()
        );
        assert!(
            parse(
                &serde_json::to_vec(&vec![light.clone(); 9]).unwrap(),
                [0.; 3]
            )
            .is_err()
        );
        pool["lights"][0]["shadow"] =
            serde_json::json!({"direction":[0,-1,0],"half_angle_degrees":40});
        assert!(parse(&serde_json::to_vec(&pool).unwrap(), [0.; 3]).is_err());
        pool["lights"] = serde_json::json!(vec![light; 257]);
        assert!(parse(&serde_json::to_vec(&pool).unwrap(), [0.; 3]).is_err());
    }
}
