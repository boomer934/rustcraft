# Stato Progetto

## Corrente
- **Fase 0, 1, 2 (parziale) completate** ✅
- Repo: https://github.com/boomer934/rustcraft
- Language: Rust 1.97
- Stack: winit 0.30 + wgpu 22 + glam + noise + serde/bincode + rodio + image

## Ultimo aggiornamento
- 2026-12-17: fase 5F fluidi (acqua/lava, caverne allagate, flow sim a passo fisso, nuoto, save v3)

## Fasi completate
- Fase 0: setup, piano, memoria, skeleton, push GitHub
- Fase 1: chunk storage, mesher face-culling, world HashMap, renderer wgpu, camera FPS, fisica player
- Fase 2: raycast DDA, mouse look, break/place blocchi, hotbar + HUD
- Fase 3 completata: sopravvivenza, giorno/notte, sky light, block light/torce, terreno noise, mobs base, drop/interazione, sound
- Fase 4A: salvataggio/caricamento mondo (bincode slot singolo + autosave)
- Fase 4B: menu completo (main/pausa, bottoni con hover, font pixel, modalita creativa/sopravvivenza)
- Fase 4C: performance tuning (re-mesh selettivo chunk dirty, buffer GPU keyed, unload chunk + reseed luce alla generazione)
- Fase 4D: build release (opt-level 3 + LTO, exe ~7.7 MB; cargo test --release 16/16; smoke run release OK)
- Fase 5A: alberi nel world generation (BlockType::Leaves, tronco h+1..h+3, chiome 5x5/3x3, margine 2 border-safe, deterministici)
- Fase 5B: crafting recipes shaped (src/crafting.rs: Recipe/RECIPES/match_recipe con bounding box; item Planks/Stick/CraftingTable + blocchi Planks=7/CraftingTable=8)
- Fase 5C: crafting UI (griglia 2x2 con E, 3x3 col banco da lavoro, slot mouse prendi/metti/scambia, output recipe, item in mano al cursore, chiusura con E/Esc restituisce gli item)
- Fase 5D: biomi + caverne (Biome::Plains/Desert da noise 2D offset; BlockType::Sand id 9 + Item::Sand; scavo caverne noise 3D nel sottosuolo, superficie sempre intatta)
- Fase 5E: furnace base (BlockType::Furnace/Glass, src/furnace.rs FurnaceState, 3 ricette, UI pannello, save v2)
- Fase 5F: fluidi (Water/Lava, allagamento caverne in generazione, flow sim a passo fisso, nuoto player, save v3) — Fase 5 completata

## Prossima fase
- Fasi 0-5 completate: nessuna task obbligatoria aperta; restano item rinviati/opzionali: meshing su thread, schermata opzioni, multi-slot di salvataggio, modalita nel salvataggio, ambient sound; rinvii 5F: danno lava, secchi (serve ferro), luce dalla lava generata

