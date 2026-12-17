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
- [ ] Generazione mondo (chunk 16³, biomi, altura, caverne)
- [ ] Rendering chunk con meshing greedy (culling facce nascoste)
- [ ] Rendering chunk dinamici (carica/scarica in radius)
- [ ] Giocatore: movimento, gravità, collisioni AABB, camera FPS
- [ ] Blocca/distruggi/posiziona con raycast
- [ ] Inventario/hotbar + selezione slot
- [ ] Crafting grid (2x2/3x3) + recipes
- [ ] Furnace (cottura/fusione, fuel)
- [ ] Mobs base (spawn, AI semplice, drop)
- [ ] Cicli giorno/notte + luce (sky light + block light)
- [ ] Fluidi (acqua lava, flow simulato) — fase 2
- [ ] Salvataggio/caricamento mondo (per chunk, su disco)
- [ ] Menu: main menu, pausa, opzioni, selezione mondo, creazione mondo
- [ ] Suoni (step, block break/place, ambient)
- [ ] Multiplayer locale (LAN) — fase 3 (opzionale)

## Fasi di sviluppo
### Fase 0 — Setup (questa sessione)
- [x] Repo git + GitHub remote
- [x] Piano scritto
- [ ] `Cargo.toml` + skeleton progetto compilante
- [ ] Finestra vuota (winit+wgpu clear screen)
- [ ] Commit iniziale + push

### Fase 1 — Core gameplay loop
- [ ] Chunk + voxel storage
- [ ] Meshing chunk (greedy meshing base)
- [ ] Camera FPS + movimento + collisioni
- [ ] Generazione terreno flat/hilly con noise
- [ ] Render mondo completo

### Fase 2 — Interazione e inventory
- [ ] Raycast block break/place
- [ ] Hotbar + inventario
- [ ] Crafting base
- [ ] Furnace base

### Fase 3 — Sopravvivenza completa
- [ ] Vita/fame/danno/morte/respawn
- [ ] Mobs + AI base
- [ ] Ciclo giorno/notte + illuminazione
- [ ] Sound

### Fase 4 — Polish e release
- [ ] Menu completo (main/pausa/opzioni/mondi)
- [ ] Salvataggio mondo robusto
- [ ] Performance tuning (meshing thread, chunk cache)
- [ ] Build release + test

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
1. Completare Fase 0 (setup skeleton compilante + push)
2. Avviare Fase 1 (chunk + meshing + render)