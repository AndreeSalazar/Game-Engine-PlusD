//! Owns the native window and dispatches its lifecycle on the main thread.

use std::{
    error::Error,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, WindowHandle,
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, WindowId},
};

pub struct WindowConfig<'a> {
    pub title: &'a str,
    pub logical_size: [u32; 2],
}

#[derive(Clone)]
pub struct Window(Arc<NativeWindow>);

struct NativeWindow {
    window: winit::window::Window,
    pointer: std::sync::Mutex<Option<[f64; 2]>>,
    cursor_captured: AtomicBool,
    exit_requested: AtomicBool,
    redraw_at: std::sync::Mutex<Option<Instant>>,
}

impl Window {
    /// Last client position in physical pixels, absent outside the window.
    pub fn pointer_position(&self) -> Option<[f64; 2]> {
        *self.0.pointer.lock().ok()?
    }

    pub fn set_crosshair(&self, active: bool) {
        use winit::window::CursorIcon;
        self.0.window.set_cursor(if active {
            CursorIcon::Crosshair
        } else {
            CursorIcon::Default
        });
    }

    /// Returns zero size while minimized so presentation can suspend.
    pub fn drawable_size(&self) -> [u32; 2] {
        if self.0.window.is_minimized() == Some(true) {
            return [0, 0];
        }
        let size = self.0.window.inner_size();
        [size.width, size.height]
    }

    /// Standard handle for native presentation paths such as Vulkan or DX12.
    ///
    /// The owning window keeps the handle valid; callers must not cache it
    /// across window destruction.
    pub fn raw_handle(&self) -> Result<RawWindowHandle, HandleError> {
        Ok(self.window_handle()?.as_raw())
    }

    pub fn scale_factor(&self) -> f64 {
        self.0.window.scale_factor()
    }

    pub fn request_redraw(&self) {
        self.0.window.request_redraw();
    }

    /// Schedule a redraw without blocking input or spinning the event loop.
    /// Call from the window callback, on the owning event-loop thread.
    pub fn request_redraw_at(&self, when: Instant) {
        if let Ok(mut deadline) = self.0.redraw_at.lock() {
            *deadline = Some(when);
        }
    }

    /// Exit the event loop after the current window callback returns successfully.
    pub fn request_exit(&self) {
        self.0.exit_requested.store(true, Ordering::Relaxed);
    }

    pub fn pre_present_notify(&self) {
        self.0.window.pre_present_notify();
    }

    pub fn set_title(&self, title: &str) {
        self.0.window.set_title(title);
    }

    pub fn cursor_captured(&self) -> bool {
        self.0.cursor_captured.load(Ordering::Relaxed)
    }

    /// Call from the window callback in response to a user gesture.
    pub fn capture_cursor(&self) -> Result<(), Box<dyn Error>> {
        let native = &self.0.window;
        if self.cursor_captured() || !native.has_focus() || self.drawable_size().contains(&0) {
            return Ok(());
        }
        native
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| native.set_cursor_grab(CursorGrabMode::Confined))?;
        native.set_cursor_visible(false);
        self.0.cursor_captured.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn release_cursor(&self) {
        if self.0.cursor_captured.swap(false, Ordering::Relaxed) {
            let native = &self.0.window;
            let released = native.set_cursor_grab(CursorGrabMode::None);
            native.set_cursor_visible(true);
            if let Err(error) = released {
                eprintln!("Game PlusD window: could not release cursor: {error}");
            }
        }
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.window.display_handle()
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window.window_handle()
    }
}

pub enum Event {
    Ready,
    Resized,
    ScaleFactorChanged,
    RedrawRequested,
    PrimaryClick,
    MouseMotion {
        delta: [f64; 2],
    },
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
    F,
    B,
    M,
    H,
    R,
    P,
    F1,
    F2,
    F3,
    F6,
    F7,
    F8,
    F9,
    F10,
    Escape,
    Shift,
}

type CallbackResult = Result<(), Box<dyn Error>>;

/// Creates the window on the calling thread and runs until close or callback failure.
pub fn run(
    config: WindowConfig<'_>,
    callback: impl FnMut(&Window, Event) -> CallbackResult,
) -> CallbackResult {
    run_with_capture_size(config, false, callback)
}

/// A capture can specify an exact pixel size without stealing desktop focus.
/// Ordinary playable windows keep their logical sizing and resize behavior.
pub fn run_with_capture_size(
    config: WindowConfig<'_>,
    fixed_capture: bool,
    callback: impl FnMut(&Window, Event) -> CallbackResult,
) -> CallbackResult {
    run_configured(config, fixed_capture, !fixed_capture, false, callback)
}

pub enum WindowMode {
    Resizable,
    /// Exact physical client size with focus and input.
    Borderless,
    /// Exact physical size without desktop activation.
    Capture,
}

pub fn run_with_mode(
    config: WindowConfig<'_>,
    mode: WindowMode,
    callback: impl FnMut(&Window, Event) -> CallbackResult,
) -> CallbackResult {
    match mode {
        WindowMode::Resizable => run(config, callback),
        WindowMode::Borderless => run_configured(config, true, true, false, callback),
        WindowMode::Capture => run_with_capture_size(config, true, callback),
    }
}

