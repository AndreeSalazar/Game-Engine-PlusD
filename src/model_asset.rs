use std::error::Error;

use plusd_animation::{Node, Transform};
use plusd_assets::{Clip, Filter, Model, Texture, Wrap};
use plusd_render::{ModelData, ModelId, ModelPart, TextureData};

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
