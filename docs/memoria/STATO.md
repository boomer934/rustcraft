# Stato Progetto

## Corrente
- **Fase 0, 1, 2 (parziale) completate** ✅
- Repo: https://github.com/boomer934/rustcraft
- Language: Rust 1.97
- Stack: winit 0.30 + wgpu 22 + glam + noise + serde/bincode + rodio + image

## Ultimo aggiornamento
- 2026-12-17: fase 4B menu completo (main/pausa, font pixel 5x7, modalita sopravvivenza/creativa)

## Fasi completate
- Fase 0: setup, piano, memoria, skeleton, push GitHub
- Fase 1: chunk storage, mesher face-culling, world HashMap, renderer wgpu, camera FPS, fisica player
- Fase 2: raycast DDA, mouse look, break/place blocchi, hotbar + HUD
- Fase 3 completata: sopravvivenza, giorno/notte, sky light, block light/torce, terreno noise, mobs base, drop/interazione, sound
- Fase 4A: salvataggio/caricamento mondo (bincode slot singolo + autosave)
- Fase 4B: menu completo (main/pausa, bottoni con hover, font pixel, modalita creativa/sopravvivenza)

## Prossima fase
- Fase 4 residue: performance tuning (meshing su thread, chunk unload, cleanup selettivo buffer), build release

## Note tecniche
- wgpu 22: Surface<'static> via transmute; depth_write_enabled/depth_compare sono valori plain; request_device(descriptor, None)
- winit 0.30: PhysicalKey::Code(KeyCode::...); MouseWheel delta LineDelta(f32,f32); no cursor grab API → set_cursor_visible(false) + delta posizione
- HUD pipeline: shader hud_vs_main/hud_fs_main (NDC diretto), depth compare Always + no write, cull_mode None
- remesh_all() dopo ogni modifica mondo: lento ma funziona (TODO: cleanup selettivo buffer)
- rodio 0.23: niente piu OutputStream/Sink; DeviceSinkBuilder::open_default_sink() + Player::connect_new(&sink.mixer()) + append + detach(); SamplesBuffer::new richiede NonZero<u16>/NonZero<u32>
- Block light: array per chunk (0-15); torcia emette 14; refresh dopo modifica = clear cube +-15 + reseed torce entro 28 (15+13); mesher usa world per le facce ai confini
- Salvataggio: bincode, slot singolo saves/world.rustcraft (gitignored); SaveData.version per migrazioni; chunk flat (blocks/light u8); autosave 30 s + CloseRequested
- Menu: scena MainMenu/Playing/Paused; avvio sempre dal menu (il mondo si crea/carica dai bottoni); font pixel 5x7 in src/ui.rs (tabella bit, quad per run); la modalita non e' salvata → "Continua" riparte in sopravvivenza; CloseRequested salva solo fuori dal menu