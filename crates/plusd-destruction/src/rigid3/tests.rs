//! Unit tests of the 3D rigid solver; moved out of rigid3.rs to respect the 1000-line gate.
use super::*;
use crate::{Face, Impulse, Profiles, clip_convex};

fn box_faces(b: Bounds) -> Vec<Face> {
    let mut result = Vec::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for positive in [true, false] {
            let mut n = [0.0; 3];
            n[axis] = if positive { 1.0 } else { -1.0 };
            let mut ring = [(false, false), (true, false), (true, true), (false, true)];
            if !positive {
                ring.reverse();
            }
            let points = ring
                .into_iter()
                .map(|(ju, jv)| {
                    let mut p = [0.0; 3];
                    p[axis] = if positive { b.max[axis] } else { b.min[axis] };
                    p[u] = if ju { b.max[u] } else { b.min[u] };
                    p[v] = if jv { b.max[v] } else { b.min[v] };
                    p
                })
                .collect();
            result.push(Face {
                points,
                normal: n,
                interior: false,
            });
        }
    }
    result
}

fn cooked(center: V, half: V) -> CookedPiece {
    let bounds = Bounds::from_center(center, half);
    CookedPiece {
        bounds,
        volume: bounds.volume(),
        anchored: true,
    }
}

fn fixture(parts: &[CookedPiece]) -> Structure {
    Structure::from_cooked(parts, &[], Material::Masonry, Profiles::default(), [0.0; 3])
        .unwrap()
        .with_rigid3()
}

fn tetra(points: [V; 4]) -> RigidHull {
    let faces = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]].map(|ids| {
        let [a, b, c] = ids.map(|i| points[i]);
        Face {
            points: vec![a, b, c],
            normal: unit(cross(sub(b, a), sub(c, a))).unwrap(),
            interior: false,
        }
    });
    RigidHull::from_faces(&faces, math::bounds(points.into_iter())).unwrap()
}

#[test]
fn true_tetrahedra_reject_aabb_false_contacts_and_raycast_actual_faces() {
    let a = tetra([[0.0, 0.0, 0.0], X, Y, [0.0, 0.0, 1.0]]);
    assert!((a.volume - 1.0 / 6.0).abs() < 1e-6);
    assert!(a.center.iter().all(|v| (*v + 0.25).abs() < 1e-6));
    let mut b = a.clone();
    let q = [0.5, 0.5, 0.5, 0.5];
    // Mirror the first tetrahedron through the midpoint; restoring plane
    // directions is not needed for this SAT-only ghost-overlap control.
    b.vertices.iter_mut().for_each(|p| *p = scale(*p, -1.0));
    let mut wa = Shape::default();
    let mut wb = Shape::default();
    wa.refresh(&a, [0.0; 3], q);
    wb.refresh(&b, [0.0; 3], q);
    assert!(wa.bound.unwrap().overlaps(wb.bound.unwrap()));
    assert!(sat(&wa, &wb).is_none());
    let v = |p| rotate(q, p);
    assert!(
        a.ray(
            [0.0; 3],
            q,
            v([-0.35, -0.35, 2.0]),
            v([0.0, 0.0, -1.0]),
            9.0
        )
        .is_some()
    );
    assert!(
        a.ray([0.0; 3], q, v([0.45, 0.45, 2.0]), v([0.0, 0.0, -1.0]), 9.0)
            .is_none()
    );
}

#[test]
fn cross_edge_axis_rejects_the_overlap_that_face_axes_miss() {
    let a = RigidHull::cuboid(Bounds::from_center([0.0; 3], [0.77, 0.17, 0.24]));
    let b = RigidHull::cuboid(Bounds::from_center([0.0; 3], [0.62, 0.24, 0.22]));
    let qa = [0.042535, 0.036607, 0.138339, 0.988794];
    let qb = [0.750945, 0.511409, 0.398105, 0.126709];
    let mut a_world = Shape::default();
    let mut b_world = Shape::default();
    a_world.refresh(&a, [0.0; 3], qa);
    b_world.refresh(&b, [-0.171932, 0.584330, -0.393148], qb);
    assert!(a_world.bound.unwrap().overlaps(b_world.bound.unwrap()));
    for &n in a_world.axes.iter().chain(&b_world.axes) {
        let (amin, amax) = projection(&a_world.vertices, n);
        let (bmin, bmax) = projection(&b_world.vertices, n);
        assert!(amax >= bmin && bmax >= amin);
    }
    assert!(sat(&a_world, &b_world).is_none());
}

#[test]
fn imported_hull_rejects_open_and_inverted_geometry() {
    let b = Bounds::from_center([0.0; 3], [0.50; 3]);
    let mut faces = box_faces(b);
    assert!(RigidHull::from_faces(&faces, b).is_some());
    let last = faces.pop().unwrap();
    assert!(RigidHull::from_faces(&faces, b).is_none());
    faces.push(last);
    faces[0].points.reverse();
    assert!(RigidHull::from_faces(&faces, b).is_none());
}

