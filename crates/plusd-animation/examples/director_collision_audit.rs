//! Real skinned geometry, fixed cameras, before/after collision evidence. No
//! second animation evaluator; the images use Director+Skin and the same guard.
#[cfg(feature = "recipe")]
mod audit {
    use glam::{Mat4, Vec3};
    use plusd_animation::{
        CollisionFrame, CollisionRecipe, DirectorBank, Matrix, PhasePolicy, Playback,
        PoseCollision, Skin, VisualBox,
    };
    use plusd_cpu_kernels::ash::{self, Backend, Layout};
    use serde_json::json;
    use std::{
        env, fs,
        io::{BufWriter, Write},
        path::Path,
    };
    type ErrBox = Box<dyn std::error::Error>;
    const W: usize = 448;
    const H: usize = 448;
    fn read(path: &str, limit: u64) -> Result<Vec<u8>, ErrBox> {
        if fs::metadata(path)?.len() > limit {
            return Err("input exceeds limit".into());
        }
        Ok(fs::read(path)?)
    }
    fn word(d: &[u8], at: usize) -> Result<usize, ErrBox> {
        Ok(u32::from_le_bytes(d.get(at..at + 4).ok_or("header")?.try_into()?) as usize)
    }
    fn half(d: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(d[at..at + 2].try_into().unwrap())
    }
    struct Mesh {
        skin: Skin,
        indices: Vec<u32>,
        colors: Vec<[f32; 3]>,
    }
    fn mesh(path: &str, weights: &str, bind: &[Matrix]) -> Result<Mesh, ErrBox> {
        let m = read(path, 32 * 1024 * 1024)?;
        let w = read(weights, 64 * 1024 * 1024)?;
        let layout = match m.get(..4) {
            Some(b"ASH1") => Layout::Ash1,
            Some(b"ASH2") => Layout::Ash2,
            _ => return Err("mesh signature".into()),
        };
        let nv = word(&m, 4)?;
        let ni = word(&m, 8)?;
        if nv == 0 || nv > 100000 || ni == 0 || ni > 300000 || !ni.is_multiple_of(3) {
            return Err("mesh bounds".into());
        }
        let end = 12 + nv * layout.stride();
        if m.len() != end + ni * 4
            || word(&w, 4)? != nv
            || word(&w, 8)? != bind.len()
            || w.len() < 36 + 20 * nv
        {
            return Err("mesh/skin mismatch".into());
        }
        let mut vertices = vec![[0.; 9]; nv];
        let mut uv = (layout == Layout::Ash2).then(|| vec![[0.; 3]; nv]);
        ash::decode(
            layout,
            &m[12..end],
            &mut vertices,
            uv.as_deref_mut(),
            Backend::Rust,
        )
        .map_err(|_| "mesh decode")?;
        let indices: Vec<_> = m[end..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect();
        if indices.iter().any(|&i| i as usize >= nv) {
            return Err("index range".into());
        }
        let mut influences = Vec::with_capacity(nv);
        for i in 0..nv {
            let row = &w[36 + i * 20..36 + (i + 1) * 20];
            let ids = std::array::from_fn(|j| half(row, j * 2));
            let raw: [u16; 4] = std::array::from_fn(|j| half(row, 8 + j * 2));
            if raw.iter().map(|x| u32::from(*x)).sum::<u32>() != 65535 {
                return Err("bad weights".into());
            }
            influences.push((ids, raw.map(|v| f32::from(v) / 65535.)));
        }
        let inverse = bind
            .iter()
            .map(|m| {
                Mat4::from(glam::Affine3A::from_mat4(Mat4::from_cols_array_2d(m)).inverse())
                    .to_cols_array_2d()
            })
            .collect();
        let rest = vertices
            .iter()
            .map(|v| v[..6].try_into().unwrap())
            .collect();
        let colors = vertices.iter().map(|v| [v[6], v[7], v[8]]).collect();
        Ok(Mesh {
            skin: Skin::new(rest, influences, (0..bind.len()).collect(), inverse)?,
            indices,
            colors,
        })
    }
    struct Shot {
        clip: usize,
        frame: usize,
        phase: f32,
        before: Vec<Matrix>,
        after: Vec<Matrix>,
        gain: f32,
        raw: f32,
        left: f32,
        world: Option<CollisionFrame>,
        bx: Option<VisualBox>,
    }
    #[allow(clippy::too_many_arguments)]
    fn snap(
        path: &Path,
        positions: &[[f32; 6]],
        colors: &[[f32; 3]],
        indices: &[u32],
        center: Vec3,
        scale: f32,
        az: f32,
        el: f32,
        wall: Option<(CollisionFrame, VisualBox)>,
    ) -> Result<(), ErrBox> {
        let dir = Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos());
        let right = Vec3::Y.cross(dir).normalize();
        let up = dir.cross(right);
        let project = |v: Vec3| {
            let p = v - center;
            [
                (W as f32 * 0.5) + p.dot(right) * scale,
                (H as f32 * 0.5) - p.dot(up) * scale,
                p.dot(dir),
            ]
        };
        let xyz: Vec<_> = positions
            .iter()
            .map(|v| project(Vec3::new(v[0], v[1], v[2])))
            .collect();
        let mut depth = vec![f32::NEG_INFINITY; W * H];
        let mut pixels = vec![0u8; W * H * 3];
        for (i, px) in pixels.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let y = i / W;
            px.copy_from_slice(if y.is_multiple_of(32) {
                &[26, 40, 52]
            } else {
                &[13, 20, 29]
            });
        }
        let light = Vec3::new(-0.4, 0.8, -0.6).normalize();
        let edge = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| {
            (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
        };
        for tri in indices.as_chunks::<3>().0 {
            let [i, j, k] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let [a, b, c] = [xyz[i], xyz[j], xyz[k]];
            let area = edge(a, b, c[0], c[1]);
            if area.abs() < 1e-6 {
                continue;
            }
            let minx = a[0].min(b[0]).min(c[0]).floor().max(0.) as usize;
            let maxx = a[0].max(b[0]).max(c[0]).ceil().min((W - 1) as f32) as usize;
            let miny = a[1].min(b[1]).min(c[1]).floor().max(0.) as usize;
            let maxy = a[1].max(b[1]).max(c[1]).ceil().min((H - 1) as f32) as usize;
            if minx > maxx || miny > maxy {
                continue;
            }
            let n = Vec3::new(positions[i][3], positions[i][4], positions[i][5]);
            let shade = 0.60 + 0.40 * n.dot(light).max(0.);
            let color = colors[i].map(|v| (v.clamp(0., 1.) * shade * 255.) as u8);
            for y in miny..=maxy {
                for x in minx..=maxx {
                    let fx = x as f32 + 0.5;
                    let fy = y as f32 + 0.5;
                    let wa = edge(b, c, fx, fy) / area;
                    let wb = edge(c, a, fx, fy) / area;
                    let wc = 1. - wa - wb;
                    if wa >= 0. && wb >= 0. && wc >= 0. {
                        let d = wa * a[2] + wb * b[2] + wc * c[2];
                        let at = y * W + x;
                        if d > depth[at] {
                            depth[at] = d;
                            pixels[3 * at..3 * at + 3].copy_from_slice(&color);
                        }
                    }
                }
            }
        }
        // Outline of the authored world AABB, projected in the very same views;
        // this is a diagnostic proxy overlay, not a second scene renderer.
        if let Some((f, b)) = wall {
            let mut corners = [[0.; 3]; 8];
            for (i, p) in corners.iter_mut().enumerate() {
                let world = Vec3::new(
                    if i & 1 == 0 { b.min[0] } else { b.max[0] },
                    if i & 2 == 0 { b.min[1] } else { b.max[1] },
                    if i & 4 == 0 { b.min[2] } else { b.max[2] },
                );
                let model =
                    glam::Quat::from_rotation_y(-f.yaw) * (world - Vec3::from_array(f.origin));
                *p = project(model);
            }
            for i in 0..8 {
                for bit in [1, 2, 4] {
                    let k = i ^ bit;
                    if k < i {
                        continue;
                    }
                    let a = corners[i];
                    let b = corners[k];
                    let steps =
                        ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) as usize).clamp(1, 3000);
                    for x in 0..=steps {
                        let u = x as f32 / steps as f32;
                        let px = (a[0] + (b[0] - a[0]) * u).round() as i32;
                        let py = (a[1] + (b[1] - a[1]) * u).round() as i32;
                        if px >= 0 && py >= 0 && px < W as i32 && py < H as i32 {
                            let at = (py as usize * W + px as usize) * 3;
                            pixels[at..at + 3].copy_from_slice(&[247, 178, 55]);
                        }
                    }
                }
            }
        }
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        let mut e = png::Encoder::new(BufWriter::new(file), W as u32, H as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()?.write_image_data(&pixels)?;
        Ok(())
    }
    fn pictures(out: &Path, label: &str, shot: &Shot, mesh: &mut Mesh) -> Result<(), ErrBox> {
        let base = mesh.skin.deform(&shot.before)?.to_vec();
        let fixed = mesh.skin.deform(&shot.after)?.to_vec();
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for p in base.iter().chain(&fixed) {
            let v = Vec3::new(p[0], p[1], p[2]);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let center = (lo + hi) * 0.5;
        let scale = 0.78 * H as f32 / (hi - lo).length().max(0.1);
        let wall = shot.world.zip(shot.bx);
        for (view, az, el) in [
            ("front", std::f32::consts::PI, 0.),
            ("side", std::f32::consts::FRAC_PI_2, 0.),
            ("back", 0., 0.),
            ("angle", 2.3, 0.34),
        ] {
            for (tag, vertices) in [("before", &base), ("after", &fixed)] {
                snap(
                    &out.join(format!("{label}-{tag}-{view}.png")),
                    vertices,
                    &mesh.colors,
                    &mesh.indices,
                    center,
                    scale,
                    az,
                    el,
                    wall,
                )?;
            }
        }
        Ok(())
    }
    pub fn main() -> Result<(), ErrBox> {
        let args: Vec<_> = env::args().collect();
        if args.len() != 6 {
            return Err("usage: director_collision_audit BANK MESH MOTION RECIPE OUTDIR".into());
        }
        let out = Path::new(&args[5]);
        if !out.is_dir() {
            return Err("create explicit output directory first".into());
        }
        let mut bank = DirectorBank::decode(&read(&args[1], 128 * 1024 * 1024)?)?;
        let recipe: CollisionRecipe = serde_json::from_slice(&read(&args[4], 1024 * 1024)?)?;
        let boxes = recipe.boxes.clone();
        let mut guard = PoseCollision::new(&bank.director, recipe)?;
        let mut mesh = mesh(&args[2], &args[3], &bank.director.bind_pose()?)?;
        let mut shot = None::<Shot>;
        let mut wall = None::<Shot>;
        let mut frames = 0;
        let mut before = 0.;
        let mut after = 0.;
        let mut hits = 0u64;
        let mut corrected = 0u64;
        let mut rejects = 0u64;
        let mut clips = Vec::new();
        // This actor origin is near the actual right-side pillar at z=0,
        // but its root stays outside the box; the diagnostic never moves it.
        let world = CollisionFrame {
            origin: [10.42, 0., 0.],
            yaw: 0.,
        };
        let bx = boxes
            .iter()
            .copied()
            .find(|b| b.min[0] > 10.6 && b.min[2] < 0. && b.max[2] > 0. && b.min[0] < 11.0);
        for i in 0..bank.names.len() {
            bank.director
                .play_base(i, Playback::Once, 1., 0., PhasePolicy::Restart)?;
            let duration = bank.director.clip_duration(i).ok_or("duration")?;
            let count = (duration * bank.fps as f32).round() as usize + 1;
            let (mut a, mut b, mut n, mut c) = (0., 0., 0, 0);
            for f in 0..count {
                let phase = f as f32 / (count - 1) as f32;
                bank.director.seek_base_phase(phase)?;
                let original = bank.director.pose().to_vec();
                let mut pose = original.clone();
                let r = guard.correct(&mut pose, None)?;
                if r.after.total > r.before.total + 1e-5 {
                    return Err("non-monotone correction".into());
                }
                if pose[0] != original[0] {
                    return Err("root changed".into());
                }
                frames += 1;
                a += r.before.total;
                b += r.after.total;
                n += u64::from(r.before.count > 0);
                c += u64::from(r.accepted > 0);
                rejects += u64::from(r.rejected);
                // Optional contact-sheet samples of every clip at normalized phase 1/2.
                // Use identical cameras and transforms before/after; output remains explicit.
                if f == count / 2 && env::var_os("PLUSD_ANIMATION_AUDIT_ALL_VIEWS").is_some() {
                    let sample = Shot {
                        clip: i,
                        frame: f,
                        phase,
                        before: original.clone(),
                        after: pose.clone(),
                        gain: 0.,
                        raw: r.before.total,
                        left: r.after.total,
                        world: None,
                        bx: None,
                    };
                    pictures(out, &format!("clip-{i:03}"), &sample, &mut mesh)?;
                }
                let gain = r.before.total - r.after.total;
                if gain > 0. && shot.as_ref().is_none_or(|s| gain > s.gain) {
                    shot = Some(Shot {
                        clip: i,
                        frame: f,
                        phase,
                        before: original.clone(),
                        after: pose,
                        gain,
                        raw: r.before.total,
                        left: r.after.total,
                        world: None,
                        bx: None,
                    });
                }
                if let Some(bx) = bx {
                    let mut pose = original.clone();
                    let rr = guard.correct(&mut pose, Some(world))?;
                    let gain = rr.before.total - rr.after.total;
                    if rr.before.total > r.before.total + 0.001
                        && gain > 0.
                        && wall.as_ref().is_none_or(|s| gain > s.gain)
                    {
                        wall = Some(Shot {
                            clip: i,
                            frame: f,
                            phase,
                            before: original,
                            after: pose,
                            gain,
                            raw: rr.before.total,
                            left: rr.after.total,
                            world: Some(world),
                            bx: Some(bx),
                        });
                    }
                }
            }
            before += a;
            after += b;
            hits += n;
            corrected += c;
            clips.push(json!({"clip":bank.names[i],"frames":count,"hit_frames":n,"corrected_frames":c,"before":a,"after":b}));
        }
        let shot = shot.ok_or("no corrected authored pose")?;
        pictures(out, "self", &shot, &mut mesh)?;
        let wall = wall.ok_or("no wall contact in selected fixture")?;
        pictures(out, "wall", &wall, &mut mesh)?;
        let report = json!({"clips":clips,"frames":frames,"hits":hits,"corrected":corrected,"rejections":rejects,"before":before,"after":after,"self_view":{"clip":bank.names[shot.clip],"frame":shot.frame,"phase":shot.phase,"before":shot.raw,"after":shot.left},"wall_view":{"clip":bank.names[wall.clip],"frame":wall.frame,"phase":wall.phase,"before":wall.raw,"after":wall.left},"renderer":"CPU orthographic actual skinned mesh; amber box is visual proxy; not gameplay framebuffer"});
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join("audit.json"))?;
        write!(file, "{}", serde_json::to_string_pretty(&report)?)?;
        println!(
            "PASS clips={} frames={frames} hits={hits} corrected={corrected} total {:.6}->{:.6} rejected={rejects}; self={} frame={} wall={} frame={}",
            bank.names.len(),
            before,
            after,
            bank.names[shot.clip],
            shot.frame,
            bank.names[wall.clip],
            wall.frame
        );
        Ok(())
    }
}
#[cfg(feature = "recipe")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    audit::main()
}
#[cfg(not(feature = "recipe"))]
fn main() {
    eprintln!("Enable recipe feature");
    std::process::exit(2);
}
