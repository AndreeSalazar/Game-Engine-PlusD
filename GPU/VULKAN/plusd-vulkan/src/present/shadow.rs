//! Stable directional shadow cascade layout. Shared by allocation and recording.
use super::CameraData;
use ash::vk;

// Finite, process-stable modes: extend depth only, never XY resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DepthSpan {
    Legacy,
    Macro4096,
}
impl DepthSpan {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "800" => Some(Self::Legacy),
            "4096" => Some(Self::Macro4096),
            _ => None,
        }
    }
    pub(super) fn metres(self) -> f32 {
        match self {
            Self::Legacy => 800.0,
            Self::Macro4096 => 4096.0,
        }
    }
    // Zero retains the existing scene-uniform representation in legacy mode.
    fn packet_word(self) -> f32 {
        match self {
            Self::Legacy => 0.0,
            Self::Macro4096 => self.metres(),
        }
    }
}

pub(super) fn configured_span() -> DepthSpan {
    static SELECTED: std::sync::OnceLock<DepthSpan> = std::sync::OnceLock::new();
    *SELECTED.get_or_init(|| {
        let selected = match std::env::var("PLUSD_SHADOW_DEPTH_SPAN") {
            Ok(value) => DepthSpan::parse(&value),
            Err(std::env::VarError::NotPresent) => Some(DepthSpan::Legacy),
            Err(_) => None,
        }
        .unwrap_or_else(|| {
            eprintln!("SHADOW_DEPTH_SPAN rejected unsupported value; fallback=800");
            DepthSpan::Legacy
        });
        eprintln!("SHADOW_DEPTH_SPAN span={} metres", selected.metres());
        selected
    })
}

// Former localShadow[1].w reserved word. Keep the 16 KiB ABI unchanged.
// The local spot's other seven words and all cascade flags remain independent.
const SPAN_WORD: usize = crate::pipeline::LOCAL_SHADOW_WORD + 7;
const _: () = assert!(SPAN_WORD + 1 == crate::pipeline::SCENE_UNIFORM_BYTES / 4);

pub(super) fn pack_span(
    uniform: &mut [f32; crate::pipeline::SCENE_UNIFORM_BYTES / 4],
    span: DepthSpan,
) {
    uniform[SPAN_WORD] = span.packet_word();
}

pub(super) const CASCADES: [(f32, u32); 3] = [(16.0, 2048), (64.0, 2048), (128.0, 1024)];

pub(super) fn extent(index: usize) -> vk::Extent2D {
    let size = CASCADES[index].1;
    vk::Extent2D {
        width: size,
        height: size,
    }
}

