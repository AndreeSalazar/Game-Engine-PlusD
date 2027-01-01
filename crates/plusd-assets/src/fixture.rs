//! Original, test-only GLB. One indexed triangle with an embedded row ramp,
//! optionally instanced under an animated parent. No game assets on disk.
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

pub(super) fn glb(animated: bool) -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [
        [0.0_f32, 0., 0.],
        [1., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [0., 0., 1.],
        [0., 0., 1.],
        [0., 0., 1.],
        [0., 0., 1.], // three packed UV pairs
    ] {
        bin.extend(v.into_iter().flat_map(f32::to_le_bytes));
    }
    bin.extend([0_u16, 1, 2, 0].into_iter().flat_map(u16::to_le_bytes));
    bin.extend(
        [0.0_f32, 1., 0., 0., 0., 1., 0., 0.]
            .into_iter()
            .flat_map(f32::to_le_bytes),
    );
    assert_eq!(bin.len(), 136);
    let ramp: Vec<u8> = (0..128u8).flat_map(|row| [row; 128]).collect();
    PngEncoder::new(&mut bin)
        .write_image(&ramp, 128, 128, ExtendedColorType::L8)
        .unwrap();
    let topology = if animated {
        let clips = ["Idle","Celebrate","Sleep"].map(|name| {
            r#"{"name":"NAME","samplers":[{"input":4,"output":5}],"channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]}"#.replace("NAME", name)
        });
        format!(
            r#""nodes":[{{"children":[1,2,3,4,5]}},{{"mesh":0}},{{"mesh":0}},{{"mesh":0}},{{"mesh":0}},{{"mesh":0}}],"animations":[{}]"#,
            clips.join(",")
        )
    } else {
        r#""nodes":[{"mesh":0}]"#.to_owned()
    };
    let mut json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
      "buffers":[{"byteLength":TOTAL}],
      "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":36},
      {"buffer":0,"byteOffset":72,"byteLength":24},{"buffer":0,"byteOffset":96,"byteLength":6},
      {"buffer":0,"byteOffset":104,"byteLength":8},{"buffer":0,"byteOffset":112,"byteLength":24},
      {"buffer":0,"byteOffset":136,"byteLength":PNG_SIZE}],
      "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
      {"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"},
      {"bufferView":2,"componentType":5126,"count":3,"type":"VEC2"},
      {"bufferView":3,"componentType":5123,"count":3,"type":"SCALAR"},
      {"bufferView":4,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[1]},
      {"bufferView":5,"componentType":5126,"count":2,"type":"VEC3"}],
      "images":[{"bufferView":6,"mimeType":"image/png"}],"textures":[{"source":0}],
      "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}],
      "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2},"indices":3,"material":0}]}],TOPOLOGY}"#
        .replace("TOTAL", &bin.len().to_string())
        .replace("PNG_SIZE", &(bin.len()-136).to_string())
        .replace("TOPOLOGY", &topology).into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    bin.resize(bin.len().next_multiple_of(4), 0);
    let mut out = b"glTF\x02\0\0\0".to_vec();
    out.extend(((28 + json.len() + bin.len()) as u32).to_le_bytes());
    for (tag, data) in [(b"JSON", json), (b"BIN\0", bin)] {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(tag);
        out.extend(data);
    }
    out
}
