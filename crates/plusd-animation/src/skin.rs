use alloc::{vec, vec::Vec};
use glam::{Mat4, Vec3};

use crate::Matrix;

/// Shared affine matrix product. The CPU reference also derives inverse-transpose
/// normals; the GPU can consume model-space affine rows from the same product.
fn skin_matrix(pose: &Matrix, inverse: Mat4) -> Mat4 {
    Mat4::from_cols_array_2d(pose) * inverse
}

/// Bounded palette encoder for native backends. Derived once from the bind pose,
/// and writes directly into a reusable caller-owned row buffer.
pub struct JointPalette {
    inverse_bind: Vec<Mat4>,
}
impl JointPalette {
    pub fn from_bind_pose(bind: &[Matrix]) -> Result<Self, &'static str> {
        if bind.is_empty() || bind.len() > 512 {
            return Err("invalid palette bind count");
        }
        let mut inverse_bind = Vec::with_capacity(bind.len());
        for p in bind {
            let m = Mat4::from_cols_array_2d(p);
            if !m.is_finite() || m.row(3).to_array() != [0., 0., 0., 1.] || m.determinant() == 0. {
                return Err("invalid palette bind");
            }
            let inv = Mat4::from(glam::Affine3A::from_mat4(m).inverse());
            if !inv.is_finite() {
                return Err("nonfinite inverse bind");
            }
            inverse_bind.push(inv);
        }
        Ok(Self { inverse_bind })
    }
    /// Returns true when palette bits differ. No per-update allocation.
    pub fn write_rows(&self, pose: &[Matrix], out: &mut [[f32; 12]]) -> Result<bool, &'static str> {
        if pose.len() != self.inverse_bind.len() || out.len() != pose.len() {
            return Err("palette length mismatch");
        }
        // Validate first so a rejected input leaves the caller's previous rows intact.
        for (p, &i) in pose.iter().zip(&self.inverse_bind) {
            let m = skin_matrix(p, i);
            if !m.is_finite() || m.row(3).to_array() != [0., 0., 0., 1.] {
                return Err("invalid palette pose");
            }
        }
        let mut changed = false;
        for ((out, p), &i) in out.iter_mut().zip(pose).zip(&self.inverse_bind) {
            let m = skin_matrix(p, i).to_cols_array_2d();
            for (c, column) in m.into_iter().enumerate() {
                for (r, v) in column.into_iter().take(3).enumerate() {
                    let at = r * 4 + c;
                    changed |= v.to_bits() != out[at].to_bits();
                    out[at] = v;
                }
            }
        }
        Ok(changed)
    }
}

pub struct Skin {
    rest: Vec<[f32; 6]>,
    influences: Vec<([u16; 4], [f32; 4])>,
    joints: Vec<usize>,
    inverse_bind: Vec<Mat4>,
    palette: Vec<(Mat4, Mat4)>,
    vertices: Vec<[f32; 6]>,
}

