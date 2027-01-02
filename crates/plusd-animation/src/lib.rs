//! Clip playback and hierarchical pose evaluation without a window or GPU.
#![no_std]

extern crate alloc;

use alloc::{vec, vec::Vec};
use glam::{Mat4, Quat, Vec3};

mod retarget;
pub use retarget::{JointAlias, RetargetPlan, RetargetScratch};
mod grip;
pub use grip::{GripContact, blend_grip_basis};
mod collision;
pub use collision::{
    BodyCapsule, CollisionFrame, CollisionRecipe, CollisionReport, LimbCollision, LimbPair,
    Penetration, PoseCollision, VisualBox,
};
mod contact;
pub use contact::{
    ContactFrame, ContactProbe, ContactReport, ContactSettings, FootContacts, FootSpec,
};
mod baked_actions;
pub use baked_actions::BakedActions;
mod bank;
pub use bank::DirectorBank;
mod director;
pub use director::{
    AdditiveComposer, AdditiveLayer, AdditiveReport, AnimationEvents, AnimationMarker,
    BalanceJoint, BalanceReport, BodyBalance, BodyBalanceRecipe, BridgeReport, Director,
    FollowJoint, FollowRecipe, FollowReport, JointMask, LoopReport, LoopVelocity, MarkerHit,
    MarkerReport, MarkerTrack, PhaseLayer, PhasePolicy, PoseBridge, PriorityLayer, SecondaryPose,
};
mod cycle;
pub use cycle::{AlignmentMethod, CycleLandmarks};
mod state_graph;
pub use state_graph::{CycleMarkers, GraphState, GraphTransition, StateGraph, StateId};
#[cfg(feature = "recipe")]
mod recipe;
#[cfg(feature = "recipe")]
pub use recipe::GraphRecipe;
mod presentation;
pub use presentation::{BodyClock, Cadence, PresentationClock};
mod upper_aim;
pub use upper_aim::{AimReport, AimSegment, UpperAim, UpperAimRecipe, UpperCadence};
mod momentum;
pub use momentum::{MomentumRecipe, MomentumResponse};
mod muscle_skin;
pub use muscle_skin::{MuscleReport, MuscleSegment, MuscleSkin, MuscleSkinRecipe};
mod skin;
pub use skin::{JointPalette, Skin};

pub type Matrix = [[f32; 4]; 4];

#[derive(Clone, Copy)]
pub struct Transform {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
}

pub struct Node {
    pub parent: Option<usize>,
    pub rest: Transform,
}

#[derive(Clone, Copy)]
pub enum Interpolation {
    Step,
    Linear,
}

pub enum Keys {
    Translation(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
}

pub struct Track {
    pub node: usize,
    pub times: Vec<f32>,
    pub keys: Keys,
    pub interpolation: Interpolation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Loop,
    Once,
}

pub struct Animator {
    nodes: Vec<Node>,
    order: Vec<usize>,
    clips: Vec<Clip>,
    local: Vec<Transform>,
    scales: Vec<[f32; 3]>,
    pose: Vec<Matrix>,
    active: usize,
    playback: Playback,
    time: f32,
}

struct Clip {
    tracks: Vec<Track>,
    duration: f32,
}

impl Animator {
    /// Read-only reference skeleton, used by the offline retarget workshop.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    pub fn new(nodes: Vec<Node>, tracks: Vec<Vec<Track>>) -> Result<Self, &'static str> {
        if tracks.is_empty() {
            return Err("animation needs at least one clip");
        }
        let order = parent_first(&nodes)?;
        let mut clips = Vec::with_capacity(tracks.len());
        for tracks in tracks {
            let mut channels = vec![[false; 3]; nodes.len()];
            let mut duration = 0.0_f32;
            for track in &tracks {
                if track.node >= nodes.len()
                    || track.times.is_empty()
                    || track
                        .times
                        .iter()
                        .any(|time| !time.is_finite() || *time < 0.0)
                    || track.times.windows(2).any(|pair| pair[0] >= pair[1])
                {
                    return Err("invalid animation target or key times");
                }
                let (channel, count, valid) = match &track.keys {
                    Keys::Translation(keys) => {
                        (0, keys.len(), keys.iter().flatten().all(|x| x.is_finite()))
                    }
                    Keys::Rotation(keys) => {
                        (1, keys.len(), keys.iter().copied().all(valid_rotation))
                    }
                    Keys::Scale(keys) => (
                        2,
                        keys.len(),
                        keys.iter().flatten().all(|x| (0.001..=1000.0).contains(x)),
                    ),
                };
                if !valid || count != track.times.len() || channels[track.node][channel] {
                    return Err("invalid or duplicate animation channel");
                }
                channels[track.node][channel] = true;
                duration = duration.max(track.times[count - 1]);
            }
            if duration <= 0.0 {
                return Err("animation clip must have a positive duration");
            }
            clips.push(Clip { tracks, duration });
        }

