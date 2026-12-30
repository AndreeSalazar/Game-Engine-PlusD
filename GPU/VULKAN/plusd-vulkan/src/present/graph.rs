//! Fixed single-queue frame graph. Discover live producers by walking the
//! dependencies from history publication back to the current scene. Layout
//! transitions and lifetime remain with the owners of the Vulkan resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Pass {
    Prepare,
    Sun,
    Spot,
    Planar,
    Scene,
    PathFilter,
    Compose,
    History,
}

use Pass::*;

pub(super) const COUNT: usize = History as usize + 1;
const ORDER: [Pass; COUNT] = [
    Prepare, Sun, Spot, Planar, Scene, PathFilter, Compose, History,
];

impl Pass {
    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

#[derive(Clone, Copy)]
pub(super) struct Plan(u8);

impl Plan {
    pub(super) fn new(
        reuse_sun: bool,
        spot: bool,
        planar: bool,
        view: u32,
        path_filter: bool,
    ) -> Self {
        // A valid cached sun map is imported. A local map always requires
        // fresh shadow work (see shadow_cache::Stamp::for_scene).
        let mut lighting = Prepare.bit();
        if !reuse_sun || spot {
            lighting |= Sun.bit();
        }
        if spot {
            lighting |= Spot.bit();
        }
        // These compose.frag diagnostics return before sampling planarColor.
        // Unknown modes conservatively keep the reflection.
        let mut inputs = Scene.bit() | lighting;
        if planar && !matches!(view, 6 | 8 | 13 | 16 | 25 | 29) {
            inputs |= Planar.bit();
        }
        let mut edges = [0; COUNT];
        edges[Sun as usize] = Prepare.bit();
        edges[Spot as usize] = Prepare.bit();
        edges[Planar as usize] = lighting;
        edges[Scene as usize] = lighting;
        edges[PathFilter as usize] = Scene.bit();
        if path_filter {
            inputs |= PathFilter.bit();
        }
        edges[Compose as usize] = inputs;
        // Do not overwrite previous HDR and normals until composition reads them.
        edges[History as usize] = Compose.bit() | Scene.bit();
        Self::compile(edges).expect("invalid built-in PlusD pass dependencies")
    }

    fn compile(edges: [u8; COUNT]) -> Option<Self> {
        let mut live = History.bit();
        for pass in ORDER.into_iter().rev() {
            let inputs = edges[pass as usize];
            // Every producer must precede its consumer in the recording order.
            if inputs >= pass.bit() {
                return None;
            }
            if live & pass.bit() != 0 {
                live |= inputs;
            }
        }
        Some(Self(live))
    }

    pub(super) fn runs(self, pass: Pass) -> bool {
        self.0 & pass.bit() != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_keeps_its_required_inputs() {
        for flags in 0..8 {
            let cached = flags & 1 != 0;
            let spot = flags & 2 != 0;
            let planar = flags & 4 != 0;
            let plan = Plan::new(cached, spot, planar, 0, false);
            for pass in [Prepare, Scene, Compose, History] {
                assert!(plan.runs(pass));
            }
            assert_eq!(plan.runs(Sun), !cached || spot);
            assert_eq!(plan.runs(Spot), spot);
            assert_eq!(plan.runs(Planar), planar);
        }
    }

    #[test]
    fn planar_culling_is_conservative() {
        for view in [6, 8, 13, 16, 25, 29] {
            assert!(!Plan::new(false, true, true, view, false).runs(Planar));
        }
        for view in [0, 7, 27, 28, u32::MAX] {
            assert!(Plan::new(false, false, true, view, false).runs(Planar));
        }
    }

    #[test]
    fn filter_is_opt_in_and_depends_on_scene() {
        assert!(!Plan::new(false, false, false, 0, false).runs(PathFilter));
        let plan = Plan::new(false, false, false, 0, true);
        assert!(plan.runs(PathFilter) && plan.runs(Scene) && plan.runs(Compose));
    }

    #[test]
    fn reject_self_reference_and_future_dependency() {
        let mut edges = [0; COUNT];
        edges[Compose as usize] = Compose.bit();
        assert!(Plan::compile(edges).is_none());
        edges[Compose as usize] = History.bit();
        assert!(Plan::compile(edges).is_none());
    }
}
