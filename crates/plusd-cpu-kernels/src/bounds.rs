//! Conservative numerical bounds for indexed static geometry, no material semantics.
pub type Vertex = [f32; 10];
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds3 {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Rust,
    Nasm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundsError {
    Nonfinite,
    Index,
    InvalidBatch,
}
/// Construct once, then native code may rely on range and finite-position checks.
pub struct Indexed<'a> {
    vertices: &'a [Vertex],
    indices: &'a [u32],
}
impl<'a> Indexed<'a> {
    pub fn new(vertices: &'a [Vertex], indices: &'a [u32]) -> Result<Self, BoundsError> {
        if vertices
            .iter()
            .any(|v| v[..3].iter().any(|x| !x.is_finite()))
        {
            return Err(BoundsError::Nonfinite);
        }
        if indices.iter().any(|&i| i as usize >= vertices.len()) {
            return Err(BoundsError::Index);
        }
        Ok(Self { vertices, indices })
    }
    #[cfg(plusd_nasm_bounds_win64)]
    pub(crate) fn vertices(&self) -> &[Vertex] {
        self.vertices
    }
    #[cfg(plusd_nasm_bounds_win64)]
    pub(crate) fn indices(&self) -> &[u32] {
        self.indices
    }
    pub fn reduce(
        &self,
        per_batch: usize,
        requested: Backend,
    ) -> Result<(Vec<Bounds3>, Backend), BoundsError> {
        if per_batch == 0 {
            return Err(BoundsError::InvalidBatch);
        }
        #[cfg(plusd_nasm_bounds_win64)]
        if requested == Backend::Nasm
            && let Some(bounds) = crate::ffi::bounds(self, per_batch)
        {
            return Ok((bounds, Backend::Nasm));
        }
        let _ = requested;
        let out = self
            .indices
            .chunks(per_batch)
            .map(|chunk| {
                let mut lo = [f32::INFINITY; 3];
                let mut hi = [f32::NEG_INFINITY; 3];
                for &idx in chunk {
                    let v = &self.vertices[idx as usize];
                    for axis in 0..3 {
                        lo[axis] = lo[axis].min(v[axis]);
                        hi[axis] = hi[axis].max(v[axis]);
                    }
                }
                Bounds3 { lo, hi }
            })
            .collect();
        Ok((out, Backend::Rust))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_bounds_match() {
        let verts = (0..1024)
            .map(|i| {
                [
                    -(i as f32),
                    i as f32 * 0.25,
                    -0.,
                    0.,
                    0.,
                    1.,
                    438.,
                    1.,
                    1.,
                    1.,
                ]
            })
            .collect::<Vec<_>>();
        let idx = (0..4099)
            .map(|i| (i * 17 % 1024) as u32)
            .collect::<Vec<_>>();
        let input = Indexed::new(&verts, &idx).unwrap();
        for batch in [1, 7, 384, 4096] {
            assert_eq!(
                input.reduce(batch, Backend::Rust).unwrap().0,
                input.reduce(batch, Backend::Nasm).unwrap().0
            );
        }
    }
    #[test]
    fn invalid_and_empty() {
        assert!(matches!(
            Indexed::new(&[[0.; 10]], &[1]),
            Err(BoundsError::Index)
        ));
        let mut v = [[0.; 10]];
        v[0][1] = f32::NAN;
        assert!(matches!(
            Indexed::new(&v, &[0]),
            Err(BoundsError::Nonfinite)
        ));
        let input = Indexed::new(&[], &[]).unwrap();
        assert!(input.reduce(7, Backend::Nasm).unwrap().0.is_empty());
        assert!(matches!(
            input.reduce(0, Backend::Rust),
            Err(BoundsError::InvalidBatch)
        ));
    }
}
