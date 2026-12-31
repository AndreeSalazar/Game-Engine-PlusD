//! Check a Blender-authored held-pose bank against independently evaluated model matrices.
use plusd_animation::{DirectorBank, PhasePolicy, Playback};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: verify_hold_bank BANK ORACLE_TSV".into());
    }
    let bytes = fs::read(&args[1])?;
    let mut bank = DirectorBank::decode(&bytes)?;
    assert_eq!(bank.fps, 24);
    assert_eq!(bank.names.len(), 3);
    assert_eq!(bank.director.pose().len(), 115);
    let oracle = fs::read_to_string(&args[2])?;
    let mut last = None;
    let mut max_error = 0.0f32;
    let mut count = 0;
    for line in oracle.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 19 {
            return Err("bad oracle row".into());
        }
        let clip = fields[0].parse::<usize>()?;
        let frame = fields[1].parse::<usize>()?;
        let node = fields[2].parse::<usize>()?;
        assert!(clip < 3 && frame <= 72 && node < 115);
        if last != Some((clip, frame)) {
            bank.director.play_base(
                (clip + 1) % 3,
                Playback::Once,
                1.,
                0.,
                PhasePolicy::Restart,
            )?;
            bank.director
                .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
            bank.director
                .advance((frame as f32 / 24. + 0.000001).min(3.))?;
            last = Some((clip, frame));
        }
        let actual = bank.director.pose()[node];
        for (&actual, value) in actual.iter().flatten().zip(&fields[3..]) {
            let expected = value.parse::<f32>()?;
            assert!(actual.is_finite() && expected.is_finite());
            max_error = max_error.max((actual - expected).abs());
        }
        count += 1;
    }
    assert_eq!(count, 3 * 73 * 9);
    assert!(max_error < 0.001, "matrix error {max_error}");
    println!(
        "BLENDER_RUST {} matrices; peak abs difference {:.8}",
        count, max_error
    );

    // Compose a mask over head and collar only while the baseline clock runs.
    // The supplied bank has the user's exact rig order; verify protected roots/feet.
    let mut control = DirectorBank::decode(&bytes)?;
    let mut test = DirectorBank::decode(&bytes)?;
    let mut mask = vec![0.; 115];
    for i in [9, 30, 57] {
        mask[i] = 1.;
    }
    test.director
        .play_layer(1, Playback::Loop, 1., 0.15, &mask)?;
    let mut changed = 0;
    for tick in 0..720 {
        if tick == 480 {
            test.director.clear_layer(0.2)?;
        }
        test.director.advance(1. / 120.)?;
        control.director.advance(1. / 120.)?;
        let a = test.director.pose();
        let b = control.director.pose();
        for i in [0, 1, 89, 90, 97, 98] {
            assert_eq!(a[i], b[i]);
        }
        if a[9] != b[9] {
            changed += 1;
        }
        assert!(a.iter().flatten().flatten().all(|x| x.is_finite()));
    }
    assert!(changed > 120);
    assert_eq!(test.director.pose(), control.director.pose());
    println!(
        "MASK 720 ticks, head changed {changed}, roots and both feet bit-exact, fade-out restored baseline"
    );
    Ok(())
}
