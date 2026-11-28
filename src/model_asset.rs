use std::{error::Error, path::Path};

use plusd_animation::{Matrix, Node, Transform};
use plusd_assets::{Clip, Filter, Model, Texture, Wrap};
use plusd_render::{ModelData, ModelId, ModelPart, Renderer, TextureData};
use plusd_window::Window;

pub struct StaticProp {
    upload: Upload,
    pose: Vec<Matrix>,
    origin: [f32; 3],
}

pub struct PlacedProp {
    id: ModelId,
    pose: Vec<Matrix>,
    origin: [f32; 3],
}

impl PlacedProp {
    pub fn rebase(
        &self,
        gpu: &mut Renderer<Window>,
        [x, z]: [f32; 2],
        [cx, cz]: [f32; 2],
    ) -> Result<(), Box<dyn Error>> {
        let [px, y, pz] = self.origin;
        let offset = [px - x, y, pz - z];
        let visible = (px - cx).abs().max((pz - cz).abs()) <= 230.0;
        gpu.set_model_visible(self.id, visible)?;
        if visible {
            gpu.set_model_pose(self.id, &self.pose, offset)?;
        }
        Ok(())
    }
}

pub fn load_decorations(
    decorations: &[crate::project::Decoration],
    ground: impl Fn(f32, f32) -> Option<f32>,
) -> Result<Vec<StaticProp>, Box<dyn Error>> {
    decorations
        .iter()
        .map(|decoration| {
            let [x, z] = decoration.position;
            let y = ground(x, z).ok_or("decoration is outside terrain")?;
            StaticProp::load(Some(&decoration.model), &[], [x, y, z])
        })
        .collect()
}

impl StaticProp {
    pub fn submit_placed(self, gpu: &mut Renderer<Window>) -> Result<PlacedProp, Box<dyn Error>> {
        let id = self.upload.submit(|data| gpu.add_model(data))?;
        Ok(PlacedProp {
            id,
            pose: self.pose,
            origin: self.origin,
        })
    }
    pub fn load(
        path: Option<&Path>,
        built_in: &[u8],
        origin: [f32; 3],
    ) -> Result<Self, Box<dyn Error>> {
        let model = match path {
            Some(path) => plusd_assets::load_glb(path)?,
            None => plusd_assets::decode_glb(built_in)?,
        };
        if model.skin.is_some() {
            return Err("a skinned GLB needs the animated model slot".into());
        }
        let (nodes, _, upload) = split(model);
        let pose = plusd_animation::rest_pose(&nodes)?;
        if let Some(path) = path {
            eprintln!("Game PlusD static model: {}", path.display());
        }
        Ok(Self {
            upload,
            pose,
            origin,
        })
    }

    pub fn submit(self, gpu: &mut Renderer<Window>) -> Result<(), Box<dyn Error>> {
        self.submit_with_id(gpu)?;
        Ok(())
    }

    pub fn height(&self) -> f32 {
        self.upload
            .vertices
            .iter()
            .map(|vertex| vertex[1])
            .fold(0.0, f32::max)
    }

    pub fn horizontal_radius(&self) -> f32 {
        self.upload
            .vertices
            .iter()
            .map(|v| v[0].hypot(v[2]))
            .fold(0.0, f32::max)
    }

    pub fn submit_batch(self, gpu: &mut Renderer<Window>) -> Result<ModelId, Box<dyn Error>> {
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        if self
            .upload
            .parts
            .iter()
            .any(|part| self.pose.get(part.node) != Some(&identity))
        {
            return Err("instanced vegetation needs identity rest transforms".into());
        }
        self.upload.submit(|data| gpu.add_model(data))
    }

    pub fn submit_with_id(self, gpu: &mut Renderer<Window>) -> Result<ModelId, Box<dyn Error>> {
        let id = self.upload.submit(|data| gpu.add_model(data))?;
        gpu.set_model_pose(id, &self.pose, self.origin)?;
        Ok(id)
    }
}

pub struct Upload {
    vertices: Vec<[f32; 6]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    parts: Vec<ModelPart>,
    textures: Vec<Texture>,
}

impl Upload {
    pub fn submit(
        self,
        add_model: impl FnOnce(ModelData<'_>) -> Result<ModelId, Box<dyn Error>>,
    ) -> Result<ModelId, Box<dyn Error>> {
        let wrap = |mode| match mode {
            Wrap::Clamp => plusd_render::Wrap::Clamp,
            Wrap::Repeat => plusd_render::Wrap::Repeat,
            Wrap::Mirror => plusd_render::Wrap::Mirror,
        };
        let filter = |mode| match mode {
            Filter::Nearest => plusd_render::Filter::Nearest,
            Filter::Linear => plusd_render::Filter::Linear,
        };
        let textures: Vec<_> = self
            .textures
            .iter()
            .map(|texture| TextureData {
                size: texture.size,
                rgba8: &texture.rgba8,
                wrap: texture.wrap.map(wrap),
                min: filter(texture.min),
                mag: filter(texture.mag),
            })
            .collect();
        add_model(ModelData {
            vertices: &self.vertices,
            uvs: &self.uvs,
            indices: &self.indices,
            parts: self.parts,
            textures: &textures,
        })
    }
}

pub fn split(model: Model) -> (Vec<Node>, Vec<Clip>, Upload) {
    let nodes = model
        .nodes
        .into_iter()
        .map(|node| Node {
            parent: node.parent,
            rest: Transform {
                translation: node.translation,
                rotation: node.rotation,
                scale: node.scale,
            },
        })
        .collect();
    let parts = model
        .parts
        .into_iter()
        .map(|part| ModelPart {
            node: part.node,
            indices: part.indices,
            color: part.color,
            texture: part.texture,
            maps: part.maps,
            surface: part.surface,
            emissive: part.emissive,
            alpha_mask: part.alpha_mask,
            double_sided: part.double_sided,
        })
        .collect();
    (
        nodes,
        model.clips,
        Upload {
            vertices: model.vertices,
            uvs: model.uvs,
            indices: model.indices,
            parts,
            textures: model.textures,
        },
    )
}
