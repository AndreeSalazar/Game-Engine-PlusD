//! Categoría `command`: pool, command buffer, fence y semáforos.
//!
//! Un `Pool` posee un solo command buffer reutilizable; un `Sync` posee el fence
//! del cuadro, el semáforo de adquisición y **un semáforo de presentación por
//! imagen**. Ese último detalle evita reutilizar un semáforo que la swapchain
//! todavía puede estar usando, que la validación marca como
//! `VUID-vkQueueSubmit-pSignalSemaphores-00067`.
//!
//! Nada de este módulo conoce pases, materiales ni la escena: solo graba y envía
//! trabajo.

use ash::vk;
mod sync_trace;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::core::Error;

/// Pool de una familia con un único command buffer de un solo uso.
pub(crate) struct Pool {
    device: ash::Device,
    raw: vk::CommandPool,
    command: vk::CommandBuffer,
}

impl Pool {
    pub(crate) fn create(device: &ash::Device, family: u32) -> Result<Self, Error> {
        let info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(family)
            .flags(vk::CommandPoolCreateFlags::TRANSIENT);
        // SAFETY: la familia pertenece al dispositivo y `info` es válido.
        let raw = unsafe { device.create_command_pool(&info, None) }.map_err(Error::Vulkan)?;
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(raw)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: el pool acaba de crearse y pertenece a este dispositivo.
        let commands = match unsafe { device.allocate_command_buffers(&allocate) } {
            Ok(commands) => commands,
            Err(error) => {
                // SAFETY: el pool existe y no tiene buffers asignados todavía.
                unsafe { device.destroy_command_pool(raw, None) };
                return Err(Error::Vulkan(error));
            }
        };
        Ok(Self {
            device: device.clone(),
            raw,
            command: commands[0],
        })
    }

    /// Reinicia el pool y empieza a grabar. El fence del cuadro anterior debe
    /// estar señalado: `Sync::wait` lo garantiza.
    pub(crate) fn begin(&self) -> Result<vk::CommandBuffer, Error> {
        // SAFETY: no hay trabajo en vuelo sobre este pool y el buffer no se está
        // grabando, porque `Present` espera el fence antes de llamar.
        unsafe {
            self.device
                .reset_command_pool(self.raw, vk::CommandPoolResetFlags::empty())
        }
        .map_err(Error::Vulkan)?;
        let info = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: el buffer pertenece al pool recién reiniciado.
        unsafe { self.device.begin_command_buffer(self.command, &info) }.map_err(Error::Vulkan)?;
        Ok(self.command)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: el pool se destruye con sus buffers una sola vez y ya no hay
        // trabajo en vuelo: `Present` espera al dispositivo antes de soltarlo.
        unsafe { self.device.destroy_command_pool(self.raw, None) };
    }
}

/// Fence de cuadro y semáforos de adquisición y presentación.
pub(crate) struct Sync {
    device: ash::Device,
    image_available: vk::Semaphore,
    render_finished: Vec<vk::Semaphore>,
    in_flight: vk::Fence,
    wait_ns: Option<AtomicU64>,
    trace: Option<sync_trace::TraceSync>,
}

impl Sync {
    /// Crea un semáforo de presentación por imagen de la swapchain.
    pub(crate) fn create(device: &ash::Device, images: u32) -> Result<Self, Error> {
        let semaphore = vk::SemaphoreCreateInfo::default();
        let fence = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
        // SAFETY: los objetos se crean con este dispositivo. Si algo falla, se
        // libera lo ya creado antes de devolver el error.
        unsafe {
            let image_available = match device.create_semaphore(&semaphore, None) {
                Ok(value) => value,
                Err(error) => return Err(Error::Vulkan(error)),
            };
            let mut render_finished = Vec::with_capacity(images as usize);
            for _ in 0..images {
                match device.create_semaphore(&semaphore, None) {
                    Ok(value) => render_finished.push(value),
                    Err(error) => {
                        for value in render_finished {
                            device.destroy_semaphore(value, None);
                        }
                        device.destroy_semaphore(image_available, None);
                        return Err(Error::Vulkan(error));
                    }
                }
            }
            let in_flight = match device.create_fence(&fence, None) {
                Ok(value) => value,
                Err(error) => {
                    for value in render_finished {
                        device.destroy_semaphore(value, None);
                    }
                    device.destroy_semaphore(image_available, None);
                    return Err(Error::Vulkan(error));
                }
            };
            Ok(Self {
                device: device.clone(),
                image_available,
                render_finished,
                in_flight,
                wait_ns: std::env::var_os("PLUSD_FRAME_PACING").map(|_| AtomicU64::new(0)),
                trace: sync_trace::TraceSync::new(device, in_flight),
            })
        }
    }