impl Skin {
    pub fn new(
        rest: Vec<[f32; 6]>,
        mut influences: Vec<([u16; 4], [f32; 4])>,
        joints: Vec<usize>,
        inverse_bind: Vec<Matrix>,
    ) -> Result<Self, &'static str> {
        if rest.is_empty()
            || rest.len() != influences.len()
            || joints.is_empty()
            || joints.len() != inverse_bind.len()
            || rest.iter().flatten().any(|value| !value.is_finite())
        {
            return Err("inconsistent skin input");
        }
        for (indices, weights) in &mut influences {
            let total: f32 = weights.iter().sum();
            if !total.is_finite()
                || total <= 0.0
                || indices.iter().any(|&index| index as usize >= joints.len())
                || weights.iter().any(|&weight| weight < 0.0)
            {
                return Err("invalid skin joint or weight");
            }
            *weights = weights.map(|weight| weight / total);
        }
        let inverse_bind: Vec<_> = inverse_bind.iter().map(Mat4::from_cols_array_2d).collect();
        if inverse_bind.iter().any(|matrix| {
            !matrix.is_finite()
                || matrix.row(3).to_array() != [0.0, 0.0, 0.0, 1.0]
                || matrix.determinant() == 0.0
        }) {
            return Err("invalid inverse bind matrix");
        }
        let palette = vec![(Mat4::IDENTITY, Mat4::IDENTITY); joints.len()];
        let vertices = vec![[0.0; 6]; rest.len()];
        Ok(Self {
            rest,
            influences,
            joints,
            inverse_bind,
            palette,
            vertices,
        })
    }

    pub fn deform(&mut self, pose: &[Matrix]) -> Result<&[[f32; 6]], &'static str> {
        for ((&joint, inverse), output) in self
            .joints
            .iter()
            .zip(&self.inverse_bind)
            .zip(&mut self.palette)
        {
            let joint = pose
                .get(joint)
                .ok_or("skin joint is missing from the pose")?;
            let matrix = skin_matrix(joint, *inverse);
            let normal_matrix = matrix.inverse().transpose();
            if !matrix.is_finite() || !normal_matrix.is_finite() {
                return Err("skin transform is not invertible and finite");
            }
            *output = (matrix, normal_matrix);
        }
        for ((&[x, y, z, nx, ny, nz], &(indices, weights)), output) in self
            .rest
            .iter()
            .zip(&self.influences)
            .zip(&mut self.vertices)
        {
            let position = Vec3::new(x, y, z);
            let normal = Vec3::new(nx, ny, nz);
            let mut skinned_position = Vec3::ZERO;
            let mut skinned_normal = Vec3::ZERO;
            for (index, weight) in indices.into_iter().zip(weights) {
                if weight > 0.0 {
                    let (matrix, normal_matrix) = self.palette[index as usize];
                    skinned_position += matrix.transform_point3(position) * weight;
                    skinned_normal += normal_matrix.transform_vector3(normal) * weight;
                }
            }
            let [x, y, z] = skinned_position.to_array();
            let [nx, ny, nz] = skinned_normal
                .try_normalize()
                .ok_or("invalid skinned normal")?
                .to_array();
            if !skinned_position.is_finite() {
                return Err("invalid skinned position");
            }
            *output = [x, y, z, nx, ny, nz];
        }
        Ok(&self.vertices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn bind_pose_and_weighted_joint_rotation_deform_the_mesh() {
        let rest = vec![[2.0, 0.0, 0.0, 1.0, 0.0, 0.0]];
        let identity = Mat4::IDENTITY.to_cols_array_2d();
        let inverse = Mat4::from_translation(Vec3::NEG_X).to_cols_array_2d();
        let bind = Mat4::from_translation(Vec3::X).to_cols_array_2d();
        let mut skin = Skin::new(
            rest.clone(),
            vec![([0, 1, 0, 0], [1.0, 3.0, 0.0, 0.0])],
            vec![0, 1],
            vec![identity, inverse],
        )
        .unwrap();
        assert_eq!(skin.deform(&[identity, bind]).unwrap(), rest);

        let bent = Mat4::from_rotation_translation(
            Quat::from_rotation_z(core::f32::consts::FRAC_PI_2),
            Vec3::X,
        )
        .to_cols_array_2d();
        let [x, y, z, nx, ny, nz] = skin.deform(&[identity, bent]).unwrap()[0];
        assert!((x - 1.25).abs() < 1e-5 && (y - 0.75).abs() < 1e-5 && z.abs() < 1e-5);
        assert!(ny > nx && nz.abs() < 1e-5);
        assert!((Vec3::new(nx, ny, nz).length() - 1.0).abs() < 1e-5);
        assert!(skin.deform(&[identity]).is_err());
    }
    #[test]
    fn palette_rows_are_exact_for_identity_and_reject_invalid_without_writing() {
        let bind = [Mat4::IDENTITY.to_cols_array_2d()];
        let p = JointPalette::from_bind_pose(&bind).unwrap();
        let mut rows = [[0.; 12]];
        assert!(p.write_rows(&bind, &mut rows).unwrap());
        assert!(!p.write_rows(&bind, &mut rows).unwrap());
        let translated = [Mat4::from_translation(Vec3::new(1., 2., 3.)).to_cols_array_2d()];
        assert!(p.write_rows(&translated, &mut rows).unwrap());
        assert_eq!(rows[0], [1., 0., 0., 1., 0., 1., 0., 2., 0., 0., 1., 3.]);
        let old = rows;
        let mut invalid = translated;
        invalid[0][0][0] = f32::NAN;
        assert!(p.write_rows(&invalid, &mut rows).is_err());
        assert_eq!(rows, old);
    }
}
