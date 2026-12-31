//! Deterministic, presentation-only marker dispatch on the actual base cursor.
//! Marker IDs are opaque to the engine. The host decides what they mean.
use super::{Director, Playback};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct AnimationMarker {
    pub phase: f32,
    pub id: u32,
}
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct MarkerTrack {
    pub clip: usize,
    pub markers: Vec<AnimationMarker>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerHit {
    pub clip: usize,
    pub id: u32,
    pub phase: f32,
    pub cycle_offset: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkerReport {
    pub emitted: usize,
    pub dropped: u64,
}
/// Clip-local normalized phase tracks. Sorted once and bounded. Per-advance
/// output reuses a vector allocated by `new`; a large hitch never allocates
/// or iterates arbitrarily many loops. Overflow is reported, not hidden.
pub struct AnimationEvents {
    tracks: Vec<MarkerTrack>,
    clips: usize,
    last: Option<(usize, Playback)>,
    hits: Vec<MarkerHit>,
    capacity: usize,
    dropped: u64,
}
impl AnimationEvents {
    pub fn new(
        d: &Director,
        mut tracks: Vec<MarkerTrack>,
        capacity: usize,
    ) -> Result<Self, &'static str> {
        let clips = d.clip_count();
        if tracks.len() > 128 || !(1..=256).contains(&capacity) {
            return Err("invalid marker budget");
        }
        tracks.sort_unstable_by_key(|t| t.clip);
        if tracks.windows(2).any(|w| w[0].clip == w[1].clip) {
            return Err("duplicate marker track");
        }
        for track in &mut tracks {
            if track.clip >= clips
                || track.markers.len() > 256
                || track
                    .markers
                    .iter()
                    .any(|m| !(0.0..=1.0).contains(&m.phase))
            {
                return Err("invalid marker track");
            }
            track
                .markers
                .sort_unstable_by(|x, y| x.phase.total_cmp(&y.phase).then(x.id.cmp(&y.id)));
            if track.markers.windows(2).any(|w| w[0] == w[1]) {
                return Err("duplicate marker");
            }
        }
        Ok(Self {
            tracks,
            clips,
            last: None,
            hits: Vec::with_capacity(capacity),
            capacity,
            dropped: 0,
        })
    }
    pub fn hits(&self) -> &[MarkerHit] {
        &self.hits
    }
    /// Reset explicitly before reusing on another playback context. Seek itself
    /// emits nothing. Repeated samples, editor scrubbing and gallery are silent.
    pub fn reset(&mut self) {
        self.last = None;
        self.clear();
    }
    fn clear(&mut self) {
        self.hits.clear();
        self.dropped = 0;
    }
    fn report(&self) -> MarkerReport {
        MarkerReport {
            emitted: self.hits.len(),
            dropped: self.dropped,
        }
    }
    fn segment(
        track: &MarkerTrack,
        range: (f32, f32, bool, u64),
        buf: &mut Vec<MarkerHit>,
        cap: usize,
        dropped: &mut u64,
    ) {
        let (from, to, include_from, cycle) = range;
        for m in &track.markers {
            // Treat sub-microphase float drift consistently at both ends. A
            // marker accepted within this tolerance cannot fire again next tick.
            let epsilon = if to > from { 8. * f32::EPSILON } else { 0. };
            if (m.phase > from + epsilon || include_from && m.phase >= from)
                && m.phase <= to + epsilon
            {
                if buf.len() < cap {
                    buf.push(MarkerHit {
                        clip: track.clip,
                        id: m.id,
                        phase: m.phase,
                        cycle_offset: cycle,
                    });
                } else {
                    *dropped = dropped.saturating_add(1);
                }
            }
        }
    }
    fn collect(&mut self, clip: usize, mode: Playback, from: f32, to: f32, wraps: u64) {
        self.clear();
        let entry = self.last != Some((clip, mode));
        self.last = Some((clip, mode));
        let Ok(index) = self.tracks.binary_search_by_key(&clip, |t| t.clip) else {
            return;
        };
        let track = &self.tracks[index];
        let markers = &track.markers;
        if markers.is_empty() {
            return;
        }
        // Phase zero fires on first entry at zero, on wrap, not on a seek to
        // zero in the same clip. At a wrap, outgoing phase 1 precedes phase 0.
        if wraps == 0 {
            Self::segment(
                track,
                (from, to, entry && from == 0., 0),
                &mut self.hits,
                self.capacity,
                &mut self.dropped,
            );
            return;
        }
        Self::segment(
            track,
            (from, 1., entry && from == 0., 0),
            &mut self.hits,
            self.capacity,
            &mut self.dropped,
        );
        let mut cycle = 1u64;
        while cycle < wraps && self.hits.len() < self.capacity {
            Self::segment(
                track,
                (0., 1., true, cycle),
                &mut self.hits,
                self.capacity,
                &mut self.dropped,
            );
            cycle += 1;
        }
        if cycle < wraps {
            self.dropped = self
                .dropped
                .saturating_add((wraps - cycle).saturating_mul(markers.len() as u64));
        }
        Self::segment(
            track,
            (0., to, true, wraps),
            &mut self.hits,
            self.capacity,
            &mut self.dropped,
        );
    }
}
impl Director {
    /// Advance the actual base clock and publish its crossed authored markers.
    /// A changed clip at nonzero normalized phase never backfills missed events.
    /// This is opt-in; ordinary `advance`, externally timed phase layers and
    /// `seek_base_phase` never publish anything. No implicit audio/VFX/gameplay.
    pub fn advance_marked(
        &mut self,
        seconds: f32,
        events: &mut AnimationEvents,
    ) -> Result<MarkerReport, &'static str> {
        if events.clips != self.clip_count() {
            return Err("marker bank mismatch");
        }
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("invalid marked delta");
        }
        if self.paused {
            events.clear();
            return Ok(events.report());
        }
        let cursor = self.base;
        let duration = self.model.clips[cursor.index].duration;
        let from = (cursor.time / duration).clamp(0., 1.);
        let wraps = if cursor.mode == Playback::Loop && seconds > 0.0 {
            ((f64::from(cursor.time) + f64::from(seconds) * f64::from(cursor.rate))
                / f64::from(duration)) as u64
        } else {
            0
        };
        self.advance(seconds)?;
        let to = self.base_phase().clamp(0., 1.);
        events.collect(cursor.index, cursor.mode, from, to, wraps);
        Ok(events.report())
    }
}
#[cfg(test)]
mod tests {
    use super::super::{PhasePolicy, tests::fixture};
    use super::*;
    use alloc::vec;
    fn track(clip: usize) -> MarkerTrack {
        MarkerTrack {
            clip,
            markers: vec![
                AnimationMarker { phase: 0., id: 7 },
                AnimationMarker { phase: 0.25, id: 1 },
                AnimationMarker { phase: 0.50, id: 2 },
                AnimationMarker { phase: 1., id: 3 },
            ],
        }
    }
    fn ids(e: &AnimationEvents) -> Vec<u32> {
        e.hits().iter().map(|x| x.id).collect()
    }
    #[test]
    fn entry_boundary_pause_seek_and_once() {
        let mut d = fixture();
        d.play_base(0, Playback::Once, 1., 0., PhasePolicy::Restart)
            .unwrap();
        let mut e = AnimationEvents::new(&d, vec![track(0)], 16).unwrap();
        d.advance_marked(0., &mut e).unwrap();
        assert_eq!(ids(&e), vec![7]);
        d.advance_marked(0.25, &mut e).unwrap();
        assert_eq!(ids(&e), vec![1]);
        d.advance_marked(0., &mut e).unwrap();
        assert!(e.hits().is_empty());
        d.pause(true);
        d.advance_marked(1., &mut e).unwrap();
        assert!(e.hits().is_empty());
        assert_eq!(d.base_phase(), 0.25);
        d.pause(false);
        d.seek_base_phase(0.75).unwrap();
        d.advance_marked(0.25, &mut e).unwrap();
        assert_eq!(ids(&e), vec![3]);
        d.advance_marked(1., &mut e).unwrap();
        assert!(e.hits().is_empty());
    }
    #[test]
    fn wrap_order_and_overflow_exact() {
        let mut d = fixture();
        d.play_base(0, Playback::Loop, 1., 0., PhasePolicy::Restart)
            .unwrap();
        let mut e = AnimationEvents::new(&d, vec![track(0)], 16).unwrap();
        d.advance_marked(0.75, &mut e).unwrap();
        assert_eq!(ids(&e), vec![7, 1, 2]);
        d.advance_marked(0.5, &mut e).unwrap();
        assert_eq!(ids(&e), vec![3, 7, 1]);
        assert_eq!(e.hits()[0].cycle_offset, 0);
        assert_eq!(e.hits()[1].cycle_offset, 1);
        let mut d = fixture();
        d.play_base(0, Playback::Loop, 1., 0., PhasePolicy::Restart)
            .unwrap();
        let mut e = AnimationEvents::new(&d, vec![track(0)], 2).unwrap();
        let r = d.advance_marked(1000., &mut e).unwrap();
        assert_eq!(ids(&e), vec![7, 1]);
        assert_eq!(
            r,
            MarkerReport {
                emitted: 2,
                dropped: 3999
            }
        );
        assert_eq!(d.base_phase(), 0.);
    }
    #[test]
    fn invalid_and_interrupted_entry() {
        let mut d = fixture();
        assert!(AnimationEvents::new(&d, vec![track(0), track(0)], 16).is_err());
        assert!(
            AnimationEvents::new(
                &d,
                vec![MarkerTrack {
                    clip: 0,
                    markers: vec![AnimationMarker {
                        phase: f32::NAN,
                        id: 0
                    }]
                }],
                16
            )
            .is_err()
        );
        let mut e = AnimationEvents::new(&d, vec![track(0), track(1)], 16).unwrap();
        d.advance_marked(0.25, &mut e).unwrap();
        d.play_base_at_phase(1, Playback::Once, 1., 0.1, 0.5)
            .unwrap();
        d.advance_marked(0.25, &mut e).unwrap();
        assert!(e.hits().is_empty());
        assert!(d.advance_marked(f32::NAN, &mut e).is_err());
        assert_eq!(d.base_phase(), 0.75);
    }
}
