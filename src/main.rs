// RustCraft - Minecraft-like in Rust
// Fase 5E: content (furnace base: fusione sabbia->vetro, legno->carbone, carne cotta)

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
mod ui;
mod crafting;
mod furnace;

use chunk::{BlockType, CHUNK_SIZE};
use mesher::{block_color, mesh_chunk, Mesh, Vertex};
use inventory::{Inventory, Item, ItemStack, MAX_STACK};
use crafting::match_recipe;
use furnace::SMELT_TIME;
use survival::{Survival, MAX_HUNGER};
use world::{ChunkPos, World};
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
    println!("RustCraft v0.1.0 - Fase 5E: content (furnace base)");

    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new();

    event_loop.run_app(&mut app).unwrap();
}

// Scena corrente: si parte dal menu principale
#[derive(PartialEq, Clone, Copy, Debug)]
enum Scene {
    MainMenu,
    Playing,
    Paused,
}

// Modalita di gioco: sopravvivenza (fame/danni) o creativa (volo, nessun danno)
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Survival,
    Creative,
}

// Stato della UI di crafting: griglia (2x2 con E, 3x3 col banco da lavoro)
// + stack "in mano" che segue il cursore. La griglia e' row-major: si usano
// solo le prime size*size celle.
struct CraftingUi {
    open: bool,
    size: usize, // 2 o 3
    grid: [Option<ItemStack>; 9],
    held: Option<ItemStack>,
}

impl CraftingUi {
    fn new() -> Self {
        Self {
            open: false,
            size: 2,
            grid: [None; 9],
            held: None,
        }
    }

    fn open_with(&mut self, size: usize) {
        self.open = true;
        self.size = size;
        self.grid = [None; 9];
        self.held = None;
    }
}

// Layout del pannello di crafting in pixel (condiviso da disegno e click)
struct CraftLayout {
    panel: [f32; 4],
    grid_slots: Vec<([f32; 4], usize)>, // rect + indice cella (row-major)
    output: [f32; 4],
}

const CRAFT_SLOT: f32 = 44.0;
const CRAFT_GAP: f32 = 6.0;
const CRAFT_PAD: f32 = 14.0;
const CRAFT_ARROW: f32 = 36.0;
const CRAFT_TITLE_H: f32 = 24.0;

fn crafting_layout(w: f32, h: f32, size: usize) -> CraftLayout {
    let grid_w = size as f32 * CRAFT_SLOT + (size as f32 - 1.0) * CRAFT_GAP;
    let pw = CRAFT_PAD + grid_w + CRAFT_ARROW + CRAFT_SLOT + CRAFT_PAD;
    let ph = CRAFT_PAD + CRAFT_TITLE_H + grid_w + CRAFT_PAD;
    let px = (w - pw) / 2.0;
    let py = (h - ph) / 2.0 - 20.0; // leggermente sopra il centro (hotbar in basso)
    let gx = px + CRAFT_PAD;
    let gy = py + CRAFT_PAD + CRAFT_TITLE_H;
    let mut grid_slots = Vec::new();
    for y in 0..size {
        for x in 0..size {
            grid_slots.push((
                [
                    gx + x as f32 * (CRAFT_SLOT + CRAFT_GAP),
                    gy + y as f32 * (CRAFT_SLOT + CRAFT_GAP),
                    CRAFT_SLOT,
                    CRAFT_SLOT,
                ],
                y * size + x,
            ));
        }
    }
    let output = [
        px + CRAFT_PAD + grid_w + CRAFT_ARROW,
        gy + (grid_w - CRAFT_SLOT) / 2.0,
        CRAFT_SLOT,
        CRAFT_SLOT,
    ];
    CraftLayout {
        panel: [px, py, pw, ph],
        grid_slots,
        output,
    }
}

// Layout del pannello furnace in pixel (condiviso da disegno e click):
// input in alto, fuel in basso (fiamma nel mezzo), output a destra con
// la freccia di progresso.
struct FurnaceLayout {
    panel: [f32; 4],
    input: [f32; 4],
    fuel: [f32; 4],
    output: [f32; 4],
}

const FURN_SLOT: f32 = 44.0;
const FURN_FLAME_H: f32 = 16.0;
const FURN_ARROW: f32 = 36.0;

fn furnace_layout(w: f32, h: f32) -> FurnaceLayout {
    const PAD: f32 = CRAFT_PAD;
    const TITLE_H: f32 = CRAFT_TITLE_H;
    let col_h = FURN_SLOT + FURN_FLAME_H + FURN_SLOT;
    let pw = PAD + FURN_SLOT + FURN_ARROW + FURN_SLOT + PAD;
    let ph = PAD + TITLE_H + col_h + PAD + 18.0; // +18: riga del suggerimento
    let px = (w - pw) / 2.0;
    let py = (h - ph) / 2.0 - 20.0;
    let ix = px + PAD;
    let iy = py + PAD + TITLE_H;
    FurnaceLayout {
        panel: [px, py, pw, ph],
        input: [ix, iy, FURN_SLOT, FURN_SLOT],
        fuel: [ix, iy + FURN_SLOT + FURN_FLAME_H, FURN_SLOT, FURN_SLOT],
        output: [
            px + PAD + FURN_SLOT + FURN_ARROW,
            iy + (col_h - FURN_SLOT) / 2.0,
            FURN_SLOT,
            FURN_SLOT,
        ],
    }
}

