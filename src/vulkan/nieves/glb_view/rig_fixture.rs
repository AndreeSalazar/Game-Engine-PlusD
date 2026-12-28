//! Original GLB skeletal fixture; CPU deformation is the GPU oracle.
use plusd_animation::{Animator, Interpolation, Keys, Node, Playback, Skin, Track, Transform};
use plusd_assets::{Values, load_glb};
use std::path::Path;

#[test]
fn two_joint_glb_preserves_root_and_rotates_tip_then_returns() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rigged-two-joint.glb");
    let model = load_glb(&path).unwrap();
    let skin = model.skin.unwrap();
    assert_eq!(skin.joints.len(), 2);
    assert_eq!(model.parts.len(), 2);
    assert_eq!(model.clips[0].name, "Bend");
    let rest = model.vertices.clone();
    let nodes = model
        .nodes
        .into_iter()
        .map(|n| Node {
            parent: n.parent,
            rest: Transform {
                translation: n.translation,
                rotation: n.rotation,
                scale: n.scale,
            },
        })
        .collect();
    let clips = model
        .clips
        .into_iter()
        .map(|c| {
            c.channels
                .into_iter()
                .map(|t| Track {
                    node: t.node,
                    times: t.times,
                    keys: match t.values {
                        Values::Translation(v) => Keys::Translation(v),
                        Values::Rotation(v) => Keys::Rotation(v),
                        Values::Scale(v) => Keys::Scale(v),
                    },
                    interpolation: if t.step {
                        Interpolation::Step
                    } else {
                        Interpolation::Linear
                    },
                })
                .collect()
        })
        .collect();
    let mut animator = Animator::new(nodes, clips).unwrap();
    let mut deformer = Skin::new(
        rest.clone(),
        skin.influences,
        skin.joints,
        skin.inverse_bind,
    )
    .unwrap();
    animator.play(0, Playback::Once).unwrap();
    assert_eq!(deformer.deform(animator.pose()).unwrap(), rest.as_slice());
    assert!(!animator.advance(0.5));
    let bent = deformer.deform(animator.pose()).unwrap();
    for (before, after) in rest.iter().zip(bent) {
        if before[1] < 0.5 {
            assert_eq!(before, after);
        }
        if before[1] > 1.9 {
            assert!((after[0] + 1.).abs() < 1e-5);
            assert!((after[1] - (1. + before[0])).abs() < 1e-5);
            assert!((after[5] - 1.).abs() < 1e-5);
        }
    }
    assert!(animator.advance(0.5));
    assert_eq!(deformer.deform(animator.pose()).unwrap(), rest.as_slice());
}
