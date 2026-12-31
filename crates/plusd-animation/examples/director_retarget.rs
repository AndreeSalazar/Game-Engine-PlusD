//! Offline artist tool: sample a named PLSDIR01 clip through the real Director,
//! retarget it to a separately named rig, and write a single-clip PLSDIR01 bank
//! with a matching SHA256 manifest. Inputs and existing outputs never change.
#[cfg(feature = "recipe")]
mod exporter {
    use glam::{Mat4, Vec3};
    use plusd_animation::{DirectorBank, JointAlias, Matrix, PhasePolicy, Playback, RetargetPlan};
    use serde::{Deserialize, Serialize};
    use std::{
        env,
        fmt::Write as _,
        fs,
        io::{Read, Write as _},
        path::Path,
    };

    const MAX_BANK: usize = 128 * 1024 * 1024;
    const MAX_JSON: usize = 1024 * 1024;
    const MAX_JOINT_FRAMES: usize = 1_000_000;
    type AnyError = Box<dyn std::error::Error>;

    #[derive(Deserialize, Serialize)]
    struct ClipEntry {
        name: String,
        frames: usize,
    }
    #[derive(Deserialize, Serialize)]
    struct Manifest {
        format: String,
        fps: u32,
        bones: Vec<String>,
        sha256: String,
        clips: Vec<ClipEntry>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Alias {
        source: String,
        target: String,
    }

    fn read(path: &Path, limit: usize) -> Result<Vec<u8>, AnyError> {
        let file = fs::File::open(path)?;
        if file.metadata()?.len() > limit as u64 {
            return Err("retarget input exceeds size limit".into());
        }
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err("retarget input exceeds size limit".into());
        }
        Ok(bytes)
    }

