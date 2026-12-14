//! Dirección de arte pixel art de CRIPTA.
//!
//! Todo se dibuja en la resolución virtual de 480x270 con coordenadas
//! redondeadas a píxel entero y una paleta fija de 71 colores (las mismas
//! rampas que los conceptos de `docs/arte`). El mundo usa losas biseladas de
//! 32x32, muro de ladrillo, círculo ritual y props grandes con luz cálida.

use macroquad::prelude::*;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub const VOID: Color = rgb(7, 6, 12);
pub const GROUT: Color = rgb(16, 13, 26);
pub const STONE0: Color = rgb(37, 31, 56);
pub const STONE1: Color = rgb(47, 40, 68);
pub const STONE2: Color = rgb(57, 49, 81);
pub const STONE3: Color = rgb(68, 59, 95);
pub const STONE_HI: Color = rgb(88, 76, 116);
pub const STONE_LO: Color = rgb(24, 20, 38);
pub const STEEL0: Color = rgb(52, 58, 76);
pub const STEEL1: Color = rgb(85, 93, 115);
pub const STEEL2: Color = rgb(124, 134, 158);
pub const MOSS0: Color = rgb(31, 57, 51);
pub const MOSS1: Color = rgb(52, 92, 78);
pub const MOSS2: Color = rgb(79, 128, 104);
pub const GOLD0: Color = rgb(104, 70, 26);
pub const GOLD1: Color = rgb(163, 110, 38);
pub const GOLD2: Color = rgb(217, 165, 74);
pub const GOLD3: Color = rgb(242, 201, 107);
pub const GOLD4: Color = rgb(255, 233, 168);
pub const TEAL0: Color = rgb(13, 63, 64);
pub const TEAL1: Color = rgb(25, 118, 114);
pub const TEAL2: Color = rgb(63, 214, 192);
pub const TEAL3: Color = rgb(140, 244, 226);
pub const VIOLET0: Color = rgb(41, 29, 71);
pub const VIOLET1: Color = rgb(77, 51, 131);
pub const VIOLET2: Color = rgb(139, 92, 246);
pub const VIOLET3: Color = rgb(190, 160, 255);
// Losa de pizarra violeta del suelo: la misma rampa que los conceptos.
pub const SLATE0: Color = rgb(41, 29, 71);
pub const SLATE1: Color = rgb(52, 41, 85);
pub const SLATE2: Color = rgb(64, 51, 100);
pub const SLATE3: Color = rgb(79, 64, 116);
pub const SLATE_HI: Color = rgb(108, 91, 148);
pub const SLATE_LO: Color = rgb(28, 20, 50);
pub const SLATE_GROUT: Color = rgb(24, 18, 40);
pub const BLOOD0: Color = rgb(72, 23, 29);
pub const BLOOD1: Color = rgb(126, 37, 43);
pub const BLOOD2: Color = rgb(199, 67, 60);
pub const BLOOD3: Color = rgb(235, 110, 92);
pub const BONE0: Color = rgb(149, 139, 123);
pub const BONE1: Color = rgb(201, 190, 168);
pub const BONE2: Color = rgb(242, 234, 216);
pub const EMBER0: Color = rgb(255, 118, 38);
pub const EMBER1: Color = rgb(255, 190, 90);
pub const EMBER2: Color = rgb(255, 240, 180);
pub const INK: Color = rgb(10, 8, 18);

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

/// Charco de luz suave con la textura radial de `Sprites`, para que las
/// antorchas y el santuario iluminen de verdad en vez de dejar óvalos planos.
pub fn draw_glow(tex: &Texture2D, x: f32, y: f32, w: f32, h: f32, color: Color, strength: f32) {
    draw_texture_ex(
        tex,
        x - w * 0.5,
        y - h * 0.5,
        rgba(color, strength * color.a),
        DrawTextureParams {
            dest_size: Some(vec2(w, h)),
            ..Default::default()
        },
    );
}

