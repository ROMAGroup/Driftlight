//! The window: opens it, turns key events into [`Keys`], runs the fixed
//! step and shows the canvas scaled to fit.

use std::fmt;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::{Canvas, Game, Key, Keys, STEPS_PER_SECOND};

/// How the window starts.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Window title.
    pub title: String,
    /// Canvas width in pixels; the game draws at this size.
    pub width: usize,
    /// Canvas height in pixels.
    pub height: usize,
    /// Starting window size as a multiple of the canvas.
    pub scale: u32,
}

/// Why the window could not run.
#[derive(Debug)]
pub struct RunError(String);

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RunError {}

/// Most fixed steps run to catch up in one frame. A longer stall (a
/// dragged window, a debugger) slows the game instead of freezing it.
const MAX_CATCH_UP: u32 = 5;

/// Opens the window and runs `game` until it returns `false` from
/// `update` or the window is closed.
pub fn run(settings: Settings, game: impl Game) -> Result<(), RunError> {
    let event_loop =
        EventLoop::new().map_err(|e| RunError(format!("can't start the window system: {e}")))?;
    let mut app = App {
        canvas: Canvas::new(settings.width, settings.height),
        settings,
        game,
        keys: Keys::default(),
        view: None,
        next_step: Instant::now(),
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| RunError(format!("the window system stopped: {e}")))?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

struct View {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App<G: Game> {
    settings: Settings,
    game: G,
    canvas: Canvas,
    keys: Keys,
    view: Option<View>,
    next_step: Instant,
    error: Option<RunError>,
}

impl<G: Game> App<G> {
    fn fail(&mut self, event_loop: &ActiveEventLoop, msg: String) {
        self.error = Some(RunError(msg));
        event_loop.exit();
    }

    fn present(&mut self) -> Result<(), String> {
        let Some(view) = self.view.as_mut() else {
            return Ok(());
        };
        let size = view.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(()); // minimised
        };
        view.surface
            .resize(w, h)
            .map_err(|e| format!("can't resize the window's buffer: {e}"))?;
        let mut buffer = view
            .surface
            .buffer_mut()
            .map_err(|e| format!("can't draw to the window: {e}"))?;
        self.game.draw(&mut self.canvas);
        self.canvas
            .blit_scaled(&mut buffer, size.width as usize, size.height as usize);
        buffer
            .present()
            .map_err(|e| format!("can't show the frame: {e}"))
    }
}

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let s = &self.settings;
        let attrs = Window::default_attributes()
            .with_title(s.title.clone())
            .with_inner_size(LogicalSize::new(
                (s.width as u32 * s.scale) as f64,
                (s.height as u32 * s.scale) as f64,
            ))
            .with_min_inner_size(LogicalSize::new(s.width as f64, s.height as f64));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => return self.fail(event_loop, format!("can't open a window: {e}")),
        };
        let surface = softbuffer::Context::new(window.clone())
            .and_then(|context| softbuffer::Surface::new(&context, window.clone()));
        match surface {
            Ok(surface) => self.view = Some(View { window, surface }),
            Err(e) => return self.fail(event_loop, format!("can't draw to the window: {e}")),
        }
        self.next_step = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => self.keys.release_all(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        ..
                    },
                ..
            } => {
                if let Some(key) = map_key(code) {
                    self.keys.set(key, state == ElementState::Pressed);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.present() {
                    self.fail(event_loop, e);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let step = Duration::from_secs(1) / STEPS_PER_SECOND;
        let now = Instant::now();
        let mut steps = 0;
        while self.next_step <= now && steps < MAX_CATCH_UP {
            let keep_going = self.game.update(&self.keys);
            self.keys.end_step();
            if !keep_going {
                event_loop.exit();
                return;
            }
            self.next_step += step;
            steps += 1;
        }
        if self.next_step <= now {
            self.next_step = now + step; // too far behind: drop the backlog
        }
        if steps > 0 {
            if let Some(view) = &self.view {
                view.window.request_redraw();
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_step));
    }
}

fn map_key(code: KeyCode) -> Option<Key> {
    use KeyCode as C;
    Some(match code {
        C::KeyA => Key::A,
        C::KeyB => Key::B,
        C::KeyC => Key::C,
        C::KeyD => Key::D,
        C::KeyE => Key::E,
        C::KeyF => Key::F,
        C::KeyG => Key::G,
        C::KeyH => Key::H,
        C::KeyI => Key::I,
        C::KeyJ => Key::J,
        C::KeyK => Key::K,
        C::KeyL => Key::L,
        C::KeyM => Key::M,
        C::KeyN => Key::N,
        C::KeyO => Key::O,
        C::KeyP => Key::P,
        C::KeyQ => Key::Q,
        C::KeyR => Key::R,
        C::KeyS => Key::S,
        C::KeyT => Key::T,
        C::KeyU => Key::U,
        C::KeyV => Key::V,
        C::KeyW => Key::W,
        C::KeyX => Key::X,
        C::KeyY => Key::Y,
        C::KeyZ => Key::Z,
        C::ArrowLeft => Key::Left,
        C::ArrowRight => Key::Right,
        C::ArrowUp => Key::Up,
        C::ArrowDown => Key::Down,
        C::Space => Key::Space,
        C::Enter | C::NumpadEnter => Key::Enter,
        C::Escape => Key::Escape,
        C::Tab => Key::Tab,
        C::ShiftLeft => Key::LeftShift,
        C::ShiftRight => Key::RightShift,
        C::Semicolon => Key::Semicolon,
        C::Slash => Key::Slash,
        C::Period => Key::Period,
        C::Comma => Key::Comma,
        _ => return None,
    })
}
