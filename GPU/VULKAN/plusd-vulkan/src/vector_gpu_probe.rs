//! Physical LV-GPU probe plus reusable resident resource module.
use crate::{Context, Error, memory::MemoryInfo};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vector-lantern.comp.spv"));
const N: usize = 128;
const STATE_WORDS: usize = 40;
#[derive(Clone, Copy, PartialEq, Eq)]
enum RecordingMode {
    Direct,
    Remembered,
    Compact,
    Spatial,
    SpatialAdaptive,
    Optical,
}

const ID: u64 = 0x1_0324_0104;
const CAP: u32 = N as u32 * 3;

mod resident;
pub(crate) use resident::Resident;

fn group(i: usize) -> [u32; 12] {
    let x: f32 = if i < 64 { 0.0 } else { 20.0 };
    let mut words = [0; 12];
    for (dst, v) in words[..8]
        .iter_mut()
        .zip([x - 0.2, -0.2, 4.9, 0.0, x + 0.2, 0.2, 5.1, 0.0])
    {
        *dst = v.to_bits();
    }
    words[8] = i as u32 * 3;
    words[9] = 3;
    words[10] = 1;
    words
}
fn check(out: &[u32], expected: std::ops::Range<usize>) -> Result<(), Error> {
    let count = expected.len() as u32;
    if out[..8] != [count.div_ceil(64), 1, 1, 1, count, count, count * 3, 0] {
        eprintln!("LV output prefix {:?} expected {count}", &out[..8]);
        return Err(Error::Unsupported("LV-GPU indirect consumer mismatch"));
    }
    for i in 0..N {
        let got = &out[8 + i * 5..13 + i * 5];
        let want = if expected.contains(&i) {
            [3, 1, i as u32 * 3, 0, 0]
        } else {
            [0; 5]
        };
        if got != want {
            return Err(Error::Unsupported("LV-GPU ordered draw slots"));
        }
    }
    let mut compact = out[8 + 5 * N..8 + 5 * N + count as usize].to_vec();
    compact.sort_unstable();
    if compact != expected.map(|i| i as u32).collect::<Vec<_>>() {
        return Err(Error::Unsupported("LV-GPU compact work list"));
    }
    Ok(())
}

