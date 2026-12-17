// RustCraft - Minecraft-like in Rust
// Fase 2: camera FPS, movimento, collisioni

mod chunk;
mod mesher;
mod world;
mod renderer;
mod camera;
mod player;
mod raycast;
mod inventory;
mod survival;
mod mob;
mod drops;
mod sound;
mod save;

use chunk::{BlockType, CHUNK_SIZE};
use mesher::{block_color, mesh_chunk, Mesh, Vertex};
use inventory::{Inventory, Item};
use survival::{Survival, MAX_HUNGER};
use world::World;
use renderer::Renderer;
use camera::Camera;
use player::Player;
use raycast::raycast_voxel;
use mob::{Mob, MobKind, Rng};
use drops::{Drop, DROP_LIFETIME, DROP_SIZE, PICKUP_RADIUS};
use sound::Sounds;
use winit::{
    application::ApplicationHandler,
    event::{MouseScrollDelta, WindowEvent},
    event_loop::EventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};
use winit::window::WindowAttributes;
use pollster::block_on;

fn main() {
    println!("RustCraft v0.1.0 - Fase 4: salvataggio/caricamento mondo");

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
    inventory: Inventory,
    survival: Survival,
    depth_texture: Option<wgpu::Texture>,
    depth_view: Option<wgpu::TextureView>,
    mouse_captured: bool,
    last_mouse: Option<(f32, f32)>,
    last_time: std::time::Instant,
    keys_pressed: std::collections::HashSet<PhysicalKey>,
    world_time: f32,
    spawn: glam::Vec3,
    mobs: Vec<Mob>,
    drops: Vec<Drop>,
    rng: Rng,
    sounds: Option<Sounds>,
    save_timer: f32,
}

