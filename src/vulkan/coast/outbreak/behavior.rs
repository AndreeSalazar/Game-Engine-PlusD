//! Optional model-specific multipliers for the original encounter rules.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Behavior {
    pub move_speed: f32,
    pub attack_reach: f32,
    pub attack_rate: f32,
    pub health: Option<u8>,
}
impl Default for Behavior {
    fn default() -> Self {
        Self {
            move_speed: 1.,
            attack_reach: 1.,
            attack_rate: 1.,
            health: None,
        }
    }
}
impl Behavior {
    pub(super) fn valid(self) -> bool {
        (0.45..=1.65).contains(&self.move_speed)
            && (0.75..=1.6).contains(&self.attack_reach)
            && (0.6..=1.5).contains(&self.attack_rate)
            && self.health.is_none_or(|h| (1..=30).contains(&h))
    }
    pub(super) fn health(self, size: f32) -> u8 {
        self.health.unwrap_or(if size > 1. { 17 } else { 3 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_bounded_overrides() {
        let b: Behavior = serde_json::from_str("{}").unwrap();
        assert_eq!(b, Behavior::default());
        assert_eq!(b.health(1.), 3);
        assert_eq!(b.health(1.5), 17);
        let b: Behavior = serde_json::from_str(
            r#"{"move_speed":0.62,"attack_reach":1.35,"attack_rate":0.72,"health":8}"#,
        )
        .unwrap();
        assert!(b.valid());
        assert_eq!(b.health(1.), 8);
        for invalid in [
            r#"{"move_speed":0}"#,
            r#"{"attack_reach":100}"#,
            r#"{"attack_rate":2}"#,
            r#"{"health":0}"#,
            r#"{"health":31}"#,
        ] {
            assert!(!serde_json::from_str::<Behavior>(invalid).unwrap().valid());
        }
        assert!(serde_json::from_str::<Behavior>(r#"{"attack_delay":1}"#).is_err());
    }
}
