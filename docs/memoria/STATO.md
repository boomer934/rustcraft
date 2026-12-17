# Stato Progetto

## Corrente
- **Fase 0, 1, 2 (parziale) completate** ✅
- Repo: https://github.com/boomer934/rustcraft
- Language: Rust 1.97
- Stack: winit 0.30 + wgpu 22 + glam + noise + serde/bincode + rodio + image

## Ultimo aggiornamento
- 2026-12-17: fase 4D build release (opt-level 3 + LTO, exe ~7.7 MB, test e smoke OK in release)

## Fasi completate
- Fase 0: setup, piano, memoria, skeleton, push GitHub
- Fase 1: chunk storage, mesher face-culling, world HashMap, renderer wgpu, camera FPS, fisica player
- Fase 2: raycast DDA, mouse look, break/place blocchi, hotbar + HUD
- Fase 3 completata: sopravvivenza, giorno/notte, sky light, block light/torce, terreno noise, mobs base, drop/interazione, sound
- Fase 4A: salvataggio/caricamento mondo (bincode slot singolo + autosave)
- Fase 4B: menu completo (main/pausa, bottoni con hover, font pixel, modalita creativa/sopravvivenza)
- Fase 4C: performance tuning (re-mesh selettivo chunk dirty, buffer GPU keyed, unload chunk + reseed luce alla generazione)
- Fase 4D: build release (opt-level 3 + LTO, exe ~7.7 MB; cargo test --release 16/16; smoke run release OK)

## Prossima fase
- Fasi 0-4 completate; restano item rinviati/opzionali: meshing su thread, schermata opzioni, multi-slot di salvataggio, modalita nel salvataggio, ambient sound; o le feature tracklist non fatte (crafting, furnace, biomi/caverne, fluidi)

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