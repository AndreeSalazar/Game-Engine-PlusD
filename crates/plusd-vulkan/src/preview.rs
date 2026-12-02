use std::io::Cursor;

use ash::vk;

use crate::Error;

const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/preview.vert.spv"));
const FRAGMENT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/preview.frag.spv"));

pub(crate) struct Pipeline {
    device: ash::Device,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pub(crate) format: vk::Format,
}

impl Pipeline {
    pub(crate) fn new(device: &ash::Device, format: vk::Format) -> Result<Self, Error> {
        let vertex = Shader::new(device, VERTEX)?;
        let fragment = Shader::new(device, FRAGMENT)?;
        // SAFETY: layout vacío; los dos shaders internos no tienen descriptores.
        let layout = unsafe {
            device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
        }
        .map_err(Error::Vulkan)?;
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vertex.raw)
                .name(c"main"),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fragment.raw)
                .name(c"main"),
        ];
        let input = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .line_width(1.0);
        let samples = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let colors = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&colors);
        let states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&states);
        let formats = [format];
        let mut rendering =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .layout(layout)
            .vertex_input_state(&input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&samples)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .push_next(&mut rendering);
        // SAFETY: los módulos, layout y estructuras están vivos; el formato corresponde a la swapchain.
        let pipeline = match unsafe {
            device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
        } {
            Ok(pipelines) => pipelines[0],
            Err((pipelines, error)) => {
                // SAFETY: solo se liberan objetos no nulos creados por esta llamada.
                unsafe {
                    for pipeline in pipelines
                        .into_iter()
                        .filter(|pipeline| *pipeline != vk::Pipeline::null())
                    {
                        device.destroy_pipeline(pipeline, None);
                    }
                    device.destroy_pipeline_layout(layout, None);
                }
                return Err(Error::Vulkan(error));
            }
        };
        Ok(Self {
            device: device.clone(),
            layout,
            pipeline,
            format,
        })
    }

    pub(crate) fn draw(&self, command: vk::CommandBuffer, extent: vk::Extent2D) {
        let viewport = vk::Viewport::default()
            .width(extent.width as f32)
            .height(extent.height as f32)
            .max_depth(1.0);
        let scissor = vk::Rect2D::default().extent(extent);
        // SAFETY: se llama dentro del dynamic rendering compatible y ambos estados dinámicos
        // cubren el attachment actual. El vertex shader lee exactamente tres índices.
        unsafe {
            self.device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            self.device.cmd_set_viewport(command, 0, &[viewport]);
            self.device.cmd_set_scissor(command, 0, &[scissor]);
            self.device.cmd_draw(command, 3, 1, 0, 0);
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // SAFETY: Present espera al dispositivo antes de sustituir o destruir el pipeline.
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

struct Shader<'a> {
    device: &'a ash::Device,
    raw: vk::ShaderModule,
}

impl<'a> Shader<'a> {
    fn new(device: &'a ash::Device, bytes: &[u8]) -> Result<Self, Error> {
        let code = ash::util::read_spv(&mut Cursor::new(bytes))
            .map_err(|_| Error::Unsupported("SPIR-V de vista previa inválido"))?;
        // SAFETY: build.rs compila y valida los shaders internos con spirv-val.
        let raw = unsafe {
            device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
        }
        .map_err(Error::Vulkan)?;
        Ok(Self { device, raw })
    }
}

impl Drop for Shader<'_> {
    fn drop(&mut self) {
        // SAFETY: la creación de pipelines ha terminado y Vulkan ya no necesita el módulo.
        unsafe { self.device.destroy_shader_module(self.raw, None) };
    }
}
