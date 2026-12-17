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
- [ ] Build release + test

## Blocker
- Nessuno