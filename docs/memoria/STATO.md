# Stato Progetto

## Corrente
- **Fase 0, 1, 2 (parziale) completate** ✅
- Repo: https://github.com/boomer934/rustcraft
- Language: Rust 1.97
- Stack: winit 0.30 + wgpu 22 + glam + serde + noise + image

## Ultimo aggiornamento
- 2026-12-17: fase 3F sound (sintesi PCM + rodio 0.23: passi, rotture, posizionamento, cibo, versi mob)

## Fasi completate
- Fase 0: setup, piano, memoria, skeleton, push GitHub
- Fase 1: chunk storage, mesher face-culling, world HashMap, renderer wgpu, camera FPS, fisica player
- Fase 2: raycast DDA, mouse look, break/place blocchi, hotbar + HUD
- Fase 3 (quasi): sopravvivenza, giorno/notte, sky light, terreno noise, mobs base, drop/interazione, sound

## Prossima fase
- Fase 3 residue: block light/torce (propagazione BFS)
- Poi Fase 4: menu, salvataggio mondo, performance, release

## Note tecniche
- wgpu 22: Surface<'static> via transmute; depth_write_enabled/depth_compare sono valori plain; request_device(descriptor, None)
- winit 0.30: PhysicalKey::Code(KeyCode::...); MouseWheel delta LineDelta(f32,f32); no cursor grab API → set_cursor_visible(false) + delta posizione
- HUD pipeline: shader hud_vs_main/hud_fs_main (NDC diretto), depth compare Always + no write, cull_mode None
- remesh_all() dopo ogni modifica mondo: lento ma funziona (TODO: cleanup selettivo buffer)
- rodio 0.23: niente piu OutputStream/Sink; DeviceSinkBuilder::open_default_sink() + Player::connect_new(&sink.mixer()) + append + detach(); SamplesBuffer::new richiede NonZero<u16>/NonZero<u32>