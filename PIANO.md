# Piano Progetto RustCraft

## Scopo
Copia funzionante di Minecraft (classe "Minecraft-like") in **Rust**, con ottime prestazioni, modalità creativa e sopravvivenza, menu completo e tutte le feature del caso.

## Stack tecnico
- **Linguaggio:** Rust (nightly stabile 1.97)
- **Rendering:** `wgpu` (Vulkan/DX12/Metal) — prestazioni GPU native
- **Finestre/input:** `winit`
- **ECS/Logic:** `bevy_ecs` o hand-rolled ECS leggero
- **Noise generation:** `noise` crate (Simplex/Perlin) per terreno
- **Save:** `serde` + bincode (mondo compatto, salvataggio chunk)
- **Math:** `glam` (vec3, matrici)
- **Asset/Texture:** texture pack PNG caricati da `image` crate

## Modalità
- **Sopravvivenza:** vita, fame, danno, morte, drop, crafting, furnace
- **Creativa:** volo, infinito blocchi, nessun danno, inv editing

## Features principali (tracklist)
- [ ] Generazione mondo (chunk 16³, biomi, altura, caverne) — altura con noise + alberi (5A) + biomi/caverne (5D) done; ocean/liquidi pending
- [x] Rendering chunk con meshing greedy (culling facce nascoste)
- [x] Rendering chunk dinamici (carica in radius; unload chunk lontani done 4C)
- [x] Giocatore: movimento, gravità, collisioni AABB, camera FPS
- [x] Blocca/distruggi/posiziona con raycast
- [x] Inventario/hotbar + selezione slot
- [x] Crafting grid (2x2/3x3) + recipes — recipes shaped (5B) + UI griglia/slot/output col mouse (5C)
- [x] Furnace (cottura/fusione, fuel) — furnace base 5E: 3 ricette, UI pannello, fuel; fusioni multiple/shift-rapid pending
- [x] Mobs base (spawn, AI semplice, drop, interazione)
- [x] Cicli giorno/notte + luce (sky light + block light) — giorno/notte, sky light e block light/torce (BFS) done
- [ ] Fluidi (acqua lava, flow simulato) — fase 2
- [ ] Salvataggio/caricamento mondo (per chunk, su disco)
- [x] Menu: main menu, pausa, selezione mondo, creazione mondo — menu/pausa/bottoni + modalita done; opzioni e multi-slot rinviati
- [x] Suoni (step, block break/place, cibo, versi mob) — sintesi PCM rodio; ambient pending
- [ ] Multiplayer locale (LAN) — fase 3 (opzionale)

## Fasi di sviluppo
### Fase 0 — Setup (questa sessione)
- [x] Repo git + GitHub remote
- [x] Piano scritto
- [x] `Cargo.toml` + skeleton progetto compilante
- [x] Finestra vuota (winit+wgpu clear screen)
- [x] Commit iniziale + push

### Fase 1 — Core gameplay loop
- [x] Chunk + voxel storage
- [x] Meshing chunk (greedy meshing base)
- [x] Camera FPS + movimento + collisioni
- [x] Generazione terreno flat/hilly con noise
- [x] Render mondo completo

### Fase 2 — Interazione e inventory
- [x] Raycast block break/place
- [x] Hotbar + inventario
- [x] Crafting base — recipes shaped (5B) + UI griglia 2x2/3x3 (5C)
- [x] Furnace base — 5E

### Fase 3 — Sopravvivenza completa
- [x] Vita/fame/danno/morte/respawn
- [x] Mobs + AI base (wander, gravita, collisioni, rendering, drop, interazione)
- [x] Ciclo giorno/notte + sky light + block light/torce (propagazione BFS, refresh zona)
- [x] Sound (sintesi PCM: passi, rotture, posizionamento, cibo, versi mob)

### Fase 4 — Polish e release
- [x] Menu completo (main/pausa/opzioni/mondi) — main/pausa/creazione/continua done (4B); opzioni e multi-slot rinviati
- [x] Salvataggio mondo robusto (bincode: autosave 30 s, save su chiusura, load all'avvio, version check)
- [x] Performance tuning (re-mesh selettivo chunk dirty, buffer GPU keyed per chunk, unload chunk lontani) — meshing su thread rinviato (opzionale)
- [x] Build release + test (opt-level 3 + LTO; exe ~7.7 MB; cargo test --release 16/16; smoke run release 8s OK)

### Fase 5 — Content (post 0-4)
- [x] Alberi nel world generation (tronco + chiome, densita' noise, border-safe) — 5A
- [x] Crafting grid (2x2/3x3) + recipes — 5B (logica recipe) + 5C (UI: E 2x2, banco 3x3, slot mouse, output)
- [x] Furnace base — 5E (stato per posizione, 3 ricette, UI pannello, save v2)
- [x] Biomi/caverne — 5D (desert/prateria + caverne noise 3D)
- [x] Fluidi (acqua/lava, flow simulato) — 5F (caverne allagate in generazione, flow a passo fisso, nuoto; danno lava/secchi rinviati)

## Convenzioni
- Un task = un commit. Messaggio: `feat:`, `fix:`, `refactor:`, `docs:`.
- Testing: `cargo test` per unità, `cargo run` per smoke test manuale.
- Mai commit su main senza verifica compilazione (`cargo check`).
- Memoria di lavoro in `docs/memoria/` (STATO, PROSSIMI_PASSI, STORIA).

## Deleghe
- Ricerche ampie / parti indipendenti → subagent `explorer` (haiku) o `implementer` (sonnet).
- Task lunghi che riempiono contesto → fork di sessione o handoff con skill `fine-sessione`.
- Decisioni su sicurezza/auth/deploy → solo agente principale.

## Prossimi passi
1. Fasi 0-5 completate (5A alberi, 5B/5C crafting, 5D biomi/caverne, 5E furnace, 5F fluidi): nessuna task obbligatoria aperta; prossimi task = elementi opzionali/rinviati qui sotto
2. Opzionale/rinviato: meshing su thread, schermata opzioni, multi-slot di salvataggio, modalita nel salvataggio (ora "Continua" riparte in sopravvivenza), ambient sound
3. Rinvii 5F: danno da lava (la salute esiste ma non viene consumata), secchi (serve ferro, non presente), emissione luce dalla lava generata