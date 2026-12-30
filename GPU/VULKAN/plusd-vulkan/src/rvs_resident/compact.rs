//! 16 B compact RVS guide. Exact depth/tag, octahedral normal SNORM16, linear RGB10.
//! Pack only at producer boundary; no expanded global buffer in shader.
use crate::Error;

fn pack_one(g: &[u32; 12]) -> Result<[u32; 4], Error> {
    let id = g[8];
    if id == 0 {
        return Ok([0; 4]);
    }
    if id > 0x7fff_ffff || g[9] > 1 {
        return Err(Error::Unsupported("RVS compact tag"));
    }
    let n: [f32; 3] = std::array::from_fn(|i| f32::from_bits(g[i]));
    let depth = f32::from_bits(g[3]);
    let color: [f32; 3] = std::array::from_fn(|i| f32::from_bits(g[i + 4]));
    let norm = n.iter().map(|v| v * v).sum::<f32>();
    if !(0.98..=1.02).contains(&norm)
        || !depth.is_finite()
        || depth <= 0.
        || color.iter().any(|v| !(0.0..=1.0).contains(v))
    {
        return Err(Error::Unsupported("RVS compact guide"));
    }
    let sum = n.iter().map(|v| v.abs()).sum::<f32>();
    let mut x = n[0] / sum;
    let mut y = n[1] / sum;
    if n[2] < 0. {
        let old = x;
        x = (1. - y.abs()) * x.signum();
        y = (1. - old.abs()) * y.signum();
    }
    // signum(+/-0) returns +/-1, matching the nonzero-sign oct decoder.
    let word = |v: f32| u32::from((v.clamp(-1., 1.) * 32767.).round() as i16 as u16);
    let oct = word(x) | (word(y) << 16);
    let q = color.map(|v| (v * 1023.).round() as u32);
    Ok([
        g[3],
        oct,
        q[0] | (q[1] << 10) | (q[2] << 20),
        id | (g[9] << 31),
    ])
}
pub(super) fn pack(guides: &[[u32; 12]]) -> Result<Vec<[u32; 4]>, Error> {
    guides.iter().map(pack_one).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn decode_normal(word: u32) -> [f32; 3] {
        let unpack = |x: u16| f32::from(x as i16) / 32767.;
        let x = unpack(word as u16);
        let y = unpack((word >> 16) as u16);
        let z = 1. - x.abs() - y.abs();
        let t = (-z).clamp(0., 1.);
        let a = [
            x - if x >= 0. { t } else { -t },
            y - if y >= 0. { t } else { -t },
            z,
        ];
        let l = a.iter().map(|v| v * v).sum::<f32>().sqrt();
        a.map(|v| v / l)
    }
    #[test]
    fn exact_tags_depth_and_bounded_quantization() {
        for n in [
            [1., 0., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [0., 0., -1.],
            [-0.57735026, 0.57735026, -0.57735026],
        ] {
            let mut g = [0u32; 12];
            for (k, v) in [n[0], n[1], n[2], 9.125, 0.123456, 0.71, 1.0]
                .into_iter()
                .enumerate()
            {
                g[k] = f32::to_bits(v);
            }
            g[8] = 54321;
            g[9] = 1;
            let p = pack_one(&g).unwrap();
            assert_eq!(p[0], g[3]);
            assert_eq!(p[3], 0x8000d431);
            let normal = decode_normal(p[1]);
            assert!(normal.iter().zip(n).all(|(a, b)| (a - b).abs() < 0.0001));
            for k in 0..3 {
                let c = ((p[2] >> (10 * k)) & 1023) as f32 / 1023.;
                assert!((c - f32::from_bits(g[4 + k])).abs() <= 0.000489);
            }
        }
        assert_eq!(pack_one(&[0; 12]).unwrap(), [0; 4]);
        let mut bad = [0u32; 12];
        bad[8] = 1;
        assert!(pack_one(&bad).is_err());
    }
}
