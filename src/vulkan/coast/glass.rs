//! Authored single rectangular glass pane recipe; no implicit glass materials.
use plusd_vulkan::GlassPane;
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    center: [f32; 3],
    half_size: [f32; 2],
    yaw: f32,
    ior: f32,
    thickness: f32,
    absorption: [f32; 3],
}
impl Recipe {
    pub(super) fn pane(&self) -> GlassPane {
        GlassPane {
            center: self.center,
            half_size: self.half_size,
            yaw: self.yaw,
            ior: self.ior,
            thickness: self.thickness,
            absorption: self.absorption,
        }
    }
}
#[test]
fn recipe_requires_explicit_bounded_material() {
    let mut v = serde_json::json!({"center":[0,1,0], "half_size":[1,1], "yaw":0,
        "ior":1.52, "thickness":0.12, "absorption":[0.4,0.1,0.2]});
    assert!(
        serde_json::from_value::<Recipe>(v.clone())
            .unwrap()
            .pane()
            .valid()
    );
    v["ior"] = serde_json::json!(3.0);
    assert!(
        !serde_json::from_value::<Recipe>(v.clone())
            .unwrap()
            .pane()
            .valid()
    );
    v["unrecognized"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Recipe>(v).is_err());
}
