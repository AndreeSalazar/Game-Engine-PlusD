//! Owns the native window and dispatches its lifecycle on the main thread.

use std::{error::Error, sync::Arc};

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::WindowId,
};

pub struct WindowConfig<'a> {
    pub title: &'a str,
    pub logical_size: [u32; 2],
}

#[derive(Clone)]
pub struct Window(Arc<winit::window::Window>);

impl Window {
    /// Returns zero size while minimized so presentation can suspend.
    pub fn drawable_size(&self) -> [u32; 2] {
        if self.0.is_minimized() == Some(true) {
            return [0, 0];
        }
        let size = self.0.inner_size();
        [size.width, size.height]
    }

    pub fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    pub fn request_redraw(&self) {
        self.0.request_redraw();
    }

    pub fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }

    pub fn set_title(&self, title: &str) {
        self.0.set_title(title);
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

pub enum Event {
    Ready,
    Resized,
    ScaleFactorChanged,
    RedrawRequested,
    Key {
        key: Key,
        pressed: bool,
        repeat: bool,
    },
    FocusLost,
    CloseRequested,
}

#[derive(Clone, Copy)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    W,
    A,
    S,
    D,
    E,
    R,
    F1,
}

type CallbackResult = Result<(), Box<dyn Error>>;

/// Creates the window on the calling thread and runs until close or callback failure.
pub fn run(
    config: WindowConfig<'_>,
    callback: impl FnMut(&Window, Event) -> CallbackResult,
) -> CallbackResult {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        config,
        callback,
        window: None,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

struct App<'a, F> {
    config: WindowConfig<'a>,
    callback: F,
    window: Option<Window>,
    error: Option<Box<dyn Error>>,
}

impl<F: FnMut(&Window, Event) -> CallbackResult> ApplicationHandler for App<'_, F> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let [width, height] = self.config.logical_size;
        let attributes = winit::window::Window::default_attributes()
            .with_title(self.config.title)
            .with_inner_size(LogicalSize::new(width, height));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Window(Arc::new(window)),
            Err(error) => {
                self.error = Some(error.into());
                event_loop.exit();
                return;
            }
        };

        if let Err(error) = (self.callback)(&window, Event::Ready) {
            self.error = Some(error);
            event_loop.exit();
            return;
        }
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = &self.window else {
            return;
        };
        if window.0.id() != window_id || self.error.is_some() {
            return;
        }

        let event = match event {
            WindowEvent::Resized(_) => Event::Resized,
            WindowEvent::ScaleFactorChanged { .. } => Event::ScaleFactorChanged,
            WindowEvent::RedrawRequested => Event::RedrawRequested,
            WindowEvent::Focused(false) => Event::FocusLost,
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                let key = match code {
                    KeyCode::ArrowLeft => Key::Left,
                    KeyCode::ArrowRight => Key::Right,
                    KeyCode::ArrowUp => Key::Up,
                    KeyCode::ArrowDown => Key::Down,
                    KeyCode::KeyW => Key::W,
                    KeyCode::KeyA => Key::A,
                    KeyCode::KeyS => Key::S,
                    KeyCode::KeyD => Key::D,
                    KeyCode::KeyE => Key::E,
                    KeyCode::KeyR => Key::R,
                    KeyCode::F1 => Key::F1,
                    _ => return,
                };
                Event::Key {
                    key,
                    pressed: event.state.is_pressed(),
                    repeat: event.repeat,
                }
            }
            WindowEvent::CloseRequested => Event::CloseRequested,
            _ => return,
        };
        let request_redraw = matches!(event, Event::Resized | Event::ScaleFactorChanged);
        let close = matches!(event, Event::CloseRequested);
        if let Err(error) = (self.callback)(window, event) {
            self.error = Some(error);
            event_loop.exit();
        } else if close {
            event_loop.exit();
        } else if request_redraw && !window.drawable_size().contains(&0) {
            window.request_redraw();
        }
    }
}
