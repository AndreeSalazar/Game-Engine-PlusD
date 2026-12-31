//! Offline acceptance of an authored director bank. No window, no GPU.
use plusd_animation::{DirectorBank, PhasePolicy, Playback};
use std::{env, fs, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 8 {
        return Err("usage: verify_bank BANK IDLE WALK RUN UPPER MASK_CSV SOCKET".into());
    }
    let bytes = fs::read(&a[1])?;
    let mut bank = DirectorBank::decode(&bytes)?;
    let mut control = DirectorBank::decode(&bytes)?;
    let idle = bank.clip_index(&a[2]).ok_or("idle not found")?;
    let walk = bank.clip_index(&a[3]).ok_or("walk not found")?;
    let run = bank.clip_index(&a[4]).ok_or("run not found")?;
    let upper = bank.clip_index(&a[5]).ok_or("upper not found")?;
    let mask: Vec<f32> = a[6].split(',').map(str::parse).collect::<Result<_, _>>()?;
    let socket: usize = a[7].parse()?;
    let nodes = bank.director.pose().len();
    assert_eq!(nodes, mask.len());
    let mut changed = 0usize;
    let neutral: Vec<_> = mask
        .iter()
        .enumerate()
        .filter(|(_, w)| **w == 0.)
        .map(|(i, _)| i)
        .collect();
    let started = Instant::now();
    for tick in 0..2400 {
        let base = match (tick / 120) % 3 {
            0 => idle,
            1 => walk,
            _ => run,
        };
        for d in [&mut bank.director, &mut control.director] {
            d.play_base(
                base,
                Playback::Loop,
                1.,
                0.15,
                PhasePolicy::PreserveNormalized,
            )?;
        }
        if tick % 240 == 25 {
            bank.director
                .play_layer(upper, Playback::Once, 1., 0.1, &mask)?;
        }
        if tick % 240 == 200 {
            bank.director.clear_layer(0.1)?;
        }
        bank.director.advance(1. / 120.)?;
        control.director.advance(1. / 120.)?;
        let pose = bank.director.pose();
        assert!(pose.iter().flatten().flatten().all(|x| x.is_finite()));
        let other = control.director.pose();
        // Compare the root, which has no animated parent. Other masked nodes
        // can legitimately inherit an unmasked ancestor's transform.
        if neutral.contains(&0) {
            assert_eq!(pose[0], other[0]);
        }
        if bank.director.has_layer() && pose != other {
            changed += 1;
        }
        assert!(
            bank.director
                .attachment(socket, glam::Mat4::IDENTITY.to_cols_array_2d())
                .is_some()
        );
    }
    assert!(changed > 0);
    println!(
        "BANK {} clips {} nodes {} Hz; 2400 ticks; overlay changed {} ticks; elapsed {:.3} sec",
        bank.names.len(),
        nodes,
        bank.fps,
        changed,
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
