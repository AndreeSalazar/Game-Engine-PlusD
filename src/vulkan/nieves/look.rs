//! Authored walking-tour layout; the old benchmark can still use the old fixture.
use plusd_vulkan::WinterContact;

#[derive(Clone, Copy)]
pub(super) struct Variation {
    pub scale: [f32; 3],
    pub turn: f32,
    pub tint: f32,
    pub sink: f32,
    pub pine: bool,
}

pub(super) fn variation(name: &str, [x, z]: [f32; 2], polished: bool) -> Variation {
    let mut out = Variation {
        scale: [1.0; 3],
        turn: 0.0,
        tint: 1.0,
        sink: 0.0,
        pine: false,
    };
    if !polished {
        return out;
    }
    let seed = x.to_bits().wrapping_mul(0x9e37_79b9) ^ z.to_bits().rotate_left(13);
    let unit = |salt: u32| {
        let n = (seed ^ salt).wrapping_mul(0x7feb_352d);
        let n = (n ^ (n >> 16)).wrapping_mul(0x846c_a68b);
        ((n ^ (n >> 16)) & 65535) as f32 / 65535.0
    };
    if name.starts_with("Abeto") {
        let width = 0.78 + 0.48 * unit(17);
        out.scale = [
            width,
            0.72 + 0.63 * unit(94),
            width * (0.91 + 0.18 * unit(3)),
        ];
        out.turn = std::f32::consts::TAU * unit(51);
        out.tint = 0.84 + 0.19 * unit(53);
        out.sink = 0.05;
        out.pine = true;
    } else if matches!(name, "Ventisquero.glb" | "Afloramiento.glb") {
        out.scale = [
            0.88 + 0.22 * unit(35),
            0.87 + 0.17 * unit(94),
            0.93 + 0.11 * unit(46),
        ];
        out.turn = 1.6 * (unit(51) - 0.5);
        out.sink = 0.12;
    } else if matches!(
        name,
        "SnowEmbankment.glb" | "SnowPile.glb" | "RockySnowPile.glb"
    ) {
        out.sink = 0.05;
    }
    out
}

pub(super) fn planted_trees([x, z]: [f32; 2]) -> impl Iterator<Item = [f32; 2]> {
    // A clearing up the middle and asymmetric groves to either side.
    (0..32).map(move |i| {
        let centers = [[-36., -27.], [33., -21.], [-38., -62.], [37., -64.]];
        let [cx, cz] = centers[i / 8];
        let j = (i % 8) as f32;
        let angle = j * 2.399_963 + (i / 8) as f32;
        let radius = 4.8 * j.sqrt();
        [x + cx + radius * angle.cos(), z + cz + radius * angle.sin()]
    })
}

/// Bend and redistribute the crown without adding vertices. The inverse-transpose
/// of the local warp keeps the branch normals consistent with the deformed mesh.
pub(super) fn crown(point: [f32; 3], normal: [f32; 3], seed: [f32; 2]) -> ([f32; 3], [f32; 3]) {
    let [x, y, z] = point;
    let [nx, ny, nz] = normal;
    let bits = seed[0].to_bits().wrapping_mul(0x7feb_352d).rotate_left(7)
        ^ seed[1].to_bits().wrapping_mul(0x846c_a68b);
    let (width, bend) = match (bits ^ (bits >> 15)) % 3 {
        0 => ([0.39, 0.26], [0.23, -0.29]),
        1 => ([-0.40, -0.30], [-0.28, 0.33]),
        _ => ([-0.19, 0.36], [0.84, 0.41]),
    };
    let t = ((y - 0.85) / 7.4).clamp(0.0, 1.0);
    let active = 1.0 / 7.4;
    let shape = t * t * (3.0 - 2.0 * t);
    let deriv = 6.0 * t * (1.0 - t) * active;
    let sx = 1.0 + width[0] * shape;
    let sz = 1.0 + width[1] * shape;
    let [nx, nz] = [nx / sx, nz / sz];
    let ny = ny - nx * (x * width[0] + bend[0]) * deriv - nz * (z * width[1] + bend[1]) * deriv;
    (
        [x * sx + bend[0] * shape, y, z * sz + bend[1] * shape],
        [nx, ny, nz],
    )
}

pub(super) const REFUGE_TRAIL: [[f32; 4]; 4] = [
    [-9.2, 6.0, -15.2, 6.2],
    [-15.2, 6.2, -16.0, -3.8],
    [-16.0, -3.8, -9.5, -4.0],
    [-9.5, -4.0, -2.0, 7.0],
];
pub(super) const TOWER_TRAIL: [[f32; 4]; 4] = [
    [0., 22., -1., 10.],
    [-1., 10., 1., -5.],
    [1., -5., 4., -17.],
    [4., -17., 8., -20.],
];

pub(super) fn contact(
    name: &str,
    [x, z]: [f32; 2],
    y: f32,
    style: Variation,
) -> Vec<WinterContact> {
    let stamp = |[dx, dz]: [f32; 2], radii, height_fade, strength, drift| WinterContact {
        center: [x + dx, y, z + dz],
        radii,
        height_fade,
        strength,
        drift,
    };
    match name {
        "MarcoBoreal.glb" => vec![
            stamp([-1.25, 0.0], [0.74, 0.86], 0.75, 0.48, 0.57),
            stamp([1.25, 0.0], [0.74, 0.86], 0.75, 0.48, 0.57),
        ],
        "Baliza.glb" => vec![stamp([0.; 2], [0.37, 0.44], 0.62, 0.48, 0.42)],
        "Ventisquero.glb" | "Afloramiento.glb" => {
            vec![stamp([0.; 2], [2.1, 1.57], 1.4, 0.36, 0.78)]
        }
        "SnowEmbankment.glb" | "SnowPile.glb" | "RockySnowPile.glb" => {
            vec![stamp([0.; 2], [1.7, 1.23], 1.2, 0.30, 0.54)]
        }
        _ if style.pine => vec![stamp(
            [0.; 2],
            [style.scale[0] * 0.92, style.scale[2] * 0.92],
            1.8,
            0.43,
            0.54,
        )],
        _ => Vec::new(),
    }
}
