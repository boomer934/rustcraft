// RustCraft - Minecraft-like in Rust
// Fase 1: render mondo base con wgpu

mod chunk;
mod mesher;
mod world;
mod renderer;

use chunk::CHUNK_SIZE;
use mesher::mesh_chunk;
use world::World;
use renderer::Renderer;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::EventLoop,
    window::Window,
};
use winit::window::WindowAttributes;
use pollster::block_on;

fn main() {
    println!("RustCraft v0.1.0 - Fase 1: render mondo");

    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new();

    event_loop.run_app(&mut app).unwrap();
}

struct App {
    window: Option<Window>,
    renderer: Option<Renderer>,
    world: World,
    depth_texture: Option<wgpu::Texture>,
    depth_view: Option<wgpu::TextureView>,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            world: World::new(),
            depth_texture: None,
            depth_view: None,
        }
    }

    fn recreate_depth(&mut self) {
        if let Some(renderer) = &self.renderer {
            let texture = renderer.create_depth_texture();
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.depth_texture = Some(texture);
            self.depth_view = Some(view);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.window.is_none() {
            let window = event_loop
                .create_window(WindowAttributes::default())
                .unwrap();

            let renderer = block_on(Renderer::new(&window));
            self.renderer = Some(renderer);
            self.window = Some(window);
            self.recreate_depth();

            // Genera mondo flat di test
            self.world.ensure_loaded(0.0, 0.0, 2);

            // Mesha e uploada chunks
            if let Some(renderer) = &mut self.renderer {
                for (_, chunk) in &self.world.chunks {
                    let mesh = mesh_chunk(chunk);
                    renderer.upload_mesh(&mesh);
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if let (Some(renderer), Some(depth_view)) = (&mut self.renderer, &self.depth_view) {
                    renderer.render(self.depth_texture.as_ref().unwrap(), depth_view);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                    self.recreate_depth();
                }
            }
            _ => {}
        }
    }
}