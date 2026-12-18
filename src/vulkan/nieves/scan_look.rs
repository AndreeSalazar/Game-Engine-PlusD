//! Lightweight material profile inferred from surface albedo samples, not lighting.
pub(super) struct Profile {
    pub(super) stone: [[f32; 3]; 2],
    pub(super) frost: [f32; 3],
}
#[derive(Clone, Copy)]
pub(super) struct FaceLook {
    pub(super) rgb: [f32; 3],
    pub(super) frost: bool,
    pub(super) area: f32,
}
fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
impl FaceLook {
    pub(super) fn new(rgb: [f32; 3], up: f32, area: f32) -> Self {
        let min = rgb.into_iter().fold(f32::MAX, f32::min);
        let max = rgb.into_iter().fold(0.0, f32::max);
        Self {
            rgb,
            frost: up > 0.53 && min > 0.46 && max - min < 0.22,
            area,
        }
    }
}
impl Profile {
    pub(super) fn fit(faces: &[FaceLook]) -> Self {
        let mut stone: Vec<_> = faces
            .iter()
            .copied()
            .filter(|f| !f.frost && f.area > 0.0 && (0.035..0.55).contains(&luma(f.rgb)))
            .collect();
        stone.sort_by(|a, b| luma(a.rgb).total_cmp(&luma(b.rgb)));
        let total = stone.iter().map(|f| f.area).sum::<f32>();
        let sample = |at: f32, fallback: [f32; 3]| {
            let mut left = at * total;
            for f in &stone {
                left -= f.area;
                if left <= 0.0 {
                    return f.rgb;
                }
            }
            fallback
        };
        let (mut frost, mut area) = ([0.0; 3], 0.0);
        for f in faces.iter().filter(|f| f.frost && f.area > 0.0) {
            for (channel, v) in frost.iter_mut().zip(f.rgb) {
                *channel += v * f.area;
            }
            area += f.area;
        }
        Self {
            // Ignore the deepest crevice shadows; favour representative dry stone.
            stone: [
                sample(0.37, [0.18, 0.17, 0.16]),
                sample(0.72, [0.27, 0.26, 0.25]),
            ],
            frost: if area > 0.0 {
                frost.map(|v| (v / area).clamp(0.40, 0.88))
            } else {
                [0.69, 0.77, 0.86]
            },
        }
    }
    pub(super) fn mineral(&self, variant: f32) -> [f32; 3] {
        std::array::from_fn(|i| self.stone[0][i] + variant * (self.stone[1][i] - self.stone[0][i]))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits_stone_from_albedo_without_using_snow_or_tiny_outliers() {
        let p = Profile::fit(&[
            FaceLook::new([0.20, 0.25, 0.30], 0.15, 4.0),
            FaceLook::new([0.29, 0.33, 0.40], 0.20, 3.0),
            FaceLook::new([0.8, 0.78, 0.75], 0.98, 2.0),
            FaceLook::new([0.05, 0.06, 0.07], 0.15, 0.1),
        ]);
        assert_eq!(p.mineral(0.0), [0.20, 0.25, 0.30]);
        assert_eq!(p.mineral(1.0), [0.29, 0.33, 0.40]);
        assert_eq!(p.frost, [0.8, 0.78, 0.75]);
    }
}
