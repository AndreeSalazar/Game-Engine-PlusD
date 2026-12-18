//! World-space snow catchment on the existing terrain vertices. The temporary
//! lattice is discarded after building each sector, with no GPU allocation.
use super::{
    deep_snow::Patch,
    scene::{AnyError, Scene},
    spindrift,
    walk::Walk,
};

const STRIDE_M: f32 = 4.0;
const WIND: [f32; 2] = [0.88, 0.48];
const MARGIN: i32 = 4;

pub(super) struct Field {
    min: [i32; 2],
    size: [usize; 2],
    cells: Vec<[f32; 2]>,
}

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

struct HeightGrid {
    min: [i32; 2],
    size: [usize; 2],
    values: Vec<f32>,
}

impl HeightGrid {
    fn at(&self, [x, z]: [i32; 2]) -> f32 {
        self.values[(z - self.min[1]) as usize * self.size[0] + (x - self.min[0]) as usize]
    }

    fn sample(&self, [x, z]: [f32; 2]) -> f32 {
        let [i, j] = [x.floor() as i32, z.floor() as i32];
        let [u, v] = [x - i as f32, z - j as f32];
        mix(
            mix(self.at([i, j]), self.at([i + 1, j]), u),
            mix(self.at([i, j + 1]), self.at([i + 1, j + 1]), u),
            v,
        )
    }

    fn catchment(&self, [x, z]: [i32; 2]) -> [f32; 2] {
        let h = self.at([x, z]);
        let [e, w, s, n] = [
            self.at([x + 1, z]),
            self.at([x - 1, z]),
            self.at([x, z + 1]),
            self.at([x, z - 1]),
        ];
        let [dx, dz] = [(e - w) / (2.0 * STRIDE_M), (s - n) / (2.0 * STRIDE_M)];
        let hollow = ramp(0.06, 0.80, 0.25 * (e + w + s + n) - h);
        let lee = [1.45, 2.85]
            .into_iter()
            .map(|back| {
                let h_up = self.sample([x as f32 - back * WIND[0], z as f32 - back * WIND[1]]);
                (h_up - h) / (back * STRIDE_M)
            })
            .fold(0.0, f32::max);
        let incoming = dx * WIND[0] + dz * WIND[1];
        let settled = (1.0 - ramp(0.16, 0.66, dx.hypot(dz)))
            * (0.18 + 0.48 * hollow + 0.56 * ramp(0.035, 0.29, lee));
        let exposed = (0.78 * ramp(0.015, 0.25, incoming)
            + 0.25 * ramp(0.08, 0.58, h - 0.25 * (e + w + s + n)))
            * (1.0 - 0.75 * hollow);
        [settled.clamp(0.0, 1.0), exposed.clamp(0.0, 1.0)]
    }
}

impl Field {
    pub(super) fn new(
        lo: [f32; 2],
        hi: [f32; 2],
        height: impl Fn([f32; 2]) -> Option<f32>,
    ) -> Result<Self, AnyError> {
        let min = lo.map(|x| (x / STRIDE_M).floor() as i32);
        let max = hi.map(|x| (x / STRIDE_M).floor() as i32 + 1);
        let size = std::array::from_fn(|i| (max[i] - min[i] + 1) as usize);
        let mut grid = HeightGrid {
            min: min.map(|x| x - MARGIN),
            size: size.map(|x| x + 2 * MARGIN as usize),
            values: Vec::new(),
        };
        grid.values.reserve(grid.size.iter().product());
        for z in grid.min[1]..=max[1] + MARGIN {
            for x in grid.min[0]..=max[0] + MARGIN {
                grid.values.push(
                    height([x as f32 * STRIDE_M, z as f32 * STRIDE_M])
                        .ok_or("Nieves snow catchment grid ran outside terrain")?,
                );
            }
        }
        let mut cells = Vec::with_capacity(size.iter().product());
        for z in min[1]..=max[1] {
            for x in min[0]..=max[0] {
                cells.push(grid.catchment([x, z]));
            }
        }
        Ok(Self { min, size, cells })
    }

