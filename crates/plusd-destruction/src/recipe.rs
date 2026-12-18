use super::{Body, Bond, Bounds, MAX_PIECES, Material, Piece, Profiles, Structure};

pub(super) fn shelter(seed: u32, origin: [f32; 3], profiles: Profiles) -> Structure {
    let mut h = seed ^ 0xa53b9dc1;
    let mut next = || {
        h = h.wrapping_add(0x9e3779b9);
        let x = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
        let x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        ((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0
    };
    let width = 5.1 + next() * 0.58;
    let depth = 4.6 + next() * 0.40;
    let row = 0.63 + next() * 0.08;
    let t = 0.32;
    let mut bodies = Vec::new();
    let mut part = |center: [f32; 3], half, material, anchored| {
        let center = std::array::from_fn(|i| center[i] + origin[i]);
        let bounds = Bounds::from_center(center, half);
        bodies.push(Body {
            piece: Piece {
                id: bodies.len(),
                original: bounds,
                material,
                free_prop: false,
                tone: next(),
                dynamic: false,
                chipped: false,
                translation: [0.0; 3],
                roll: 0.0,
            },
            anchored,
            volume: bounds.volume(),
            velocity: [0.0; 3],
            spin: 0.0,
            orientation: crate::rigid_hull::IDENTITY,
            angular: [0.0; 3],
            quiet: 0,
            sleep_on: None,
            retired: None,
            hull: None,
        });
    };

    // Sandwiched courses: butt joints are staggered; sides meet front/back
    // without intersecting. The prefracture stays in local metres.
    for level in 0..3 {
        let y = row * (level as f32 + 0.5);
        for side in [-1.0, 1.0] {
            let weights = if level % 2 == 0 {
                [0.25; 4]
            } else {
                [0.18, 0.32, 0.32, 0.18]
            };
            let mut edge = -width * 0.5;
            for w in weights {
                let length = w * width;
                part(
                    [edge + length * 0.5, y, side * (depth - t) * 0.5],
                    [length * 0.5, row * 0.5, t * 0.5],
                    Material::Masonry,
                    level == 0,
                );
                edge += length;
            }
            // The side walls fill exactly the span between the end walls.
            let span = (depth - 2.0 * t) / 3.0;
            for i in 0..3 {
                part(
                    [
                        side * (width - t) * 0.5,
                        y,
                        -depth * 0.5 + t + span * (i as f32 + 0.5),
                    ],
                    [t * 0.5, row * 0.5, span * 0.5],
                    Material::Masonry,
                    level == 0,
                );
            }
        }
    }
    // Slight eaves and three packed timber panels.
    let panel = width / 3.0;
    for i in 0..3 {
        part(
            [
                -width * 0.5 + panel * (i as f32 + 0.5),
                row * 3.0 + 0.09,
                0.0,
            ],
            [panel * 0.5, 0.09, depth * 0.5 + 0.12],
            Material::Timber,
            false,
        );
    }
    part(
        [width * 0.5 + 0.85, 0.43, -0.82],
        [0.42, 0.43, 0.4],
        Material::Steel,
        true,
    );
    part(
        [width * 0.5 + 0.89, 0.29, 0.31],
        [0.31, 0.29, 0.39],
        Material::Timber,
        true,
    );

    part(
        [-width * 0.5 - 1.15, 0.33, -0.15],
        [0.38, 0.33, 0.38],
        Material::Stone,
        true,
    );
    for body in bodies.iter_mut().rev().take(3) {
        body.piece.free_prop = true;
    }
    assert!(bodies.len() <= MAX_PIECES);
    let mut bonds = Vec::new();
    for (i, a) in bodies.iter().enumerate() {
        let a = a.piece;
        for b in &bodies[i + 1..] {
            let b = b.piece;
            if (0..3).any(|axis| {
                let gap = (a.original.min[axis] - b.original.max[axis])
                    .abs()
                    .min((b.original.min[axis] - a.original.max[axis]).abs());
                gap < 0.002
                    && (0..3)
                        .filter(|&j| j != axis)
                        .all(|j| a.original.overlap_on(b.original, j))
            }) {
                bonds.push(Bond {
                    a: i,
                    b: b.id,
                    strength: profiles.bond(a.material, b.material, a.tone),
                    intact: true,
                });
            }
        }
    }
    Structure {
        bodies,
        bonds,
        profiles,
        allow_chips: true,
        impact_seed: None,
        tumble: false,
        rigid3: None,
        support: None,
    }
}