        let local = nodes.iter().map(|node| node.rest).collect();
        let scales = nodes.iter().map(|node| [node.rest.scale; 3]).collect();
        let pose = vec![Mat4::IDENTITY.to_cols_array_2d(); nodes.len()];
        let mut animator = Self {
            nodes,
            order,
            clips,
            local,
            scales,
            pose,
            active: 0,
            playback: Playback::Loop,
            time: 0.0,
        };
        animator.evaluate();
        Ok(animator)
    }

    pub fn play(&mut self, clip: usize, playback: Playback) -> Result<(), &'static str> {
        if clip >= self.clips.len() {
            return Err("animation clip index is out of range");
        }
        self.active = clip;
        self.playback = playback;
        self.time = 0.0;
        self.evaluate();
        Ok(())
    }

    /// Advances by seconds and returns true when a one-shot reaches its last pose.
    pub fn advance(&mut self, seconds: f32) -> bool {
        let duration = self.clips[self.active].duration;
        if seconds.is_finite() && seconds > 0.0 {
            self.time = match self.playback {
                Playback::Loop => {
                    ((f64::from(self.time) + f64::from(seconds)) % f64::from(duration)) as f32
                }
                Playback::Once => (self.time + seconds).min(duration),
            };
            self.evaluate();
        }
        matches!(self.playback, Playback::Once) && self.time == duration
    }

    pub fn pose(&self) -> &[Matrix] {
        &self.pose
    }

    fn evaluate(&mut self) {
        for ((transform, scale), node) in
            self.local.iter_mut().zip(&mut self.scales).zip(&self.nodes)
        {
            *transform = node.rest;
            *scale = [node.rest.scale; 3];
        }
        for track in &self.clips[self.active].tracks {
            track.apply(
                self.time,
                &mut self.local[track.node],
                &mut self.scales[track.node],
            );
        }
        resolve_pose(
            &self.nodes,
            &self.order,
            &self.local,
            &self.scales,
            &mut self.pose,
        );
    }
}

/// Evaluates the node hierarchy in its authored pose, including models without clips.
pub fn rest_pose(nodes: &[Node]) -> Result<Vec<Matrix>, &'static str> {
    let order = parent_first(nodes)?;
    let local: Vec<_> = nodes.iter().map(|node| node.rest).collect();
    let mut pose = vec![Mat4::IDENTITY.to_cols_array_2d(); nodes.len()];
    let scales: Vec<_> = nodes.iter().map(|node| [node.rest.scale; 3]).collect();
    resolve_pose(nodes, &order, &local, &scales, &mut pose);
    Ok(pose)
}

fn resolve_pose(
    nodes: &[Node],
    order: &[usize],
    local: &[Transform],
    scales: &[[f32; 3]],
    pose: &mut [Matrix],
) {
    for &index in order {
        let transform = local[index];
        let matrix = Mat4::from_scale_rotation_translation(
            Vec3::from_array(scales[index]),
            Quat::from_array(transform.rotation).normalize(),
            Vec3::from_array(transform.translation),
        );
        pose[index] = nodes[index]
            .parent
            .map_or(matrix, |parent| {
                Mat4::from_cols_array_2d(&pose[parent]) * matrix
            })
            .to_cols_array_2d();
    }
}

