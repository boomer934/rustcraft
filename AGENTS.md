# RustCraft

Scopo: clone di Minecraft in Rust (winit + wgpu) con modalita creativa/sopravvivenza; piano e tracciamento in PIANO.md.

## Comandi
- Build: `cargo build`
- Test unitari: `cargo test` (moduli `#[cfg(test)]` in src/*.rs)
- Smoke run: prima `cargo build`, poi `timeout 8 ./target/debug/rustcraft.exe`; exit 124 = OK, panic nel log = FAIL
- Run interactivo: `cargo run` (mai `timeout cargo run`: il timeout puo' uccidere la ricompilazione invece del gioco)

## Convenzioni
- Un task = un commit: prefissi `feat:` / `fix:` / `refactor:` / `docs:`
- Memoria di lavoro in `docs/memoria/`: STATO.md, PROSSIMI_PASSI.md, STORIA.md
- Chunk 16³ single y-layer (y sempre 0..16), HashMap<ChunkPos(cx,cz), Chunk> nel World
- Coordinate mondo: x/z globali con div_euclid/rem_euclid per i locals; y e' sempre locale
- Mai commit su main senza `cargo check`/`cargo test` passed

## Decisioni non visibili nel codice
- Mesher world-aware: `mesh_chunk(chunk, world, cx, cz)` usa neighbor in coordinate globali; le facce ai confini chunk e a y=15 erano prima bucate (fix in 3G)
- Block light: array per chunk 0-15; la torcia emette 14; BFS scende di 1 per step e non attraversa blocchi opachi
- Refresh luce dopo modifica: clear cube +-15 + reseed torce entro Chebyshev 28 (15 raggio clear + 13 portata luce)
- Salvataggio: bincode, slot singolo `saves/world.rustcraft` (gitignored); autosave ogni 30 s + al CloseRequested (solo fuori dal menu); campo `version` per future migrazioni
- Audio: sintesi PCM pura (noise/tone/sweep), nessun asset; rodio 0.23 con API nuova (DeviceSinkBuilder/MixerDeviceSink/Player); muto graceful se nessun device
- Collisioni (player e world.is_solid/is_solid_box) usano `is_solid` = is_opaque o vetro: aria e torcia non solide, il vetro si'
- Menu: scena MainMenu/Playing/Paused; avvio sempre dal menu (il mondo si crea/carica dai bottoni); font pixel 5x7 in src/ui.rs (quad per run di bit); la modalita non e' salvata ("Continua" riparte in sopravvivenza)
- Chunk dinamici: si generano fino a Chebyshev 2 dal player, si scaricano oltre 4 (`unload_far`, histeresi); alla generazione di chunk nuovi si risemina tutta la block light (`reseed_all_torches`: azzera i chunk + ri-propaga le torce) perche' la luce attraversi i confini
- Alberi: `generate_terrain` scandisce le colonne del chunk con margine 2 (la chiome si estende a 2 voxel), cosi' un albero radicato nel chunk vicino scrive anche le sue foglie dentro questo chunk; la densita' e' simplex con offset su coordinate mondo (deterministico)
- Crafting UI: E apre griglia 2x2, right-click su CraftingTable apre 3x3; la griglia aperta congela player (niente WASD/volo) e i click non interagiscono col mondo; layout crafting_layout(w,h,size) condiviso da disegno e hit-test (stessi rect per slot); chiusura (E/Esc) restituisce griglia+item in mano all'inventario (drop ai piedi se pieno); Esc chiude prima di pausare; right-click sul banco apre la griglia invece di mangiare/posare
- Biomi/caverne: biome_at(wx,wz) = simplex offset (scale 80, soglia 0.25) -> Desert = superficie Sand + 3 layer Sand, nessun albero; is_cave(wx,wy,wz) = simplex 3D (scale 20, soglia 0.45) scavata solo in 1..h (superficie e y=0 sempre solidi: spawn sicuro); Item::Sand = id save 10 (in coda: save vecchi restano validi, niente bump version)
- Furnace: is_opaque (luce) separata da is_solid (collisione + culling mesher): il vetro passa luce ma e' solido; World.furnaces HashMap per posizione (contenuti indipendenti), tick avanza in update() anche con UI chiusa; un tick di furnace avanza solo se il fuel copre tutto il dt (fuel finito a meta' = pausa col progresso); rottura furnace perde lo stato (v1); SAVE_VERSION 2 (layout SaveData cambiato: furnaces serializzati, save v1 rifiutati graceful); item id in coda: Charcoal 11, CookedPorkchop 12, Glass 13, Furnace 14
- Fluidi: Water/Lava non opachi ne' solidi (luce attraversa, raycast traversa, si nuota dentro); Chunk.levels per voxel (0 = non fluido, 1..7 = scorrimento, 8 = sorgente); in generazione la cavernaria (y < h) si allaga con sorgenti: lava y <= 2, acqua 3..=SEA_LEVEL (5), mai in superficie; flow sim a passo fisso 0.25 s con due passate read-then-apply (caduta stesso livello, dispersione level-1 con supporto solido sotto, acqua/lava non si mischiano, asciugatura senza vicino con level maggiore eccetto la cella sopra); mesher: face di gradino solo se il vicino ha level minore (una face per piano), bottom solo verso aria; save v3 (levels; v1/v2 rifiutati)

## Trappole note
- wgpu 22: Surface<'static> via transmute; depth_write_enabled/depth_compare sono valori plain; request_device(descriptor, None)
- winit 0.30: PhysicalKey::Code(KeyCode::...); MouseWheel delta LineDelta(f32,f32); niente cursor grab API -> set_cursor_visible(false) + delta posizione
- HUD: shader hud_vs_main/hud_fs_main in NDC diretto, depth compare Always senza write, cull_mode None
- Buffer mesh GPU keyed da (cx,cz) in `Renderer::chunk_meshes`; una modifica al mondo marca dirty la regione 3x3 (`mark_dirty_around`) e ri-mesha solo quelle (`remesh_dirty`); i chunk generati/caricati nascono dirty
- rodio 0.23 SamplesBuffer::new richiede NonZero<u16> (canali) e NonZero<u32> (sample rate)