#[test]
fn split_obliquely_at_current_pose_without_intersecting_real_hulls() {
    let parent = cooked([0.0, 2.0, 0.0], [0.5; 3]);
    let mut sim = fixture(&[parent, cooked([9.0, 0.5, 0.0], [0.5; 3])]);
    sim.bodies[0].piece.dynamic = true;
    sim.bodies[0].orientation = advance(IDENTITY, [1.8, -0.88, 2.25], 0.45);
    let q = sim.orientation_3d(0).unwrap();
    assert!(q[..3].iter().all(|p| p.abs() > 0.01));
    sim.bodies[0].piece.translation = [0.4, 0.8, 0.3];
    let old = sim.bodies[0];
    let n = unit([0.63, 0.41, 0.65]).unwrap();
    let parts = [1.0, -1.0].map(|d| {
        let axis = scale(n, d);
        let mut faces = box_faces(parent.bounds);
        clip_convex(&mut faces, axis, dot(axis, parent.bounds.center()));
        let b = math::bounds(faces.iter().flat_map(|f| f.points.iter().copied()));
        let hull = RigidHull::from_faces(&faces, b).unwrap();
        (
            CookedPiece {
                bounds: b,
                volume: hull.volume,
                anchored: false,
            },
            hull,
        )
    });
    assert!(parts[0].0.bounds.overlaps(parts[1].0.bounds));
    let ids = sim.split_volumes(0, &parts, pivot(&old), 0.72).unwrap();
    assert_eq!(ids, [0, 2]);
    assert_eq!(sim.volume_count(), 2);
    for (id, (part, hull)) in ids.into_iter().zip(parts.iter()) {
        let b = &sim.bodies[id];
        let w = add(pivot(b), rotate(q, hull.vertices[0]));
        let original = add(part.bounds.center(), hull.vertices[0]);
        let expected = add(
            pivot(&old),
            rotate(q, sub(original, old.piece.original.center())),
        );
        assert!(dot(sub(w, expected), sub(w, expected)) < 1e-8);
        assert_eq!(sim.orientation_3d(id), Some(q));
    }
}

#[test]
fn resting_3d_stack_sleeps_retains_colliders_and_wakes_from_push() {
    let mut sim = fixture(&[
        cooked([0.0, 0.25, 0.0], [0.30, 0.25, 0.28]),
        cooked([0.0, 0.80, 0.0], [0.27, 0.25, 0.29]),
    ]);
    sim.bodies.iter_mut().for_each(|b| b.piece.dynamic = true);
    for _ in 0..660 {
        sim.step(|_| Some(0.0), &[]);
    }
    assert_eq!(
        sim.sleeping(),
        2,
        "q={:?} pos={:?}",
        sim.orientation_3d(1),
        sim.bodies[1].piece.translation
    );
    assert_eq!(sim.moving(), 0);
    let before = sim.collider_bounds(1).unwrap();
    assert!(before.min[1] > 0.44);
    assert!(
        sim.raycast_collider(1, [0.0, 3.0, 0.0], [0.0, -1.0, 0.0], 5.0)
            .is_some()
    );
    assert!(sim.push(0, Impulse::new(X, 1950.0).unwrap()));
    sim.step(|_| Some(0.0), &[]);
    assert!(!sim.is_sleeping(0) && !sim.is_sleeping(1));
    for _ in 0..900 {
        sim.step(|_| Some(0.0), &[]);
    }
    assert!(
        sim.collider_bounds(1).unwrap().min[1] < 0.15,
        "upper={:?}; lower={:?}",
        sim.collider_bounds(1),
        sim.collider_bounds(0)
    );
    assert!(sim.collider_bounds(1).unwrap().min[1] > -0.015);
    assert_eq!(sim.sleeping(), 2);
}

#[test]
fn off_center_3d_body_contact_transmits_motion_and_torque() {
    let mut sim = fixture(&[
        cooked([-0.52, 0.65, 0.10], [0.25, 0.22, 0.24]),
        cooked([0.12, 0.71, -0.10], [0.25, 0.30, 0.24]),
    ]);
    sim.bodies.iter_mut().for_each(|b| b.piece.dynamic = true);
    sim.bodies[0].velocity = [6.0, -0.44, 0.34];
    sim.bodies[1].orientation = advance(IDENTITY, [1.8, -0.88, 2.25], 0.10);
    let before = sim.orientation_3d(1).unwrap();
    let mut contacts = 0;
    let mut transfer = 0;
    for _ in 0..55 {
        let step = sim.step(|_| Some(0.0), &[]);
        contacts += step.angular_contacts;
        transfer += step.transfers;
    }
    let q = sim.orientation_3d(1).unwrap();
    assert!(contacts > 0 && transfer > 0);
    assert!(q.iter().zip(before).any(|(&a, b)| (a - b).abs() > 0.03));
    assert!((q.into_iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-5);
    assert!(sim.bodies[1].piece.translation[0] > 0.03);
}