/// A resizable diagnostic window that must not request desktop activation.
pub fn run_inactive(
    config: WindowConfig<'_>,
    callback: impl FnMut(&Window, Event) -> CallbackResult,
) -> CallbackResult {
    run_configured(config, false, false, true, callback)
}

fn run_configured(
    config: WindowConfig<'_>,
    fixed_capture: bool,
    active: bool,
    defer_visibility: bool,
    callback: impl FnMut(&Window, Event) -> CallbackResult,
) -> CallbackResult {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        config,
        fixed_capture,
        active,
        defer_visibility,
        callback,
        window: None,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

struct App<'a, F> {
    config: WindowConfig<'a>,
    fixed_capture: bool,
    active: bool,
    defer_visibility: bool,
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
            .with_active(self.active)
            .with_visible(!self.defer_visibility);

        let attributes = if self.fixed_capture {
            // A decorated window the size of the monitor gets clamped to
            // the desktop work area on Windows, invalidating exact captures.
            let mut attributes = attributes
                .with_inner_size(PhysicalSize::new(width, height))
                .with_min_inner_size(PhysicalSize::new(width, height))
                .with_decorations(false)
                .with_resizable(false);
            if self.active
                && let Some(monitor) = event_loop.primary_monitor()
            {
                let origin = monitor.position();
                let screen = monitor.size();
                let x = origin.x + (screen.width.saturating_sub(width) / 2) as i32;
                let y = origin.y + (screen.height.saturating_sub(height) / 2) as i32;
                attributes = attributes.with_position(winit::dpi::PhysicalPosition::new(x, y));
            }
            attributes
        } else {
            attributes.with_inner_size(LogicalSize::new(width, height))
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Window(Arc::new(NativeWindow {
                window,
                pointer: std::sync::Mutex::new(None),
                cursor_captured: AtomicBool::new(false),
                exit_requested: AtomicBool::new(false),
                redraw_at: std::sync::Mutex::new(None),
            })),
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
        // A diagnostic can initialize Vulkan while its HWND stays hidden.
        // First show uses winit's inactive marker, after the Ready callback
        // has finished expensive GPU setup and before actual presentation.
        if self.defer_visibility {
            window.0.window.set_visible(true);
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
        if window.0.window.id() != window_id || self.error.is_some() {
            return;
        }

        let event = match event {
            WindowEvent::CursorMoved { position, .. } => {
                if let Ok(mut pointer) = window.0.pointer.lock() {
                    *pointer = Some([position.x, position.y]);
                }
                return;
            }
            WindowEvent::CursorLeft { .. } => {
                if let Ok(mut pointer) = window.0.pointer.lock() {
                    *pointer = None;
                }
                return;
            }
            WindowEvent::Resized(_) => Event::Resized,
            WindowEvent::ScaleFactorChanged { .. } => Event::ScaleFactorChanged,
            WindowEvent::RedrawRequested => Event::RedrawRequested,
            WindowEvent::Focused(false) => Event::FocusLost,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => Event::PrimaryClick,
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
                    KeyCode::KeyB => Key::B,
                    KeyCode::KeyM => Key::M,
                    KeyCode::KeyH => Key::H,
                    KeyCode::KeyR => Key::R,
                    KeyCode::KeyP => Key::P,
                    KeyCode::KeyF => Key::F,
                    KeyCode::F1 => Key::F1,
                    KeyCode::F2 => Key::F2,
                    KeyCode::F3 => Key::F3,
                    KeyCode::F6 => Key::F6,
                    KeyCode::F7 => Key::F7,
                    KeyCode::F8 => Key::F8,
                    KeyCode::F9 => Key::F9,
                    KeyCode::F10 => Key::F10,
                    KeyCode::Escape => Key::Escape,
                    KeyCode::ShiftLeft => Key::Shift,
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
        if close
            || matches!(event, Event::FocusLost)
            || (request_redraw && window.drawable_size().contains(&0))
        {
            window.release_cursor();
        }
        if let Err(error) = (self.callback)(window, event) {
            self.error = Some(error);
            event_loop.exit();
        } else if close || window.0.exit_requested.load(Ordering::Relaxed) {
            event_loop.exit();
        } else if request_redraw && !window.drawable_size().contains(&0) {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        let Some(window) = &self.window else { return };
        let Ok(mut deadline) = window.0.redraw_at.lock() else {
            return;
        };
        if window.drawable_size().contains(&0) {
            *deadline = None;
        } else if let Some(when) = *deadline {
            if when <= Instant::now() {
                *deadline = None;
                window.request_redraw();
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(when));
            }
        }
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let Some(window) = &self.window else {
            return;
        };
        if self.error.is_some() || !window.cursor_captured() || !window.0.window.has_focus() {
            return;
        }
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event
            && x.is_finite()
            && y.is_finite()
            && (x != 0.0 || y != 0.0)
            && let Err(error) = (self.callback)(window, Event::MouseMotion { delta: [x, y] })
        {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.release_cursor();
        }
    }
}
