//! Banco de rendimiento (`CRIPTA_BENCH=1`).
//!
//! Dibuja una escena de combate real durante unos segundos con vsync
//! desactivado y deja las métricas en `qa/bench.txt`, para comprobar que el
//! post-proceso no se come los fotogramas.

use macroquad::prelude::*;

use crate::audio::Sfx;
use crate::game::{Game, View};
use crate::post::PostFx;
use crate::sprites::{Sprites, VH, VW};
use crate::ui::UiFonts;

pub async fn run(
    game: &mut Game,
    sprites: &Sprites,
    fonts: &UiFonts,
    target: &RenderTarget,
    post: &PostFx,
    sfx: &mut Sfx,
) {
    let frames = std::env::var("CRIPTA_BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(900)
        .max(30);
    let warmup = 60u32;
    crate::prepare_shot(game, "combat");

    let sw = screen_width();
    let sh = screen_height();
    let scale = ((sw / VW).min(sh / VH)).max(0.01);
    let ox = (sw - VW * scale) * 0.5;
    let oy = (sh - VH * scale) * 0.5;
    game.view = View {
        scale,
        ox,
        oy,
        mx: -1000.0,
        my: -1000.0,
    };

    let mut samples = Vec::with_capacity(frames as usize);
    for i in 0..(frames + warmup) {
        let t0 = get_time();
        game.update(1.0 / 60.0, sfx);
        crate::draw_frame(game, sprites, fonts, target, post);
        next_frame().await;
        if i >= warmup {
            samples.push((get_time() - t0) as f32);
        }
    }

    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let avg = samples.iter().sum::<f32>() / samples.len().max(1) as f32;
    let pct = |p: f32| samples[((samples.len() - 1) as f32 * p).round() as usize];
    let text = format!(
        "resolucion: {}x{}\npost: {}\nframes: {}\nmedia: {:.2} ms ({:.0} fps)\np95: {:.2} ms\np99: {:.2} ms\nmejor: {:.2} ms\npeor: {:.2} ms\n",
        sw,
        sh,
        if post.enabled() { "si" } else { "no" },
        samples.len(),
        avg * 1000.0,
        1.0 / avg,
        pct(0.95) * 1000.0,
        pct(0.99) * 1000.0,
        samples[0] * 1000.0,
        samples[samples.len() - 1] * 1000.0,
    );
    let _ = std::fs::write("qa/bench.txt", text);
    std::process::exit(0);
}
