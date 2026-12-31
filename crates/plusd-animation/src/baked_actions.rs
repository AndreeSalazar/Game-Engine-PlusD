//! Sample validated baked affine action palettes. The host supplies phase and
//! movement weight; this adapter neither advances nor interprets game rules.
pub struct BakedActions {
    start: usize,
    end: usize,
    joints: usize,
    slots: usize,
    frames: usize,
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl BakedActions {
    /// The caller retains the original motion words (no duplicated bank).
    pub fn from_motion(words: &[u32]) -> Result<Option<Self>, &'static str> {
        let vertices = *words.get(1).ok_or("motion header")? as usize;
        let joints = *words.get(2).ok_or("motion header")? as usize;
        let walk = *words.get(3).ok_or("motion header")? as usize;
        if !(1..=512).contains(&joints) || walk < 2 {
            return Err("motion dimensions");
        }
        let stride = joints * 12;
        let idle = vertices
            .checked_mul(5)
            .and_then(|v| v.checked_add(9))
            .and_then(|v| walk.checked_mul(stride).and_then(|w| v.checked_add(w)))
            .ok_or("motion overflow")?;
        if idle == words.len() {
            return Ok(None);
        }
        let idle_frames = *words.get(idle).ok_or("motion idle header")? as usize;
        let start = idle_frames
            .checked_mul(stride)
            .and_then(|v| v.checked_add(idle))
            .and_then(|v| v.checked_add(2))
            .ok_or("motion idle overflow")?;
        if start == words.len() {
            return Ok(None);
        }
        let slots = match words.get(start).copied() {
            Some(0x50414331) => 1,
            Some(0x50414332) => 4,
            Some(0x50414333 | 0x50414334) => 8,
            _ => return Err("unknown baked action format"),
        };
        let total = *words.get(start + 1).ok_or("action header")? as usize;
        if !total.is_multiple_of(slots) || !(2..=4096).contains(&(total / slots)) {
            return Err("action frame count");
        }
        let end = total
            .checked_mul(stride)
            .and_then(|v| v.checked_add(start + 2 + joints))
            .ok_or("action overflow")?;
        if end != words.len() {
            return Err("action length");
        }
        let mask = &words[start + 2..start + 2 + joints];
        if mask
            .iter()
            .any(|&w| !(-1. ..=1.).contains(&f32::from_bits(w)))
            || words[start + 2 + joints..end]
                .iter()
                .any(|&w| !f32::from_bits(w).is_finite())
        {
            return Err("nonfinite action or invalid mask");
        }
        Ok(Some(Self {
            start,
            end,
            joints,
            slots,
            frames: total / slots,
        }))
    }
    pub fn slots(&self) -> usize {
        self.slots
    }
    pub fn apply(
        &self,
        words: &[u32],
        phase: f32,
        travel: f32,
        rows: &mut [[f32; 12]],
    ) -> Result<(), &'static str> {
        if words.len() != self.end
            || rows.len() != self.joints
            || !(0. ..=1.).contains(&phase)
            || !(0. ..=1.).contains(&travel)
        {
            return Err("invalid baked action sample");
        }
        let scaled = phase * self.slots as f32;
        let slot = (scaled as usize).min(self.slots - 1);
        let u = scaled - slot as f32;
        let time = u * (self.frames - 1) as f32;
        let a = time as usize;
        let b = (a + 1).min(self.frames - 1);
        let fraction = time - a as f32;
        let edge = smooth(0., 0.08, u) * (1. - smooth(0.88, 1., u));
        if edge == 0. {
            return Ok(());
        }
        let base = self.start + 2 + self.joints;
        let stride = self.joints * 12;
        for (j, row) in rows.iter_mut().enumerate() {
            let mut mask = f32::from_bits(words[self.start + 2 + j]);
            if mask < 0. {
                mask = -mask * (1. - smooth(0., 0.8, travel));
            }
            let weight = edge * mask;
            if weight == 0. {
                continue;
            }
            let lo = base + (slot * self.frames + a) * stride + j * 12;
            let hi = base + (slot * self.frames + b) * stride + j * 12;
            for (k, x) in row.iter_mut().enumerate() {
                let v = (1. - fraction) * f32::from_bits(words[lo + k])
                    + fraction * f32::from_bits(words[hi + k]);
                *x = *x * (1. - weight) + v * weight;
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    #[test]
    fn eight_slots_and_planted_mask() {
        let mut w = vec![0; 9 + 2 * 2 * 12 + 2 + 2 * 2 * 12];
        w[2] = 2;
        w[3] = 2;
        w[9 + 2 * 2 * 12] = 2;
        w.extend([0x50414334, 16, 1f32.to_bits(), (-1f32).to_bits()]);
        for i in 0..8 {
            for _ in 0..2 * 2 * 12 {
                w.push((i as f32 + 1.).to_bits());
            }
        }
        let a = BakedActions::from_motion(&w).unwrap().unwrap();
        for i in 0..8 {
            let mut rows = [[0.; 12]; 2];
            a.apply(&w, (i as f32 + 0.5) / 8., 1., &mut rows).unwrap();
            assert_eq!(rows[0], [i as f32 + 1.; 12]);
            assert_eq!(rows[1], [0.; 12]);
        }
        let mut rows = [[3.; 12]; 2];
        a.apply(&w, 1., 0., &mut rows).unwrap();
        assert_eq!(rows, [[3.; 12]; 2]);
        assert!(a.apply(&w, f32::NAN, 0., &mut rows).is_err());
        assert_eq!(rows, [[3.; 12]; 2]);
        w.pop();
        assert!(BakedActions::from_motion(&w).is_err());
    }
}