// Rettangoli degli slot dell'hotbar in pixel (condivisi da HUD e click crafting)
fn hotbar_slot_rects(w: f32, h: f32) -> Vec<[f32; 4]> {
    const SLOT: f32 = 48.0;
    const GAP: f32 = 8.0;
    const MARGIN: f32 = 24.0;
    let total_w =
        inventory::HOTBAR_SIZE as f32 * SLOT + (inventory::HOTBAR_SIZE as f32 - 1.0) * GAP;
    let x0 = (w - total_w) / 2.0;
    let y0 = h - MARGIN - SLOT;
    (0..inventory::HOTBAR_SIZE)
        .map(|i| [x0 + i as f32 * (SLOT + GAP), y0, SLOT, SLOT])
        .collect()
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
    scene: Scene,
    mode: Mode,
    crafting: CraftingUi,
    // Furnace aperta: posizione mondo del blocco + stack "in mano" della UI
    furnace_open: Option<(i32, i32, i32)>,
    furnace_held: Option<ItemStack>,
    // Ultima posizione del puntatore in pixel screen (per i bottoni del menu)
    mouse_px: (f32, f32),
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
            scene: Scene::MainMenu,
            mode: Mode::Survival,
            crafting: CraftingUi::new(),
            furnace_open: None,
            furnace_held: None,
            mouse_px: (0.0, 0.0),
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

    // Ri-mesha solo i chunk dirty e sostituisce i loro buffer GPU (keyed da
    // (cx, cz)): una modifica al mondo marca dirty al piu' una regione 3x3
    // (chunk modificato + vicini + raggio luce), non piu' tutto il mondo.
    fn remesh_dirty(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let dirty: Vec<ChunkPos> = self
            .world
            .chunks
            .iter()
            .filter(|(_, c)| c.dirty)
            .map(|(p, _)| *p)
            .collect();
        for pos in dirty {
            let mesh = {
                let chunk = self.world.get(pos.0, pos.1).unwrap();
                mesh_chunk(chunk, &self.world, pos.0, pos.1)
            };
            renderer.upload_mesh(&mesh, (pos.0, pos.1));
            if let Some(chunk) = self.world.get_mut(pos.0, pos.1) {
                chunk.dirty = false;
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

    // Mostra/nasconde il puntatore: nel menu serve, in gioco no (mouse look a delta)
    fn set_cursor(&mut self, visible: bool) {
        if let Some(window) = &self.window {
            let _ = window.set_cursor_visible(visible);
        }
        self.mouse_captured = !visible;
        self.last_mouse = None;
    }

    // Nuova partita: resetta mondo/player/inventario e entra in gioco
    fn start_new_game(&mut self, mode: Mode) {
        self.world = World::new();
        self.world.ensure_loaded(0.0, 0.0, 2);
        let surf = self.world.surface_height(8.0, 8.0);
        self.spawn = glam::Vec3::new(8.0, surf as f32 + 1.0, 8.0);
        self.player = Player::new();
        self.player.position = self.spawn;
        self.camera = Camera::new();
        self.inventory = Inventory::new();
        self.survival = Survival::new();
        self.mode = mode;
        self.world_time = 0.0;
        self.save_timer = 0.0;
        self.mobs.clear();
        self.drops.clear();
        self.crafting = CraftingUi::new();
        self.furnace_open = None;
        self.furnace_held = None;
        self.scene = Scene::Playing;
        self.set_cursor(false);
        self.remesh_dirty();
    }

    // Continua dal salvataggio: la modalita non e' salvata, si riparte in sopravvivenza
    fn continue_game(&mut self) -> bool {
        if !self.load_game() {
            return false;
        }
        self.mode = Mode::Survival;
        self.player.fly = false;
        self.crafting = CraftingUi::new();
        self.furnace_open = None;
        self.furnace_held = None;
        self.remesh_dirty();
        self.scene = Scene::Playing;
        self.set_cursor(false);
        true
    }

    fn pause(&mut self) {
        self.scene = Scene::Paused;
        self.set_cursor(true);
    }

    fn resume(&mut self) {
        self.scene = Scene::Playing;
        self.set_cursor(false);
    }

    // Torna al menu principale: salva il mesh vuoto (il mondo non si disegna nel menu)
    fn goto_menu(&mut self) {
        self.scene = Scene::MainMenu;
        self.set_cursor(true);
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_meshes();
            renderer.upload_mob_mesh(&Mesh {
                vertices: Vec::new(),
                indices: Vec::new(),
            });
        }
    }

    // Apre la griglia di crafting (size 2 = player con E, 3 = banco da lavoro)
    fn open_crafting(&mut self, size: usize) {
        self.crafting.open_with(size);
        self.set_cursor(true);
    }

    // Chiude la griglia: gli item in grid e in mano tornano nell'inventario
    fn close_crafting(&mut self) {
        let size = self.crafting.size;
        // Copia gli item prima di restituendoli (evita borrow simultaneo)
        let items: Vec<(Item, u32)> = self
            .crafting
            .grid
            .iter()
            .take(size * size)
            .filter_map(|s| s.as_ref())
            .map(|s| (s.item, s.count))
            .chain(self.crafting.held.as_ref().map(|h| (h.item, h.count)))
            .collect();
        self.crafting.grid = [None; 9];
        self.crafting.held = None;
        self.crafting.open = false;
        for (item, count) in items {
            self.give_item(item, count);
        }
        self.set_cursor(false);
    }

    // Aggiunge all'inventario; se e' pieno, dropa l'item ai piedi del player
    fn give_item(&mut self, item: Item, count: u32) {
        if !self.inventory.add(item, count) {
            self.drops.push(Drop::new(item, self.player.position + glam::Vec3::Y));
        }
    }

    // Merge/scambio tra lo stack in mano e uno slot (griglia o hotbar).
    // Left: prendi/metti tutto o scambia; right: 1 item alla volta.
    fn slot_merge(held: &mut Option<ItemStack>, target: &mut Option<ItemStack>, right: bool) {
        // Mano vuota + slot occupato: prendi tutto lo stack
        if held.is_none() {
            if let Some(t) = target.take() {
                *held = Some(t);
            }
            return;
        }
        let same = target
            .as_ref()
            .map_or(false, |t| t.item == held.as_ref().unwrap().item);
        if same {
            // Stesso item: mescola fino al cap (left: quanto sta, right: 1)
            let cap = (MAX_STACK - target.as_ref().unwrap().count).min(if right {
                1
            } else {
                u32::MAX
            });
            let take = cap.min(held.as_ref().unwrap().count);
            target.as_mut().unwrap().count += take;
            held.as_mut().unwrap().count -= take;
            if held.as_mut().unwrap().count == 0 {
                *held = None;
            }
        } else if target.is_some() {
            // Item diversi: scambio
            std::mem::swap(held, target);
        } else if right {
            // Slot vuoto + right: posa 1 item
            let item = held.as_ref().unwrap().item;
            target.replace(ItemStack { item, count: 1 });
            held.as_mut().unwrap().count -= 1;
            if held.as_mut().unwrap().count == 0 {
                *held = None;
            }
        } else {
            // Slot vuoto + left: posa tutto lo stack
            *target = held.take();
        }
    }

    // Click sinistro/destro sulla UI di crafting: slot output, griglia, hotbar
    fn crafting_click(&mut self, right: bool) {
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        let wf = size.width as f32;
        let hf = size.height as f32;
        let (mx, my) = self.mouse_px;
        let layout = crafting_layout(wf, hf, self.crafting.size);

        // Slot di output: prendi il risultato (consuma gli ingredienti)
        if ui::point_in(mx, my, layout.output) {
            self.take_craft_output();
            return;
        }
        // Slot della griglia
        for (r, idx) in &layout.grid_slots {
            if ui::point_in(mx, my, *r) {
                Self::slot_merge(&mut self.crafting.held, &mut self.crafting.grid[*idx], right);
                return;
            }
        }
        // Slot dell'hotbar
        for (i, r) in hotbar_slot_rects(wf, hf).into_iter().enumerate() {
            if ui::point_in(mx, my, r) {
                Self::slot_merge(&mut self.crafting.held, &mut self.inventory.slots[i], right);
                return;
            }
        }
    }

    // Prende il risultato della recipe: lo aggiunge all'inventario e consuma
    // 1 unita da ogni cella della griglia (se l'inventario e' pieno, niente)
    fn take_craft_output(&mut self) {
        let size = self.crafting.size;
        let cells: Vec<Option<Item>> = self
            .crafting
            .grid
            .iter()
            .take(size * size)
            .map(|s| s.as_ref().map(|st| st.item))
            .collect();
        if let Some((item, count)) = match_recipe(&cells, size) {
            if self.inventory.add(item, count) {
                for cell in self.crafting.grid.iter_mut().take(size * size) {
                    if let Some(s) = cell {
                        s.count -= 1;
                        if s.count == 0 {
                            *cell = None;
                        }
                    }
                }
            }
        }
    }

    // Apre la UI della furnace (right-click sul blocco): lo stato vive nel
    // World, la UI e' solo una finestra su quello stato
    fn open_furnace(&mut self, pos: (i32, i32, i32)) {
        self.world
            .furnaces
            .entry(pos)
            .or_insert_with(furnace::FurnaceState::new);
        self.furnace_open = Some(pos);
        self.furnace_held = None;
        self.set_cursor(true);
    }

    // Chiude la furnace: lo stack in mano torna nell'inventario (il contenuto
    // della furnace resta nel blocco)
    fn close_furnace(&mut self) {
        if let Some(hs) = self.furnace_held.take() {
            self.give_item(hs.item, hs.count);
        }
        self.furnace_open = None;
        self.set_cursor(false);
    }

    // Click sulla UI furnace: output (prendi 1 nell'inventario), slot
    // input/fuel e hotbar con slot_merge
    fn furnace_click(&mut self, right: bool) {
        let Some(pos) = self.furnace_open else {
            return;
        };
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        let (mx, my) = self.mouse_px;
        let layout = furnace_layout(size.width as f32, size.height as f32);

        // Slot di output: prende 1 item nell'inventario (pieno: niente)
        if ui::point_in(mx, my, layout.output) {
            if let Some(st) = self.world.furnaces.get_mut(&pos) {
                if let Some(out) = st.output {
                    if self.inventory.add(out.item, 1) {
                        st.output = if out.count > 1 {
                            Some(ItemStack {
                                item: out.item,
                                count: out.count - 1,
                            })
                        } else {
                            None
                        };
                    }
                }
            }
            return;
        }
        // Slot input/fuel
        for r in [layout.input, layout.fuel] {
            if ui::point_in(mx, my, r) {
                if let Some(st) = self.world.furnaces.get_mut(&pos) {
                    let slot = if r == layout.input {
                        &mut st.input
                    } else {
                        &mut st.fuel
                    };
                    Self::slot_merge(&mut self.furnace_held, slot, right);
                }
                return;
            }
        }
        // Slot dell'hotbar
        for (i, r) in hotbar_slot_rects(size.width as f32, size.height as f32)
            .into_iter()
            .enumerate()
        {
            if ui::point_in(mx, my, r) {
                Self::slot_merge(&mut self.furnace_held, &mut self.inventory.slots[i], right);
                return;
            }
        }
    }

    // Pannello della pausa in pixel: [x, y, w, h]
    fn pause_panel(&self, w: f32, h: f32) -> [f32; 4] {
        let pw = 340.0;
        let ph = 70.0 + 3.0 * 44.0 + 2.0 * 12.0 + 20.0;
        [(w - pw) / 2.0, (h - ph) / 2.0, pw, ph]
    }

    // Bottoni del menu corrente: (label, [x, y, w, h]) in pixel
    fn menu_button_rects(&self, w: f32, h: f32) -> Vec<(&'static str, [f32; 4])> {
        const BW: f32 = 280.0;
        const BH: f32 = 44.0;
        const GAP: f32 = 12.0;
        let mut labels: Vec<&'static str> = Vec::new();
        let (x, y0) = match self.scene {
            Scene::MainMenu => {
                labels.push("Sopravvivenza");
                labels.push("Creativa");
                if std::path::Path::new(save::SAVE_PATH).exists() {
                    labels.push("Continua");
                }
                labels.push("Esci");
                ((w - BW) / 2.0, h * 0.35)
            }
            Scene::Paused => {
                labels.push("Riprendi");
                labels.push("Torna al menu");
                labels.push("Esci");
                let p = self.pause_panel(w, h);
                (p[0] + (p[2] - BW) / 2.0, p[1] + 70.0)
            }
            Scene::Playing => return Vec::new(),
        };
        labels
            .into_iter()
            .enumerate()
            .map(|(i, l)| (l, [x, y0 + i as f32 * (BH + GAP), BW, BH]))
            .collect()
    }

    // Mesh del menu/pausa: sfondo, titolo, pannello e bottoni (font pixel 5x7)
    fn build_menu_mesh(&self, w: u32, h: u32) -> Mesh {
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();

        match self.scene {
            Scene::MainMenu => {
                // Sfondo scuro a schermo intero
                ui::push_quad(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    0.0,
                    0.0,
                    w as f32,
                    h as f32,
                    [0.05, 0.07, 0.11],
                );
                let title = "RUSTCRAFT";
                let scale = 6.0;
                let tw = ui::text_width(title, scale);
                ui::push_text(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    title,
                    (w as f32 - tw) / 2.0,
                    h as f32 * 0.16,
                    scale,
                    [0.35, 0.85, 0.35],
                );
            }
            Scene::Paused => {
                // Pannello centrale scuro (il mondo resta visibile intorno)
                let p = self.pause_panel(w as f32, h as f32);
                ui::push_quad(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    p[0],
                    p[1],
                    p[2],
                    p[3],
                    [0.08, 0.09, 0.12],
                );
                let title = "PAUSA";
                let scale = 4.0;
                let tw = ui::text_width(title, scale);
                ui::push_text(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    title,
                    p[0] + (p[2] - tw) / 2.0,
                    p[1] + 20.0,
                    scale,
                    [0.9, 0.9, 0.9],
                );
            }
            Scene::Playing => {}
        }

        // Bottoni con evidenziazione hover
        for (label, r) in self.menu_button_rects(w as f32, h as f32) {
            let hover = ui::point_in(self.mouse_px.0, self.mouse_px.1, r);
            let bg = if hover { [0.25, 0.3, 0.4] } else { [0.12, 0.13, 0.16] };
            ui::push_quad(&mut vertices, &mut indices, w, h, r[0], r[1], r[2], r[3], bg);
            let scale = 2.0;
            let tw = ui::text_width(label, scale);
            let ty = r[1] + (r[3] - 7.0 * scale) / 2.0;
            let fg = if hover { [1.0, 1.0, 1.0] } else { [0.85, 0.85, 0.85] };
            ui::push_text(
                &mut vertices,
                &mut indices,
                w,
                h,
                label,
                r[0] + (r[2] - tw) / 2.0,
                ty,
                scale,
                fg,
            );
        }

        Mesh { vertices, indices }
    }

    // Mesh HUD: hotbar in basso al centro, quadranti in NDC (px -> NDC: x=2*px/w-1, y=1-2*py/h)
    fn build_hud_mesh(&self, w: u32, h: u32) -> Mesh {
        const INSET: f32 = 6.0;
        let wf = w as f32;
        let hf = h as f32;

        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();

        // Hotbar: sfondo slot (bianco se selezionato) + colore dell'item
        for (i, r) in hotbar_slot_rects(wf, hf).into_iter().enumerate() {
            let selected = i == self.inventory.selected;
            let bg = if selected { [1.0, 1.0, 1.0] } else { [0.15, 0.15, 0.15] };
            ui::push_quad(&mut vertices, &mut indices, w, h, r[0], r[1], r[2], r[3], bg);
            if let Some(stack) = &self.inventory.slots[i] {
                let color = item_color(stack.item);
                ui::push_quad(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    r[0] + INSET,
                    r[1] + INSET,
                    r[2] - 2.0 * INSET,
                    r[3] - 2.0 * INSET,
                    color,
                );
            }
        }

        // Vita e fame (icone) sopra la hotbar: solo in sopravvivenza
        if self.mode == Mode::Survival {
            const ICON: f32 = 16.0;
            const STEP: f32 = 20.0;
            let bar_y = hf - 24.0 - 48.0 - ICON - 6.0;
            let hearts = ((self.survival.health / 2.0).ceil() as usize).min(10);
            for i in 0..10 {
                let filled = i < hearts;
                let color = if filled { [0.9, 0.15, 0.15] } else { [0.25, 0.25, 0.25] };
                ui::push_quad(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    16.0 + i as f32 * STEP,
                    bar_y,
                    ICON,
                    ICON,
                    color,
                );
            }

            // Fame (10 icone arancioni) sopra la hotbar a destra, allineata a destra
            let hunger_total = 10.0 * STEP;
            let hx0 = wf - 16.0 - hunger_total;
            let hunger = ((self.survival.hunger / 2.0).ceil() as usize).min(10);
            for i in 0..10 {
                let filled = i < hunger;
                let color = if filled { [0.9, 0.6, 0.1] } else { [0.25, 0.25, 0.25] };
                ui::push_quad(
                    &mut vertices,
                    &mut indices,
                    w,
                    h,
                    hx0 + i as f32 * STEP,
                    bar_y,
                    ICON,
                    ICON,
                    color,
                );
            }
        }

        // Pannello di crafting aperto (E o banco da lavoro)
        if self.crafting.open {
            self.push_crafting_mesh(&mut vertices, &mut indices, w, h);
        }

        // Pannello furnace aperto (right-click sul blocco furnace)
        if self.furnace_open.is_some() {
            self.push_furnace_mesh(&mut vertices, &mut indices, w, h);
        }

        Mesh { vertices, indices }
    }

    // Disegno del pannello crafting: sfondo, titolo, griglia, freccia, output,
    // stack in mano al cursore, conteggi degli stack
    fn push_crafting_mesh(&self, vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>, w: u32, h: u32) {
        let size = self.crafting.size;
        let layout = crafting_layout(w as f32, h as f32, size);

        // Pannello di sfondo + titolo
        ui::push_quad(
            vertices, indices, w, h,
            layout.panel[0], layout.panel[1], layout.panel[2], layout.panel[3],
            [0.10, 0.10, 0.10],
        );
        ui::push_text(
            vertices, indices, w, h,
            "CRAFTING",
            layout.panel[0] + CRAFT_PAD,
            layout.panel[1] + 7.0,
            2.0,
            [0.9, 0.9, 0.9],
        );

        // Slot della griglia + item dentro
        for (r, idx) in &layout.grid_slots {
            ui::push_quad(vertices, indices, w, h, r[0], r[1], r[2], r[3], [0.30, 0.30, 0.30]);
            if let Some(s) = &self.crafting.grid[*idx] {
                ui::push_quad(
                    vertices, indices, w, h,
                    r[0] + 5.0, r[1] + 5.0, r[2] - 10.0, r[3] - 10.0,
                    item_color(s.item),
                );
                if s.count > 1 {
                    let txt = s.count.to_string();
                    let tw = ui::text_width(&txt, 1.5);
                    ui::push_text(
                        vertices, indices, w, h,
                        &txt,
                        r[0] + r[2] - tw - 3.0,
                        r[1] + r[3] - 12.0,
                        1.5,
                        [1.0, 1.0, 1.0],
                    );
                }
            }
        }

        // Freccia griglia -> output (asta + testa a 3 barre)
        let grid_right = layout.panel[0] + CRAFT_PAD
            + (size as f32 * CRAFT_SLOT + (size as f32 - 1.0) * CRAFT_GAP);
        let arrow_cy = layout.output[1] + CRAFT_SLOT / 2.0;
        ui::push_quad(vertices, indices, w, h, grid_right + 2.0, arrow_cy - 3.0, CRAFT_ARROW - 18.0, 6.0, [0.8, 0.8, 0.8]);
        ui::push_quad(vertices, indices, w, h, grid_right + CRAFT_ARROW - 14.0, arrow_cy - 7.0, 4.0, 14.0, [0.8, 0.8, 0.8]);
        ui::push_quad(vertices, indices, w, h, grid_right + CRAFT_ARROW - 10.0, arrow_cy - 5.0, 4.0, 10.0, [0.8, 0.8, 0.8]);
        ui::push_quad(vertices, indices, w, h, grid_right + CRAFT_ARROW - 6.0, arrow_cy - 3.0, 4.0, 6.0, [0.8, 0.8, 0.8]);

        // Slot di output + risultato della recipe
        ui::push_quad(vertices, indices, w, h, layout.output[0], layout.output[1], layout.output[2], layout.output[3], [0.30, 0.30, 0.30]);
        let cells: Vec<Option<Item>> = self
            .crafting
            .grid
            .iter()
            .take(size * size)
            .map(|s| s.as_ref().map(|st| st.item))
            .collect();
        if let Some((item, count)) = match_recipe(&cells, size) {
            let o = layout.output;
            ui::push_quad(vertices, indices, w, h, o[0] + 5.0, o[1] + 5.0, o[2] - 10.0, o[3] - 10.0, item_color(item));
            if count > 1 {
                let txt = count.to_string();
                let tw = ui::text_width(&txt, 1.5);
                ui::push_text(vertices, indices, w, h, &txt, o[0] + o[2] - tw - 3.0, o[1] + o[3] - 12.0, 1.5, [1.0, 1.0, 1.0]);
            }
        }

        // Suggerimento di chiusura in fondo al pannello
        ui::push_text(vertices, indices, w, h, "E: CHIUDI", layout.panel[0] + CRAFT_PAD, layout.panel[1] + layout.panel[3] - 14.0, 1.5, [0.6, 0.6, 0.6]);

        // Stack in mano: segue il cursore
        if let Some(hs) = &self.crafting.held {
            let (mx, my) = self.mouse_px;
            ui::push_quad(vertices, indices, w, h, mx - 8.0, my - 8.0, 16.0, 16.0, item_color(hs.item));
        }
    }

    // Disegno del pannello furnace: sfondo, titolo, slot input/fuel/output,
    // fiamma, freccia di progresso, stack in mano al cursore
    fn push_furnace_mesh(&self, vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>, w: u32, h: u32) {
        let Some(pos) = self.furnace_open else {
            return;
        };
        let Some(st) = self.world.furnaces.get(&pos) else {
            return;
        };
        let layout = furnace_layout(w as f32, h as f32);

        // Pannello di sfondo + titolo
        ui::push_quad(vertices, indices, w, h, layout.panel[0], layout.panel[1], layout.panel[2], layout.panel[3], [0.10, 0.10, 0.10]);
        ui::push_text(vertices, indices, w, h, "FURNACE", layout.panel[0] + CRAFT_PAD, layout.panel[1] + 7.0, 2.0, [0.9, 0.9, 0.9]);

        // Helper: slot (sfondo + item dentro + conteggio)
        let mut draw_slot = |r: [f32; 4], stack: Option<ItemStack>| {
            ui::push_quad(vertices, indices, w, h, r[0], r[1], r[2], r[3], [0.30, 0.30, 0.30]);
            if let Some(s) = stack {
                ui::push_quad(vertices, indices, w, h, r[0] + 5.0, r[1] + 5.0, r[2] - 10.0, r[3] - 10.0, item_color(s.item));
                if s.count > 1 {
                    let txt = s.count.to_string();
                    let tw = ui::text_width(&txt, 1.5);
                    ui::push_text(vertices, indices, w, h, &txt, r[0] + r[2] - tw - 3.0, r[1] + r[3] - 12.0, 1.5, [1.0, 1.0, 1.0]);
                }
            }
        };
        draw_slot(layout.input, st.input);
        draw_slot(layout.fuel, st.fuel);
        draw_slot(layout.output, st.output);

        // Fiamma tra input e fuel: arancione se brucia, grigia se spenta
        let flame_color = if st.burn_left > 0.0 { [0.95, 0.6, 0.1] } else { [0.35, 0.35, 0.35] };
        let fx = layout.input[0] + (FURN_SLOT - 12.0) / 2.0;
        let fy = layout.input[1] + FURN_SLOT + (FURN_FLAME_H - 12.0) / 2.0;
        ui::push_quad(vertices, indices, w, h, fx, fy, 12.0, 12.0, flame_color);

        // Freccia input -> output: asta grigia + testa, poi riempimento
        // arancione proporzionale al progresso della fusione
        let arrow_x = layout.input[0] + FURN_SLOT + 2.0;
        let arrow_cy = layout.output[1] + FURN_SLOT / 2.0;
        ui::push_quad(vertices, indices, w, h, arrow_x, arrow_cy - 3.0, FURN_ARROW - 18.0, 6.0, [0.8, 0.8, 0.8]);
        ui::push_quad(vertices, indices, w, h, arrow_x + FURN_ARROW - 14.0, arrow_cy - 7.0, 4.0, 14.0, [0.8, 0.8, 0.8]);
        ui::push_quad(vertices, indices, w, h, arrow_x + FURN_ARROW - 10.0, arrow_cy - 5.0, 4.0, 10.0, [0.8, 0.8, 0.8]);
        ui::push_quad(vertices, indices, w, h, arrow_x + FURN_ARROW - 6.0, arrow_cy - 3.0, 4.0, 6.0, [0.8, 0.8, 0.8]);
        let fill = (st.progress / SMELT_TIME).clamp(0.0, 1.0) * (FURN_ARROW - 18.0);
        if fill > 0.0 {
            ui::push_quad(vertices, indices, w, h, arrow_x, arrow_cy - 3.0, fill, 6.0, [0.95, 0.6, 0.1]);
        }

        // Suggerimento di chiusura in fondo al pannello
        ui::push_text(vertices, indices, w, h, "ESC: CHIUDI", layout.panel[0] + CRAFT_PAD, layout.panel[1] + layout.panel[3] - 14.0, 1.5, [0.6, 0.6, 0.6]);

        // Stack in mano: segue il cursore
        if let Some(hs) = &self.furnace_held {
            let (mx, my) = self.mouse_px;
            ui::push_quad(vertices, indices, w, h, mx - 8.0, my - 8.0, 16.0, 16.0, item_color(hs.item));
        }
    }

    fn update(&mut self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_time).as_secs_f32();
        self.last_time = now;

        // Menu/pausa: il mondo non avanza (dt e' gia stato consumato per il resume)
        if self.scene != Scene::Playing {
            return;
        }

        // Ciclo giorno/notte
        self.world_time += dt;

        // Furnace: la fusione avanza anche con la UI chiusa
        self.world.tick_furnaces(dt);

        // Fluidi: acqua/lava scorrono con un passo fisso (accumulator interno)
        self.world.tick_fluids(dt);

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
        // Con griglia di crafting o pannello furnace aperto il player non si muove
        let mut moving = false;
        if !self.crafting.open && self.furnace_open.is_none() {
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
        if self.mode == Mode::Creative {
            // Volo: spazio sale, shift scende, rilascio -> hover (vy smussata verso il target)
            self.player.fly = true;
            let up = self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::Space));
            let down = self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::ShiftLeft));
            let target = if up {
                6.0
            } else if down {
                -6.0
            } else {
                0.0
            };
            self.player.velocity.y += (target - self.player.velocity.y) * (10.0 * dt).min(1.0);
        } else {
            self.player.fly = false;
            if self.keys_pressed.contains(&PhysicalKey::Code(KeyCode::Space)) {
                self.player.jump();
            }
        }
        } // fine del guard "griglia di crafting / furnace chiusi"

        // Sopravvivenza: fame, starvation, regen (Creativa: nessun consumo)
        if self.mode == Mode::Survival {
            self.survival.update(dt, moving);
        }

        // Suoni: passi mentre si cammina per terra
        if let Some(s) = &mut self.sounds {
            s.step(dt, moving, self.player.on_ground);
        }

        // Aggiorna player (fisica) + danno da caduta (solo in sopravvivenza)
        if let Some(impact_vy) = self.player.update(&self.world, dt) {
            if self.mode == Mode::Survival && impact_vy < -12.0 {
                self.survival.damage(-impact_vy - 12.0);
            }
        }

        // Danno da vuoto (caduta sotto il mondo)
        if self.mode == Mode::Survival && self.player.position.y < -10.0 {
            self.survival.damage(1000.0);
        }

        // Camera segue player
        self.camera.position = self.player.position + glam::Vec3::Y * 1.6;

        // Genera chunk attorno al player se necessario; scarica quelli lontani
        // (histeresi: si tengono fino a Chebyshev 4, se ne generano fino a 2)
        self.world
            .ensure_loaded(self.player.position.x, self.player.position.z, 2);
        let removed = self
            .world
            .unload_far(self.player.position.x, self.player.position.z, 4);
        if !removed.is_empty() {
            if let Some(renderer) = &mut self.renderer {
                for pos in removed {
                    renderer.remove_mesh((pos.0, pos.1));
                }
            }
        }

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

