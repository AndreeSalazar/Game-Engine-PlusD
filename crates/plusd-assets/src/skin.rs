use gltf::{
    accessor::{DataType, Dimensions},
    mesh::{Primitive, Semantic},
};

use crate::ImportError;

pub struct Skin {
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<[[f32; 4]; 4]>,
    pub influences: Vec<([u16; 4], [f32; 4])>,
}

impl Skin {
    pub(crate) fn read(
        asset: &gltf::Document,
        bytes: &[u8],
        shared: bool,
    ) -> Result<Option<Self>, ImportError> {
        let Some(node) = asset.nodes().find(|node| node.skin().is_some()) else {
            return Ok(None);
        };
        if asset.skins().len() != 1
            || node.mesh().is_none()
            || asset.nodes().any(|other| {
                if shared {
                    other.mesh().is_some() != other.skin().is_some()
                        || other
                            .skin()
                            .is_some_and(|s| s.index() != node.skin().unwrap().index())
                        || (other.mesh().is_some()
                            && other.transform().matrix()
                                != [
                                    [1., 0., 0., 0.],
                                    [0., 1., 0., 0.],
                                    [0., 0., 1., 0.],
                                    [0., 0., 0., 1.],
                                ])
                } else {
                    other.index() != node.index()
                        && (other.mesh().is_some() || other.skin().is_some())
                }
            })
        {
            return Err(ImportError("expected one skinned mesh node".into()));
        }
        let skin = node
            .skin()
            .ok_or_else(|| ImportError("missing skin".into()))?;
        let joints: Vec<_> = skin.joints().map(|joint| joint.index()).collect();
        let mut seen = vec![false; asset.nodes().len()];
        if joints.is_empty()
            || joints
                .iter()
                .any(|&joint| core::mem::replace(&mut seen[joint], true))
        {
            return Err(ImportError("skin requires distinct joint nodes".into()));
        }
        let inverse_bind = match skin.inverse_bind_matrices() {
            Some(accessor)
                if accessor.dimensions() == Dimensions::Mat4
                    && accessor.data_type() == DataType::F32
                    && accessor.count() >= joints.len() =>
            {
                skin.reader(|_| Some(bytes))
                    .read_inverse_bind_matrices()
                    .ok_or_else(|| ImportError("missing inverse bind matrices".into()))?
                    .take(joints.len())
                    .collect()
            }
            Some(_) => {
                return Err(ImportError(
                    "expected float MAT4 inverse bind matrices".into(),
                ));
            }
            None => vec![
                [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ];
                joints.len()
            ],
        };
        Ok(Some(Self {
            joints,
            inverse_bind,
            influences: Vec::new(),
        }))
    }

    pub(crate) fn append(
        &mut self,
        primitive: &Primitive<'_>,
        bytes: &[u8],
        count: usize,
    ) -> Result<(), ImportError> {
        let invalid =
            || ImportError("skin requires four valid joints and weights per vertex".into());
        let joints = primitive.get(&Semantic::Joints(0)).ok_or_else(invalid)?;
        let weights = primitive.get(&Semantic::Weights(0)).ok_or_else(invalid)?;
        if joints.dimensions() != Dimensions::Vec4
            || weights.dimensions() != Dimensions::Vec4
            || joints.count() != count
            || weights.count() != count
            || !matches!(joints.data_type(), DataType::U8 | DataType::U16)
            || joints.normalized()
            || !(weights.data_type() == DataType::F32
                || (matches!(weights.data_type(), DataType::U8 | DataType::U16)
                    && weights.normalized()))
            || primitive.attributes().any(|(semantic, _)| {
                matches!(semantic,
                Semantic::Joints(set) | Semantic::Weights(set) if set != 0)
            })
        {
            return Err(invalid());
        }
        let reader = primitive.reader(|_| Some(bytes));
        let joints = reader.read_joints(0).ok_or_else(invalid)?.into_u16();
        let weights = reader.read_weights(0).ok_or_else(invalid)?.into_f32();
        for (indices, weights) in joints.zip(weights) {
            let total: f32 = weights.iter().sum();
            if indices
                .iter()
                .any(|&index| index as usize >= self.joints.len())
                || !total.is_finite()
                || total <= 0.0
                || weights.iter().any(|&weight| weight < 0.0)
            {
                return Err(invalid());
            }
            self.influences.push((indices, weights));
        }
        Ok(())
    }
}
