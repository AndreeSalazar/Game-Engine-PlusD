//! Composición de `swapchain` + `command` para presentar un cuadro.
//!
//! `Present` es el primer consumidor real de las categorías base: crea la
//! superficie desde el handle de `plusd-window`, abre la swapchain, graba un
//! *dynamic rendering* y lo presenta. La feature `preview` añade un pipeline
//! de diagnóstico.
//!
//! El `Context` que lo crea debe vivir más que `Present`: los handles crudos del
//! dispositivo se copian, no se poseen. En la práctica se declara `context`
//! antes que `present` y Rust los destruye en orden inverso.

use ash::vk;
use raw_window_handle::RawWindowHandle;

use crate::command::{Pool, Sync};
use crate::context::Context;
use crate::core::Error;
use crate::swapchain::{Surface, Swapchain};

/// Ventana lista para presentar el cuadro de diagnóstico de Vulkan.
pub struct Present {
    device: ash::Device,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    queue: vk::Queue,
    pool: Pool,
    sync: Sync,
    swapchain: Swapchain,
    surface: Surface,
    size: [u32; 2],
    #[cfg(feature = "preview")]
    preview: crate::preview::Pipeline,
}

impl Present {
    /// Abre la superficie y la swapchain para el tamaño físico actual.
    ///
    /// El contexto debe haberse creado con `ContextOptions::presentation = true`;
    /// si no, devuelve `Error::Unsupported` en lugar de fallar dentro del driver.
    pub fn new(context: &Context, handle: RawWindowHandle, size: [u32; 2]) -> Result<Self, Error> {
        if !context.presentation() {
            return Err(Error::Unsupported(
                "presentar con un contexto sin swapchain habilitada",
            ));
        }
        let instance = context.instance().raw();
        let entry = context.instance().entry();
        let device = context.device().raw();
        let physical = context.device().physical();
        let surface = Surface::create(entry, instance, handle)?;
        if !surface.supports(physical, context.graphics_queue())? {
            return Err(Error::NoPresentQueue);
        }
        let swapchain = Swapchain::create(
            instance,
            device,
            physical,
            &surface,
            size,
            vk::SwapchainKHR::null(),
        )?;
        let pool = Pool::create(device, context.graphics_queue())?;
        let sync = Sync::create(device, swapchain.image_count())?;
        #[cfg(feature = "preview")]
        let preview = crate::preview::Pipeline::new(device, swapchain.format())?;
        Ok(Self {
            device: device.clone(),
            instance: instance.clone(),
            physical,
            queue: context.device().queue(),
            pool,
            sync,
            swapchain,
            surface,
            size,
            #[cfg(feature = "preview")]
            preview,
        })
    }