    pub(super) fn at(&self, [x, z]: [f32; 2]) -> [f32; 2] {
        let [gx, gz] = [x / STRIDE_M, z / STRIDE_M];
        let [i, j] = [gx.floor() as i32, gz.floor() as i32];
        let [u, v] = [gx - i as f32, gz - j as f32];
        let k = (j - self.min[1]) as usize * self.size[0] + (i - self.min[0]) as usize;
        let a = self.cells[k];
        let b = self.cells[k + 1];
        let c = self.cells[k + self.size[0]];
        let d = self.cells[k + self.size[0] + 1];
        std::array::from_fn(|axis| mix(mix(a[axis], b[axis], u), mix(c[axis], d[axis], u), v))
    }

    pub(super) fn len(&self) -> usize {
        self.cells.len()
    }

    pub(super) fn material(
        &self,
        scene: &Scene,
        patches: Option<[Patch; 2]>,
        p: [f32; 3],
        path: f32,
    ) -> [f32; 2] {
        let mut coat = self.at([p[0], p[2]]);
        // The prevailing wind unloads powder in the obstacle's lee, not on
        // its windward face. Reuse the same shelter as the blowing snow.
        let wake = spindrift::wake(scene, [p[0], p[1] + 0.36, p[2]]);
        coat[0] = mix(coat[0], 0.92, 0.88 * wake);
        coat[1] *= 1.0 - wake;
        let feather = patches.map_or(1.0, |patches| {
            patches
                .iter()
                .map(|p0| p0.drift_feather([p[0], p[2]]))
                .fold(1.0, f32::min)
        });
        for value in &mut coat {
            *value *= feather * (1.0 - 0.92 * path);
        }
        coat
    }
}

pub(super) fn camera(scene: &Scene, refuge: bool) -> Result<Walk, AnyError> {
    let [x, z] = scene.refuge_position;
    let (p, look, height, pitch) = if refuge {
        ([x + 11.0, z + 9.3], [x + 0.6, z + 0.9], 3.3, 0.23)
    } else {
        ([x + 29.0, z + 12.0], [x + 63.0, z - 24.0], 11.0, 0.20)
    };
    let mut camera = Walk::new(
        scene.targets[0].map(|v| v as f32),
        p,
        scene.floor(p).ok_or("snow drifts camera floor")?,
    );
    camera.face(look);
    camera.set_photo_pose(height, pitch);
    Ok(camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hollows_and_leeward_slopes_keep_snow_windward_slopes_lose() {
        let field =
            |height: fn([f32; 2]) -> Option<f32>| Field::new([-16.; 2], [16.; 2], height).unwrap();
        let flat = field(|_| Some(0.0)).at([0.0; 2]);
        let bowl = field(|[x, z]| Some(0.035 * (x * x + z * z))).at([0.0; 2]);
        let lee = field(|[x, _]| Some(-0.27 * x)).at([0.0; 2]);
        let windward = field(|[x, _]| Some(0.27 * x)).at([0.0; 2]);
        assert!(bowl[0] > flat[0] + 0.4 && lee[0] > windward[0] + 0.23);
        assert!(windward[1] > 0.75 && lee[1] < 0.05 && bowl[1] < 0.05);
    }

    #[test]
    fn overlapping_windows_sample_the_same_world_field() {
        let height = |[x, z]: [f32; 2]| Some(1.3 * (0.20 * x).sin() + 0.15 * z);
        let a = Field::new([-23.0, -13.0], [11.0, 19.0], height).unwrap();
        let b = Field::new([-11.2, -1.0], [49.0, 28.0], height).unwrap();
        for p in [[-9.9, 1.22], [0.0, 2.0], [9.88, 16.4]] {
            assert_eq!(a.at(p), b.at(p));
        }
    }
}