impl Track {
    fn apply(&self, time: f32, target: &mut Transform, scale: &mut [f32; 3]) {
        let end = self.times.partition_point(|key| *key <= time);
        let first = end.saturating_sub(1);
        let next = end.min(self.times.len() - 1);
        let weight = if first == next || matches!(self.interpolation, Interpolation::Step) {
            0.0
        } else {
            (time - self.times[first]) / (self.times[next] - self.times[first])
        };
        match &self.keys {
            Keys::Translation(keys) => {
                target.translation = Vec3::from_array(keys[first])
                    .lerp(Vec3::from_array(keys[next]), weight)
                    .to_array();
            }
            Keys::Rotation(keys) => {
                target.rotation = Quat::from_array(keys[first])
                    .normalize()
                    .slerp(Quat::from_array(keys[next]).normalize(), weight)
                    .normalize()
                    .to_array();
            }
            Keys::Scale(keys) => {
                *scale = Vec3::from_array(keys[first])
                    .lerp(Vec3::from_array(keys[next]), weight)
                    .to_array()
            }
        }
    }
}

fn valid_transform(transform: Transform) -> bool {
    transform.translation.iter().all(|value| value.is_finite())
        && valid_rotation(transform.rotation)
        && transform.scale.is_finite()
        && transform.scale > 0.0
}

fn valid_rotation(rotation: [f32; 4]) -> bool {
    let length = Quat::from_array(rotation).length_squared();
    length.is_finite() && length > 0.0
}

fn parent_first(nodes: &[Node]) -> Result<Vec<usize>, &'static str> {
    if nodes.is_empty() || nodes.len() > 512 {
        return Err("pose needs 1–256 nodes");
    }
    if nodes.iter().any(|node| !valid_transform(node.rest)) {
        return Err("invalid rest transform");
    }
    let mut seen = vec![false; nodes.len()];
    let mut order = Vec::with_capacity(nodes.len());
    while order.len() < nodes.len() {
        let before = order.len();
        for (index, node) in nodes.iter().enumerate() {
            if !seen[index]
                && node
                    .parent
                    .is_none_or(|parent| seen.get(parent) == Some(&true))
            {
                seen[index] = true;
                order.push(index);
            }
        }
        if before == order.len() {
            return Err("animation hierarchy has a cycle or invalid parent");
        }
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anisotropic_scale_uses_actual_pose_and_rejects_invalid_keys() {
        let rest = Transform {
            translation: [0.; 3],
            rotation: [0., 0., 0., 1.],
            scale: 1.,
        };
        let nodes = vec![Node { parent: None, rest }];
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Scale(vec![[1., 1., 1.], [2., 3., 4.]]),
            interpolation: Interpolation::Linear,
        };
        let mut a = Animator::new(nodes, vec![vec![track]]).unwrap();
        a.play(0, Playback::Once).unwrap();
        a.advance(0.5);
        assert_eq!(a.pose()[0][0][0], 1.5);
        assert_eq!(a.pose()[0][1][1], 2.0);
        assert_eq!(a.pose()[0][2][2], 2.5);
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Scale(vec![[1.; 3], [0., 2., 1.]]),
            interpolation: Interpolation::Step,
        };
        assert!(Animator::new(vec![Node { parent: None, rest }], vec![vec![track]]).is_err());
    }
    #[test]
    fn interpolates_children_and_holds_the_last_pose_for_a_one_shot() {
        let rest = Transform {
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
        };
        let child = Node {
            parent: Some(1),
            rest,
        };
        let parent = Node {
            parent: None,
            rest: Transform {
                translation: [3.0, 0.0, 0.0],
                ..rest
            },
        };
        let track = Track {
            node: 0,
            times: vec![0.0, 1.0],
            keys: Keys::Translation(vec![[0.0; 3], [2.0, 0.0, 0.0]]),
            interpolation: Interpolation::Linear,
        };
        let nodes = vec![child, parent];
        assert_eq!(rest_pose(&nodes).unwrap()[0][3][0], 3.0);
        let mut animator = Animator::new(nodes, vec![vec![track]]).unwrap();
        animator.play(0, Playback::Once).unwrap();
        assert!(!animator.advance(0.5));
        assert_eq!(animator.pose()[0][3][0], 4.0);
        assert!(animator.advance(0.8));
        assert_eq!(animator.pose()[0][3][0], 5.0);
        animator.play(0, Playback::Loop).unwrap();
        assert!(!animator.advance(1.25));
        assert_eq!(animator.pose()[0][3][0], 3.5);
    }
}
