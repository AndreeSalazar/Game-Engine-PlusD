//! Keep both authored opaque representations resident; publish one only after
//! the screen-door temporal fade. The existing retirement owner frees old buffers.
use super::{Error, Mesh, Present};
use crate::scene::LvcRole;
const SLOT: usize = usize::MAX - 2;
impl<W> Present<W> {
    pub fn begin_world_lvc_fade(
        &mut self,
        id: usize,
        v: &[[f32; 10]],
        i: &[u32],
        uv: Option<&[[f32; 3]]>,
    ) -> Result<(), Error> {
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("LVC terrain"))?;
        let old = t.layers.get(&id).ok_or(Error::Unsupported("LVC base"))?;
        if id == SLOT
            || t.layers.contains_key(&SLOT)
            || old.lvc_role.is_some()
            || !old.visible
            || old.index_window.is_some()
            || !old.authored_only
            || old.atlas_only
            || t.eyes.as_ref().is_some_and(|(x, _)| *x == id)
            || t.world_light.as_ref().is_some_and(|l| l.id == id)
            || crate::rvs_live::enabled()
            || !v.iter().all(|x| x[6] == 438.)
        {
            return Err(Error::Unsupported("LVC fade eligibility"));
        }
        let mut next = Mesh::new_with_uv_residency(
            &self.device,
            t.memory,
            v,
            uv,
            i,
            (0, 0),
            (true, Some(id)),
        )?;
        next.lvc_role = Some(LvcRole::Incoming(0));
        t.layers.insert(SLOT, next);
        t.layers
            .get_mut(&id)
            .ok_or(Error::Unsupported("LVC base"))?
            .lvc_role = Some(LvcRole::Outgoing(0));
        Ok(())
    }
    pub fn set_world_lvc_mix(&mut self, id: usize, mix: f64) -> Result<u8, Error> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(Error::Unsupported("LVC mix"));
        }
        let q = (mix * 64.).round() as u8;
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("LVC terrain"))?;
        if !t
            .layers
            .get(&id)
            .is_some_and(|m| matches!(m.lvc_role, Some(LvcRole::Outgoing(_))))
            || !t
                .layers
                .get(&SLOT)
                .is_some_and(|m| matches!(m.lvc_role, Some(LvcRole::Incoming(_))))
        {
            return Err(Error::Unsupported("LVC missing pair"));
        }
        t.layers.get_mut(&id).unwrap().lvc_role = Some(LvcRole::Outgoing(q));
        t.layers.get_mut(&SLOT).unwrap().lvc_role = Some(LvcRole::Incoming(q));
        Ok(q)
    }
    pub fn finish_world_lvc_fade(&mut self, id: usize) -> Result<(), Error> {
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("LVC terrain"))?;
        if !t
            .layers
            .get(&id)
            .is_some_and(|m| matches!(m.lvc_role, Some(LvcRole::Outgoing(_))))
            || !t
                .layers
                .get(&SLOT)
                .is_some_and(|m| matches!(m.lvc_role, Some(LvcRole::Incoming(_))))
        {
            return Err(Error::Unsupported("LVC missing pair"));
        }
        // If a wait fails, the old layer and the candidate remain untouched.
        t.replace_layer(&self.sync, id, None)?;
        let mut next = t
            .layers
            .remove(&SLOT)
            .ok_or(Error::Unsupported("LVC candidate"))?;
        next.lvc_role = None;
        t.layers.insert(id, next);
        t.refresh_optical_layer(SLOT);
        t.refresh_optical_layer(id);
        // First single-representation frame must not inherit mixed history.
        t.frame.previous.set(None);
        Ok(())
    }
    pub fn world_lvc_pair(&self, id: usize) -> Option<(u8, usize, usize)> {
        let t = self.terrain.as_ref()?;
        let old = t.layers.get(&id)?;
        let next = t.layers.get(&SLOT)?;
        match (old.lvc_role, next.lvc_role) {
            (Some(LvcRole::Outgoing(q)), Some(LvcRole::Incoming(r))) if q == r => {
                Some((q, old.count as usize, next.count as usize))
            }
            _ => None,
        }
    }
}