// Colore HUD/mesh di un item: blocco -> colore del blocco, item speciali -> colore proprio
fn item_color(item: Item) -> [f32; 3] {
    match item.block() {
        Some(b) => block_color(b),
        None if item == Item::Stick => [0.6, 0.45, 0.25],
        None if item == Item::Charcoal => [0.2, 0.2, 0.2],
        None if item == Item::CookedPorkchop => [0.75, 0.45, 0.2],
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
        BlockType::Leaves => None, // le foglie non dropano (come in Minecraft)
        BlockType::Planks => Some(Item::Planks),
        BlockType::CraftingTable => Some(Item::CraftingTable),
        BlockType::Sand => Some(Item::Sand),
        BlockType::Furnace => Some(Item::Furnace),
        BlockType::Glass => Some(Item::Glass),
        // I fluidi non si minano (il raycast li traverse), ma la match e' esaustiva
        BlockType::Water | BlockType::Lava => None,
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

            self.window = Some(window);
            self.recreate_depth();

            // Audio (muto se non c'e' device)
            self.sounds = Sounds::new();

            // Si parte dal menu principale: il mondo si genera o carica a gioco avviato
            self.set_cursor(true);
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
                // Salva solo se c'e' un mondo in gioco/pausa: dal menu il salvataggio
                // sovrascriverebbe il slot con un mondo vuoto
                if self.scene != Scene::MainMenu {
                    self.save_game();
                }
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                self.update();

                let Some(window) = &self.window else {
                    return;
                };
                let size = window.inner_size();

                // HUD: in gioco hotbar + vita/fame; nel menu/pausa overlay con bottoni
                let hud = match self.scene {
                    Scene::Playing => self.build_hud_mesh(size.width, size.height),
                    Scene::MainMenu | Scene::Paused => {
                        self.build_menu_mesh(size.width, size.height)
                    }
                };

                // Entita (mob + drop): solo quando il mondo e' visibile (gioco/pausa)
                if self.scene != Scene::MainMenu {
                    let entity_mesh = self.build_entity_mesh();
                    if let Some(renderer) = &mut self.renderer {
                        renderer.upload_mob_mesh(&entity_mesh);
                    }
                }

                if let (Some(renderer), Some(depth_view)) = (&mut self.renderer, &self.depth_view) {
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

                    let vp = self.camera.vp_matrix(size.width, size.height);
                    renderer.update_camera(vp, sunlight);
                    renderer.upload_hud(&hud);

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
                    // Esc: chiude griglia/furnace, altrimenti pausa/riprendi
                    if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                        match self.scene {
                            Scene::Playing => {
                                if self.crafting.open {
                                    self.close_crafting();
                                } else if self.furnace_open.is_some() {
                                    self.close_furnace();
                                } else {
                                    self.pause();
                                }
                            }
                            Scene::Paused => self.resume(),
                            Scene::MainMenu => {}
                        }
                    }
                    // E: apre/chiude la griglia di crafting 2x2 (del player)
                    if event.physical_key == PhysicalKey::Code(KeyCode::KeyE)
                        && self.scene == Scene::Playing
                    {
                        if self.crafting.open {
                            self.close_crafting();
                        } else {
                            self.open_crafting(2);
                        }
                    }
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
                if state == winit::event::ElementState::Pressed && self.scene == Scene::Playing {
                    // Griglia di crafting aperta: i click gestiscono gli slot della UI,
                    // nessuna interazione col mondo
                    if self.crafting.open {
                        match button {
                            winit::event::MouseButton::Left => self.crafting_click(false),
                            winit::event::MouseButton::Right => self.crafting_click(true),
                            _ => {}
                        }
                    } else if self.furnace_open.is_some() {
                        // Pannello furnace aperto: i click gestiscono gli slot, nessuna interazione col mondo
                        match button {
                            winit::event::MouseButton::Left => self.furnace_click(false),
                            winit::event::MouseButton::Right => self.furnace_click(true),
                            _ => {}
                        }
                    } else {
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
                                    // Furnace rotto: lo stato va perso (contenuti persi, v1)
                                    if block == BlockType::Furnace {
                                        self.world.remove_furnace((gx, gy, gz));
                                    }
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
                                self.world.mark_dirty_around(gx, gz, 1);
                                self.remesh_dirty();
                            }
                        }
                        // Destro: banco -> griglia 3x3; furnace -> pannello; altrimenti cibo o blocco
                        winit::event::MouseButton::Right => {
                            // Click su banco da lavoro o furnace: rispettiva UI
                            let mut table_hit = false;
                            let mut furnace_hit = None;
                            if let Some(hit) = &block_hit {
                                if let Some(chunk) =
                                    self.world.get(hit.chunk_pos.0, hit.chunk_pos.1)
                                {
                                    let b = chunk.get(hit.local.0, hit.local.1, hit.local.2);
                                    table_hit = b == BlockType::CraftingTable;
                                    if b == BlockType::Furnace {
                                        furnace_hit = Some((
                                            hit.chunk_pos.0 * CHUNK_SIZE as i32 + hit.local.0 as i32,
                                            hit.local.1 as i32,
                                            hit.chunk_pos.1 * CHUNK_SIZE as i32 + hit.local.2 as i32,
                                        ));
                                    }
                                }
                            }
                            if table_hit {
                                self.open_crafting(3);
                            } else if let Some(pos) = furnace_hit {
                                self.open_furnace(pos);
                            } else {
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
                                        // Furnace posato: stato vuoto nuovo
                                        if block == BlockType::Furnace {
                                            self.world.add_furnace((px, py, pz));
                                        }
                                        self.inventory.consume_selected(1);
                                        if let Some(s) = &mut self.sounds {
                                            s.place_block();
                                        }
                                        self.world.mark_dirty_around(px, pz, 1);
                                        self.remesh_dirty();
                                    }
                                }
                            }
                            } // fine del guard "non sul banco da lavoro"
                        }
                        _ => {}
                    }
                    } // fine del guard "griglia di crafting chiusa"
                } else if state == winit::event::ElementState::Pressed
                    && button == winit::event::MouseButton::Left
                {
                    // Menu: click su un bottone (solo tasto sinistro)
                    let size = self.window.as_ref().map(|w| w.inner_size());
                    if let Some(size) = size {
                        let rects = self.menu_button_rects(size.width as f32, size.height as f32);
                        for (label, r) in rects {
                            if ui::point_in(self.mouse_px.0, self.mouse_px.1, r) {
                                match (self.scene, label) {
                                    (Scene::MainMenu, "Sopravvivenza") => {
                                        self.start_new_game(Mode::Survival);
                                    }
                                    (Scene::MainMenu, "Creativa") => {
                                        self.start_new_game(Mode::Creative);
                                    }
                                    (Scene::MainMenu, "Continua") => {
                                        if !self.continue_game() {
                                            self.start_new_game(Mode::Survival);
                                        }
                                    }
                                    (Scene::MainMenu, "Esci") => event_loop.exit(),
                                    (Scene::Paused, "Riprendi") => self.resume(),
                                    (Scene::Paused, "Torna al menu") => {
                                        self.save_game();
                                        self.goto_menu();
                                    }
                                    (Scene::Paused, "Esci") => {
                                        self.save_game();
                                        event_loop.exit();
                                    }
                                    _ => {}
                                }
                                break;
                            }
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { device_id: _, position } => {
                // Posizione puntatore sempre tracciata (hover bottoni nel menu)
                self.mouse_px = (position.x as f32, position.y as f32);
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

    #[test]
    fn menu_button_rects_main_and_pause() {
        let app = App::new();
        assert_eq!(app.scene, Scene::MainMenu);
        let rects = app.menu_button_rects(800.0, 600.0);
        // 3 bottoni senza save (4 con): il primo e' sempre Sopravvivenza
        assert!(rects.len() == 3 || rects.len() == 4);
        assert_eq!(rects[0].0, "Sopravvivenza");
        assert!(rects
            .iter()
            .all(|(_, r)| r[0] >= 0.0 && r[0] + r[2] <= 800.0 && r[1] >= 0.0));

        let mut paused = App::new();
        paused.scene = Scene::Paused;
        let rects = paused.menu_button_rects(800.0, 600.0);
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[0].0, "Riprendi");
        // I bottoni stanno dentro il pannello
        let p = paused.pause_panel(800.0, 600.0);
        assert!(rects
            .iter()
            .all(|(_, r)| r[0] >= p[0] && r[0] + r[2] <= p[0] + p[2]));
    }

    #[test]
    fn menu_mesh_builds_in_main_and_pause() {
        let app = App::new();
        let m = app.build_menu_mesh(800, 600);
        assert!(!m.vertices.is_empty());
        let mut paused = App::new();
        paused.scene = Scene::Paused;
        let m = paused.build_menu_mesh(800, 600);
        assert!(!m.vertices.is_empty());
    }

    #[test]
    fn crafting_open_close_returns_items() {
        let mut app = App::new();
        app.inventory.slots = [None; inventory::HOTBAR_SIZE];
        app.open_crafting(2);
        assert!(app.crafting.open);
        assert_eq!(app.crafting.size, 2);
        app.crafting.grid[0] = Some(ItemStack { item: Item::Wood, count: 3 });
        app.crafting.held = Some(ItemStack { item: Item::Stick, count: 2 });
        app.close_crafting();
        assert!(!app.crafting.open);
        // Item della griglia e in mano tornano nell'inventario
        assert!(app
            .inventory
            .slots
            .iter()
            .any(|s| s.as_ref().map_or(false, |st| st.item == Item::Wood && st.count == 3)));
        assert!(app
            .inventory
            .slots
            .iter()
            .any(|s| s.as_ref().map_or(false, |st| st.item == Item::Stick && st.count == 2)));
    }

    #[test]
    fn crafting_take_output_consumes_ingredients() {
        let mut app = App::new();
        app.inventory.slots = [None; inventory::HOTBAR_SIZE];
        app.open_crafting(2);
        // 1 legno -> 4 tavole
        app.crafting.grid[0] = Some(ItemStack { item: Item::Wood, count: 1 });
        app.take_craft_output();
        assert!(app
            .inventory
            .slots
            .iter()
            .any(|s| s.as_ref().map_or(false, |st| st.item == Item::Planks && st.count == 4)));
        // Ingrediente consumato
        assert_eq!(app.crafting.grid[0], None);
        // Griglia vuota: il secondo click non fa nulla
        app.take_craft_output();
    }

    #[test]
    fn slot_merge_pickup_place_swap_and_stack() {
        // Mano vuota + slot occupato: prendi tutto
        let mut held = None;
        let mut target = Some(ItemStack { item: Item::Wood, count: 5 });
        App::slot_merge(&mut held, &mut target, false);
        assert_eq!(held, Some(ItemStack { item: Item::Wood, count: 5 }));
        assert_eq!(target, None);
        // Slot vuoto + left: posa tutto lo stack
        let mut empty = None;
        App::slot_merge(&mut held, &mut empty, false);
        assert_eq!(empty, Some(ItemStack { item: Item::Wood, count: 5 }));
        assert_eq!(held, None);
        // Right su slot vuoto: posa 1 item
        let mut held2 = Some(ItemStack { item: Item::Stone, count: 10 });
        let mut t2 = None;
        App::slot_merge(&mut held2, &mut t2, true);
        assert_eq!(t2, Some(ItemStack { item: Item::Stone, count: 1 }));
        assert_eq!(held2, Some(ItemStack { item: Item::Stone, count: 9 }));
        // Item diversi: scambio
        let mut held3 = Some(ItemStack { item: Item::Dirt, count: 1 });
        let mut t3 = Some(ItemStack { item: Item::Wood, count: 2 });
        App::slot_merge(&mut held3, &mut t3, false);
        assert_eq!(held3, Some(ItemStack { item: Item::Wood, count: 2 }));
        assert_eq!(t3, Some(ItemStack { item: Item::Dirt, count: 1 }));
        // Stesso item: mescola fino al cap
        let mut held4 = Some(ItemStack { item: Item::Wood, count: 10 });
        let mut t4 = Some(ItemStack { item: Item::Wood, count: 60 });
        App::slot_merge(&mut held4, &mut t4, false);
        assert_eq!(t4, Some(ItemStack { item: Item::Wood, count: 64 }));
        assert_eq!(held4, Some(ItemStack { item: Item::Wood, count: 6 }));
    }

    #[test]
    fn crafting_layout_fits_panel_and_hotbar_rects() {
        for size in [2usize, 3] {
            let layout = crafting_layout(800.0, 600.0, size);
            assert_eq!(layout.grid_slots.len(), size * size);
            for (r, _) in &layout.grid_slots {
                assert!(r[0] >= layout.panel[0]
                    && r[0] + r[2] <= layout.panel[0] + layout.panel[2]);
                assert!(r[1] >= layout.panel[1]
                    && r[1] + r[3] <= layout.panel[1] + layout.panel[3]);
            }
            let o = layout.output;
            assert!(o[0] >= layout.panel[0] && o[0] + o[2] <= layout.panel[0] + layout.panel[2]);
            assert!(o[1] >= layout.panel[1] && o[1] + o[3] <= layout.panel[1] + layout.panel[3]);
        }
        let rects = hotbar_slot_rects(800.0, 600.0);
        assert_eq!(rects.len(), inventory::HOTBAR_SIZE);
        assert!(rects.iter().all(|r| r[0] >= 0.0 && r[0] + r[2] <= 800.0));
    }

    #[test]
    fn hud_mesh_includes_crafting_panel_when_open() {
        let mut app = App::new();
        app.scene = Scene::Playing;
        app.mode = Mode::Creative;
        let closed = app.build_hud_mesh(800, 600);
        app.crafting.open = true;
        app.crafting.size = 3;
        let open = app.build_hud_mesh(800, 600);
        assert!(open.vertices.len() > closed.vertices.len());
    }

    #[test]
    fn furnace_layout_slots_fit_panel() {
        let layout = furnace_layout(800.0, 600.0);
        for r in [layout.input, layout.fuel, layout.output] {
            assert!(r[0] >= layout.panel[0]
                && r[0] + r[2] <= layout.panel[0] + layout.panel[2]);
            assert!(r[1] >= layout.panel[1]
                && r[1] + r[3] <= layout.panel[1] + layout.panel[3]);
        }
        // Gli slot verticali non si sovrappongono
        assert!(layout.input[1] + layout.input[3] <= layout.fuel[1]);
    }

    #[test]
    fn furnace_open_close_returns_held() {
        let mut app = App::new();
        app.inventory.slots = [None; inventory::HOTBAR_SIZE];
        app.open_furnace((1, 2, 3));
        assert_eq!(app.furnace_open, Some((1, 2, 3)));
        assert!(app.world.furnaces.contains_key(&(1, 2, 3)));
        app.furnace_held = Some(ItemStack { item: Item::Wood, count: 3 });
        app.close_furnace();
        assert!(app.furnace_open.is_none());
        assert!(app
            .inventory
            .slots
            .iter()
            .any(|s| s.as_ref().map_or(false, |st| st.item == Item::Wood && st.count == 3)));
    }

    #[test]
    fn furnace_ticks_smelt_and_hud_grows_when_open() {
        let mut app = App::new();
        app.scene = Scene::Playing;
        app.mode = Mode::Creative;
        let closed = app.build_hud_mesh(800, 600);

        let pos = (5, 4, 5);
        app.world.add_furnace(pos);
        {
            let st = app.world.furnaces.get_mut(&pos).unwrap();
            st.input = Some(ItemStack { item: Item::Sand, count: 1 });
            st.fuel = Some(ItemStack { item: Item::Wood, count: 1 });
        }
        app.world.tick_furnaces(SMELT_TIME);
        {
            let st = app.world.furnaces.get(&pos).unwrap();
            assert_eq!(st.output, Some(ItemStack { item: Item::Glass, count: 1 }));
            assert_eq!(st.input, None);
        }

        app.furnace_open = Some(pos);
        let open = app.build_hud_mesh(800, 600);
        assert!(open.vertices.len() > closed.vertices.len());
    }
}

