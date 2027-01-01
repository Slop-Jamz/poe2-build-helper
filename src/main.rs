#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod ask;
mod build;
mod charm;
mod chat;
mod compare;
mod cursor;
mod data;
mod frost;
mod guides;
mod keys;
mod light;
mod lore;
mod quill;
mod rates;
mod settings;
mod shadow;
mod single;
mod skin;
mod slots;
#[cfg(test)]
mod tests;
mod timeline;
mod tome;
mod worth;
mod written;

use eframe::{UserEvent, egui};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// Keeps the window from using the processor while nothing happens. The event loop can be woken over and
/// over with nothing to do: by eframe while a frame it asked for can't be drawn, as when the window is
/// hidden, and by a pending repaint that belongs to no window. Then this rests between turns.
struct Quiet<A> { app: A, heard: bool }

/// The most frames a second to draw, from the settings.
static FPS: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(60);
pub fn cap(fps: u16) { FPS.store(fps.clamp(settings::FPS.0, settings::FPS.1), std::sync::atomic::Ordering::Relaxed); }
/// The least time from one frame to the next.
pub fn frame() -> std::time::Duration { std::time::Duration::from_secs(1) / FPS.load(std::sync::atomic::Ordering::Relaxed) as u32 }

impl<A: ApplicationHandler<UserEvent>> ApplicationHandler<UserEvent> for Quiet<A> {
    fn about_to_wait(&mut self, l: &ActiveEventLoop) {
        self.app.about_to_wait(l);
        if !std::mem::take(&mut self.heard) { std::thread::sleep(std::time::Duration::from_millis(8)); }
    }
    fn resumed(&mut self, l: &ActiveEventLoop) { self.app.resumed(l); }
    fn window_event(&mut self, l: &ActiveEventLoop, w: WindowId, e: WindowEvent) {
        self.heard = true;
        let (drew, began) = (matches!(e, WindowEvent::RedrawRequested), std::time::Instant::now());
        self.app.window_event(l, w, e);
        // In place of vsync, the player's own limit. After the frame, when the window is whole
        if drew { std::thread::sleep(frame().saturating_sub(began.elapsed())); }
    }
    fn new_events(&mut self, l: &ActiveEventLoop, c: StartCause) { self.app.new_events(l, c); }
    fn user_event(&mut self, l: &ActiveEventLoop, e: UserEvent) { self.heard = true; self.app.user_event(l, e); }
    fn device_event(&mut self, l: &ActiveEventLoop, d: DeviceId, e: DeviceEvent) { self.app.device_event(l, d, e); }
    fn suspended(&mut self, l: &ActiveEventLoop) { self.app.suspended(l); }
    fn exiting(&mut self, l: &ActiveEventLoop) { self.app.exiting(l); }
    fn memory_warning(&mut self, l: &ActiveEventLoop) { self.app.memory_warning(l); }
}

fn main() -> eframe::Result {
    if !single::only() { return Ok(()); }
    let s = settings::load();
    let scale = s.scale as f32 / 100.0;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PoE 2 Build Helper")
            .with_inner_size(skin::Skin::named(&s.skin).size().map(|x| x * scale))
            .with_min_inner_size(app::LEAST.map(|x| x * scale))
            .with_position([24.0, 90.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(),
        // eframe wipes the window before it draws. Waiting for the screen then lets the wiped window show for a
        // moment, as black flashes while it is moved. Quiet limits the frames instead
        vsync: false,
        ..Default::default()
    };
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let app = eframe::create_native("PoE 2 Build Helper", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))), &events);
    let end = events.run_app(&mut Quiet { app, heard: false });
    single::closing();
    end?;
    Ok(())
}