    // SHA-256 for matching a bank's existing manifest. Only the digest of the
    // exact bytes decoded is accepted; no shell utilities or external service.
    fn digest(bytes: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut state = [
            0x6a09e667u32,
            0xbb67ae85,
            0x3c6ef372,
            0xa54ff53a,
            0x510e527f,
            0x9b05688c,
            0x1f83d9ab,
            0x5be0cd19,
        ];
        let compress = |s: &mut [u32; 8], block: &[u8; 64]| {
            let mut w = [0u32; 64];
            for (v, b) in w[..16].iter_mut().zip(block.as_chunks::<4>().0) {
                *v = u32::from_be_bytes(*b);
            }
            for i in 16..64 {
                let x = w[i - 15];
                let y = w[i - 2];
                w[i] = w[i - 16]
                    .wrapping_add(x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3))
                    .wrapping_add(w[i - 7])
                    .wrapping_add(y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10));
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *s;
            for (&k, &v) in K.iter().zip(&w) {
                let t1 = h
                    .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                    .wrapping_add((e & f) ^ (!e & g))
                    .wrapping_add(k)
                    .wrapping_add(v);
                let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                    .wrapping_add((a & b) ^ (a & c) ^ (b & c));
                (a, b, c, d, e, f, g, h) =
                    (t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g);
            }
            for (x, v) in s.iter_mut().zip([a, b, c, d, e, f, g, h]) {
                *x = x.wrapping_add(v);
            }
        };
        let (blocks, remainder) = bytes.as_chunks::<64>();
        for block in blocks {
            compress(&mut state, block);
        }
        let mut final_blocks = [0u8; 128];
        let n = if remainder.len() < 56 { 64 } else { 128 };
        final_blocks[..remainder.len()].copy_from_slice(remainder);
        final_blocks[remainder.len()] = 0x80;
        final_blocks[n - 8..n].copy_from_slice(&((bytes.len() as u64) * 8).to_be_bytes());
        for block in final_blocks[..n].as_chunks::<64>().0 {
            compress(&mut state, block);
        }
        let mut out = String::with_capacity(64);
        for word in state {
            write!(&mut out, "{word:08x}").expect("write to string");
        }
        out
    }

    fn validate_manifest(
        bytes: &[u8],
        bank: &DirectorBank,
        manifest: &Manifest,
    ) -> Result<(), AnyError> {
        let count = bank.director.pose().len();
        if manifest.format != "PLSDIR01"
            || manifest.fps != bank.fps
            || manifest.bones.len() != count
            || manifest.clips.len() != bank.names.len()
            || manifest.sha256.len() != 64
            || !manifest.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || !digest(bytes).eq_ignore_ascii_case(&manifest.sha256)
        {
            return Err("retarget bank and manifest identity differ".into());
        }
        if manifest.bones.iter().enumerate().any(|(i, n)| {
            n.is_empty()
                || n.len() > 128
                || n.chars().any(char::is_control)
                || manifest.bones[..i].contains(n)
        }) {
            return Err("invalid or ambiguous rig manifest names".into());
        }
        for (i, c) in manifest.clips.iter().enumerate() {
            let duration = bank
                .director
                .clip_duration(i)
                .ok_or("manifest clip missing")?;
            let frames = (duration * bank.fps as f32).round() as usize + 1;
            if c.name != bank.names[i] || c.frames != frames {
                return Err("retarget manifest clip table differs from bank".into());
            }
        }
        Ok(())
    }

    fn sample(bank: &mut DirectorBank, frame: usize, frames: usize) -> Result<(), &'static str> {
        // PLSDIR01 authors STEP at the encoded lattice. Sample the interior of
        // each key's interval, not its floating-point boundary; preserve the exact
        // final key. This is not a new timeline or interpolation implementation.
        let phase = ((frame as f32 + 0.25) / (frames - 1) as f32).min(1.0);
        bank.director.seek_base_phase(phase)
    }

    fn append_u32(bytes: &mut Vec<u8>, n: usize) -> Result<(), AnyError> {
        bytes.extend_from_slice(&u32::try_from(n)?.to_le_bytes());
        Ok(())
    }
    fn append_floats(bytes: &mut Vec<u8>, values: &[f32]) -> Result<(), AnyError> {
        if values.iter().any(|v| !v.is_finite()) {
            return Err("retarget local transform not finite".into());
        }
        for v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        Ok(())
    }

    /// Reconstruct target-local TRS from RetargetPlan's validated model matrices.
    /// The target bank's bind scales are the authoritative values, not a new fit.
    fn append_pose(
        out: &mut Vec<u8>,
        target: &DirectorBank,
        pose: &[Matrix],
    ) -> Result<(), AnyError> {
        let nodes = target.director.source_animator().nodes();
        for (i, node) in nodes.iter().enumerate() {
            let world = Mat4::from_cols_array_2d(&pose[i]);
            let local = node.parent.map_or(world, |p| {
                Mat4::from_cols_array_2d(&pose[p]).inverse() * world
            });
            if !local.is_finite() || local.determinant() <= 0.0 {
                return Err("invalid target-local affine pose".into());
            }
            let (scale, rotation, translation) = local.to_scale_rotation_translation();
            let expected = Vec3::splat(node.rest.scale);
            if !scale.is_finite()
                || !rotation.is_finite()
                || (scale - expected).abs().max_element() > 0.002 * node.rest.scale
            {
                return Err("unexpected target-local retarget scale".into());
            }
            append_floats(out, &translation.to_array())?;
            append_floats(out, &rotation.normalize().to_array())?;
            append_floats(out, &expected.to_array())?;
        }
        Ok(())
    }

    fn write_pair(output: &Path, bytes: &[u8], manifest: &[u8]) -> Result<(), AnyError> {
        let manifest_path = output.with_extension("manifest.json");
        if output.extension().and_then(|s| s.to_str()) != Some("dirbank") {
            return Err("retarget output needs .dirbank extension".into());
        }
        // create_new is authoritative even if another process wins a race.
        if output.exists() || manifest_path.exists() {
            return Err("retarget output or manifest already exists".into());
        }
        let mut bank_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)?;
        let mut manifest_file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&manifest_path)
        {
            Ok(f) => f,
            Err(e) => {
                drop(bank_file);
                let _ = fs::remove_file(output);
                return Err(e.into());
            }
        };
        let saved = (|| -> std::io::Result<()> {
            bank_file.write_all(bytes)?;
            manifest_file.write_all(manifest)?;
            bank_file.sync_all()?;
            manifest_file.sync_all()
        })()
        .map_err(AnyError::from);
        drop(bank_file);
        drop(manifest_file);
        if saved.is_err() {
            let _ = fs::remove_file(output);
            let _ = fs::remove_file(&manifest_path);
        }
        saved
    }

    pub fn main() -> Result<(), AnyError> {
        let args: Vec<_> = env::args_os().collect();
        if !(7..=9).contains(&args.len()) {
            return Err("usage: director_retarget SOURCE.dirbank SOURCE.manifest.json TARGET.dirbank TARGET.manifest.json SOURCE_CLIP OUTPUT.dirbank [ALIASES.json|-] [OUTPUT_CLIP_NAME]".into());
        }
        let source_bytes = read(Path::new(&args[1]), MAX_BANK)?;
        let target_bytes = read(Path::new(&args[3]), MAX_BANK)?;
        let source_manifest: Manifest =
            serde_json::from_slice(&read(Path::new(&args[2]), MAX_JSON)?)?;
        let target_manifest: Manifest =
            serde_json::from_slice(&read(Path::new(&args[4]), MAX_JSON)?)?;
        let mut source = DirectorBank::decode(&source_bytes)?;
        let target = DirectorBank::decode(&target_bytes)?;
        validate_manifest(&source_bytes, &source, &source_manifest)?;
        validate_manifest(&target_bytes, &target, &target_manifest)?;
        let name = args[5].to_str().ok_or("clip name must be UTF-8")?;
        let output_name = args
            .get(8)
            .map_or(Some(name), |v| v.to_str())
            .ok_or("output clip name must be UTF-8")?;
        if output_name.is_empty()
            || output_name.len() > 256
            || output_name.chars().any(char::is_control)
        {
            return Err("invalid output clip name".into());
        }
        let i = source.clip_index(name).ok_or("source clip not found")?;
        let frames = source_manifest.clips[i].frames;
        let joints = target.director.pose().len();
        if frames
            .checked_mul(joints.max(source.director.pose().len()))
            .is_none_or(|n| n > MAX_JOINT_FRAMES)
        {
            return Err("retarget job exceeds joint-frame limit".into());
        }
        let aliases: Vec<Alias> = match args.get(7) {
            Some(path) if path != "-" => serde_json::from_slice(&read(Path::new(path), MAX_JSON)?)?,
            _ => Vec::new(),
        };
        let aliases: Vec<_> = aliases
            .iter()
            .map(|a| JointAlias {
                source: &a.source,
                target: &a.target,
            })
            .collect();
        let source_names: Vec<_> = source_manifest.bones.iter().map(String::as_str).collect();
        let target_names: Vec<_> = target_manifest.bones.iter().map(String::as_str).collect();
        let plan = RetargetPlan::new(
            source.director.source_animator().nodes(),
            &source_names,
            target.director.source_animator().nodes(),
            &target_names,
            &aliases,
        )?;
        let mut scratch = plan.scratch();
        let mut pose = vec![[[0.0; 4]; 4]; joints];
        // Keep the target bank's exact bind table and hierarchy, but encode a
        // standalone clip at the source's original frame count and cadence.
        let head = 20 + joints * 44;
        let length = head + 8 + output_name.len() + frames * joints * 40;
        if length > MAX_BANK {
            return Err("retarget output exceeds bank size limit".into());
        }
        let mut out = Vec::with_capacity(length);
        out.extend_from_slice(b"PLSDIR01");
        append_u32(&mut out, joints)?;
        append_u32(&mut out, source.fps as usize)?;
        append_u32(&mut out, 1)?;
        out.extend_from_slice(
            target_bytes
                .get(20..head)
                .ok_or("truncated target bind table")?,
        );
        append_u32(&mut out, output_name.len())?;
        append_u32(&mut out, frames)?;
        out.extend_from_slice(output_name.as_bytes());
        source
            .director
            .play_base(i, Playback::Once, 1., 0., PhasePolicy::Restart)?;
        for f in 0..frames {
            sample(&mut source, f, frames)?;
            plan.retarget_pose(source.director.pose(), &mut pose, &mut scratch)?;
            append_pose(&mut out, &target, &pose)?;
        }
        if out.len() != length {
            return Err("retarget bank size differs from expected".into());
        }
        // Decode through the production bank decoder and compare all resulting
        // model matrices against a fresh retarget. No successful output without
        // a round-trip, including the bind table and endpoint.
        let mut check = DirectorBank::decode(&out)?;
        if check.director.bind_pose()? != target.director.bind_pose()?
            || check.names != [output_name]
            || check.fps != source.fps
        {
            return Err("retarget output rig or clip did not round-trip".into());
        }
        check
            .director
            .play_base(0, Playback::Once, 1., 0., PhasePolicy::Restart)?;
        let mut worst = 0.0f32;
        for f in 0..frames {
            sample(&mut source, f, frames)?;
            plan.retarget_pose(source.director.pose(), &mut pose, &mut scratch)?;
            sample(&mut check, f, frames)?;
            if check.director.pose().len() != pose.len() {
                return Err("retarget round-trip pose dimensions differ".into());
            }
            for (actual, expected) in check.director.pose().iter().zip(&pose) {
                for (&x, &y) in actual.iter().flatten().zip(expected.iter().flatten()) {
                    let error = (x - y).abs() / y.abs().max(1.0);
                    if !error.is_finite() || error > 0.002 {
                        return Err(
                            format!("retarget round-trip differs at frame {f}: {error}").into()
                        );
                    }
                    worst = worst.max(error);
                }
            }
        }
        let manifest = Manifest {
            format: "PLSDIR01".into(),
            fps: source.fps,
            bones: target_manifest.bones,
            sha256: digest(&out),
            clips: vec![ClipEntry {
                name: output_name.into(),
                frames,
            }],
        };
        validate_manifest(&out, &check, &manifest)?;
        let manifest_data = serde_json::to_vec_pretty(&manifest)?;
        write_pair(Path::new(&args[6]), &out, &manifest_data)?;
        println!(
            "Retarget: {} of {} target joints mapped; {} frames at {} Hz; root ratio {:.5}; round-trip worst relative matrix error {:.7}; output SHA256 {}",
            plan.mapped_joints(),
            joints,
            frames,
            source.fps,
            plan.root_motion_scale(),
            worst,
            manifest.sha256
        );
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn sha256_known_vectors_and_multiblock() {
            assert_eq!(
                digest(b""),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            );
            assert_eq!(
                digest(b"abc"),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            );
            assert_eq!(
                digest(&[b'a'; 1000]),
                "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
            );
            assert_eq!(
                digest(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
            );
        }
        #[test]
        fn encode_named_rig_preserves_bind_and_rejects_wrong_hash() {
            let name = "walk";
            let mut bytes = b"PLSDIR01".to_vec();
            append_u32(&mut bytes, 1).unwrap();
            append_u32(&mut bytes, 24).unwrap();
            append_u32(&mut bytes, 1).unwrap();
            bytes.extend_from_slice(&u32::MAX.to_le_bytes());
            let pose = [0., 0., 0., 0., 0., 0., 1., 1., 1., 1.];
            append_floats(&mut bytes, &pose).unwrap();
            append_u32(&mut bytes, name.len()).unwrap();
            append_u32(&mut bytes, 2).unwrap();
            bytes.extend_from_slice(name.as_bytes());
            append_floats(&mut bytes, &pose).unwrap();
            append_floats(&mut bytes, &pose).unwrap();
            let bank = DirectorBank::decode(&bytes).unwrap();
            let mut manifest = Manifest {
                format: "PLSDIR01".into(),
                fps: 24,
                bones: vec!["root".into()],
                sha256: digest(&bytes),
                clips: vec![ClipEntry {
                    name: name.into(),
                    frames: 2,
                }],
            };
            validate_manifest(&bytes, &bank, &manifest).unwrap();
            manifest.sha256 = "0".repeat(64);
            assert!(validate_manifest(&bytes, &bank, &manifest).is_err());
            let mut encoded = Vec::new();
            append_pose(&mut encoded, &bank, bank.director.pose()).unwrap();
            assert_eq!(encoded.len(), 40);
        }
    }
}

#[cfg(feature = "recipe")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    exporter::main()
}
#[cfg(not(feature = "recipe"))]
fn main() {
    eprintln!("Build director_retarget with --features recipe");
    std::process::exit(2);
}
