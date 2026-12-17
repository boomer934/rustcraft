# Storia

## 2026-12-17
- Inizializzato progetto RustCraft
- Scritto PIANO.md completo
- Creato repo git + remote GitHub
- Scritta memoria progetto (STATO, PROSSIMI_PASSI, STORIA)
- Completata Fase 0: skeleton compilante, cargo check OK, push su GitHub
- Completata Fase 1: chunk 16³, mesher face-culling, world, renderer wgpu, camera FPS, fisica player (commit d319120)
- Completata Fase 3A: raycast DDA voxel, mouse look, break/place blocchi (commit cdc0fd3)
- Completata Fase 3B: hotbar 9 slot (src/inventory.rs), selezione Digit1-9 + rotellina, HUD pipeline wgpu (quadranti NDC, depth Always), right-click usa blocco selezionato; cargo check OK, smoke run OK
- Completata Fase 3A sopravvivenza (src/survival.rs): vita/fame, starvation+regen, danno da caduta (>12 m/s) e vuoto, morte+respawn con R, HUD cuori/fame; cargo check OK, smoke run OK (commit 81c1443)
- Completato ciclo giorno/notte (600s/giorno, colore cielo interpolato, uniform sunlight nel shader) (commit 2d2821a)
- Completata sky light nel mesher (colonna libera = luce, altrimenti ombra 0.45) (commit 6dd0f98)
- Completata generazione terreno collinare: simplex 2 ottave, grass/dirt/stone, spawn su superficie (commit 71b4a29)
- Completati mobs base (src/mob.rs): spawn pig vicino al player (cap 8), AI wander, gravita+collisioni AABB (world.is_solid_box), rendering cubi con pipeline principale; cargo check OK, smoke run OK (commit 4d49d7b)
- Completata fase 3E drop/interazione: inventario refactor a stack (Item/ItemStack, MAX_STACK 64), mining drop in inventario (erba->dirt), ray-AABB per colpimento mob, morte pig -> drop porkchop a terra (src/drops.rs) con pickup radius, right-click mangia (+4 fame) o posiziona blocco (consuma stack); cargo check OK, smoke run OK (commit 612ee2f)
- Completata fase 3F sound (src/sound.rs): sintesi PCM pura (noise burst, tone, sweep) + rodio 0.23 (API nuova: DeviceSinkBuilder/Player/detach, niente piu OutputStream/Sink); passi while walking, rotture, posizionamento, cibo, pig hurt/death; muto graceful se nessun device; cargo check OK, smoke run 8s OK (commit a38ba49)
- Completata fase 3G block light/torce: array block_light per chunk (0-15), propagate_light BFS (-1 per passo, blocchi opachi bloccano), Torch emette 14; lista torce in World con place/remove; refresh_light azzera cube +-15 e risemina torce entro 28; mesher world-aware (neighbor in coordinate globali) risolve buchi ai confini chunk e a y=15 + shading facce con block light; Item::Torch in inventario; 3 unit test; cargo test OK, smoke run 8s OK (commit 79e4e71)
- Completata fase 4A salvataggio/caricamento (src/save.rs): bincode su saves/world.rustcraft (gitignored), chunk flat u8 + luce + torce + player/camera/spawn/world_time/sopravvivenza/inventario; autosave 30 s + save su CloseRequested + load all'avvio se il file esiste; version check e validazione lunghezze; fix collisione player: is_opaque (la torcia non e' solida); 3 unit test (2 save + 1 app roundtrip); cargo test 6/6 OK, smoke run 8s OK (commit 86143eb)
- Creati CLAUDE.md e AGENTS.md alla radice (comandi, convenzioni, decisioni non ovvie, trappole)
- Completata fase 4B menu completo (src/ui.rs): font pixel 5x7 a tabella di bit (un quad per run di pixel), mesh menu in NDC sulla pipeline HUD; scena MainMenu/Playing/Paused; bottoni main menu (Sopravvivenza/Creativa/Continua-se-save/Esci) con hover, menu pausa (Riprendi/Torna al menu/Esci) su Esc; puntatore visibile nei menu, mouse look solo in gioco; modalita Creativa (volo spazio/shift, niente fame/danni, HUD senza cuori/fame); avvio ora parte dal menu (niente piu load all'avvio); CloseRequested salva solo se il mondo e' in gioco/pausa (evita sovrascritture col mondo vuoto); 4 unit test nuovi; cargo test 12/12 OK, smoke run 8s OK