    /// Graba y presenta un cuadro de diagnóstico.
    ///
    /// `Err(Error::OutOfDate)` significa que la swapchain debe recrearse; el
    /// llamador puede hacerlo con `resize` y volver a intentar. Un tamaño cero
    /// (ventana minimizada) no dibuja y devuelve `Ok`.
    pub fn draw(&mut self, color: [f32; 4]) -> Result<(), Error> {
        if self.size.contains(&0) {
            return Ok(());
        }
        self.sync.wait()?;
        let (image, suboptimal) = match unsafe {
            self.swapchain.loader().acquire_next_image(
                self.swapchain.raw(),
                u64::MAX,
                self.sync.image_available(),
                vk::Fence::null(),
            )
        } {
            Ok(pair) => pair,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Err(Error::OutOfDate),
            Err(error) => return Err(Error::Vulkan(error)),
        };

        let command = self.pool.begin()?;
        self.record(command, image, color)?;
        // SAFETY: el command buffer está grabando y pertenece al pool.
        unsafe { self.device.end_command_buffer(command) }.map_err(Error::Vulkan)?;

        let wait = [self.sync.image_available()];
        let stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
        let signal = [self.sync.render_finished(image)];
        let commands = [command];
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&wait)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&commands)
            .signal_semaphores(&signal);
        // SAFETY: el comando terminó de grabarse, los semáforos y el fence
        // pertenecen a este dispositivo y la cola es la de gráficos.
        unsafe {
            self.device
                .queue_submit(self.queue, &[submit], self.sync.in_flight())
        }
        .map_err(Error::Vulkan)?;

        let swapchains = [self.swapchain.raw()];
        let indices = [image];
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&signal)
            .swapchains(&swapchains)
            .image_indices(&indices);
        // SAFETY: la swapchain y la cola pertenecen al dispositivo; el índice
        // salió de `acquire_next_image` en este mismo cuadro.
        match unsafe { self.swapchain.loader().queue_present(self.queue, &present) } {
            Ok(_) => {}
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Err(Error::OutOfDate),
            Err(error) => return Err(Error::Vulkan(error)),
        }
        if suboptimal {
            return Err(Error::OutOfDate);
        }
        Ok(())
    }

    /// Recrea la swapchain para un tamaño nuevo. Un tamaño cero suspende el
    /// dibujo sin destruir nada, para que restaurar la ventana sea barato.
    pub fn resize(&mut self, size: [u32; 2]) -> Result<(), Error> {
        if size == self.size {
            return Ok(());
        }
        self.size = size;
        if size.contains(&0) {
            return Ok(());
        }
        self.recreate()
    }

    /// Fuerza la recreación conservando el tamaño actual (por `OutOfDate`).
    pub fn recreate(&mut self) -> Result<(), Error> {
        if self.size.contains(&0) {
            return Ok(());
        }
        // SAFETY: se espera a que no quede trabajo en vuelo antes de retirar la
        // swapchain anterior.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        let next = Swapchain::create(
            &self.instance,
            &self.device,
            self.physical,
            &self.surface,
            self.size,
            self.swapchain.raw(),
        )?;
        #[cfg(feature = "preview")]
        if self.preview.format != next.format() {
            self.preview = crate::preview::Pipeline::new(&self.device, next.format())?;
        }
        // La swapchain anterior queda retirada cuando `next` se crea. Asignarla
        // aquí la destruye junto con sus vistas, ya sin trabajo en vuelo.
        self.swapchain = next;
        self.sync = Sync::create(&self.device, self.swapchain.image_count())?;
        Ok(())
    }

    /// Tamaño físico usado por la swapchain.
    pub fn extent(&self) -> [u32; 2] {
        [
            self.swapchain.extent().width,
            self.swapchain.extent().height,
        ]
    }

    /// Formato de color elegido, en texto, para la línea de diagnóstico.
    pub fn format_name(&self) -> String {
        format!("{:?}", self.swapchain.format())
    }

    fn record(&self, command: vk::CommandBuffer, image: u32, color: [f32; 4]) -> Result<(), Error> {
        let view = self.swapchain.view(image);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(0)
            .level_count(1)
            .base_array_layer(0)
            .layer_count(1);
        // SAFETY: el command buffer está grabando; la imagen y su vista salieron
        // de la swapchain actual y el layout de partida es `UNDEFINED` porque la
        // imagen se adquirió en este cuadro.
        unsafe {
            let to_color = vk::ImageMemoryBarrier::default()
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                .src_access_mask(vk::AccessFlags::empty())
                .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);
            self.device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_color],
            );
        }

        let clear = vk::ClearValue {
            color: vk::ClearColorValue { float32: color },
        };
        let attachment = vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(clear);
        let attachments = [attachment];
        let info = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: self.swapchain.extent(),
            })
            .layer_count(1)
            .color_attachments(&attachments);
        // SAFETY: el attachment apunta a la vista de la imagen adquirida y el área cabe en ella.
        unsafe { self.device.cmd_begin_rendering(command, &info) };
        #[cfg(feature = "preview")]
        self.preview.draw(command, self.swapchain.extent());
        // SAFETY: el mismo command buffer tiene una instancia de rendering abierta.
        unsafe { self.device.cmd_end_rendering(command) };

        // SAFETY: la imagen ya se usó como attachment y se transfiere a
        // presentación; el command buffer sigue grabando.
        unsafe {
            let to_present = vk::ImageMemoryBarrier::default()
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                .dst_access_mask(vk::AccessFlags::empty());
            self.device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_present],
            );
        }
        Ok(())
    }
}

impl Drop for Present {
    fn drop(&mut self) {
        // SAFETY: se espera a que el dispositivo termine antes de destruir
        // semáforos, pool, vistas y swapchain, en ese orden de campos.
        unsafe { self.device.device_wait_idle() }.ok();
    }
}
