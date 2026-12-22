//! Authored service-link schema shared by the WGPU and Vulkan scene readers.
use serde::Deserialize;

pub(crate) const MAX_GUIDES: usize = 4;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ServiceLinkData {
    pub(crate) console: [f32; 3],
    pub(crate) receiver: [f32; 3],
    pub(crate) guides: [Vec<[f32; 2]>; 2],
}

impl ServiceLinkData {
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        if self
            .guides
            .iter()
            .any(|g| g.is_empty() || g.len() > MAX_GUIDES)
            || self
                .console
                .iter()
                .chain(&self.receiver)
                .any(|n| !n.is_finite() || n.abs() > 6.0)
        {
            return Err("invalid Nieves service link layout");
        }
        if self
            .guides
            .iter()
            .flatten()
            .any(|&[x, z]| !x.is_finite() || !z.is_finite() || x.hypot(z) > 85.0)
        {
            return Err("service beacon is outside the loaded sector");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_schema_rejects_invalid_layout_and_unknown_keys() {
        let valid = r#"{"console":[0,1,1],"receiver":[0,2,0],"guides":[[[1,2]],[[3,4]]]}"#;
        assert!(
            serde_json::from_str::<ServiceLinkData>(valid)
                .unwrap()
                .validate()
                .is_ok()
        );
        let out_of_bounds = valid.replace("[[1,2]]", "[[100,2]]");
        assert!(
            serde_json::from_str::<ServiceLinkData>(&out_of_bounds)
                .unwrap()
                .validate()
                .is_err()
        );
        let unknown = valid.replace("receiver", "reciever");
        assert!(serde_json::from_str::<ServiceLinkData>(&unknown).is_err());
    }
}