/// Snap the center in the light plane to a texel grid. Receiver offsets use
/// the same view-space Y inversion as the caster. Span is passed to GLSL,
/// avoiding a second independently maintained cascade-radius table.
pub(super) fn camera(
    eye: [f32; 4],
    sun: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    index: usize,
    forward: [f32; 4],
    span: DepthSpan,
) -> (CameraData, [f32; 4]) {
    let (radius, size) = CASCADES[index];
    let texel = 2.0 * f64::from(radius) / f64::from(size);
    let correction = |axis: [f32; 3]| {
        let plane: f64 = axis
            .iter()
            .zip(eye)
            .map(|(&a, b)| f64::from(a) * f64::from(b))
            .sum();
        // Translate on the light plane only. Snap *after* look-ahead so
        // receiver coordinates remain stable across sub-texel translations.
        let lead = axis
            .iter()
            .zip(forward)
            .map(|(&a, b)| f64::from(a) * f64::from(b))
            .sum::<f64>()
            * f64::from(radius)
            * 0.24;
        (((plane + lead) / texel).round() * texel - plane) as f32
    };
    let dx = correction(right);
    let dy = correction(up);
    let light_eye: [f32; 3] = std::array::from_fn(|i| {
        eye[i] + sun[i] * (span.metres() * 0.5) + right[i] * dx + up[i] * dy
    });
    (
        [
            [light_eye[0], light_eye[1], light_eye[2], 1.0],
            [right[0], right[1], right[2], radius],
            [up[0], up[1], up[2], -1.0],
            [-sun[0], -sun[1], -sun[2], span.metres()],
        ],
        [dx, -dy, 2.0 * radius, 0.0],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_ahead_keeps_the_blend_inside_the_next_map() {
        let mut prev = None;
        for (i, (r, size)) in CASCADES.into_iter().enumerate() {
            let (_, packet) = camera(
                [0.; 4],
                [0., 0., 1.],
                [1., 0., 0.],
                [0., 1., 0.],
                i,
                [1., 0., 0., 0.],
                DepthSpan::Legacy,
            );
            let dx = packet[0];
            assert!((dx - 0.24 * r).abs() <= r / size as f32);
            assert!(dx < 0.82 * r);
            if let Some((x, r0)) = prev {
                assert!(dx - x + 0.98 * r0 < 0.82 * r);
            }
            prev = Some((dx, r));
        }
    }

    #[test]
    fn sub_texel_translation_keeps_projection_and_receiver_agreeing() {
        let sun = [0., 0., 1.];
        let right = [1., 0., 0.];
        let up = [0., 1., 0.];
        let (first, initial) = camera(
            [0., 0., 0., 1.],
            sun,
            right,
            up,
            0,
            [0.; 4],
            DepthSpan::Legacy,
        );
        let (second, receiver) = camera(
            [0.004, 0.003, 0., 1.],
            sun,
            right,
            up,
            0,
            [0.; 4],
            DepthSpan::Legacy,
        );
        assert_eq!(first, second);
        assert_eq!(initial[2], 32.0);
        assert!((receiver[0] + 0.004).abs() < 1e-6 && (receiver[1] - 0.003).abs() < 1e-6);
        let world = [1.0, 2.0];
        let caster = [world[0] - second[0][0], -(world[1] - second[0][1])];
        let sampled = [
            world[0] - 0.004 - receiver[0],
            -(world[1] - 0.003) - receiver[1],
        ];
        assert!((caster[0] - sampled[0]).abs() < 1e-6 && (caster[1] - sampled[1]).abs() < 1e-6);
    }

    #[test]
    fn macro_extends_only_light_depth_and_matches_receiver() {
        let sun = [0., 1., 0.];
        let right = [1., 0., 0.];
        let up = [0., 0., -1.];
        let eye = [0.004, 0., 0.003, 1.];
        for i in 0..3 {
            let (legacy, a) = camera(eye, sun, right, up, i, [0.; 4], DepthSpan::Legacy);
            let (macro_cam, b) = camera(eye, sun, right, up, i, [0.; 4], DepthSpan::Macro4096);
            assert_eq!(a, b);
            assert_eq!(legacy[1], macro_cam[1]);
            assert_eq!(legacy[2], macro_cam[2]);
            assert_eq!(legacy[0][0], macro_cam[0][0]);
            assert_eq!(legacy[0][2], macro_cam[0][2]);
            assert_eq!(legacy[3][3], 800.);
            assert_eq!(macro_cam[3][3], 4096.);
            let depth = |cam: CameraData, height: f32| (cam[0][1] - height) / cam[3][3];
            assert_eq!(depth(legacy, 0.), 0.5);
            assert_eq!(depth(macro_cam, 0.), 0.5);
            assert!(depth(legacy, 900.) < 0.);
            assert!((0. ..0.5).contains(&depth(macro_cam, 900.)));
            assert_eq!(
                depth(macro_cam, 900.),
                0.5 - 900. / DepthSpan::Macro4096.metres()
            );
        }
    }

    #[test]
    fn span_packet_reuses_only_reserved_word_and_bounds_modes() {
        assert_eq!(DepthSpan::parse("800"), Some(DepthSpan::Legacy));
        assert_eq!(DepthSpan::parse("4096"), Some(DepthSpan::Macro4096));
        for invalid in ["0", "180000", "NaN", "inf", "4096.0", ""] {
            assert_eq!(DepthSpan::parse(invalid), None);
        }
        let mut original = [7.0; crate::pipeline::SCENE_UNIFORM_BYTES / 4];
        original[SPAN_WORD] = 0.;
        let mut packet = original;
        pack_span(&mut packet, DepthSpan::Legacy);
        assert_eq!(packet, original);
        pack_span(&mut packet, DepthSpan::Macro4096);
        assert_eq!(packet[SPAN_WORD], 4096.);
        assert_eq!(&packet[..SPAN_WORD], &original[..SPAN_WORD]);
    }
}