    /// Espera al cuadro anterior.
    #[track_caller]
    pub(crate) fn wait(&self) -> Result<(), Error> {
        let start = (self.wait_ns.is_some() || self.trace.is_some()).then(std::time::Instant::now);
        // SAFETY: el fence pertenece a este dispositivo y solo se espera desde
        // el hilo que graba y envía.
        unsafe {
            self.device
                .wait_for_fences(&[self.in_flight], true, u64::MAX)
        }
        .map_err(Error::Vulkan)?;
        if let Some(start) = start {
            let elapsed = start.elapsed().as_nanos() as u64;
            if let Some(total) = &self.wait_ns {
                total.fetch_add(elapsed, Ordering::Relaxed);
            }
            if let Some(trace) = &self.trace {
                let loc = std::panic::Location::caller();
                trace.wait(elapsed, &format!("{}:{}", loc.file(), loc.line()));
            }
        }
        Ok(())
    }

    #[cfg(feature = "preview")]
    pub(crate) fn take_wait(&self) -> std::time::Duration {
        std::time::Duration::from_nanos(
            self.wait_ns
                .as_ref()
                .map_or(0, |v| v.swap(0, Ordering::Relaxed)),
        )
    }

    pub(crate) fn reset(&self) -> Result<(), Error> {
        // SAFETY: Present esperó al cuadro anterior y tiene un nuevo envío listo.
        unsafe { self.device.reset_fences(&[self.in_flight]) }.map_err(Error::Vulkan)?;
        if let Some(trace) = &self.trace {
            trace.reset();
        }
        Ok(())
    }
    pub(crate) fn submitted(&self) {
        if let Some(trace) = &self.trace {
            trace.submit();
        }
    }
    #[track_caller]
    pub(crate) fn device_idle(&self) -> Result<(), Error> {
        let start = self.trace.as_ref().map(|_| std::time::Instant::now());
        // SAFETY: caller already requires the device to finish all pending work.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        if let (Some(trace), Some(start)) = (&self.trace, start) {
            let loc = std::panic::Location::caller();
            trace.idle(
                start.elapsed().as_nanos() as u64,
                &format!("{}:{}", loc.file(), loc.line()),
            );
        }
        Ok(())
    }
    #[cfg(feature = "preview")]
    pub(crate) fn tracing(&self) -> bool {
        self.trace.is_some()
    }
    #[cfg(feature = "preview")]
    pub(crate) fn trace_retire(&self, event: &str, mesh: (u64, u64, u64, usize), site: &str) {
        if let Some(trace) = &self.trace {
            trace.retire(event, mesh, site);
        }
    }

    pub(crate) fn image_available(&self) -> vk::Semaphore {
        self.image_available
    }

    /// Semáforo que debe señalarse al presentar la imagen `index`.
    pub(crate) fn render_finished(&self, index: u32) -> vk::Semaphore {
        self.render_finished[index as usize]
    }

    pub(crate) fn in_flight(&self) -> vk::Fence {
        self.in_flight
    }
}

impl Drop for Sync {
    fn drop(&mut self) {
        if let Some(trace) = &self.trace {
            trace.drop_sync();
        }
        // SAFETY: los objetos se destruyen una sola vez y el dispositivo ya
        // esperó a que terminara el trabajo que los usa.
        unsafe {
            self.device.destroy_fence(self.in_flight, None);
            for semaphore in self.render_finished.drain(..) {
                self.device.destroy_semaphore(semaphore, None);
            }
            self.device.destroy_semaphore(self.image_available, None);
        }
    }
}
