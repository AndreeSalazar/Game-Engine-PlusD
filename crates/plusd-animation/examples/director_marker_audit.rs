//! A marker manifest from artist-authored frames, tested against the real cursor
//! at multiple host frequencies. No gameplay callback is executed.
use plusd_animation::{
    AnimationEvents, AnimationMarker, DirectorBank, MarkerTrack, PhasePolicy, Playback,
};
use std::{env, fs};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 4 {
        return Err("usage: director_marker_audit BANK CLIP MARKER_JSON".into());
    }
    let bank = fs::read(&a[1])?;
    let mut markers: Vec<AnimationMarker> = serde_json::from_str(&fs::read_to_string(&a[3])?)?;
    markers.sort_by(|x, y| x.phase.total_cmp(&y.phase).then(x.id.cmp(&y.id)));
    let expected: Vec<_> = markers.iter().map(|m| m.id).collect();
    for hz in [24u32, 60, 120] {
        let mut b = DirectorBank::decode(&bank)?;
        let clip = b.clip_index(&a[2]).ok_or("clip missing")?;
        let d = b.director.clip_duration(clip).ok_or("duration")?;
        let mut events = AnimationEvents::new(
            &b.director,
            vec![MarkerTrack {
                clip,
                markers: markers.clone(),
            }],
            64,
        )?;
        b.director
            .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
        let mut seen = Vec::with_capacity(expected.len());
        let mut worst = 0f32;
        b.director.advance_marked(0., &mut events)?;
        for m in events.hits() {
            seen.push(m.id);
            println!(
                "{hz}Hz marker={} phase={:.6} detected=0.000000",
                m.id, m.phase
            );
        }
        let dt = 1. / hz as f32;
        for _ in 0..((d * hz as f32).ceil() as usize + 3) {
            let r = b.director.advance_marked(dt, &mut events)?;
            if r.dropped != 0 {
                return Err("marker overflow".into());
            }
            for m in events.hits() {
                let detected = b.director.base_phase() * d;
                let error = (detected - m.phase * d).abs();
                worst = worst.max(error);
                if error > dt + 0.0002 {
                    return Err("marker outside host tick".into());
                }
                seen.push(m.id);
                println!(
                    "{hz}Hz marker={} phase={:.6} detected={detected:.6}",
                    m.id, m.phase
                );
            }
        }
        if seen != expected {
            return Err(format!("{hz}Hz marker mismatch {seen:?} expected {expected:?}").into());
        }
        println!(
            "PASS {hz}Hz events={} worst_quantization_ms={:.3}",
            seen.len(),
            worst * 1000.
        );
    }
    Ok(())
}
