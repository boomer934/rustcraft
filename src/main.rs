// RustCraft - Minecraft-like in Rust
// Fase 2: camera FPS, movimento, collisioni

mod chunk;
mod mesher;
mod world;
mod renderer;
mod camera;
mod player;

use chunk::CHUNK_SIZE;
use mesher::mesh_chunk;
use world::World;
use renderer::Renderer;
use camera::Camera;
use player::Player;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::EventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};
use winit::window::WindowAttributes;
use pollster::block_on;
use std::f32::consts::PI;

fn main() {
    println!("RustCraft v0.1.0 - Fase 2: camera FPS");

    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new();

    event_loop.run_app(&mut app).unwrap();
}

struct App {
    window: Option<Window>,
    renderer: Option<Renderer>,
    world: World,
    camera: Camera,
    player: Player,
    depth_texture: Option<wgpu::Texture>,
    depth_view: Option<wgpu::TextureView>,
    mouse_captured: bool,
    last_time: std::time::Instant,
    keys_pressed: std::collections::HashSet<PhysicalKey>,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            world: World::new(),
            camera: Camera::new(),
            player: Player::new(),
            depth_texture: None,
            depth_view: None,
            mouse_captured: false,
            last_time: std::time::Instant::now(),
            keys_pressed: std::collections::HashSet::new(),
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

    fn update(&mut self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_time).as_secs_f32();
        self.last_time = now;

        // Input tastiera (winit 0.30: PhysicalKey::Code(KeyCode::...))
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyW)) {
            self.player.velocity.x += self.camera.direction().normalize().x * 5.0 * dt;
            self.player.velocity.z += self.camera.direction().normalize().z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyS)) {
            self.player.velocity.x -= self.camera.direction().normalize().x * 5.0 * dt;
            self.player.velocity.z -= self.camera.direction().normalize().z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyA)) {
            let left = self.camera.direction().cross(glam::Vec3::Y).normalize();
            self.player.velocity.x += left.x * 5.0 * dt;
            self.player.velocity.z += left.z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyD)) {
            let right = self.camera.direction().cross(glam::Vec3::Y).normalize();
            self.player.velocity.x -= right.x * 5.0 * dt;
            self.player.velocity.z -= right.z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::Space)) {
            self.player.jump();
        }

        // Aggiorna player (fisica)
        self.player.update(&self.world, dt);

        // Camera segue player
        self.camera.position = self.player.position + glam::Vec3::Y * 1.6;

        // Genera chunk attorno al player se necessario
        self.world.ensure_loaded(self.player.position.x, self.player.position.z, 2);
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

            // Mouse capture: da implementare in fase 3 con raw-window-handle + pointer lock
            // Per ora non catturiamo il mouse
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
                self.update();

                if let (Some(renderer), Some(depth_view), Some(window)) = (&mut self.renderer, &self.depth_view, &self.window) {
                    // Aggiorna camera matrix
                    let size = window.inner_size();
                    let vp = self.camera.vp_matrix(size.width, size.height);
                    renderer.update_camera(vp);

                    renderer.render(self.depth_texture.as_ref().unwrap(), depth_view);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                    self.recreate_depth();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == winit::event::ElementState::Pressed {
                    self.keys_pressed.insert(event.physical_key);
                } else {
                    self.keys_pressed.remove(&event.physical_key);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                // Click per跳跃
                if state == winit::event::ElementState::Pressed && button == winit::event::MouseButton::Left {
                    // placeholder: raycast in fase 3
                }
            }
            WindowEvent::CursorMoved { device_id: _, position } => {
                // Mouse capture in fase 3
            }
            _ => {}
        }
    }
}

