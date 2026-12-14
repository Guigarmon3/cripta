//! Post-proceso de pantalla: bloom de los píxeles brillantes, grading de color
//! hacia la paleta de la cripta y grano de película sutil.
//!
//! Se aplica en el blit del render target de 480x270 a la ventana, así que el
//! coste es un puñado de lecturas de textura por píxel y no toca el dibujado
//! del mundo. La UI se pinta después, en resolución nativa y sin efecto.

use macroquad::prelude::*;

use crate::sprites::{VH, VW};

const VERTEX: &str = r#"#version 100
precision highp float;

attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;

varying vec2 uv;
varying lowp vec4 tint;

uniform mat4 Model;
uniform mat4 Projection;

void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    tint = color0 / 255.0;
}"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;

varying vec2 uv;
varying lowp vec4 tint;

uniform sampler2D Texture;
uniform vec2 u_texel;
uniform float u_bloom;
uniform float u_grain;
uniform float u_threshold;
uniform vec4 _Time;

float luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

void main() {
    vec3 col = texture2D(Texture, uv).rgb;

    // Bloom: espiral áurea de 14 muestras sobre la imagen de 480x270. Los
    // píxeles que superan el umbral se suman con caída radial, así que velas,
    // braseros, el círculo ritual y los proyectiles desprenden luz sin lavar
    // el resto de la escena.
    vec3 bloom = vec3(0.0);
    float total = 0.0;
    for (int i = 0; i < 14; i++) {
        float fi = float(i) + 0.5;
        float ang = fi * 2.39996323;
        float r = pow(fi / 14.0, 0.62);
        vec2 off = vec2(cos(ang), sin(ang)) * u_texel * (0.8 + r * 8.0);
        vec3 s = texture2D(Texture, uv + off).rgb;
        float b = max(luma(s) - u_threshold, 0.0);
        float w = 1.0 - r * 0.55;
        bloom += s * b * w;
        total += w;
    }
    col += bloom * (u_bloom / total);

    // Contraste y saturación suaves: la paleta gana cuerpo sin quemar luces.
    col = (col - 0.5) * 1.07 + 0.5;
    float l = luma(col);
    col = mix(vec3(l), col, 1.10);

    // Sombras hacia violeta y luces hacia ámbar: unifica la escena bajo la
    // paleta de la cripta y separa los planos.
    col += vec3(0.012, 0.005, 0.022) * (1.0 - smoothstep(0.0, 0.32, l));
    col += vec3(0.020, 0.011, 0.002) * smoothstep(0.55, 0.95, l);

    // Grano fílmico anclado a la rejilla lógica: cambia 12 veces por segundo,
    // se mueve en bloques de un píxel de juego y disimula el banding.
    vec2 gp = floor(uv * vec2(480.0, 270.0));
    float n = hash12(gp + floor(_Time.x * 12.0) * vec2(19.0, 37.0));
    col += (n - 0.5) * u_grain * (0.35 + (1.0 - l) * 0.65);

    gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0) * tint;
}"#;

/// Material y ajustes del post-proceso. Se crea una sola vez al arrancar.
pub struct PostFx {
    material: Material,
    enabled: bool,
}

fn tune(name: &str, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(default)
}

impl PostFx {
    pub fn load() -> Self {
        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("u_texel", UniformType::Float2),
                    UniformDesc::new("u_bloom", UniformType::Float1),
                    UniformDesc::new("u_grain", UniformType::Float1),
                    UniformDesc::new("u_threshold", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .expect("no se pudo cargar el shader de post-proceso");

        material.set_uniform("u_texel", vec2(1.0 / VW, 1.0 / VH));
        material.set_uniform("u_bloom", tune("CRIPTA_BLOOM", 1.0));
        material.set_uniform("u_grain", tune("CRIPTA_GRAIN", 0.020));
        material.set_uniform("u_threshold", tune("CRIPTA_GLOW", 0.40));

        let enabled = std::env::var("CRIPTA_POST")
            .map(|v| v != "0")
            .unwrap_or(true);

        Self { material, enabled }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Copia el render target a la ventana aplicando el efecto.
    pub fn blit(&self, texture: &Texture2D, x: f32, y: f32, size: Vec2, flip_y: bool) {
        if !self.enabled {
            draw_texture_ex(
                texture,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(size),
                    flip_y,
                    ..Default::default()
                },
            );
            return;
        }
        gl_use_material(&self.material);
        draw_texture_ex(
            texture,
            x,
            y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                flip_y,
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}
