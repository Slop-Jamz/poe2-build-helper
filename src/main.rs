#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod ask;
mod build;
mod chat;
mod compare;
mod data;
mod guides;
mod keys;
mod rates;
mod settings;
#[cfg(test)]
mod tests;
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

impl<A: ApplicationHandler<UserEvent>> ApplicationHandler<UserEvent> for Quiet<A> {
    fn about_to_wait(&mut self, l: &ActiveEventLoop) {
        self.app.about_to_wait(l);
        if !std::mem::take(&mut self.heard) { std::thread::sleep(std::time::Duration::from_millis(8)); }
    }
    fn resumed(&mut self, l: &ActiveEventLoop) { self.app.resumed(l); }
    fn window_event(&mut self, l: &ActiveEventLoop, w: WindowId, e: WindowEvent) { self.heard = true; self.app.window_event(l, w, e); }
    fn new_events(&mut self, l: &ActiveEventLoop, c: StartCause) { self.app.new_events(l, c); }
    fn user_event(&mut self, l: &ActiveEventLoop, e: UserEvent) { self.heard = true; self.app.user_event(l, e); }
    fn device_event(&mut self, l: &ActiveEventLoop, d: DeviceId, e: DeviceEvent) { self.app.device_event(l, d, e); }
    fn suspended(&mut self, l: &ActiveEventLoop) { self.app.suspended(l); }
    fn exiting(&mut self, l: &ActiveEventLoop) { self.app.exiting(l); }
    fn memory_warning(&mut self, l: &ActiveEventLoop) { self.app.memory_warning(l); }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PoE 2 Build Helper")
            .with_inner_size([460.0, 660.0])
            .with_min_inner_size([340.0, 260.0])
            .with_position([24.0, 90.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(),
        ..Default::default()
    };
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let app = eframe::create_native("PoE 2 Build Helper", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))), &events);
    events.run_app(&mut Quiet { app, heard: false })?;
    Ok(())
}