fn rgba(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

/// Ruido determinista y barato para variar losas, ladrillos y adornos.
pub fn hash(seed: u32, a: u32, b: u32) -> f32 {
    let mut h = seed
        .wrapping_mul(374_761_393)
        .wrapping_add(a.wrapping_mul(668_265_263))
        .wrapping_add(b.wrapping_mul(2_147_483_647));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

fn px(x: f32, y: f32, color: Color) {
    draw_rectangle(x.floor(), y.floor(), 1.0, 1.0, color);
}

/// Línea de píxeles (Bresenham entero) para estrellas, grietas y símbolos rúnicos.
fn pixel_line(x0: f32, y0: f32, x1: f32, y1: f32, color: Color) {
    let mut x = x0.floor() as i32;
    let mut y = y0.floor() as i32;
    let tx = x1.floor() as i32;
    let ty = y1.floor() as i32;
    let dx = (tx - x).abs();
    let dy = -(ty - y).abs();
    let sx = if x < tx { 1 } else { -1 };
    let sy = if y < ty { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        draw_rectangle(x as f32, y as f32, 1.0, 1.0, color);
        if x == tx && y == ty {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Aro de píxeles (sin suavizado) muestreando la circunferencia.
fn pixel_ring(cx: f32, cy: f32, radius: f32, color: Color, thick: f32) {
    let steps = ((radius * 6.5) as i32).clamp(16, 720);
    for i in 0..steps {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        let x = cx + a.cos() * radius;
        let y = cy + a.sin() * radius;
        draw_rectangle(x.floor(), y.floor(), thick, thick, color);
    }
}

/// Aro discontinuo: pequeños trazos separados por huecos.
fn dashed_ring(cx: f32, cy: f32, radius: f32, color: Color, on: i32, off: i32) {
    let steps = ((radius * 6.5) as i32).clamp(16, 720);
    for i in 0..steps {
        if (i % (on + off)) >= on {
            continue;
        }
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        px(cx + a.cos() * radius, cy + a.sin() * radius, color);
    }
}

/// Fondo del abismo: vacío azul-violeta con polvo de estrellas parpadeante.
pub fn draw_backdrop(time: f32, floor: u32) {
    draw_rectangle(0.0, 0.0, 480.0, 270.0, VOID);
    // Franjas de vacío cada vez más oscuras hacia arriba.
    for i in 0..6 {
        let y = i as f32 * 8.0;
        draw_rectangle(0.0, y, 480.0, 8.0, alpha(VIOLET0, 0.05));
    }
    for i in 0..34u32 {
        let x = hash(floor, i, 1) * 480.0;
        let y = hash(floor, i, 2) * 270.0;
        let tw = 0.5 + (time * 1.3 + i as f32 * 0.7).sin() * 0.5;
        let c = if i % 5 == 0 { TEAL3 } else if i % 3 == 0 { VIOLET3 } else { BONE2 };
        px(x, y, alpha(c, 0.10 + tw * 0.35));
        if i % 7 == 0 {
            px(x - 1.0, y, alpha(c, 0.12));
            px(x + 1.0, y, alpha(c, 0.12));
        }
    }
}

/// Suelo de losas de 32x32 con bisel, brillos, grietas y runas dispersas.
pub fn draw_floor(l: f32, r: f32, t: f32, b: f32, seed: u32, accent: Color, boss: bool) {
    draw_rectangle(l, t, r - l, b - t, SLATE_GROUT);
    let tile = 32.0;
    let rows = ((b - t) / tile).ceil() as u32;
    let cols = ((r - l) / tile).ceil() as u32;
    for row in 0..rows {
        for col in 0..cols {
            let x = l + col as f32 * tile;
            let y = t + row as f32 * tile;
            let w = tile.min(r - x).floor();
            let h = tile.min(b - y).floor();
            if w < 3.0 || h < 3.0 {
                continue;
            }
            let n = hash(seed, row * 31 + 7, col * 17 + 3);
            let n2 = hash(seed, row * 13 + 1, col * 29 + 5);
            // Rampa violeta saturada: la losa media manda y las variantes
            // claras y oscuras rompen la repetición.
            let mut base = match (n * 12.0) as u32 {
                0..=1 => SLATE0,
                2..=5 => SLATE1,
                6..=9 => SLATE2,
                _ => SLATE3,
            };
            if boss {
                base = mix(base, VIOLET0, 0.30);
            }
            // Cara de la losa.
            draw_rectangle(x + 1.0, y + 1.0, w - 2.0, h - 2.0, base);
            // Bisel: luz arriba/izquierda, sombra abajo/derecha.
            let hi = mix(base, SLATE_HI, 0.60);
            let lo = mix(base, SLATE_LO, 0.85);
            draw_rectangle(x + 1.0, y + 1.0, w - 2.0, 1.0, hi);
            draw_rectangle(x + 1.0, y + 1.0, 1.0, h - 2.0, alpha(hi, 0.72));
            draw_rectangle(x + 1.0, y + h - 2.0, w - 2.0, 1.0, lo);
            draw_rectangle(x + w - 2.0, y + 1.0, 1.0, h - 2.0, lo);
            // Desgaste y manchas dentro de la losa: rompen el color plano.
            if w > 10.0 && h > 10.0 {
                let lx = x + 3.0 + hash(seed, row + 11, col + 41) * (w - 11.0);
                let ly = y + 3.0 + hash(seed, row + 43, col + 13) * (h - 11.0);
                let lw = 3.0 + hash(seed, row + 61, col + 23) * 5.0;
                let lh = 1.0 + hash(seed, row + 71, col + 31) * 2.0;
                draw_rectangle(lx, ly, lw, lh, alpha(hi, 0.30));
                draw_rectangle(lx, ly, 1.0, lh, alpha(SLATE_HI, 0.45));
                let dx = x + 4.0 + hash(seed, row + 83, col + 53) * (w - 12.0);
                let dy = y + 8.0 + hash(seed, row + 97, col + 67) * (h - 13.0);
                draw_rectangle(
                    dx,
                    dy,
                    2.0 + hash(seed, row + 17, col + 89) * 3.0,
                    1.0,
                    alpha(lo, 0.55),
                );
            }
            // Brillo de esquina: la marca de luz de las losas del concepto.
            if n > 0.50 && w > 8.0 && h > 8.0 {
                draw_rectangle(x + 2.0, y + 2.0, w * 0.36, 1.0, alpha(SLATE_HI, 0.42));
                draw_rectangle(x + 2.0, y + 2.0, 1.0, h * 0.28, alpha(SLATE_HI, 0.28));
                draw_rectangle(x + 2.0, y + 3.0, 2.0, 1.0, alpha(SLATE_HI, 0.62));
                draw_rectangle(x + 3.0, y + 2.0, 1.0, 2.0, alpha(SLATE_HI, 0.62));
            }
            // Grietas quebradas.
            if n2 > 0.80 && w > 12.0 && h > 12.0 {
                let mut cx = x + 5.0 + hash(seed, row, col + 90) * (w - 14.0);
                let mut cy = y + 5.0 + hash(seed, row + 90, col) * (h - 14.0);
                for s in 0..3u32 {
                    let ang = hash(seed, row + s * 7, col + s * 11) * std::f32::consts::TAU;
                    let len = 3.0 + hash(seed, row + s, col + s) * 5.0;
                    let nx = (cx + ang.cos() * len).clamp(x + 2.0, x + w - 3.0);
                    let ny = (cy + ang.sin() * len * 0.7).clamp(y + 2.0, y + h - 3.0);
                    pixel_line(cx, cy, nx, ny, alpha(SLATE_LO, 0.95));
                    pixel_line(cx, cy + 1.0, nx, ny + 1.0, alpha(SLATE_HI, 0.30));
                    cx = nx;
                    cy = ny;
                }
            }
            // Musgo en esquinas y juntas.
            if n2 < 0.16 && w > 10.0 && h > 10.0 {
                let mx = x + 2.0 + hash(seed, row + 40, col) * (w - 10.0);
                let my = y + h - 6.0 - hash(seed, row, col + 40) * 4.0;
                draw_rectangle(mx, my, 4.0, 2.0, MOSS0);
                draw_rectangle(mx + 1.0, my - 1.0, 2.0, 2.0, MOSS1);
                px(mx + 4.0, my + 1.0, MOSS0);
                px(mx + 2.0, my - 2.0, MOSS2);
            }
            // Runa cuadrada dorada o teal, muy tenue.
            if n > 0.86 && w > 14.0 && h > 14.0 {
                let rx = x + (w * 0.5).floor() - 2.0;
                let ry = y + (h * 0.5).floor() - 2.0;
                let rune = if n > 0.93 { accent } else { GOLD1 };
                draw_rectangle(rx, ry, 5.0, 1.0, alpha(rune, 0.55));
                draw_rectangle(rx, ry + 4.0, 5.0, 1.0, alpha(rune, 0.55));
                draw_rectangle(rx, ry, 1.0, 5.0, alpha(rune, 0.55));
                draw_rectangle(rx + 4.0, ry, 1.0, 5.0, alpha(rune, 0.55));
                px(rx + 2.0, ry + 2.0, alpha(GOLD2, 0.55));
            }
        }
    }
    // Motas de brillo frío salteadas: la piedra pulida devuelve la luz.
    for i in 0..8u32 {
        let gx = l + 8.0 + hash(seed, i, 211) * (r - l - 16.0);
        let gy = t + 8.0 + hash(seed, i, 213) * (b - t - 16.0);
        px(gx, gy, alpha(SLATE_HI, 0.35 + 0.30 * hash(seed, i, 215)));
    }
    // Sombra de contacto bajo los muros y junto al borde superior.
    draw_rectangle(l, t, r - l, 2.0, alpha(VOID, 0.35));
    draw_rectangle(l, t, 1.0, b - t, alpha(VOID, 0.30));
    draw_rectangle(r - 1.0, t, 1.0, b - t, alpha(VOID, 0.30));
    draw_rectangle(l, b - 1.0, r - l, 1.0, alpha(VOID, 0.25));
}

/// Muro de ladrillo: banda superior, muros laterales y zócalo inferior.
pub fn draw_walls(l: f32, r: f32, t: f32, b: f32, seed: u32, boss: bool, accent: Color) {
    let top_y = 35.0;
    let tint = if boss { VIOLET0 } else { SLATE1 };
    let brick_a = mix(SLATE0, tint, if boss { 0.45 } else { 0.20 });
    let brick_b = mix(SLATE1, tint, if boss { 0.40 } else { 0.16 });
    let brick_c = mix(SLATE0, STONE_LO, if boss { 0.20 } else { 0.42 });
    let mortar = mix(GROUT, VOID, 0.35);

    // --- Banda superior de ladrillo ---
    draw_rectangle(l - 11.0, top_y, (r - l) + 22.0, t - top_y, GROUT);
    let row_h: f32 = 7.0;
    let brick_w: f32 = 22.0;
    let mut row = 0u32;
    let mut y = top_y;
    while y < t - 0.5 {
        let h = row_h.min(t - y);
        let off = if row % 2 == 0 { 0.0 } else { brick_w * 0.5 };
        let mut x = l - 11.0 - off;
        let mut col = 0u32;
        while x < r + 11.0 {
            let bx0 = x.max(l - 11.0);
            let bx1 = (x + brick_w - 1.0).min(r + 11.0);
            if bx1 > bx0 {
                let n = hash(seed, row + 3, col + 17);
                let face = match (n * 10.0) as u32 {
                    0..=3 => brick_a,
                    4..=7 => brick_b,
                    _ => brick_c,
                };
                draw_rectangle(bx0, y + 1.0, bx1 - bx0, (h - 1.5).max(1.0), face);
                draw_rectangle(
                    bx0,
                    y + 1.0,
                    bx1 - bx0,
                    1.0,
                    alpha(mix(face, SLATE_HI, 0.65), 0.85),
                );
                draw_rectangle(bx0, y + h - 1.0, bx1 - bx0, 1.0, alpha(VOID, 0.45));
            }
            x += brick_w;
            col += 1;
        }
        y += row_h;
        row += 1;
    }
    // Remate dorado sobre el muro.
    draw_rectangle(l - 11.0, top_y, (r - l) + 22.0, 1.0, alpha(GOLD1, 0.55));

    // --- Muros laterales ---
    for side in 0..2 {
        let x0 = if side == 0 { l - 11.0 } else { r };
        let x1 = x0 + 11.0;
        if x1 <= l || x0 >= r {
            // En salas que ocupan todo el ancho el muro lateral queda fuera.
        }
        draw_rectangle(x0, top_y, 11.0, (b - top_y) + 10.0, GROUT);
        let mut yy = top_y;
        let mut rr = 0u32;
        while yy < b + 8.0 {
            let h = 9.0_f32.min(b + 9.0 - yy);
            let n = hash(seed, rr + 71, side as u32 + 5);
            let face = if n > 0.5 { brick_a } else { brick_c };
            draw_rectangle(x0 + 1.0, yy + 1.0, 9.0, (h - 1.5).max(1.0), face);
            draw_rectangle(x0 + 1.0, yy + 1.0, 9.0, 1.0, alpha(mix(face, STONE_HI, 0.45), 0.70));
            let jx = if rr % 2 == 0 { x0 + 5.0 } else { x0 + 9.0 };
            draw_rectangle(jx, yy + 1.0, 1.0, (h - 2.0).max(1.0), mortar);
            yy += 9.0;
            rr += 1;
        }
        draw_rectangle(x0, top_y, 1.0, (b - top_y) + 10.0, alpha(GOLD1, 0.45));
        draw_rectangle(x0 + 10.0, top_y, 1.0, (b - top_y) + 10.0, alpha(VOID, 0.55));
    }

    // --- Zócalo inferior ---
    let bot_y = b;
    let bot_h = (238.0 - b).clamp(0.0, 11.0);
    if bot_h > 2.0 {
        draw_rectangle(l - 11.0, bot_y, (r - l) + 22.0, bot_h, GROUT);
        let mut x = l - 11.0;
        let mut col = 0u32;
        while x < r + 11.0 {
            let w = 24.0_f32.min(r + 11.0 - x);
            let n = hash(seed, 201, col);
            let face = if n > 0.5 { brick_a } else { brick_c };
            draw_rectangle(x + 1.0, bot_y + 1.0, (w - 1.5).max(1.0), bot_h - 2.0, face);
            draw_rectangle(x + 1.0, bot_y + 1.0, (w - 1.5).max(1.0), 1.0, alpha(mix(face, STONE_HI, 0.4), 0.6));
            x += 24.0;
            col += 1;
        }
        draw_rectangle(l - 11.0, bot_y, (r - l) + 22.0, 1.0, alpha(VOID, 0.60));
    }

    // Filete interior dorado alrededor del suelo y acento de la sala.
    draw_rectangle(l - 11.0, top_y, (r - l) + 22.0, 1.0, alpha(GOLD0, 0.65));
    draw_rectangle(l, t, r - l, 1.0, alpha(accent, 0.42));
}

/// Círculo ritual central: aros dorados, estrella teal, rombo y runas.
pub fn draw_ritual(cx: f32, cy: f32, rad: f32, time: f32, accent: Color, boss: bool) {
    let pulse = 0.80 + (time * 1.6).sin() * 0.20;
    // Halo de suelo bajo el círculo: tres capas para que se note la luz.
    draw_ellipse(cx, cy, rad * 1.55, rad * 1.45, 0.0, alpha(TEAL0, 0.10));
    draw_ellipse(cx, cy, rad * 1.22, rad * 1.18, 0.0, alpha(GOLD1, 0.05));
    draw_ellipse(cx, cy, rad * 1.05, rad * 1.05, 0.0, alpha(VIOLET0, 0.30));
    draw_ellipse(cx, cy, rad * 0.86, rad * 0.86, 0.0, alpha(TEAL1, 0.07 + 0.04 * pulse));
    if boss {
        draw_ellipse(cx, cy, rad * 0.78, rad * 0.78, 0.0, alpha(BLOOD0, 0.28));
    }
    // Aros exteriores dorados.
    pixel_ring(cx, cy, rad, alpha(GOLD2, 0.80 + 0.20 * pulse), 2.4);
    pixel_ring(cx, cy, rad - 2.0, alpha(GOLD0, 0.95), 1.2);
    pixel_ring(cx, cy, rad * 0.88, alpha(TEAL1, 0.90), 1.2);
    pixel_ring(cx, cy, rad * 0.84, alpha(TEAL2, 0.25 * pulse), 0.8);
    dashed_ring(cx, cy, rad * 0.80, alpha(GOLD1, 0.80), 3, 4);

    // Pentagrama interior (estrella de cinco puntas) en teal.
    let star_r = rad * 0.74;
    let mut pts = [vec2(0.0, 0.0); 5];
    for (k, p) in pts.iter_mut().enumerate() {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 5.0
            + (time * 0.04).sin() * 0.02;
        *p = vec2(cx + a.cos() * star_r, cy + a.sin() * star_r);
    }
    for k in 0..5 {
        let a = pts[k];
        let b = pts[(k + 2) % 5];
        pixel_line(a.x, a.y, b.x, b.y, alpha(TEAL2, 0.58));
        pixel_line(a.x + 0.7, a.y + 0.7, b.x + 0.7, b.y + 0.7, alpha(TEAL1, 0.42));
        if k == 0 {
            pixel_line(a.x, a.y, b.x, b.y, alpha(TEAL3, 0.28));
        }
    }
    // Pentágono de puntos dorados.
    for k in 0..5 {
        let a = pts[k];
        let b = pts[(k + 1) % 5];
        let steps = 14;
        for s in 0..steps {
            if s % 2 == 0 {
                let tt = s as f32 / steps as f32;
                px(a.x + (b.x - a.x) * tt, a.y + (b.y - a.y) * tt, alpha(GOLD2, 0.50));
            }
        }
        draw_rectangle((a.x - 1.0).floor(), (a.y - 1.0).floor(), 2.0, 2.0, GOLD3);
    }

    // Rombo central con gema.
    let dr = (rad * 0.26).max(6.0);
    let dia = [vec2(cx, cy - dr), vec2(cx + dr, cy), vec2(cx, cy + dr), vec2(cx - dr, cy)];
    for k in 0..4 {
        pixel_line(dia[k].x, dia[k].y, dia[(k + 1) % 4].x, dia[(k + 1) % 4].y, alpha(GOLD3, 0.95));
        pixel_line(dia[k].x, dia[k].y + 1.0, dia[(k + 1) % 4].x, dia[(k + 1) % 4].y + 1.0, alpha(GOLD1, 0.55));
    }
    let inner = dr * 0.58;
    let dia2 = [vec2(cx, cy - inner), vec2(cx + inner, cy), vec2(cx, cy + inner), vec2(cx - inner, cy)];
    draw_triangle(dia2[0], dia2[1], dia2[2], alpha(TEAL0, 0.95));
    draw_triangle(dia2[0], dia2[2], dia2[3], alpha(TEAL1, 0.85));
    for k in 0..4 {
        pixel_line(dia2[k].x, dia2[k].y, dia2[(k + 1) % 4].x, dia2[(k + 1) % 4].y, alpha(TEAL2, 0.85));
    }
    draw_rectangle((cx - 1.0).floor(), (cy - 1.0).floor(), 2.0, 2.0, alpha(GOLD4, 0.70 + pulse * 0.30));

    // Runas alrededor del aro.
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::TAU / 12.0 + time * 0.05;
        let rr = rad + 6.0;
        let rx = (cx + a.cos() * rr).floor();
        let ry = (cy + a.sin() * rr).floor();
        let on = 0.45 + 0.35 * (time * 2.0 + k as f32).sin().abs();
        if k % 3 == 0 {
            draw_rectangle(rx - 1.0, ry - 1.0, 4.0, 4.0, alpha(GOLD1, 0.8 * on));
            draw_rectangle(rx, ry, 2.0, 2.0, alpha(GOLD4, on));
        } else if k % 3 == 1 {
            px(rx, ry, alpha(TEAL2, on));
            px(rx + 2.0, ry, alpha(TEAL1, on));
            px(rx + 1.0, ry + 2.0, alpha(TEAL1, on));
        } else {
            draw_rectangle(rx, ry, 2.0, 2.0, alpha(GOLD2, 0.65 * on));
        }
    }

    // Chispas ascendentes.
    for i in 0..7u32 {
        let ph = (time * 0.22 + i as f32 * 0.19) % 1.0;
        let a = i as f32 * 1.7 + ph * 0.6;
        let rr = rad * (0.35 + hash(i + 3, i, 9) * 0.6);
        let sx = cx + a.cos() * rr;
        let sy = cy + a.sin() * rr * 0.55 - ph * 14.0;
        let c = if i % 2 == 0 { EMBER1 } else { TEAL3 };
        px(sx, sy, alpha(c, (1.0 - ph) * 0.85));
    }
    let _ = accent;
}

/// Brasero de pie: pie de hierro, cuenco oscuro de bronce y una llama alta
/// que proyecta un charco de luz cálido amplio sobre las losas.
pub fn draw_brazier(x: f32, y: f32, time: f32, phase: f32, size: f32, glow: &Texture2D) {
    let x = x.floor();
    let y = y.floor();
    let s = size.clamp(0.8, 1.6);
    let flick = 0.85 + (time * 8.0 + phase).sin() * 0.15;
    let sway = (time * 5.0 + phase * 1.7).sin() * 0.9;

    // Luz: charco ancho y suave en el suelo y un halo tibio corto sobre la
    // llama. Nada de discos neón alrededor del cuenco.
    draw_glow(glow, x, y + 9.0 * s, 150.0 * s, 56.0 * s, EMBER0, 0.62);
    draw_glow(glow, x, y + 6.0 * s, 66.0 * s, 28.0 * s, EMBER0, 0.70);
    draw_glow(glow, x, y - 5.0 * s, 34.0 * s, 30.0 * s, EMBER1, 0.28);

    // Pie: basa de piedra y fuste de hierro.
    draw_rectangle(x - 3.0 * s, y + 8.0 * s, 7.0 * s, 2.0 * s, STONE_LO);
    draw_rectangle(x - 2.0 * s, y + 7.0 * s, 5.0 * s, 1.0, alpha(STONE2, 0.85));
    draw_rectangle(x - 1.0 * s, y + 3.0 * s, 3.0 * s, 5.0 * s, GOLD0);
    draw_rectangle(x - 1.0 * s, y + 3.0 * s, 1.0, 5.0 * s, alpha(GOLD1, 0.75));

    // Cuenco: copa ancha de bronce oscuro con filo iluminado.
    let r = 7.0 * s;
    draw_rectangle(x - r, y - 2.4 * s, r * 2.0, 2.6 * s, mix(GOLD0, VOID, 0.30));
    draw_rectangle(x - r + 1.0, y + 0.2 * s, r * 2.0 - 2.0, 1.2 * s, mix(GOLD0, VOID, 0.55));
    draw_rectangle(x - r + 2.5, y + 1.3 * s, r * 2.0 - 5.0, 1.0 * s, mix(GOLD0, VOID, 0.70));
    draw_rectangle(x - r, y - 2.4 * s, r * 2.0, 1.0, GOLD1);
    draw_rectangle(x - r - 1.0, y - 2.4 * s, 1.5, 3.0 * s, alpha(GOLD2, 0.85));
    draw_rectangle(x + r - 0.5, y - 2.4 * s, 1.5, 3.0 * s, alpha(GOLD0, 0.95));
    // Interior oscuro, brasas y un par de ascuas vivas.
    draw_rectangle(x - r + 1.5, y - 3.2 * s, r * 2.0 - 3.0, 1.2 * s, GROUT);
    draw_rectangle(x - r + 2.5, y - 3.3 * s, r * 2.0 - 5.0, 1.0, BLOOD1);
    draw_rectangle(x - 2.4 * s, y - 3.3 * s, 2.2 * s, 1.0, EMBER0);
    draw_rectangle(x + 0.8 * s, y - 3.3 * s, 1.4 * s, 1.0, EMBER1);

    // Llama: cuerpo ancho en la base que se afila en punta, con tres capas.
    let base = y - 3.4 * s;
    let h = (12.0 + 2.0 * flick) * s;
    let fx = x + sway * 0.6;
    // Capa exterior naranja.
    draw_rectangle(x - 4.4 * s, base - 4.0 * s, 8.8 * s, 4.2 * s, EMBER0);
    draw_rectangle(x - 3.4 * s, base - 7.6 * s, 6.8 * s, 3.8 * s, EMBER0);
    draw_rectangle(x - 2.2 * s + sway * 0.3, base - 10.4 * s, 4.4 * s, 3.0 * s, EMBER0);
    draw_rectangle(fx - 1.0 * s, base - h, 2.0 * s, h - 10.4 * s, EMBER0);
    // Lenguas laterales.
    draw_rectangle(x - 5.6 * s, base - 5.0 * s, 1.4 * s, 3.0 * s, EMBER0);
    draw_rectangle(x + 4.4 * s, base - 6.6 * s, 1.4 * s, 2.4 * s, EMBER0);
    // Capa media dorada.
    draw_rectangle(x - 2.8 * s, base - 4.5 * s, 5.6 * s, 4.5 * s, EMBER1);
    draw_rectangle(x - 2.0 * s, base - 7.8 * s, 4.0 * s, 3.4 * s, EMBER1);
    draw_rectangle(fx - 0.8 * s, base - 10.6 * s, 1.6 * s, 3.0 * s, EMBER1);
    // Núcleo claro junto a las brasas.
    draw_rectangle(x - 1.4 * s, base - 3.6 * s, 2.8 * s, 3.4 * s, EMBER2);

    // Chispas.
    for i in 0..4u32 {
        let ph = (time * 0.50 + phase * 0.13 + i as f32 * 0.27) % 1.0;
        let sx = x + ((time * 2.0 + i as f32 * 2.3).sin()) * (2.0 + ph * 5.0) * s;
        let sy = base - h - 1.0 - ph * 18.0 * s;
        px(sx, sy, alpha(if i % 2 == 0 { EMBER1 } else { EMBER0 }, (1.0 - ph) * 0.85));
    }
}

/// Columna de piedra de la sala: basa, fuste acanalado y capitel con filo
/// dorado. Da volumen a los obstáculos, que antes eran losas grises planas.
pub fn draw_pillar(x: f32, y: f32, time: f32) {
    let x = x.floor();
    let y = y.floor();
    let sway = (time * 0.6 + x * 0.01).sin() * 0.2;
    let _ = sway;

    // Basa.
    draw_rectangle(x - 8.0, y - 1.0, 16.0, 3.0, SLATE_LO);
    draw_rectangle(x - 8.0, y - 1.0, 16.0, 1.0, SLATE2);
    draw_rectangle(x - 6.0, y - 4.0, 12.0, 3.0, SLATE1);
    draw_rectangle(x - 6.0, y - 4.0, 12.0, 1.0, SLATE_HI);
    // Fuste con acanaladuras.
    draw_rectangle(x - 5.0, y - 26.0, 10.0, 22.0, SLATE1);
    draw_rectangle(x - 5.0, y - 26.0, 2.0, 22.0, SLATE2);
    draw_rectangle(x - 5.0, y - 26.0, 1.0, 22.0, alpha(SLATE_HI, 0.80));
    draw_rectangle(x + 3.0, y - 26.0, 2.0, 22.0, SLATE_LO);
    draw_rectangle(x - 2.0, y - 24.0, 1.0, 18.0, alpha(SLATE_LO, 0.80));
    draw_rectangle(x + 1.0, y - 24.0, 1.0, 18.0, alpha(SLATE_LO, 0.65));
    // Grietas y musgo.
    pixel_line(x - 3.0, y - 20.0, x - 1.0, y - 15.0, alpha(SLATE_LO, 0.9));
    pixel_line(x - 1.0, y - 15.0, x + 1.0, y - 13.0, alpha(SLATE_LO, 0.7));
    draw_rectangle(x - 4.0, y - 7.0, 2.0, 1.0, MOSS0);
    draw_rectangle(x + 2.0, y - 9.0, 1.0, 1.0, MOSS1);
    // Capitel.
    draw_rectangle(x - 6.0, y - 30.0, 12.0, 4.0, SLATE2);
    draw_rectangle(x - 7.0, y - 33.0, 14.0, 3.0, SLATE2);
    draw_rectangle(x - 7.0, y - 33.0, 14.0, 1.0, SLATE_HI);
    draw_rectangle(x - 6.0, y - 30.0, 12.0, 1.0, alpha(GOLD1, 0.85));
    draw_rectangle(x - 6.0, y - 29.0, 12.0, 1.0, alpha(SLATE_LO, 0.85));
    // Remate: una pequeña losa más clara.
    draw_rectangle(x - 4.0, y - 35.0, 8.0, 2.0, SLATE3);
    draw_rectangle(x - 4.0, y - 35.0, 8.0, 1.0, alpha(SLATE_HI, 0.9));
}

/// Estandarte colgado con una llave dorada, como en los conceptos.
pub fn draw_banner(x: f32, y_top: f32, len: f32, accent: Color, time: f32) {
    let x = x.floor();
    let y_top = y_top.floor();
    let sway = (time * 1.4 + x * 0.07).sin() * 0.6;
    // Barra dorada.
    draw_rectangle(x - 8.0, y_top, 17.0, 1.0, GOLD2);
    draw_rectangle(x - 9.0, y_top - 1.0, 2.0, 3.0, GOLD3);
    draw_rectangle(x + 8.0, y_top - 1.0, 2.0, 3.0, GOLD3);
    // Tela.
    let cloth = mix(BLOOD1, accent, 0.28);
    let cloth_d = mix(BLOOD0, accent, 0.22);
    let top = y_top + 1.0;
    draw_rectangle(x - 6.0, top, 12.0, len, cloth);
    draw_rectangle(x - 6.0, top, 2.0, len, alpha(cloth_d, 0.95));
    draw_rectangle(x + 4.0, top, 2.0, len, alpha(cloth_d, 0.95));
    // Punta en cola de golondrina.
    draw_triangle(
        vec2(x - 6.0, top + len),
        vec2(x + 6.0, top + len),
        vec2(x + sway, top + len + 5.0),
        VOID,
    );
    draw_rectangle(x - 6.0, top, 12.0, 1.0, GOLD1);
    // Emblema de llave.
    if len >= 12.0 {
        let ky = top + (len * 0.34).floor();
        draw_circle_lines(x, ky, 2.4, 1.0, GOLD2);
        draw_rectangle(x, ky + 2.0, 1.0, 6.0, GOLD2);
        draw_rectangle(x + 1.0, ky + 6.0, 2.0, 1.0, GOLD2);
        draw_rectangle(x + 1.0, ky + 4.0, 1.0, 1.0, GOLD2);
        px(x, ky - 1.0, GOLD4);
    }
}

/// Medallón de piedra circular con runa, para el muro.
pub fn draw_medallion(x: f32, y: f32, seed: u32, time: f32) {
    let x = x.floor();
    let y = y.floor();
    draw_circle(x, y + 1.5, 8.0, alpha(VOID, 0.55));
    draw_circle(x, y, 8.0, STONE_LO);
    draw_circle(x, y, 7.0, STONE1);
    draw_circle_lines(x, y, 7.0, 1.0, STONE2);
    draw_circle_lines(x, y, 4.5, 0.8, alpha(STONE_HI, 0.55));
    let on = 0.55 + 0.3 * (time * 2.2 + seed as f32).sin().abs();
    let rune = if seed % 2 == 0 { GOLD2 } else { TEAL2 };
    if seed % 2 == 0 {
        pixel_line(x - 2.0, y, x + 2.0, y, alpha(rune, on));
        pixel_line(x, y - 3.0, x, y + 3.0, alpha(rune, on));
    } else {
        pixel_line(x - 2.0, y - 2.0, x + 2.0, y + 2.0, alpha(rune, on));
        pixel_line(x + 2.0, y - 2.0, x - 2.0, y + 2.0, alpha(rune, on));
    }
    px(x, y, alpha(GOLD4, on * 0.8));
}

/// Estante de piedra con pociones teal y un libro.
pub fn draw_potion_shelf(x: f32, y: f32, seed: u32, time: f32) {
    let x = x.floor();
    let y = y.floor();
    // Sombra.
    draw_rectangle(x - 10.0, y + 6.0, 20.0, 2.0, alpha(VOID, 0.55));
    // Cuerpo de piedra.
    draw_rectangle(x - 10.0, y - 1.0, 20.0, 7.0, STONE1);
    draw_rectangle(x - 10.0, y - 1.0, 20.0, 1.0, STONE2);
    draw_rectangle(x - 10.0, y + 4.0, 20.0, 1.0, STONE_LO);
    draw_rectangle_lines(x - 10.0, y - 1.0, 20.0, 7.0, 0.6, alpha(STONE_HI, 0.35));
    let on = 0.65 + 0.35 * (time * 2.6 + seed as f32).sin().abs();
    for k in 0..3u32 {
        let bx = x - 7.0 + k as f32 * 6.0;
        let is_book = hash(seed, k, 4) > 0.72;
        if is_book {
            draw_rectangle(bx, y - 6.0, 4.0, 5.0, mix(BLOOD1, VIOLET1, hash(seed, k, 5)));
            draw_rectangle(bx, y - 6.0, 4.0, 1.0, BONE1);
            draw_rectangle(bx + 3.0, y - 5.0, 1.0, 4.0, BONE0);
        } else {
            // Frasco teal con brillo.
            draw_rectangle(bx + 1.0, y - 3.0, 2.0, 2.0, BONE1);
            draw_rectangle(bx, y - 5.0, 4.0, 1.0, BONE0);
            draw_rectangle(bx, y - 2.0, 4.0, 3.0, TEAL1);
            draw_rectangle(bx, y - 2.0, 4.0, 1.0, alpha(TEAL2, 0.85));
            px(bx + 1.0, y - 1.0, alpha(TEAL3, on));
        }
    }
    // Halo teal muy leve.
    draw_ellipse(x, y - 2.0, 12.0, 6.0, 0.0, alpha(TEAL2, 0.05 * on));
}

/// Huesos y calaveras olvidadas en el suelo.
pub fn draw_bones(x: f32, y: f32, seed: u32) {
    let x = x.floor();
    let y = y.floor();
    let flip = if seed % 2 == 0 { 1.0 } else { -1.0 };
    draw_rectangle(x - 1.0, y + 1.0, 6.0, 1.0, alpha(VOID, 0.35));
    pixel_line(x - 4.0 * flip, y - 1.0, x + 4.0 * flip, y, BONE0);
    px(x - 5.0 * flip, y - 2.0, BONE1);
    px(x - 5.0 * flip, y, BONE1);
    px(x + 5.0 * flip, y - 1.0, BONE1);
    px(x + 5.0 * flip, y + 1.0, BONE1);
    // Calavera minimalista.
    draw_rectangle(x + 2.0, y - 5.0, 4.0, 3.0, BONE1);
    draw_rectangle(x + 2.0, y - 5.0, 4.0, 1.0, BONE2);
    px(x + 3.0, y - 4.0, VOID);
    draw_rectangle(x + 3.0, y - 2.0, 2.0, 1.0, BONE0);
}

/// Antorcha de muro con soporte dorado y luz cálida suave.
pub fn draw_wall_torch(x: f32, y: f32, time: f32, phase: f32, size: f32, glow: &Texture2D) {
    let x = x.floor();
    let y = y.floor();
    let s = size.clamp(0.8, 2.2);
    let flick = 0.85 + (time * 9.0 + phase).sin() * 0.15;
    draw_glow(glow, x, y + 5.0 * s, 96.0 * s, 48.0 * s, EMBER0, 0.85);
    draw_glow(glow, x, y + 1.0 * s, 42.0 * s, 30.0 * s, EMBER1, 0.85);
    // Soporte.
    draw_rectangle(x - 1.2 * s, y, 3.4 * s, 6.0 * s, GOLD1);
    draw_rectangle(x - 2.4 * s, y - 1.2 * s, 5.8 * s, 2.2 * s, GOLD2);
    draw_rectangle(x - 3.4 * s, y + 5.0 * s, 7.8 * s, 1.2 * s, GOLD0);
    // Llama.
    draw_rectangle(x - 1.2 * s, y - 4.5 * s, 3.2 * s, 3.6 * s, EMBER0);
    draw_rectangle(x - 1.2 * s, y - 6.8 * s - flick, 2.2 * s, 3.4 * s + flick, EMBER1);
    px(x, y - 9.0 * s - flick, EMBER2);
}

/// Oscurece el borde interior del suelo para que la cámara tenga profundidad.
pub fn draw_floor_shadow(l: f32, r: f32, t: f32, b: f32) {
    let steps = 13;
    for i in 0..steps {
        let k = i as f32;
        let a = 0.024 * (1.0 - k / steps as f32);
        let w = (r - l - 2.0 * k).max(1.0);
        let h = (b - t - 2.0 * k).max(1.0);
        draw_rectangle(l + k, t + k, w, 1.0, alpha(INK, a));
        draw_rectangle(l + k, b - k - 1.0, w, 1.0, alpha(INK, a));
        draw_rectangle(l + k, t + k, 1.0, h, alpha(INK, a));
        draw_rectangle(r - k - 1.0, t + k, 1.0, h, alpha(INK, a));
    }
}

/// Santuario del muro norte: gran arco de medio punto con un portal teal
/// resplandeciente, alféizar dorado y chispas. Es el foco de luz fría de la
/// cámara, como el portal de los conceptos.
pub fn draw_shrine(
    glow: &Texture2D,
    cx: f32,
    base_y: f32,
    max_h: f32,
    time: f32,
    accent: Color,
) {
    let cx = cx.floor();
    let base = base_y.floor();
    let h = max_h.clamp(26.0, 52.0);
    let top = base - h;
    if top < 36.0 {
        return;
    }
    let half = (h * 0.50).clamp(14.0, 27.0);
    let arc_h = half.max(1.0);
    let pulse = 0.60 + 0.40 * (time * 1.7).sin().abs();

    // Halos: luz teal contenida sobre el muro, el portal y el suelo.
    draw_glow(glow, cx, top + h * 0.42, half * 4.2, h * 1.8, TEAL1, 0.38);
    draw_glow(glow, cx, top + h * 0.52, half * 2.4, h * 1.1, TEAL2, 0.26);
    draw_glow(glow, cx, base + 1.0, half * 3.4, 26.0, TEAL1, 0.30);

    // Arco: marco de piedra oscura por filas y hueco teal con degradado.
    for yy in 0..(h as i32) {
        let y = top + yy as f32;
        let fy = yy as f32;
        let w = if fy < arc_h {
            let t = 1.0 - fy / arc_h;
            (half * (1.0 - t * t).max(0.0).sqrt()).max(1.0).round()
        } else {
            half.round()
        };
        // Marco de piedra.
        draw_rectangle(cx - w - 4.0, y, (w + 4.0) * 2.0, 1.0, SLATE_LO);
        draw_rectangle(cx - w - 4.0, y, 1.0, 1.0, alpha(SLATE2, 0.55));
        draw_rectangle(cx + w + 3.0, y, 1.0, 1.0, alpha(SLATE2, 0.30));
        // Hueco: profundo arriba y abajo, brillante en el centro.
        let f = fy / (h - 1.0);
        let deep = mix(VIOLET0, TEAL0, 0.55);
        let core = (1.0 - (f - 0.52).abs() * 1.55).clamp(0.12, 1.0);
        let c = mix(deep, TEAL1, 0.30 + 0.55 * core);
        draw_rectangle(cx - w, y, w * 2.0, 1.0, c);
        if w > 2.0 {
            // Tramado ordenado: puntos teal que se concentran en el centro.
            let span = (w * 2.0) as i32;
            for dx in 0..span {
                let u = (dx as f32 / (span as f32 - 1.0)) * 2.0 - 1.0;
                let edge = 1.0 - u.abs();
                let n = hash(11, yy as u32 * 3 + 1, dx as u32 / 2 + 7);
                let dens = (0.25 + 0.55 * core) * edge;
                if n < dens * 0.45 {
                    let col = if n < dens * 0.18 {
                        alpha(TEAL2, 0.75)
                    } else {
                        alpha(TEAL1, 0.85)
                    };
                    px(cx - w + dx as f32, y, col);
                }
            }
            // Núcleo vertical brillante.
            let cw = (w * 0.42).max(1.0);
            draw_rectangle(cx - cw, y, cw * 2.0, 1.0, alpha(TEAL2, 0.12 + 0.30 * core));
            let cw2 = (w * 0.16).max(0.8);
            draw_rectangle(cx - cw2, y, cw2 * 2.0, 1.0, alpha(TEAL3, 0.14 + 0.34 * core * core));
        }
        // Base del portal más oscura, como el fondo del arco del concepto.
        if fy > h - 9.0 {
            draw_rectangle(cx - w, y, w * 2.0, 1.0, alpha(TEAL0, 0.22));
        }
        // Filo dorado interior.
        draw_rectangle(cx - w, y, 1.0, 1.0, alpha(GOLD2, 0.88));
        draw_rectangle(cx + w - 1.0, y, 1.0, 1.0, alpha(GOLD2, 0.88));
    }
    // Línea dorada en la clave del arco.
    draw_rectangle(cx - 3.0, top, 7.0, 1.0, alpha(GOLD2, 0.80));

    // Clave: pequeña ménsula dorada sobre el arco.
    draw_rectangle(cx - 3.0, top - 5.0, 7.0, 4.0, SLATE_LO);
    draw_rectangle(cx - 2.0, top - 4.0, 5.0, 1.0, alpha(GOLD2, 0.90));
    draw_rectangle(cx - 1.0, top - 3.0, 3.0, 2.0, GOLD1);
    px(cx, top - 6.0, alpha(GOLD3, 0.85));

    // Tramado oscuro en la base del portal: da sensación de profundidad.
    for k in 0..14u32 {
        let dx = (hash(k, 5, 11) - 0.5) * half * 1.7;
        let dy = base - 1.0 - hash(k, 7, 13) * 7.0;
        px(cx + dx, dy, alpha(TEAL0, 0.55));
    }

    // Runas y chispas flotando dentro del portal.
    for k in 0..10u32 {
        let yy = top + arc_h * 0.35 + hash(k, 3, 7) * (h - arc_h * 0.45);
        let xx = cx + (hash(k, 9, 1) - 0.5) * half * 1.35;
        let c = if k % 3 == 0 { GOLD3 } else { TEAL3 };
        let tw = 0.45 + 0.55 * ((time * 2.2 + k as f32 * 1.9).sin().abs());
        px(xx, yy, alpha(c, (0.35 + 0.55 * pulse) * tw));
    }
    // Chispas que ascienden por delante del santuario.
    for i in 0..6u32 {
        let ph = (time * 0.35 + i as f32 * 0.17) % 1.0;
        let sx = cx + (hash(i, 7, 2) - 0.5) * half * 1.5;
        let sy = base - 2.0 - ph * h * 0.95;
        px(sx, sy, alpha(TEAL3, (1.0 - ph) * 0.85));
    }

    // Alféizar ancho y escalón: el portal se apoya en el suelo de la sala.
    draw_rectangle(
        cx - half - 13.0,
        base,
        (half + 13.0) * 2.0,
        3.0,
        mix(SLATE1, GOLD0, 0.28),
    );
    draw_rectangle(cx - half - 13.0, base, (half + 13.0) * 2.0, 1.0, alpha(GOLD2, 0.82));
    draw_rectangle(cx - half - 10.0, base + 3.0, (half + 10.0) * 2.0, 2.0, SLATE_LO);
    draw_rectangle(cx - half - 10.0, base + 3.0, (half + 10.0) * 2.0, 1.0, alpha(SLATE2, 0.60));
    draw_rectangle(
        cx - half - 6.0,
        base + 5.0,
        (half + 6.0) * 2.0,
        1.0,
        alpha(VOID, 0.45),
    );

    // Dos velas a los lados del alféizar.
    for side in [-1.0, 1.0] {
        let wx = cx + side * (half + 10.0);
        draw_glow(glow, wx, base - 6.0, 26.0, 18.0, EMBER1, 0.55);
        draw_rectangle(wx - 1.0, base - 8.0, 3.0, 7.0, BONE1);
        draw_rectangle(wx - 1.0, base - 8.0, 3.0, 1.0, BONE2);
        draw_rectangle(wx, base - 10.0, 1.0, 3.0, EMBER1);
        px(wx, base - 11.0, EMBER2);
    }
    let _ = accent;
}

/// Cadena colgante del muro, con una anilla dorada al final.
pub fn draw_chain(x: f32, top: f32, len: f32) {
    let x = x.floor();
    let top = top.floor();
    let n = len.floor() as i32;
    for i in 0..n {
        let y = top + i as f32;
        if i % 4 == 0 {
            draw_rectangle(x - 1.0, y, 3.0, 1.0, STEEL1);
            draw_rectangle(x, y + 1.0, 1.0, 2.0, STEEL0);
        } else if i % 4 == 2 {
            px(x, y, STEEL2);
        }
    }
    draw_circle_lines(x, top + n as f32 + 1.0, 2.0, 0.7, alpha(GOLD1, 0.65));
}

/// Grupo de velas con su luz cálida.
pub fn draw_candles(x: f32, y: f32, seed: u32, time: f32, glow: &Texture2D) {
    let x = x.floor();
    let y = y.floor();
    draw_glow(glow, x, y - 2.0, 62.0, 32.0, EMBER1, 0.60);
    for i in 0..5u32 {
        let cx = x + (hash(seed, i, 2) - 0.5) * 22.0;
        let h = (4.0 + hash(seed, i, 3) * 8.0).floor();
        let w = if i % 3 == 0 { 3.0 } else { 2.0 };
        draw_rectangle(cx, y - h, w, h, BONE1);
        draw_rectangle(cx, y - h, w, 1.0, BONE2);
        draw_rectangle(cx - 1.0, y - 1.0, w + 2.0, 1.0, alpha(BONE0, 0.75));
        draw_rectangle(cx, y - h - 1.0, 1.0, 2.0, EMBER0);
        px(cx, y - h - 2.0 + (time * 6.0 + i as f32).sin() * 0.4, EMBER2);
    }
}

/// Motas de polvo y ascuas suspendidas en el aire de la cámara.
pub fn draw_motes(l: f32, r: f32, t: f32, b: f32, time: f32, seed: u32) {
    for i in 0..24u32 {
        let base_x = l + hash(seed, i, 21) * (r - l);
        let speed = 1.6 + hash(seed, i, 22) * 2.6;
        let phase = hash(seed, i, 23);
        let y = b - ((time * speed + phase * 42.0) % (b - t).max(1.0));
        let x = base_x + (time * 0.7 + i as f32).sin() * 4.0;
        let c = if i % 5 == 0 { TEAL3 } else { EMBER1 };
        let a = 0.10 + 0.20 * hash(seed, i, 24);
        px(x, y, alpha(c, a));
    }
}