// Ciclo giorno/notte: durata un giorno completo in secondi
const DAY_LENGTH: f32 = 600.0;

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            world: World::new(),
            camera: Camera::new(),
            player: Player::new(),
            inventory: Inventory::new(),
            survival: Survival::new(),
            depth_texture: None,
            depth_view: None,
            mouse_captured: false,
            last_mouse: None,
            last_time: std::time::Instant::now(),
            keys_pressed: std::collections::HashSet::new(),
            world_time: 0.0,
            spawn: glam::Vec3::new(8.0, 5.0, 8.0),
            mobs: Vec::new(),
            drops: Vec::new(),
            rng: Rng::new(12345),
            sounds: None,
            save_timer: 0.0,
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

    // Ri-mesha tutto il mondo e re-uploada i buffer GPU.
    // TODO: cleanup selettivo dei buffer del chunk modificato (ora riemeshiamo tutto: lento ma funziona)
    fn remesh_all(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_meshes();
            for (pos, chunk) in self.world.chunks.iter() {
                let mesh = mesh_chunk(chunk, &self.world, pos.0, pos.1);
                renderer.upload_mesh(&mesh);
            }
        }
    }

    // Salvataggio su file bincode (path configurabile via save_game_to per i test)
    fn save_game(&self) {
        self.save_game_to(save::SAVE_PATH);
    }

    fn save_game_to(&self, path: &str) {
        let data = save::collect_save(
            &self.world,
            [
                self.player.position.x,
                self.player.position.y,
                self.player.position.z,
            ],
            self.camera.yaw,
            self.camera.pitch,
            [self.spawn.x, self.spawn.y, self.spawn.z],
            self.world_time,
            &self.survival,
            &self.inventory,
        );
        if let Err(e) = save::write_save(path, &data) {
            eprintln!("Salvataggio fallito: {e}");
        }
    }

    // Caricamento: true se il salvataggio esiste ed e' stato applicato
    fn load_game(&mut self) -> bool {
        self.load_game_from(save::SAVE_PATH)
    }

    fn load_game_from(&mut self, path: &str) -> bool {
        let Some(data) = save::read_save(path) else {
            return false;
        };
        data.apply_stats(&mut self.inventory, &mut self.survival);
        self.player.position = glam::Vec3::from(data.player_pos);
        self.player.velocity = glam::Vec3::ZERO;
        self.camera.yaw = data.cam_yaw;
        self.camera.pitch = data.cam_pitch;
        self.spawn = glam::Vec3::from(data.spawn);
        self.world_time = data.world_time;
        data.apply(&mut self.world); // ultimo consumo: chunk + torches
        true
    }

    // Mesh HUD: hotbar in basso al centro, quadranti in NDC (px -> NDC: x=2*px/w-1, y=1-2*py/h)
    fn build_hud_mesh(&self, w: u32, h: u32) -> Mesh {
        const SLOT: f32 = 48.0;
        const GAP: f32 = 8.0;
        const MARGIN: f32 = 24.0;
        const INSET: f32 = 6.0;

        let total_w = inventory::HOTBAR_SIZE as f32 * SLOT + (inventory::HOTBAR_SIZE as f32 - 1.0) * GAP;
        let x0 = (w as f32 - total_w) / 2.0;
        let y0 = h as f32 - MARGIN - SLOT;

        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut n = 0u32;

        // Aggiunge un quadrilatero in pixel screen space, convertito in NDC
        let mut push_quad = |x: f32, y: f32, qw: f32, qh: f32, color: [f32; 3]| {
            let corners = [
                [x, y],
                [x + qw, y],
                [x + qw, y + qh],
                [x, y + qh],
            ];
            for [cx, cy] in corners {
                vertices.push(Vertex {
                    position: [2.0 * cx / w as f32 - 1.0, 1.0 - 2.0 * cy / h as f32, 0.0],
                    color,
                });
            }
            indices.extend_from_slice(&[n, n + 1, n + 2, n, n + 2, n + 3]);
            n += 4;
        };

        for i in 0..inventory::HOTBAR_SIZE {
            let x = x0 + i as f32 * (SLOT + GAP);
            let selected = i == self.inventory.selected;
            // Sfondo slot: bianco se selezionato, grigio scuro altrimenti
            let bg = if selected { [1.0, 1.0, 1.0] } else { [0.15, 0.15, 0.15] };
            push_quad(x, y0, SLOT, SLOT, bg);
            // Colore dell'item dentro lo slot (solo se lo slot e' occupato)
            if let Some(stack) = &self.inventory.slots[i] {
                let color = item_color(stack.item);
                push_quad(x + INSET, y0 + INSET, SLOT - 2.0 * INSET, SLOT - 2.0 * INSET, color);
            }
        }

        // Vita (cuori rossi, 10 icone da 2 HP ciascuna) sopra la hotbar a sinistra
        const ICON: f32 = 16.0;
        const STEP: f32 = 20.0;
        let bar_y = y0 - ICON - 6.0;
        let hearts = ((self.survival.health / 2.0).ceil() as usize).min(10);
        for i in 0..10 {
            let filled = i < hearts;
            let color = if filled { [0.9, 0.15, 0.15] } else { [0.25, 0.25, 0.25] };
            push_quad(16.0 + i as f32 * STEP, bar_y, ICON, ICON, color);
        }

        // Fame (10 icone arancioni) sopra la hotbar a destra, allineata a destra
        let hunger_total = 10.0 * STEP;
        let hx0 = w as f32 - 16.0 - hunger_total;
        let hunger = ((self.survival.hunger / 2.0).ceil() as usize).min(10);
        for i in 0..10 {
            let filled = i < hunger;
            let color = if filled { [0.9, 0.6, 0.1] } else { [0.25, 0.25, 0.25] };
            push_quad(hx0 + i as f32 * STEP, bar_y, ICON, ICON, color);
        }

        Mesh { vertices, indices }
    }

    fn update(&mut self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_time).as_secs_f32();
        self.last_time = now;

        // Ciclo giorno/notte
        self.world_time += dt;

        // Autosave periodico (ogni 30 s)
        self.save_timer += dt;
        if self.save_timer >= 30.0 {
            self.save_timer = 0.0;
            self.save_game();
        }

        // Morto: congela il player, R per respawn
        if self.survival.dead {
            if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyR)) {
                self.survival.respawn();
                self.player.position = self.spawn;
                self.player.velocity = glam::Vec3::ZERO;
            }
            self.camera.position = self.player.position + glam::Vec3::Y * 1.6;
            return;
        }

        // Input tastiera (winit 0.30: PhysicalKey::Code(KeyCode::...))
        let mut moving = false;
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyW)) {
            moving = true;
            self.player.velocity.x += self.camera.direction().normalize().x * 5.0 * dt;
            self.player.velocity.z += self.camera.direction().normalize().z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyS)) {
            moving = true;
            self.player.velocity.x -= self.camera.direction().normalize().x * 5.0 * dt;
            self.player.velocity.z -= self.camera.direction().normalize().z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyA)) {
            moving = true;
            let left = self.camera.direction().cross(glam::Vec3::Y).normalize();
            self.player.velocity.x += left.x * 5.0 * dt;
            self.player.velocity.z += left.z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::KeyD)) {
            moving = true;
            let right = self.camera.direction().cross(glam::Vec3::Y).normalize();
            self.player.velocity.x -= right.x * 5.0 * dt;
            self.player.velocity.z -= right.z * 5.0 * dt;
        }
        if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::Space)) {
            self.player.jump();
        }

        // Sopravvivenza: fame, starvation, regen
        self.survival.update(dt, moving);

        // Suoni: passi mentre si cammina per terra
        if let Some(s) = &mut self.sounds {
            s.step(dt, moving, self.player.on_ground);
        }

        // Aggiorna player (fisica) + danno da caduta
        if let Some(impact_vy) = self.player.update(&self.world, dt) {
            if impact_vy < -12.0 {
                self.survival.damage(-impact_vy - 12.0);
            }
        }

        // Danno da vuoto (caduta sotto il mondo)
        if self.player.position.y < -10.0 {
            self.survival.damage(1000.0);
        }

        // Camera segue player
        self.camera.position = self.player.position + glam::Vec3::Y * 1.6;

        // Genera chunk attorno al player se necessario
        self.world.ensure_loaded(self.player.position.x, self.player.position.z, 2);

        // Mobs: despawn se lontano o nel vuoto, spawn vicino, update AI
        let pp = self.player.position;
        self.mobs.retain(|m| m.position.distance(pp) < 48.0 && m.position.y > -20.0);
        if self.mobs.len() < 8 && self.rng.next_f32() < 0.1 {
            let angle = self.rng.next_f32() * std::f32::consts::TAU;
            let dist = 6.0 + self.rng.next_f32() * 20.0;
            let x = pp.x + angle.cos() * dist;
            let z = pp.z + angle.sin() * dist;
            let cx = (x / CHUNK_SIZE as f32).floor() as i32;
            let cz = (z / CHUNK_SIZE as f32).floor() as i32;
            if self.world.get(cx, cz).is_some() {
                let surf = self.world.surface_height(x, z);
                let pos = glam::Vec3::new(x, surf as f32 + 1.0, z);
                self.mobs.push(Mob::new(MobKind::Pig, pos, &mut self.rng));
            }
        }
        for m in &mut self.mobs {
            m.update(&self.world, dt, &mut self.rng);
        }

        // Drop: update fisica, pickup ravvicinato, despawn per vetustita/distanza
        for d in &mut self.drops {
            d.update(&self.world, dt);
        }
        let pickup: Vec<usize> = self
            .drops
            .iter()
            .enumerate()
            .filter(|(_, d)| d.position.distance(pp) < PICKUP_RADIUS)
            .map(|(i, _)| i)
            .collect();
        for i in pickup.into_iter().rev() {
            let d = self.drops.remove(i);
            self.inventory.add(d.item, 1);
        }
        self.drops
            .retain(|d| d.age < DROP_LIFETIME && d.position.distance(pp) < 48.0);
    }

    // Mesh di tutte le entita 3D (mob + drop) come cubi con ombra per faccia
    fn build_entity_mesh(&self) -> Mesh {
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut n = 0u32;

        // Cubo da origin (piedi) + size + colore, 6 facce CCW dall'esterno
        let mut push_cube = |origin: [f32; 3], size: [f32; 3], color: [f32; 3]| {
            // 8 vertici: 0=(0,0,0) 1=(1,0,0) 2=(0,1,0) 3=(1,1,0) 4=(0,0,1) 5=(1,0,1) 6=(0,1,1) 7=(1,1,1)
            let v = [
                origin,
                [origin[0] + size[0], origin[1], origin[2]],
                [origin[0], origin[1] + size[1], origin[2]],
                [origin[0] + size[0], origin[1] + size[1], origin[2]],
                [origin[0], origin[1], origin[2] + size[2]],
                [origin[0] + size[0], origin[1], origin[2] + size[2]],
                [origin[0], origin[1] + size[1], origin[2] + size[2]],
                [origin[0] + size[0], origin[1] + size[1], origin[2] + size[2]],
            ];
            // Facce: +X, -X, +Y, -Y, +Z, -Z con ombra per orientamento
            let faces: [([usize; 4], f32); 6] = [
                ([1, 3, 7, 5], 0.80),
                ([0, 4, 6, 2], 0.80),
                ([2, 6, 7, 3], 1.00),
                ([0, 1, 5, 4], 0.55),
                ([4, 5, 7, 6], 0.70),
                ([0, 2, 3, 1], 0.70),
            ];
            for (face, shade) in faces {
                for &vi in &face {
                    vertices.push(Vertex {
                        position: v[vi],
                        color: [color[0] * shade, color[1] * shade, color[2] * shade],
                    });
                }
                indices.extend_from_slice(&[n, n + 1, n + 2, n, n + 2, n + 3]);
                n += 4;
            }
        };

        for mob in &self.mobs {
            let s = mob.kind.size();
            push_cube(
                [mob.position.x, mob.position.y, mob.position.z],
                [s.x, s.y, s.z],
                mob.kind.color(),
            );
        }
        for d in &self.drops {
            push_cube(
                [d.position.x, d.position.y, d.position.z],
                [DROP_SIZE, DROP_SIZE, DROP_SIZE],
                item_color(d.item),
            );
        }

        Mesh { vertices, indices }
    }
}