/// Run a bounded real-GPU test. No window and no production state is changed.
pub fn run() -> Result<String, Error> {
    let context = Context::new(crate::validation_from_env())?;
    // SAFETY: the query is for the selected physical device.
    let flags = unsafe {
        context
            .instance()
            .raw()
            .get_physical_device_queue_family_properties(context.device().physical())
    };
    if !flags[context.graphics_queue() as usize]
        .queue_flags
        .contains(vk::QueueFlags::COMPUTE)
    {
        return Err(Error::Unsupported("LV-GPU needs compute queue"));
    }
    let h = [
        u32::from_le_bytes(*b"LVH1"),
        1,
        12,
        1,
        ID as u32,
        (ID >> 32) as u32,
        CAP,
        N as u32,
        31,
        CAP,
        0,
        0,
    ];
    let groups: Vec<_> = (0..N).map(group).collect();
    let resident = Resident::new(&context, &h, &groups)?;
    let forward = [
        [0., 0., 0., 1.],
        [1., 0., 0., 1.],
        [0., 1., 0., 0.1],
        [0., 0., 1., 40.],
    ];
    let right = [
        [0., 0., 0., 1.],
        [0., 0., -1., 1.],
        [0., 1., 0., 0.1],
        [1., 0., 0., 40.],
    ];
    let back = [
        [0., 0., 0., 1.],
        [-1., 0., 0., 1.],
        [0., 1., 0., 0.1],
        [0., 0., -1., 40.],
    ];
    check(&resident.run(&context, forward, ID, false)?, 0..64)?;
    check(&resident.run(&context, right, ID, false)?, 64..128)?;
    check(&resident.run(&context, back, ID, false)?, 0..0)?;
    if resident
        .run(&context, forward, ID + 1, false)?
        .iter()
        .any(|&v| v != 0)
    {
        return Err(Error::Unsupported("LV-GPU stale generation accepted"));
    }
    let memory = Resident::new(&context, &h, &groups)?;
    let state = 8 + 6 * N;
    for (camera, expected, rebuild, reuse, dispatch) in [
        (forward, 0..64, 1, 0, 2),
        (forward, 0..64, 1, 1, 0),
        (right, 64..128, 2, 1, 2),
        (right, 64..128, 2, 2, 0),
        (back, 0..0, 3, 2, 2),
        (back, 0..0, 3, 3, 0),
    ] {
        let out = memory.run(&context, camera, ID, true)?;
        check(&out, expected)?;
        if out[state] != dispatch
            || out[state + 5] != rebuild
            || out[state + 6] != reuse
            || out[state + 3] != 1
        {
            eprintln!("LV-GPU memory state {:?}", &out[state..state + 8]);
            return Err(Error::Unsupported(
                "LV-GPU resident key did not reuse/rebuild",
            ));
        }
    }
    let stale = memory.run(&context, back, ID + 1, true)?;
    if stale[..state].iter().any(|&v| v != 0) || stale[state] != 0 || stale[state + 3] != 0 {
        return Err(Error::Unsupported(
            "LV-GPU cached generation survived invalidation",
        ));
    }
    let restored = memory.run(&context, back, ID, true)?;
    check(&restored, 0..0)?;
    if restored[state] != 2 || restored[state + 5] != 4 {
        return Err(Error::Unsupported("LV-GPU did not recover after denial"));
    }
    let compact = Resident::new(&context, &h, &groups)?;
    for (camera, first, amount, visible) in [
        (forward, 0u32, 192u32, 64u32),
        (forward, 0, 192, 64),
        (right, 192, 192, 64),
        (back, 0, 0, 0),
    ] {
        let out = compact.run_mode(&context, camera, ID, RecordingMode::Compact)?;
        let calls = u32::from(amount != 0);
        if out[..8] != [calls, 1, 1, 1, visible, calls, amount, calls]
            || (amount != 0 && out[8..13] != [amount, 1, first, 0, 0])
            || out[(8 + 5 * calls as usize)..8 + 5 * N]
                .iter()
                .any(|&v| v != 0)
        {
            eprintln!("LV compact prefix {:?}", &out[..13]);
            return Err(Error::Unsupported("LV-GPU compact ordered draw mismatch"));
        }
    }
    // Interleaved group positions require 64 disjoint commands, not one merged range.
    let alternate: Vec<_> = (0..N)
        .map(|i| {
            let mut g = group(if i % 2 == 0 { 0 } else { 64 });
            g[8] = i as u32 * 3;
            g
        })
        .collect();
    let separate = Resident::new(&context, &h, &alternate)?;
    let out = separate.run_mode(&context, forward, ID, RecordingMode::Compact)?;
    if out[..8] != [1, 1, 1, 1, 64, 64, 192, 64]
        || (0..64).any(|i| out[8 + 5 * i..13 + 5 * i] != [3, 1, (6 * i) as u32, 0, 0])
    {
        return Err(Error::Unsupported("LV-GPU compact merged disjoint ranges"));
    }
    let spatial = Resident::new(&context, &h, &alternate)?;
    let data = spatial.run_mode(&context, forward, ID, RecordingMode::Spatial)?;
    if data[..8] != [1, 1, 1, 1, 64, 64, 192, 64]
        || data[state + 28] != 8
        || data[state + 29] != 0
        || data[state + 30] != 64
        || data[state + 31] != 64
        || (0..64).any(|i| data[8 + 5 * i..13 + 5 * i] != [3, 1, (6 * i) as u32, 0, 0])
    {
        eprintln!(
            "LV spatial prefix {:?} state {:?}",
            &data[..8],
            &data[state + 28..]
        );
        return Err(Error::Unsupported("LV-GPU spatial parent or ordered slots"));
    }
    let reuse = spatial.run_mode(&context, forward, ID, RecordingMode::Spatial)?;
    if reuse[state] != 0
        || reuse[state + 28] != 8
        || reuse[state + 29] != 0
        || reuse[..8] != data[..8]
    {
        return Err(Error::Unsupported(
            "LV-GPU spatial memory reused incorrectly",
        ));
    }
    let partial: Vec<_> = (0..N)
        .map(|i| {
            let mut g = group(i);
            g[0] = (-20f32).to_bits();
            g[4] = 20f32.to_bits();
            g
        })
        .collect();
    let adaptive = Resident::new(&context, &h, &partial)?;
    let initial = adaptive.run_mode(&context, forward, ID, RecordingMode::SpatialAdaptive)?;
    if initial[state + 32] != 136
        || initial[state + 33] != 8
        || initial[state + 34] != 1
        || initial[..8] != [1, 1, 1, 1, 128, 1, 384, 1]
    {
        return Err(Error::Unsupported(
            "LV-GPU expensive spatial route not rejected",
        ));
    }
    let mut changed = forward;
    changed[0][0] = 0.1;
    let flat = adaptive.run_mode(&context, changed, ID, RecordingMode::SpatialAdaptive)?;
    if flat[state + 35] != 1
        || flat[state + 33] != 7
        || flat[state + 34] != 0
        || flat[..8] != initial[..8]
    {
        return Err(Error::Unsupported("LV-GPU did not choose flat path"));
    }
    let flat_reused = adaptive.run_mode(&context, changed, ID, RecordingMode::SpatialAdaptive)?;
    if flat_reused[state] != 0 || flat_reused[state + 35] != 1 || flat_reused[state + 33] != 7 {
        return Err(Error::Unsupported("LV-GPU flat path reuse"));
    }
    let vertices: Vec<[f32; 10]> = (0..8)
        .map(|i| {
            let mut v = [0.; 10];
            v[0] = if i & 1 == 0 { -1. } else { 1. };
            v[1] = if i & 2 == 0 { -1. } else { 1. };
            v[2] = if i & 4 == 0 { 2. } else { 3. };
            v[6] = 9.;
            v
        })
        .collect();
    let mut face_indices = Vec::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for side in 0..2 {
            let a = (side << axis) as u32;
            let b = a | 1 << u;
            let c = b | 1 << v;
            let d = a | 1 << v;
            if side == 1 {
                face_indices.extend([a, b, c, a, c, d]);
            } else {
                face_indices.extend([a, c, b, a, d, c]);
            }
        }
    }
    let blockers = crate::vector_occlusion::certified_blockers(&vertices, &face_indices);
    if blockers.len() != 1 {
        return Err(Error::Unsupported("LV-GPU test solid certificate"));
    }
    let mut optical_groups = groups.clone();
    optical_groups[0][0] = 3f32.to_bits();
    optical_groups[0][4] = 3.5f32.to_bits();
    let device = context.device().raw();
    // SAFETY: selected physical device belongs to this context.
    let memory_info = MemoryInfo(unsafe {
        context
            .instance()
            .raw()
            .get_physical_device_memory_properties(context.device().physical())
    });
    let optical = Resident::create_impl(device, memory_info, &h, &optical_groups, true, blockers)?;
    let optical_result = optical.run_mode(&context, forward, ID, RecordingMode::Optical)?;
    if optical_result[..8] != [1, 1, 1, 1, 1, 1, 3, 1]
        || optical_result[8..13] != [3, 1, 0, 0, 0]
        || optical_result[state + 37] + optical_result[state + 39] != 63
    {
        eprintln!(
            "LV optical prefix {:?} state {:?}",
            &optical_result[..13],
            &optical_result[state + 36..]
        );
        return Err(Error::Unsupported("LV-GPU optical coverage proof"));
    }
    // Same camera, distinct source lifecycle: close, keep, remove, restore.
    let external = crate::vector_occlusion::certified_blockers(&vertices, &face_indices);
    let multi = Resident::create_impl(device, memory_info, &h, &optical_groups, true, Vec::new())?;
    let closed = multi.run_mode_with_optical(
        &context,
        forward,
        ID,
        RecordingMode::Optical,
        Some(&external),
    )?;
    let same = multi.run_mode_with_optical(
        &context,
        forward,
        ID,
        RecordingMode::Optical,
        Some(&external),
    )?;
    let removed = multi.run_mode_with_optical(
        &context,
        forward,
        ID,
        RecordingMode::SpatialAdaptive,
        Some(&[]),
    )?;
    let restored = multi.run_mode_with_optical(
        &context,
        forward,
        ID,
        RecordingMode::Optical,
        Some(&external),
    )?;
    let mut shifted = vertices.clone();
    for v in &mut shifted {
        v[0] += 20.;
    }
    let shifted = crate::vector_occlusion::certified_blockers(&shifted, &face_indices);
    let moved = multi.run_mode_with_optical(
        &context,
        forward,
        ID,
        RecordingMode::Optical,
        Some(&shifted),
    )?;
    if closed[4] != 1
        || same[4] != 1
        || same[state] != 0
        || removed[4] != 64
        || restored[4] != 1
        || moved[4] != 64
        || moved[state + 5] != 4
        || moved[state + 6] != 1
    {
        return Err(Error::Unsupported("LV-GPU external blocker lifecycle"));
    }
    let truncated = Resident::new(&context, &h[..1], &groups)?;
    if truncated
        .run(&context, forward, ID, false)?
        .iter()
        .any(|&v| v != 0)
    {
        return Err(Error::Unsupported("LV-GPU truncated header accepted"));
    }
    let mut broken = groups;
    broken[0][9] = CAP + 3;
    let malformed = Resident::new(&context, &h, &broken)?;
    let rejected = malformed.run(&context, forward, ID, false)?;
    if rejected[3] != 2 || rejected.iter().enumerate().any(|(i, &v)| i != 3 && v != 0) {
        return Err(Error::Unsupported("LV-GPU malformed packet accepted"));
    }
    Ok(format!(
        "LV-GPU {}: 128 groups, forward 64, right 64, reverse 0; 3 resident runs reused header+atlas, stale/truncated/malformed rejected; GPU indirect consumer matched exact counts and ordered slots. Resident GPU key: 3 reuses with zero producer groups, 4 rebuilds including recovery after denial. Compact GPU counts 64 adjacent groups -> 1 command; 64 disjoint groups -> 64. Spatial atlas: 128 groups, 8 parent tests, 0 leaf tests, 64 accepted and 64 rejected in grouped bank. Adaptive spatial: 136 tests vs128 groups triggers GPU-only flat fallback; identical commands, cooldown preserved on exact reuse. Optical: 63 covered groups removed, exposed group retained, one real solid certificate. External source lifecycle with fixed camera: 1/1/64/1/64 visible, 4 rebuilds 1 reuse.",
        context.summary()
    ))
}