## Note tecniche
- wgpu 22: Surface<'static> via transmute; depth_write_enabled/depth_compare sono valori plain; request_device(descriptor, None)
- winit 0.30: PhysicalKey::Code(KeyCode::...); MouseWheel delta LineDelta(f32,f32); no cursor grab API → set_cursor_visible(false) + delta posizione
- HUD pipeline: shader hud_vs_main/hud_fs_main (NDC diretto), depth compare Always + no write, cull_mode None
- Buffer mesh GPU keyed da (cx,cz) in renderer.chunk_meshes: modifica al mondo = mark_dirty_around regione 3x3 + remesh_dirty (solo chunk dirty); chunk generati/caricati nascono dirty
- Unload chunk: si generano fino a Chebyshev 2, si tengono fino a 4 (histeresi); alla generazione di chunk nuovi reseed_all_torches (azzera block light di tutti i chunk + ri-propaga le torce) per la luce oltre i confini
- rodio 0.23: niente piu OutputStream/Sink; DeviceSinkBuilder::open_default_sink() + Player::connect_new(&sink.mixer()) + append + detach(); SamplesBuffer::new richiede NonZero<u16>/NonZero<u32>
- Block light: array per chunk (0-15); torcia emette 14; refresh dopo modifica = clear cube +-15 + reseed torce entro 28 (15+13); mesher usa world per le facce ai confini
- Salvataggio: bincode, slot singolo saves/world.rustcraft (gitignored); SaveData.version per migrazioni; chunk flat (blocks/light u8); autosave 30 s + CloseRequested
- Menu: scena MainMenu/Playing/Paused; avvio sempre dal menu (il mondo si crea/carica dai bottoni); font pixel 5x7 in src/ui.rs (tabella bit, quad per run); la modalita non e' salvata → "Continua" riparte in sopravvivenza; CloseRequested salva solo fuori dal menu
- Alberi: generati in generate_terrain scandendo le colonne del chunk con margine 2 (la chiome si estende a 2 voxel) cosi' gli alberi radicati nel chunk vicino scrivano anche dentro questo chunk; densita' = simplex con offset su coordinate mondo; tronco Wood h+1..h+3, chiome Leaves 5x5 a h+3..h+4 e 3x3 a h+5; h solo 3..10 per stare in 0..16; le foglie non dropano
- Crafting UI: stato CraftingUi{open,size,grid[9],held} in main.rs; layout crafting_layout(w,h,size) condiviso da disegno (push_crafting_mesh) e click (crafting_click); griglia row-major size*size; slot_merge gestisce prendi/metti/scambia/mixa (left tutto, right 1 item); take_craft_output consuma 1 per cella solo se inventory.add riesce; chiusura (E/Esc) restituisce grid+held all'inventario (drop ai piedi se pieno); con griglia aperta niente WASD/volo e i click non interagiscono col mondo; right-click sul banco apre 3x3 invece di mangiare/posare
- Biomi/caverne: biome_at(wx,wz) = simplex offset (scale 80, soglia 0.25) -> Desert = superficie Sand + 3 layer Sand, nessun albero; is_cave(wx,wy,wz) = simplex 3D (scale 20, soglia 0.45) scavata solo in 1..h (superficie e y=0 mai scavate: spawn sicuro); id save Item::Sand = 10 (aggiunto in coda: save vecchi restano validi)
- Furnace: is_opaque (luce) separata da is_solid (collisione + culling mesher): Glass e' solida ma passa luce, il mesher culla su is_solid; World.furnaces HashMap<(i32,i32,i32), FurnaceState> per posizione (contenuti indipendenti), tick_furnaces in update() anche con UI chiusa; rottura furnace perde stato (v1, documentato); un tick di furnace avanza solo se il fuel copre tutto il dt (fuel finito a meta' = pausa col progresso); SAVE_VERSION 2 (layout cambiato: furnaces nel SaveData, v1 rifiutato graceful -> "Continua" nascosto); item id in coda: Charcoal 11, CookedPorkchop 12, Glass 13, Furnace 14
- Fluidi: Chunk.levels (0 = non fluido, 1..7 = scorrimento, 8 = sorgente) valido solo dove blocks e' Water/Lava; is_fluid non opaco ne' solido (luce attraversa, raycast traversa, il player ci nuota dentro); SEA_LEVEL = 5, in generazione la cavernaria (y < h) si allaga: lava y <= 2, acqua 3..=5, sempre livello 8, mai in superficie (y >= h); flow sim World.tick_fluids(dt) con accumulator (FLUID_STEP 0.25 s, max 4 passi, backlog scartato dopo pausa lunga); fluid_step in due passate (prima collection sola lettura: caduta mantiene il livello, dispersione level > 1 con supporto solido sotto -> level - 1, acqua/lava non si mischiano; poi asciugatura: level < 8 senza vicino stesso fluido con level maggiore, eccetto la cella sopra che sostiene la catena di caduta); mesher: top = level/8 per level < 8, face di gradino disegnata solo se il vicino ha level minore (una face per piano), bottom verso aria sola (niente z-fight acqua/sotto-lava), colore flowing x1.15 (schiuma); nuoto player: in_water da World.fluid_at (piedi + testa), gravita 9.81*0.3, drag orizzontale 3.0 (acqua) / 8.0 (lava), jump() in acqua = vy 3.0; SAVE_VERSION 3 (levels in ChunkSave; v1/v2 rifiutati graceful)