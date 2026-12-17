# Prossimi Passi

## Fase 3 - Sopravvivenza
- [x] Vita/fame/danno/morte/respawn (health bar HUD)
- [x] Ciclo giorno/notte (sky color + luce)
- [x] Illuminazione block light/torce (BFS propagazione + refresh zona, unit test)
- [x] Mobs base (spawn, AI wander, rendering, drop, interazione)
- [x] Suoni (step, break/place, cibo, versi mob) — ambient pending

## Fase 4 - Polish
- [x] Menu completo (main/pausa/selezione mondo/creazione) — opzioni e multi-slot rinviati
- [x] Salvataggio/caricamento mondo (bincode per chunk, autosave 30 s, load all'avvio)
- [x] Performance: re-mesh selettivo chunk dirty, buffer GPU keyed, unload distance (4C) — meshing su thread rinviato (opzionale)
- [x] Build release + test (opt-level 3 + LTO; exe ~7.7 MB; cargo test --release 16/16; smoke release OK)

## Fase 5 - Content
- [x] Alberi nel world generation (tronco + chiome, densita' noise, border-safe) — 5A
- [x] Crafting grid (2x2/3x3) + recipes — 5B (logica shaped) + 5C (UI slot/output)
- [x] Furnace base — 5E (3 ricette: sabbia->vetro, legno->carbone, carne->cotta; fuel legno 8s/tavole 2s/carbone 12s; UI pannello right-click)
- [x] Biomi/caverne — 5D (desert/prateria + caverne noise 3D)
- [x] Fluidi (acqua/lava, flow simulato) — 5F (caverne allagate, flow a passo fisso, nuoto; danno lava/secchi/luce lava rinviati)

## Blocker
- Nessuno