use alloc::{vec, vec::Vec};

pub(crate) struct Downsample {
    srgb: Option<[f32; 256]>,
}

impl Downsample {
    pub(crate) fn new(srgb: bool) -> Self {
        Self {
            srgb: srgb.then(|| {
                core::array::from_fn(|i| {
                    let value = i as f32 / 255.0;
                    if value <= 0.04045 {
                        value / 12.92
                    } else {
                        libm::powf((value + 0.055) / 1.055, 2.4)
                    }
                })
            }),
        }
    }

    pub(crate) fn next(&self, source: &[u8], [width, height]: [usize; 2]) -> (Vec<u8>, [usize; 2]) {
        let [w, h] = [(width / 2).max(1), (height / 2).max(1)];
        let mut out = vec![0; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let mut sums = [0.0; 4];
                let mut count = 0.0;
                for row in y * height / h..(y + 1) * height / h {
                    for col in x * width / w..(x + 1) * width / w {
                        let offset = (row * width + col) * 4;
                        for (channel, total) in sums.iter_mut().enumerate() {
                            let value = source[offset + channel];
                            *total += match &self.srgb {
                                Some(table) if channel < 3 => table[usize::from(value)],
                                _ => f32::from(value) / 255.0,
                            };
                        }
                        count += 1.0;
                    }
                }
                for (channel, total) in sums.into_iter().enumerate() {
                    let average = total / count;
                    let value = match &self.srgb {
                        Some(table) if channel < 3 => {
                            let high = table
                                .partition_point(|value| *value < average)
                                .clamp(1, 255);
                            let low = high - 1;
                            if average - table[low] <= table[high] - average {
                                low as u8
                            } else {
                                high as u8
                            }
                        }
                        _ => (average * 255.0 + 0.5) as u8,
                    };
                    out[(y * w + x) * 4 + channel] = value;
                }
            }
        }
        (out, [w, h])
    }
}

#[cfg(test)]
mod tests {
    use super::Downsample;

    #[test]
    fn color_averages_in_linear_light_but_data_is_linear_already() {
        let source = [0, 0, 0, 0, 255, 255, 255, 255];
        let (pixel, size) = Downsample::new(true).next(&source, [2, 1]);
        assert_eq!(size, [1, 1]);
        assert_eq!(pixel, [188, 188, 188, 128]);
        assert_eq!(Downsample::new(false).next(&source, [2, 1]).0, [128; 4]);
    }

    #[test]
    fn odd_dimensions_keep_the_far_edge() {
        let source = [0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255];
        assert_eq!(Downsample::new(false).next(&source, [1, 3]).0, [85; 4]);
    }
}
