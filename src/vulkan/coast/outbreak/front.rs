//! Optional scripted prologue. Authored box rigs share the encounter clock.
//! NPCs keep moving off camera and do not participate in player targeting.
use super::{Game, Point, STEP, distance};
use serde::Deserialize;
use std::{
    error::Error,
    path::{Path, PathBuf},
};
type V = [f32; 3];
type Part = (V, V, V, i8);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Front {
    #[serde(skip)]
    pub(super) rehearsal: bool,
    models: Vec<Vec<Part>>,
    actors: Vec<Actor>,
    pub(super) signal: Point,
    times: [f32; 3],
    cues: [String; 6],
    #[serde(skip)]
    state: State,
    #[serde(skip)]
    batch: Batch,
    #[serde(skip)]
    save: Option<PathBuf>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Civilian,
    Walker,
    Unit,
    Beacon,
}
#[derive(Deserialize)]
struct Actor {
    model: usize,
    role: Role,
    a: V,
    b: V,
    period: f32,
    offset: f32,
    team: u8,
    hp: u8,
}
#[derive(Default)]
struct State {
    age: f32,
    shift: f32,
    contact: bool,
    diverted: bool,
    live: bool,
    war: bool,
    hits: Vec<u8>,
    shots: Vec<Shot>,
    rounds: u32,
    mark: Option<[usize; 3]>,
}
struct Shot {
    from: V,
    to: V,
    target: usize,
    t: f32,
    team: u8,
}
fn blend(a: V, b: V, t: f32) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn sweep(time: f32) -> f32 {
    1. - (time.rem_euclid(2.) - 1.).abs()
}
impl Front {
    // Called on a fresh, detached scene. No filesystem, device or player input.
    pub(super) fn profile(&mut self) -> serde_json::Value {
        let mut times = Vec::with_capacity(180);
        let mut peak = 0;
        let mut reserved = 0;
        let mut changes = 0;
        self.state.war = true;
        self.state.age = self.times[1];
        for tick in 0..210 {
            let clock = tick as f32 * STEP;
            self.state.age += STEP;
            self.battle(clock);
            let old_capacity = (self.batch.v.capacity(), self.batch.i.capacity());
            let start = std::time::Instant::now();
            let mesh = self.geometry(clock);
            let (v, i) = (&mesh.v, &mesh.i);
            std::hint::black_box((&v, &i));
            let elapsed = start.elapsed().as_nanos() as u64;
            let bytes = v.len() * 40 + mesh.indices().len() * 4;
            reserved = reserved.max(v.capacity() * 40 + i.capacity() * 4);
            changes += usize::from(old_capacity != (v.capacity(), i.capacity()));
            peak = peak.max(bytes);
            if tick >= 30 {
                times.push(elapsed);
            }
        }
        let mut ordered = times.clone();
        ordered.sort_unstable();
        let q = |p: usize| ordered[(ordered.len() * p).div_ceil(100) - 1];
        serde_json::json!({"actors":self.actors.len(),"warmup":30,"peak_payload_bytes":peak,
            "peak_capacity_bytes":reserved,"capacity_growth_ticks":changes,"samples_ns":times,
            "p50_ns":q(50),"p95_ns":q(95),"p99_ns":q(99)})
    }
    pub(super) fn validate(&self) -> Result<(), Box<dyn Error>> {
        let [a, b, c] = self.times;
        let pos = |v: V| v.iter().all(|k| k.abs() <= 2000.);
        let unit = |n: f32| n.is_finite() && n > 0. && n <= 256.;
        if !(0. < a && a < b && b < c && c <= 300.)
            || self
                .signal
                .iter()
                .any(|n| !n.is_finite() || n.abs() > 2000.)
            || self
                .cues
                .iter()
                .any(|s| s.is_empty() || s.len() > 165 || s.chars().any(char::is_control))
            || !(1..=64).contains(&self.actors.len())
            || !(1..=16).contains(&self.models.len())
            || self.models.iter().any(|m| {
                m.is_empty()
                    || m.iter().any(|&(p, d, t, k)| {
                        !pos(p)
                            || !d.into_iter().all(unit)
                            || t.iter().any(|n| !(0.0..=16.).contains(n))
                            || !(-2..=2).contains(&k)
                    })
            })
            || self.actors.iter().any(|u| {
                u.model >= self.models.len()
                    || !pos(u.a)
                    || !pos(u.b)
                    || !(0.5..=300.).contains(&u.period)
                    || !(0.0..=2.).contains(&u.offset)
                    || u.hp == 0
                    || u.team > 2
                    || matches!(u.role, Role::Unit) != (u.team > 0)
            })
            || self
                .actors
                .iter()
                .map(|u| self.models[u.model].len())
                .sum::<usize>()
                > 4800
        {
            return Err("frente inválido".into());
        }
        Ok(())
    }
    pub(super) fn bind(&mut self, root: &Path) {
        if std::env::var_os("PLUSD_LOCAL_CHECKPOINT").as_deref() == Some(std::ffi::OsStr::new("1"))
            && std::env::var_os("PLUSD_VK_FRAMES").is_none()
        {
            self.save = Some(root.join("PlusD.checkpoint.json"));
        }
    }
    pub(super) fn reset(&mut self, g: &mut Game, waves: &[Vec<[f32; 3]>]) {
        self.state = State {
            hits: self.actors.iter().map(|u| u.hp).collect(),
            ..State::default()
        };
        g.dirty = true;
        g.running = std::env::var_os("PLUSD_VK_FRAMES").is_none();
        let checkpoint = if self.rehearsal {
            Some([3, 0, 0])
        } else {
            self.save
                .as_deref()
                .and_then(|p| read_checkpoint(p, waves.len()))
        };
        let Some([stage, wave, signal]) = checkpoint else {
            return;
        };
        g.collected = stage > 0;
        self.state.contact = g.collected;
        self.state.diverted = signal == 1;
        if self.state.diverted {
            self.state.shift = 24.;
        }
        self.state.war = stage >= 2;
        self.state.live = stage == 3;
        self.state.age = match stage {
            1 => self.times[0],
            2 => self.times[1],
            3 => self.times[2],
            _ => 0.,
        };
        if self.state.live {
            g.wave = wave;
            g.spawn(&waves[wave]);
        }
        self.state.mark = Some([stage, wave, signal]);
        eprintln!("PlusD · punto de control {stage} · oleada {}", wave + 1);
    }
    pub(super) fn label(&self) -> Option<&str> {
        let s = &self.state;
        let index = if !s.contact {
            0
        } else if s.age < self.times[0] {
            1
        } else if !s.war {
            2
        } else if !s.diverted && !s.live {
            3
        } else if !s.live {
            4
        } else if s.age < self.times[2] + 3.0 {
            5
        } else {
            return None;
        };
        Some(&self.cues[index])
    }
    fn checkpoint(&mut self, g: &Game) {
        let Some(path) = &self.save else { return };
        let s = &mut self.state;
        let mark = [
            if s.live {
                3
            } else if s.war {
                2
            } else if s.contact && s.age >= self.times[0] {
                1
            } else {
                0
            },
            g.wave,
            usize::from(s.diverted),
        ];
        if mark[0] == 0 || s.mark == Some(mark) {
            return;
        }
        let result = write_checkpoint(path, mark);
        if let Err(e) = result {
            eprintln!("PlusD · no se pudo guardar {e}");
            self.save = None;
        } else {
            s.mark = Some(mark);
        }
    }
    pub(super) fn step(&mut self, g: &mut Game, p: Point, waves: &[Vec<[f32; 3]>]) -> bool {
        let s = &mut self.state;
        s.contact |= g.collected;
        if s.contact {
            s.age += STEP;
        }
        if s.age >= self.times[1] && !s.war {
            s.war = true;
            eprintln!(
                "PlusD · combate entre facciones · {} unidades",
                self.actors.iter().filter(|u| u.team > 0).count()
            );
        }
        if s.war && !s.diverted && distance(p, self.signal) < 1.65 {
            s.diverted = true;
            eprintln!("PlusD · desvío de ruta activado");
        }
        if s.diverted {
            s.shift = (s.shift + STEP * 3.).min(24.);
        }
        if !s.live && s.age >= self.times[2] {
            s.live = true;
            g.spawn(&waves[0]);
            eprintln!("PlusD · encuentro activo");
        }
        if !s.live {
            g.single = false;
            g.trigger = false;
        }
        if s.war {
            self.battle(g.clock);
        }
        self.checkpoint(g);
        self.state.live
    }
    fn position(&self, u: &Actor, clock: f32) -> V {
        let s = &self.state;
        let mut p = blend(
            u.a,
            u.b,
            match u.role {
                Role::Civilian => ((s.age - self.times[0] - u.offset) / u.period).clamp(0., 1.),
                Role::Walker => sweep(clock / u.period + u.offset),
                Role::Unit => sweep((s.age - self.times[1]).max(0.) / u.period + u.offset),
                Role::Beacon => 0.,
            },
        );
        if matches!(u.role, Role::Walker) && s.diverted {
            p[2] += s.shift;
        }
        p
    }
    fn battle(&mut self, clock: f32) {
        let s = &mut self.state;
        for shot in &mut s.shots {
            let prev = shot.t;
            shot.t += STEP / 0.78;
            if prev < 1. && shot.t >= 1. {
                let hp = &mut s.hits[shot.target];
                *hp = hp.saturating_sub(1);
            }
        }
        s.shots.retain(|shot| shot.t < 1.46);
        let tick = s.rounds;
        s.rounds = s.rounds.wrapping_add(1);
        for (i, u) in self.actors.iter().enumerate() {
            if u.team == 0 || self.state.hits[i] == 0 || !(tick + i as u32 * 7).is_multiple_of(25) {
                continue;
            }
            let mut from = self.position(u, clock);
            let Some((target, v)) = self
                .actors
                .iter()
                .enumerate()
                .filter(|(j, v)| v.team > 0 && v.team != u.team && self.state.hits[*j] > 0)
                .min_by_key(|(j, _)| j.abs_diff(i))
            else {
                continue;
            };
            let mut to = self.position(v, clock);
            from[1] += 1.48;
            to[1] += 1.0;
            if self.state.shift > 12. && u.team == 2 && !tick.is_multiple_of(3) {
                continue;
            }
            self.state.shots.push(Shot {
                from,
                to,
                target,
                t: 0.,
                team: u.team,
            });
        }
    }
    pub(super) fn upload(
        &mut self,
        clock: f32,
        present: &mut plusd_vulkan::Present<plusd_window::Window>,
    ) -> Result<(), Box<dyn Error>> {
        let mesh = self.geometry(clock);
        present.load_world_layer(super::CROWD + 1, &mesh.v, mesh.indices())?;
        Ok(())
    }
    fn geometry(&mut self, clock: f32) -> &Batch {
        let mut mesh = std::mem::take(&mut self.batch);
        mesh.v.clear();
        let s = &self.state;
        for (i, u) in self.actors.iter().enumerate() {
            let base = self.position(u, clock);
            let walker = matches!(u.role, Role::Walker);
            let work = matches!(u.role, Role::Civilian);
            let pulse = matches!(u.role, Role::Beacon);
            let stride = clock * (if walker { 1.55 } else { 5.4 }) + i as f32 * 0.8;
            let fallen = s.hits[i] == 0;
            let retreat =
                work && s.age > self.times[0] && s.age < self.times[0] + u.period + u.offset;
            for &(p, mut d, mut tint, k) in &self.models[u.model] {
                let mut q = std::array::from_fn(|j| base[j] + p[j]);
                if fallen {
                    q[1] = base[1] + 0.22 + p[2];
                    q[2] = base[2] - p[1];
                    d.swap(1, 2);
                    tint = tint.map(|a| a * 0.3);
                } else if pulse {
                    if tint[1] > 1. {
                        tint = if s.diverted {
                            [0.2, 4., 1.]
                        } else if s.war {
                            [4., 1. + (clock * 5.).sin(), 0.1]
                        } else {
                            [0.1, 0.3, 0.45]
                        };
                    }
                } else if walker {
                    q[1] += stride.sin().abs() * 0.75;
                    q[2] += (stride * 0.5).cos() * 1.1;
                    if k != 0 {
                        let a = stride + if k < 0 { std::f32::consts::PI } else { 0. };
                        if k.abs() == 1 {
                            q[0] += a.sin() * 8.5 * (1. - p[1] / 48.);
                            q[1] += a.cos().max(0.) * 5. - stride.sin().abs() * 0.75;
                        } else {
                            q[0] -= a.sin() * 4.0;
                            q[1] += a.cos() * 1.5;
                        }
                    }
                } else if work && !retreat {
                    if k.abs() == 2 {
                        q[1] += 0.15 * stride.sin();
                        q[2] += 0.1 * stride.cos();
                    }
                } else if k != 0 {
                    let dir = k.signum() as f32;
                    if k.abs() == 1 {
                        q[if work { 2 } else { 0 }] += dir * 0.19 * stride.sin();
                        q[1] += 0.14 * (stride.cos() * dir).max(0.);
                    } else {
                        q[1] += 0.04 * stride.sin();
                    }
                }
                mesh.add(q, d, tint);
            }
        }
        for shot in &s.shots {
            let t = shot.t;
            let color = if shot.team == 1 {
                [0.36, 3.5, 6.]
            } else {
                [7., 1.1, 0.15]
            };
            if t < 1. {
                for k in 0..6 {
                    let phase = (t - k as f32 * 0.014).max(0.);
                    let mut p = blend(shot.from, shot.to, phase);
                    p[1] += 4. * phase * (1. - phase) * 1.55;
                    mesh.add(p, [0.29, 0.065, 0.07], color);
                }
                if t < 0.15 {
                    mesh.add(shot.from, [0.5; 3], [6., 3., 1.]);
                }
            } else {
                for n in 0..8 {
                    let a = n as f32 * 2.4;
                    let f = (t - 1.) * 2.;
                    let mut p = shot.to;
                    p[0] += a.cos() * f * 1.65;
                    p[2] += a.sin() * f * 1.4;
                    p[1] += f * (4. - f * 2.8) + a.cos() * 0.3;
                    let c = if f < 0.48 {
                        [5., 1.8, 0.2]
                    } else {
                        [0.11, 0.10, 0.14]
                    };
                    mesh.add(p, [0.55 * (1. - f); 3], c);
                }
            }
        }
        mesh.finish();
        self.batch = mesh;
        &self.batch
    }
}
#[derive(Default)]
pub(super) struct Batch {
    pub(super) v: Vec<[f32; 10]>,
    i: Vec<u32>,
}
impl Batch {
    // Each emitted face always uses the same two triangles. Only extend
    // the index cache at its high-water mark and submit the live prefix.
    pub(super) fn finish(&mut self) {
        for face in self.i.len() / 6..self.v.len() / 4 {
            let base = (face * 4) as u32;
            self.i.extend([0, 1, 2, 0, 2, 3].map(|n| base + n));
        }
    }
    pub(super) fn indices(&self) -> &[u32] {
        &self.i[..self.v.len() / 4 * 6]
    }
    pub(super) fn add(&mut self, p: V, d: V, t: V) {
        let mat = if t.iter().any(|v| *v > 1.) { 436. } else { 9. };
        for axis in 0..3 {
            let a = (axis + 1) % 3;
            let b = (axis + 2) % 3;
            for sign in [-1., 1.] {
                let mut n = [0.; 3];
                n[axis] = sign;
                for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    let mut q = p;
                    q[axis] += d[axis] * sign * 0.5;
                    q[a] += d[a] * x * 0.5;
                    q[b] += d[b] * y * sign * 0.5;
                    self.v
                        .push([q[0], q[1], q[2], n[0], n[1], n[2], mat, t[0], t[1], t[2]]);
                }
            }
        }
    }
}
fn read_checkpoint(path: &Path, n: usize) -> Option<[usize; 3]> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 128 {
        return None;
    }
    let [stage, wave, signal] =
        serde_json::from_slice::<[usize; 3]>(&std::fs::read(path).ok()?).ok()?;
    ((1..=3).contains(&stage) && wave < n && signal <= 1 && (stage == 3 || wave == 0))
        .then_some([stage, wave, signal])
}
fn write_checkpoint(path: &Path, data: [usize; 3]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = std::fs::File::create_new(&tmp)?;
    let result = (|| {
        f.write_all(&serde_json::to_vec(&data)?)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn front() -> Front {
        serde_json::from_str(r#"{"models":[[[[0,1,0],[1,1,1],[1,1,1],1]]],
        "actors":[{"model":0,"role":"unit","a":[1,0,0],"b":[3,0,0],"period":2,"offset":0,"team":1,"hp":4},
        {"model":0,"role":"unit","a":[-1,0,0],"b":[-3,0,0],"period":2,"offset":0,"team":2,"hp":4},
        {"model":0,"role":"walker","a":[-40,0,-90],"b":[40,0,-90],"period":15,"offset":0,"team":0,"hp":1}],
        "signal":[4,2],"times":[1,2,9],"cues":["a","b","c","d","e","f"]}"#).unwrap()
    }
    #[test]
    fn contact_gates_war_then_enemies_and_redirects_walker() {
        let mut f = front();
        f.validate().unwrap();
        let mut game = Game::default();
        let waves = [vec![[0., 0., 1.]]];
        f.reset(&mut game, &waves);
        for i in 0..60 {
            game.clock = i as f32 * STEP;
            assert!(!f.step(&mut game, [4., 2.], &waves));
        }
        assert!(!f.state.war);
        game.collected = true;
        for _ in 0..85 {
            game.clock += STEP;
            assert!(!f.step(&mut game, [4., 2.], &waves));
        }
        assert!(f.state.war && f.state.diverted && f.state.hits[0] < 4 && f.state.hits[1] < 4);
        assert_eq!(f.state.hits[2], 1);
        assert!(f.position(&f.actors[2], game.clock)[2] > -90.);
        assert!(game.enemies.is_empty());
        let before = f.geometry(1.).v.clone();
        assert_ne!(before, f.geometry(2.).v);
        for _ in 0..60 {
            game.clock += STEP;
            f.step(&mut game, [4., 2.], &waves);
        }
        assert_eq!(game.enemies.len(), 1);
        f.actors[0].model = 99;
        assert!(f.validate().is_err());
    }
    #[test]
    fn reused_faces_submit_only_the_live_prefix_and_regrow() {
        let mut batch = Batch::default();
        for count in [12, 1, 0, 5, 19] {
            batch.v.clear();
            for _ in 0..count {
                batch.add([0.; 3], [1.; 3], [0.; 3]);
            }
            batch.finish();
            let mut expected = Vec::new();
            for base in (0..count * 24).step_by(4) {
                expected.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            assert_eq!(batch.indices(), expected);
        }
    }
    #[test]
    fn checkpoint_rejects_invalid_wave_and_restores_progress() {
        let p = std::env::current_exe()
            .unwrap()
            .with_extension("checkpoint-test.json");
        write_checkpoint(&p, [3, 8, 1]).unwrap();
        assert_eq!(read_checkpoint(&p, 2), None);
        write_checkpoint(&p, [3, 1, 1]).unwrap();
        let mut f = front();
        f.save = Some(p.clone());
        let mut g = Game::default();
        f.reset(&mut g, &[vec![[0., 0., 1.]], vec![[2., 0., 1.]]]);
        assert!(g.collected && f.state.diverted && f.state.live);
        assert_eq!(g.enemies[0].pos, [2., 0.]);
        std::fs::remove_file(p).unwrap();
    }
}