// Colore HUD/mesh di un item: blocco -> colore del blocco, cibo -> rosa
fn item_color(item: Item) -> [f32; 3] {
    match item.block() {
        Some(b) => block_color(b),
        None => [0.95, 0.6, 0.6], // porkchop
    }
}

// Item che dropa la miniera di un blocco (l'erba dropa dirt, come Minecraft)
fn drop_item(block: BlockType) -> Option<Item> {
    match block {
        BlockType::Stone => Some(Item::Stone),
        BlockType::Grass => Some(Item::Dirt),
        BlockType::Dirt => Some(Item::Dirt),
        BlockType::Wood => Some(Item::Wood),
        BlockType::Torch => Some(Item::Torch),
        BlockType::Air => None,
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

            // Nascondi il cursore (mouse look con delta di posizione)
            let _ = window.set_cursor_visible(false);
            self.mouse_captured = true;

            self.window = Some(window);
            self.recreate_depth();

            // Audio (muto se non c'e' device)
            self.sounds = Sounds::new();

            // Carica il salvataggio se esiste, altrimenti genera mondo nuovo
            if !self.load_game() {
                self.world.ensure_loaded(0.0, 0.0, 2);
                let surf = self.world.surface_height(8.0, 8.0);
                self.spawn = glam::Vec3::new(8.0, surf as f32 + 1.0, 8.0);
                self.player.position = self.spawn;
            }

            // Mesha e uploada chunks
            if let Some(renderer) = &mut self.renderer {
                for (pos, chunk) in self.world.chunks.iter() {
                    let mesh = mesh_chunk(chunk, &self.world, pos.0, pos.1);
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
                self.save_game();
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                self.update();

                // HUD rebuild ogni frame (vita/fame cambiano continuamente); mesh piccola.
                // Costruisci il mesh prima (borrow immutabile), poi uploada (borrow mutabile)
                let hud = self.window.as_ref().map(|window| {
                    let size = window.inner_size();
                    self.build_hud_mesh(size.width, size.height)
                });
                if let (Some(renderer), Some(hud)) = (&mut self.renderer, hud) {
                    renderer.upload_hud(&hud);
                }

                // Entita (mob + drop): mesh cubi ogni frame (buffer sostituiti)
                let entity_mesh = self.build_entity_mesh();
                if let Some(renderer) = &mut self.renderer {
                    renderer.upload_mob_mesh(&entity_mesh);
                }

                if let (Some(renderer), Some(depth_view), Some(window)) = (&mut self.renderer, &self.depth_view, &self.window) {
                    // Ciclo giorno/notte: t=0 mezzogiorno, t=0.5 mezzanotte
                    let t = (self.world_time / DAY_LENGTH) % 1.0;
                    let b = 0.5 * (1.0 + (t * std::f32::consts::TAU).cos()); // 0..1
                    // Cielo: interpolazione notte -> giorno
                    let sky = [
                        0.02 + (0.5 - 0.02) * b,
                        0.03 + (0.8 - 0.03) * b,
                        0.10 + (1.0 - 0.10) * b,
                    ];
                    // Luce sul mondo: di notte non va completamente nero
                    let sunlight = 0.25 + 0.75 * b;

                    let size = window.inner_size();
                    let vp = self.camera.vp_matrix(size.width, size.height);
                    renderer.update_camera(vp, sunlight);

                    renderer.render(self.depth_texture.as_ref().unwrap(), depth_view, sky);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                    self.recreate_depth();
                }
                // La posizione del cursore salta al resize: resetta il riferimento
                self.last_mouse = None;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == winit::event::ElementState::Pressed {
                    self.keys_pressed.insert(event.physical_key);
                    // Digit1..Digit9: seleziona slot hotbar
                    let slot = match event.physical_key {
                        PhysicalKey::Code(KeyCode::Digit1) => Some(0),
                        PhysicalKey::Code(KeyCode::Digit2) => Some(1),
                        PhysicalKey::Code(KeyCode::Digit3) => Some(2),
                        PhysicalKey::Code(KeyCode::Digit4) => Some(3),
                        PhysicalKey::Code(KeyCode::Digit5) => Some(4),
                        PhysicalKey::Code(KeyCode::Digit6) => Some(5),
                        PhysicalKey::Code(KeyCode::Digit7) => Some(6),
                        PhysicalKey::Code(KeyCode::Digit8) => Some(7),
                        PhysicalKey::Code(KeyCode::Digit9) => Some(8),
                        _ => None,
                    };
                    if let Some(idx) = slot {
                        self.inventory.select(idx);
                    }
                } else {
                    self.keys_pressed.remove(&event.physical_key);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Rotellina: scorri gli slot dell'hotbar
                if let MouseScrollDelta::LineDelta(_, y) = delta {
                    if y > 0.0 {
                        self.inventory.prev();
                    } else if y < 0.0 {
                        self.inventory.next();
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == winit::event::ElementState::Pressed {
                    // Raycast dalla camera: blocco + mob (vince il piu vicino)
                    let origin = self.camera.position;
                    let dir = self.camera.direction();
                    let block_hit = raycast_voxel(&self.world, origin, dir, 6.0);

                    let mut mob_hit: Option<(usize, f32)> = None;
                    for (i, m) in self.mobs.iter().enumerate() {
                        if let Some(t) = mob::ray_hits_mob(origin, dir, m, 6.0) {
                            if mob_hit.map_or(true, |(_, d)| t < d) {
                                mob_hit = Some((i, t));
                            }
                        }
                    }
                    // Il mob hit conta solo se e' piu vicino del blocco (o non c'e blocco)
                    let hit_mob = match mob_hit {
                        Some((i, t)) if block_hit.as_ref().map_or(true, |h| t <= h.dist) => Some(i),
                        _ => None,
                    };

                    match button {
                        // Sinistro: colpisci mob (danno) oppure distrugui blocco (+ drop in inventario)
                        winit::event::MouseButton::Left => {
                            if let Some(i) = hit_mob {
                                let dead = self.mobs[i].damage(2);
                                if dead {
                                    if let Some(s) = &mut self.sounds {
                                        s.pig_death();
                                    }
                                    let pos = self.mobs[i].position + glam::Vec3::Y * 0.5;
                                    self.mobs.remove(i);
                                    // 1-2 porkchop a terra
                                    let mut count = 1;
                                    if self.rng.next_f32() < 0.4 {
                                        count += 1;
                                    }
                                    for _ in 0..count {
                                        self.drops.push(Drop::new(Item::Porkchop, pos));
                                    }
                                } else if let Some(s) = &mut self.sounds {
                                    s.pig_hurt();
                                }
                            } else if let Some(hit) = block_hit {
                                let gx = hit.chunk_pos.0 * CHUNK_SIZE as i32 + hit.local.0 as i32;
                                let gy = hit.local.1 as i32;
                                let gz = hit.chunk_pos.1 * CHUNK_SIZE as i32 + hit.local.2 as i32;
                                let mut was_torch = false;
                                if let Some(chunk) = self.world.get_mut(hit.chunk_pos.0, hit.chunk_pos.1) {
                                    let block = chunk.get(hit.local.0, hit.local.1, hit.local.2);
                                    chunk.set(hit.local.0, hit.local.1, hit.local.2, BlockType::Air);
                                    was_torch = block == BlockType::Torch;
                                    if let Some(item) = drop_item(block) {
                                        self.inventory.add(item, 1);
                                    }
                                }
                                // Luce: remove_torch gestisce lista + clear + reseed;
                                // gli altri blocchi possono ostruire luce passata -> refresh
                                if was_torch {
                                    self.world.remove_torch(gx, gy, gz);
                                } else {
                                    self.world.refresh_light(gx, gy, gz);
                                }
                                if let Some(s) = &mut self.sounds {
                                    s.break_block();
                                }
                                self.remesh_all();
                            }
                        }
                        // Destro: mangia il cibo selezionato oppure posiziona il blocco
                        winit::event::MouseButton::Right => {
                            // Copia l'item: evita borrow di self.inventory mentre si consuma
                            let selected_item = self.inventory.selected_stack().map(|s| s.item);
                            if let Some(item) = selected_item {
                                if item.is_food() {
                                    // Mangia: recupera fame (solo se non e' gia piena)
                                    if self.survival.hunger < MAX_HUNGER {
                                        self.survival.hunger = (self.survival.hunger + 4.0).min(MAX_HUNGER);
                                        self.inventory.consume_selected(1);
                                        if let Some(s) = &mut self.sounds {
                                            s.eat();
                                        }
                                    }
                                } else if let (Some(hit), Some(block)) = (&block_hit, item.block()) {
                                    let n = hit.normal;
                                    let px = hit.world_pos.0 + n.x as i32;
                                    let py = hit.world_pos.1 + n.y as i32;
                                    let pz = hit.world_pos.2 + n.z as i32;
                                    let cx = px.div_euclid(CHUNK_SIZE as i32);
                                    let cz = pz.div_euclid(CHUNK_SIZE as i32);
                                    if py >= 0 && py < CHUNK_SIZE as i32 {
                                        if let Some(chunk) = self.world.get_mut(cx, cz) {
                                            let lx = px.rem_euclid(CHUNK_SIZE as i32) as usize;
                                            let lz = pz.rem_euclid(CHUNK_SIZE as i32) as usize;
                                            chunk.set(lx, py as usize, lz, block);
                                        }
                                        // Luce: la torcia si illumina da sola; gli altri
                                        // blocchi possono ostruire luce passata -> refresh
                                        if block == BlockType::Torch {
                                            self.world.place_torch(px, py, pz);
                                        } else {
                                            self.world.refresh_light(px, py, pz);
                                        }
                                        self.inventory.consume_selected(1);
                                        if let Some(s) = &mut self.sounds {
                                            s.place_block();
                                        }
                                        self.remesh_all();
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorMoved { device_id: _, position } => {
                if self.mouse_captured {
                    // Mouse look: delta rispetto alla posizione precedente
                    match self.last_mouse {
                        None => {
                            self.last_mouse = Some((position.x as f32, position.y as f32));
                        }
                        Some((last_x, last_y)) => {
                            let dx = position.x as f32 - last_x;
                            let dy = position.y as f32 - last_y;
                            self.camera.yaw_delta(dx * 0.15);
                            self.camera.pitch_delta(-dy * 0.15);
                            self.last_mouse = Some((position.x as f32, position.y as f32));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_save_load_roundtrip() {
        let path = std::env::temp_dir()
            .join("rustcraft_app_roundtrip.rustcraft")
            .to_str()
            .unwrap()
            .to_string();
        std::fs::remove_file(&path).ok();

        let mut app = App::new();
        app.world.ensure_loaded(0.0, 0.0, 1);
        app.player.position = glam::Vec3::new(8.0, 6.0, 8.0);
        app.camera.yaw = 90.0;
        app.world_time = 42.0;
        app.save_game_to(&path);

        let mut app2 = App::new();
        assert!(app2.load_game_from(&path));
        assert_eq!(app2.world.chunks.len(), app.world.chunks.len());
        assert_eq!(app2.world_time, 42.0);
        assert_eq!(app2.player.position, app.player.position);
        assert_eq!(app2.camera.yaw, 90.0);
        std::fs::remove_file(&path).ok();
    }
}

