//! Host image import and capture on the frame fence.
use super::{Error, FrameImage, MemoryInfo, Pipeline, Present, TerrainView};
use ash::vk;

impl<W> Present<W> {
    /// Copies only the rendered game frame, not desktop pixels. Not for timed runs.
    pub fn capture_terrain_rgba(
        &mut self,
        color: [f32; 4],
        view: TerrainView,
    ) -> Result<Vec<u8>, Error> {
        if !self.swapchain.capture_supported || self.size.contains(&0) {
            return Err(Error::Unsupported(
                "swapchain RGBA8 transfer-source capture",
            ));
        }
        let t = self
            .terrain
            .as_ref()
            .ok_or(Error::Unsupported("capture without terrain"))?;
        let [width, height] = self.extent();
        let camera = view.pack(self.swapchain.extent())?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        self.sync.wait()?;
        self.capture = Some(crate::memory::Buffer::upload(
            &self.device,
            t.memory,
            &pixels,
            vk::BufferUsageFlags::TRANSFER_DST,
        )?);
        let frame = self.draw_frame(color, Some(camera), false);
        if frame.is_ok() || matches!(frame, Err(Error::OutOfDate)) {
            self.sync.wait()?;
            let buffer = self.capture.take().expect("capture buffer");
            frame?;
            buffer.read_idle(&mut pixels)?;
            if self.swapchain.format() == vk::Format::B8G8R8A8_SRGB {
                for p in pixels.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
            }
            return Ok(pixels);
        }
        frame.map(|_| pixels)
    }

    /// Instala una imagen RGBA8 sRGB externa para presentarla con draw.
    pub fn set_external_rgba(&mut self, size: [u32; 2], bytes: &[u8]) -> Result<(), Error> {
        self.set_external_planes((size, bytes), None)
    }

    /// Instala una escena y una interfaz RGBA8 sRGB con alfa recto.
    pub fn set_external_planes(
        &mut self,
        scene: ([u32; 2], &[u8]),
        overlay: Option<([u32; 2], &[u8])>,
    ) -> Result<(), Error> {
        let sources = std::iter::once(scene).chain(overlay);
        if self.terrain.is_some()
            || sources
                .clone()
                .flat_map(|(size, _)| size)
                .any(|n| !(1..=8192).contains(&n))
        {
            return Err(Error::Unsupported(
                "imagen externa incompatible con este destino",
            ));
        }
        // SAFETY: the physical device belongs to this instance. The upload
        // reuses the frame command pool, so previously submitted work must finish.
        let memory = unsafe {
            self.device.device_wait_idle().map_err(Error::Vulkan)?;
            MemoryInfo(
                self.instance
                    .get_physical_device_memory_properties(self.physical),
            )
        };
        let images = sources
            .map(|(size, bytes)| {
                let extent = vk::Extent2D {
                    width: size[0],
                    height: size[1],
                };
                FrameImage::upload_rgba(
                    &self.device,
                    memory,
                    &self.pool,
                    self.queue,
                    (extent, 1),
                    vk::Format::R8G8B8A8_SRGB,
                    bytes,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let views: Vec<_> = images.iter().map(|image| image.view).collect();
        let pipeline = Pipeline::new(&self.device, self.swapchain.format(), None, &views, None)?;
        self.pipeline = pipeline;
        self.external_images = images;
        Ok(())
    }
}
