//! Multijugador cooperativo por LAN (UDP).
//!
//! El anfitrión ejecuta toda la simulación y comparte el mundo ya dibujado:
//! lee su render target de 480x270, lo comprime con RLE y lo trocea en
//! datagramas de ~1,1 KB a unas 24 Hz. El invitado solo envía su entrada
//! (WASD, esquiva, interactuar) y pinta el último fotograma recibido con su
//! propio HUD. No hay dependencias externas: solo `std::net::UdpSocket`.
//!
//! Protocolo (little-endian), cabecera `C7 1A` + tipo:
//! - 0x01 DISCOVER  (sin carga)
//! - 0x02 JOIN      (nombre, clase)
//! - 0x03 INPUT     (seq u32, botones u8)
//! - 0x04 BYE       (sin carga)
//! - 0x11 OFFER     (nombre, clase, jugadores, en_partida)
//! - 0x12 WELCOME   (nombre_anfitrion, clase_anfitrion)
//! - 0x13 REJECT    (motivo)
//! - 0x14 FRAME     (frame_id u32, trozo u16, total_trozos u16, bytes u32, carga)
//! - 0x15 STATE     (estado compacto del anfitrion y del invitado)
//! - 0x16 START     (sin carga)
//! - 0x17 CLOSED    (motivo)

use std::io::Write as IoWrite;
use std::net::{SocketAddr, UdpSocket};

use macroquad::prelude::*;

use crate::art;
use crate::audio::{Sfx, SfxKind};
use crate::game::{Game, LanAction, LanRoom, Screen};
use crate::post::PostFx;
use crate::sprites::{Sprites, VH, VW};
use crate::types::{with_alpha, Class};
use crate::ui::{Ui, UiFonts};

fn safe_norm(v: Vec2) -> Vec2 {
    let l = v.length();
    if l > 0.0001 {
        v / l
    } else {
        Vec2::ZERO
    }
}

/// Paquetes de fotograma que el anfitrión manda como máximo en cada
/// fotograma renderizado (~64 × 1,1 KB ≈ 73 KB cada 16 ms). Así una ráfaga
/// nunca desborda el buffer UDP del invitado.
const TX_BURST: usize = 64;
/// Tamaño de los buffers UDP (1 MiB): margen de sobra para dos fotogramas
/// enteros aunque el invitado se retrase un instante.
const UDP_BUF: i32 = 1 << 20;

fn tune_udp(sock: &UdpSocket) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawSocket;
        #[link(name = "ws2_32")]
        extern "system" {
            fn setsockopt(
                s: usize,
                level: i32,
                optname: i32,
                optval: *const u8,
                optlen: i32,
            ) -> i32;
        }
        const SOL_SOCKET: i32 = 0xffff;
        const SO_SNDBUF: i32 = 0x1001;
        const SO_RCVBUF: i32 = 0x1002;
        let size: i32 = UDP_BUF;
        let fd = sock.as_raw_socket() as usize;
        unsafe {
            let _ = setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &size as *const i32 as *const u8, 4);
            let _ = setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &size as *const i32 as *const u8, 4);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        extern "C" {
            fn setsockopt(
                fd: i32,
                level: i32,
                optname: i32,
                optval: *const std::ffi::c_void,
                optlen: u32,
            ) -> i32;
        }
        const SOL_SOCKET: i32 = 1;
        const SO_SNDBUF: i32 = 7;
        const SO_RCVBUF: i32 = 8;
        let size: i32 = UDP_BUF;
        let fd = sock.as_raw_fd();
        unsafe {
            let _ = setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &size as *const i32 as *const std::ffi::c_void, 4);
            let _ = setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &size as *const i32 as *const std::ffi::c_void, 4);
        }
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = sock;
    }
}

pub const DEFAULT_PORT: u16 = 47777;
const MAGIC: [u8; 2] = [0xC7, 0x1A];
const MAX_PACKET: usize = 1150;
const FRAME_HEADER: usize = 15; // magia(2) + tipo(1) + id(4) + idx(2) + count(2) + total(4)
const MAX_CHUNKS: usize = 2048;
const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

const T_DISCOVER: u8 = 0x01;
const T_JOIN: u8 = 0x02;
const T_INPUT: u8 = 0x03;
const T_BYE: u8 = 0x04;
const T_OFFER: u8 = 0x11;
const T_WELCOME: u8 = 0x12;
const T_REJECT: u8 = 0x13;
const T_FRAME: u8 = 0x14;
const T_STATE: u8 = 0x15;
const T_START: u8 = 0x16;
const T_CLOSED: u8 = 0x17;

// Botones de INPUT.
const B_UP: u8 = 1;
const B_DOWN: u8 = 2;
const B_LEFT: u8 = 4;
const B_RIGHT: u8 = 8;
const B_DASH: u8 = 16;
const B_INTERACT: u8 = 32;

const C_CYAN: Color = Color::new(0.40, 0.90, 0.90, 1.0);
const C_GOLD: Color = Color::new(0.98, 0.82, 0.45, 1.0);
const C_RED: Color = Color::new(0.92, 0.36, 0.38, 1.0);
const C_BONE: Color = Color::new(0.80, 0.77, 0.86, 1.0);
const C_DIM: Color = Color::new(0.62, 0.59, 0.72, 1.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    None,
    Host,
    Client,
}

// ===== Lectura/escritura binaria =====

fn put_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}
fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_str(out: &mut Vec<u8>, s: &str) {
    let mut b = s.as_bytes();
    if b.len() > 240 {
        // Corta en un límite de caractere UTF-8 para no partir secuencias.
        let mut cut = 240;
        while cut > 0 && (b[cut] & 0xC0) == 0x80 {
            cut -= 1;
        }
        b = &b[..cut];
    }
    out.push(b.len() as u8);
    out.extend_from_slice(b);
}

pub fn clean_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(16)
        .collect();
    if cleaned.is_empty() {
        "Aventurero".to_owned()
    } else {
        cleaned
    }
}

pub fn parse_class(s: &str) -> Class {
    let raw = s.trim().to_lowercase();
    let norm: String = raw
        .chars()
        .map(|c| match c {
            'á' | 'à' => 'a',
            'é' | 'è' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            _ => c,
        })
        .collect();
    if let Ok(i) = norm.parse::<usize>() {
        return Class::ALL[i.min(Class::ALL.len() - 1)];
    }
    if norm.starts_with("cab") || norm.starts_with("knight") {
        Class::Knight
    } else if norm.starts_with("arq") || norm.starts_with("arch") {
        Class::Archer
    } else if norm.starts_with("mag") {
        Class::Mage
    } else if norm.starts_with("as") && !norm.starts_with("asist") {
        Class::Assassin
    } else if norm.starts_with("nig") || norm.starts_with("nec") {
        Class::Necro
    } else if norm.starts_with("cle") || norm.starts_with("cler") {
        Class::Cleric
    } else if norm.starts_with("mer") {
        Class::Merchant
    } else {
        Class::Knight
    }
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> Reader<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.p + n > self.d.len() {
            return None;
        }
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    fn string(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        if n > 240 {
            return None;
        }
        let b = self.take(n)?;
        Some(String::from_utf8_lossy(b).into_owned())
    }
    fn rest(&mut self) -> &'a [u8] {
        let s = &self.d[self.p..];
        self.p = self.d.len();
        s
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateMsg {
    pub host_hp: f32,
    pub host_max: f32,
    pub host_lvl: u16,
    pub host_class: u8,
    pub guest_hp: f32,
    pub guest_max: f32,
    pub guest_lvl: u16,
    pub guest_class: u8,
    pub guest_downed: bool,
    pub revive_pct: f32,
    pub floor: u16,
    pub room: String,
    pub screen: u8,
    pub host_pos: [f32; 2],
    pub guest_pos: [f32; 2],
    pub in_run: bool,
    pub guest_present: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Discover,
    Join { name: String, class: u8 },
    Input { seq: u32, buttons: u8 },
    Bye,
    Offer { name: String, class: u8, players: u8, in_run: bool },
    Welcome { host_name: String, host_class: u8 },
    Reject { reason: String },
    Start,
    Closed { reason: String },
    Frame { frame_id: u32, idx: u16, count: u16, total: u32, payload: Vec<u8> },
    State(Box<StateMsg>),
}

fn msg_head(kind: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&MAGIC);
    out.push(kind);
    out
}

pub fn encode_msg(msg: &Msg) -> Vec<u8> {
    match msg {
        Msg::Discover => msg_head(T_DISCOVER),
        Msg::Bye => msg_head(T_BYE),
        Msg::Start => msg_head(T_START),
        Msg::Join { name, class } => {
            let mut o = msg_head(T_JOIN);
            put_str(&mut o, name);
            put_u8(&mut o, *class);
            o
        }
        Msg::Input { seq, buttons } => {
            let mut o = msg_head(T_INPUT);
            put_u32(&mut o, *seq);
            put_u8(&mut o, *buttons);
            o
        }
        Msg::Offer { name, class, players, in_run } => {
            let mut o = msg_head(T_OFFER);
            put_str(&mut o, name);
            put_u8(&mut o, *class);
            put_u8(&mut o, *players);
            put_u8(&mut o, if *in_run { 1 } else { 0 });
            o
        }
        Msg::Welcome { host_name, host_class } => {
            let mut o = msg_head(T_WELCOME);
            put_str(&mut o, host_name);
            put_u8(&mut o, *host_class);
            o
        }
        Msg::Reject { reason } => {
            let mut o = msg_head(T_REJECT);
            put_str(&mut o, reason);
            o
        }
        Msg::Closed { reason } => {
            let mut o = msg_head(T_CLOSED);
            put_str(&mut o, reason);
            o
        }
        Msg::Frame { frame_id, idx, count, total, payload } => {
            let mut o = Vec::with_capacity(FRAME_HEADER + payload.len());
            o.extend_from_slice(&MAGIC);
            o.push(T_FRAME);
            put_u32(&mut o, *frame_id);
            put_u16(&mut o, *idx);
            put_u16(&mut o, *count);
            put_u32(&mut o, *total);
            o.extend_from_slice(payload);
            o
        }
        Msg::State(s) => {
            let mut o = msg_head(T_STATE);
            put_f32(&mut o, s.host_hp);
            put_f32(&mut o, s.host_max);
            put_u16(&mut o, s.host_lvl);
            put_u8(&mut o, s.host_class);
            put_f32(&mut o, s.guest_hp);
            put_f32(&mut o, s.guest_max);
            put_u16(&mut o, s.guest_lvl);
            put_u8(&mut o, s.guest_class);
            let mut flags = 0u8;
            if s.guest_downed {
                flags |= 1;
            }
            if s.in_run {
                flags |= 2;
            }
            if s.guest_present {
                flags |= 4;
            }
            put_u8(&mut o, flags);
            put_f32(&mut o, s.revive_pct);
            put_u16(&mut o, s.floor);
            put_str(&mut o, &s.room);
            put_u8(&mut o, s.screen);
            put_f32(&mut o, s.host_pos[0]);
            put_f32(&mut o, s.host_pos[1]);
            put_f32(&mut o, s.guest_pos[0]);
            put_f32(&mut o, s.guest_pos[1]);
            o
        }
    }
}

pub fn decode_msg(d: &[u8]) -> Option<Msg> {
    if d.len() < 3 || d[0] != MAGIC[0] || d[1] != MAGIC[1] {
        return None;
    }
    let kind = d[2];
    let mut r = Reader::new(&d[3..]);
    match kind {
        T_DISCOVER => Some(Msg::Discover),
        T_BYE => Some(Msg::Bye),
        T_START => Some(Msg::Start),
        T_JOIN => Some(Msg::Join {
            name: clean_name(&r.string()?),
            class: r.u8()?,
        }),
        T_INPUT => Some(Msg::Input {
            seq: r.u32()?,
            buttons: r.u8()?,
        }),
        T_OFFER => Some(Msg::Offer {
            name: clean_name(&r.string()?),
            class: r.u8()?,
            players: r.u8()?,
            in_run: r.u8()? != 0,
        }),
        T_WELCOME => Some(Msg::Welcome {
            host_name: clean_name(&r.string()?),
            host_class: r.u8()?,
        }),
        T_REJECT => Some(Msg::Reject {
            reason: r.string()?,
        }),
        T_CLOSED => Some(Msg::Closed {
            reason: r.string()?,
        }),
        T_FRAME => {
            let frame_id = r.u32()?;
            let idx = r.u16()?;
            let count = r.u16()?;
            let total = r.u32()?;
            if count == 0 || count as usize > MAX_CHUNKS || idx >= count || total as usize > MAX_FRAME_BYTES {
                return None;
            }
            let payload = r.rest().to_vec();
            Some(Msg::Frame { frame_id, idx, count, total, payload })
        }
        T_STATE => {
            let host_hp = r.f32()?;
            let host_max = r.f32()?;
            let host_lvl = r.u16()?;
            let host_class = r.u8()?;
            let guest_hp = r.f32()?;
            let guest_max = r.f32()?;
            let guest_lvl = r.u16()?;
            let guest_class = r.u8()?;
            let flags = r.u8()?;
            let revive_pct = r.f32()?;
            let floor = r.u16()?;
            let room = r.string()?;
            let screen = r.u8()?;
            let hx = r.f32()?;
            let hy = r.f32()?;
            let gx = r.f32()?;
            let gy = r.f32()?;
            Some(Msg::State(Box::new(StateMsg {
                host_hp,
                host_max,
                host_lvl,
                host_class,
                guest_hp,
                guest_max,
                guest_lvl,
                guest_class,
                guest_downed: flags & 1 != 0,
                revive_pct,
                floor,
                room,
                screen,
                host_pos: [hx, hy],
                guest_pos: [gx, gy],
                in_run: flags & 2 != 0,
                guest_present: flags & 4 != 0,
            })))
        }
        _ => None,
    }
}

// ===== RLE de píxeles RGB =====

fn put_varint(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn get_varint(d: &[u8], p: &mut usize) -> Option<u32> {
    let mut v = 0u32;
    let mut shift = 0u32;
    for _ in 0..5 {
        let b = *d.get(*p)?;
        *p += 1;
        v |= ((b & 0x7F) as u32) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
        shift += 7;
    }
    None
}

/// Codifica píxeles RGB con RLE por píxel. Token varint `(longitud << 1) | tipo`:
/// tipo 1 = repetición del píxel RGB siguiente (longitud = n + 3),
/// tipo 0 = literal de n píxeles RGB (n <= 127).
pub fn encode_rle(rgb: &[u8], out: &mut Vec<u8>) {
    out.clear();
    let n = rgb.len() / 3;
    let mut i = 0usize;
    while i < n {
        let px = &rgb[i * 3..i * 3 + 3];
        let mut run = 1usize;
        while i + run < n && run < 4096 && &rgb[(i + run) * 3..(i + run) * 3 + 3] == px {
            run += 1;
        }
        if run >= 3 {
            put_varint(out, (((run - 3) as u32) << 1) | 1);
            out.extend_from_slice(px);
            i += run;
        } else {
            let start = i;
            let mut len = 0usize;
            while i < n && len < 127 {
                if len > 0 && i + 2 < n {
                    let a = &rgb[i * 3..i * 3 + 3];
                    if a == &rgb[(i + 1) * 3..(i + 1) * 3 + 3]
                        && a == &rgb[(i + 2) * 3..(i + 2) * 3 + 3]
                    {
                        break;
                    }
                }
                i += 1;
                len += 1;
            }
            put_varint(out, (len as u32) << 1);
            out.extend_from_slice(&rgb[start * 3..(start + len) * 3]);
        }
    }
}

/// Descomprime a RGB. Devuelve `false` si los datos están mal formados o no
/// ocupan exactamente `pixels` píxeles. `out` se limpia siempre.
pub fn decode_rle(data: &[u8], pixels: usize, out: &mut Vec<u8>) -> bool {
    out.clear();
    out.reserve(pixels * 3);
    let mut p = 0usize;
    while p < data.len() {
        let token = match get_varint(data, &mut p) {
            Some(v) => v,
            None => {
                out.clear();
                return false;
            }
        };
        let tag = token & 1;
        let len = (token >> 1) as usize;
        if tag == 1 {
            let count = len + 3;
            if p + 3 > data.len() || out.len() + count * 3 > pixels * 3 {
                out.clear();
                return false;
            }
            let px = [data[p], data[p + 1], data[p + 2]];
            p += 3;
            for _ in 0..count {
                out.extend_from_slice(&px);
            }
        } else {
            if len == 0 || len > 127 {
                out.clear();
                return false;
            }
            let bytes = len * 3;
            if p + bytes > data.len() || out.len() + bytes > pixels * 3 {
                out.clear();
                return false;
            }
            out.extend_from_slice(&data[p..p + bytes]);
            p += bytes;
        }
    }
    let ok = out.len() == pixels * 3;
    if !ok {
        out.clear();
    }
    ok
}

/// Trocea un RLE en paquetes FRAME de como mucho `MAX_PACKET` bytes.
pub fn build_frame_packets(frame_id: u32, rle: &[u8]) -> Vec<Vec<u8>> {
    let cap = MAX_PACKET - FRAME_HEADER;
    let total = rle.len() as u32;
    let count = ((rle.len() + cap - 1) / cap).max(1);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let start = idx * cap;
        let end = (start + cap).min(rle.len());
        let payload = if start <= rle.len() { &rle[start..end] } else { &[][..] };
        out.push(encode_msg(&Msg::Frame {
            frame_id,
            idx: idx as u16,
            count: count as u16,
            total,
            payload: payload.to_vec(),
        }));
    }
    out
}

/// Reensambla los trozos de un fotograma. Ignora duplicados y trozos de
/// fotogramas viejos.
#[derive(Default)]
pub struct FrameAsm {
    frame_id: Option<u32>,
    count: u16,
    total: u32,
    got: u32,
    chunks: Vec<Option<Vec<u8>>>,
    last_done: Option<u32>,
}

impl FrameAsm {
    pub fn reset(&mut self) {
        self.frame_id = None;
        self.count = 0;
        self.total = 0;
        self.got = 0;
        self.chunks.clear();
        self.last_done = None;
    }

    pub fn push(&mut self, frame_id: u32, idx: u16, count: u16, total: u32, payload: &[u8]) -> Option<Vec<u8>> {
        if count == 0 || count as usize > MAX_CHUNKS || idx >= count || total as usize > MAX_FRAME_BYTES {
            return None;
        }
        if let Some(done) = self.last_done {
            // Los ids van con wrap; un fotograma "anterior" es viejo.
            let diff = frame_id.wrapping_sub(done);
            if diff == 0 || diff >= 0x8000_0000 {
                return None;
            }
        }
        let is_new = match self.frame_id {
            Some(cur) => {
                let diff = frame_id.wrapping_sub(cur);
                diff < 0x8000_0000 && diff != 0
            }
            None => true,
        };
        if is_new {
            self.frame_id = Some(frame_id);
            self.count = count;
            self.total = total;
            self.got = 0;
            self.chunks = vec![None; count as usize];
        } else if self.frame_id != Some(frame_id) {
            return None;
        }
        if self.count != count || self.total != total {
            return None;
        }
        let slot = &mut self.chunks[idx as usize];
        if slot.is_none() {
            // Cota de seguridad: cada trozo debe caber en un paquete.
            if payload.len() > MAX_PACKET {
                return None;
            }
            self.got += payload.len() as u32;
            if self.got > self.total {
                self.frame_id = None;
                self.chunks.clear();
                return None;
            }
            *slot = Some(payload.to_vec());
            if self.chunks.iter().all(|c| c.is_some()) {
                let mut out = Vec::with_capacity(self.total as usize);
                for c in self.chunks.iter() {
                    out.extend_from_slice(c.as_ref().unwrap());
                }
                let id = frame_id;
                self.last_done = Some(id);
                self.frame_id = None;
                self.chunks.clear();
                if out.len() as u32 != self.total {
                    return None;
                }
                return Some(out);
            }
        }
        None
    }
}

// ===== Estado de la conexión =====

#[derive(Default)]
struct InputState {
    seq: u32,
    buttons: u8,
    seen_at: f64,
}

fn parse_addr(s: &str, default_port: u16) -> Option<SocketAddr> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(a) = t.parse::<SocketAddr>() {
        return Some(a);
    }
    // IP sin puerto (o nombre): se añade el puerto por defecto.
    if !t.contains(':') {
        if let Ok(a) = format!("{}:{}", t, default_port).parse::<SocketAddr>() {
            return Some(a);
        }
    }
    None
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn screen_code(game: &Game) -> u8 {
    match game.screen {
        Screen::Playing => 0,
        Screen::LevelUp => 1,
        Screen::Paused
        | Screen::Inventory
        | Screen::Settings
        | Screen::Audio
        | Screen::Stats
        | Screen::Library => 2,
        Screen::Dead => 3,
        Screen::Victory => 4,
        _ => 5,
    }
}

fn room_label(game: &Game) -> String {
    game.rooms
        .get(game.room_index)
        .map(|r| {
            if r.kind == crate::game::RoomKind::Vault && r.vault_open {
                "Bóveda abierta".to_owned()
            } else {
                r.kind.name().to_owned()
            }
        })
        .unwrap_or_else(|| "Cripta".to_owned())
}

pub struct Net {
    sock: UdpSocket,
    port: u16,
    role: Role,
    // Anfitrión
    disc: Option<UdpSocket>,
    host_session: bool,
    live: bool,
    guest_addr: Option<SocketAddr>,
    guest_name: String,
    guest_seen: f64,
    host_input: InputState,
    autostart_t: f32,
    pending_host: bool,
    // Invitado
    host_addr: Option<SocketAddr>,
    host_name: String,
    host_class: Class,
    local_name: String,
    local_class: Class,
    connecting: bool,
    join_t: f32,
    join_retry: f32,
    join_timeout: f32,
    last_recv: f64,
    lost_t: f32,
    lost_reason: String,
    // Entorno / QA
    env_host_autostart: bool,
    env_host_bot: bool,
    env_lan_demo_room: bool,
    env_guest_auto: bool,
    env_auto_join: Option<String>,
    auto_join_until: f64,
    auto_join_next: f64,
    bot_auto_t: f32,
    // Descubrimiento
    disc_send_t: f64,
    discover_burst: bool,
    // Fotogramas
    asm: FrameAsm,
    tex: Option<Texture2D>,
    rgba: Vec<u8>,
    rgb: Vec<u8>,
    rle: Vec<u8>,
    // Paquetes del último fotograma pendientes de enviar (se dosifican en
    // tandas cortas para no desbordar el buffer UDP del invitado).
    tx_queue: Vec<Vec<u8>>,
    tx_pos: usize,
    frame_dirty: bool,
    frame_id: u32,
    last_frame_send: f64,
    last_state_send: f64,
    state: StateMsg,
    state_seen: bool,
    // Estadísticas
    bytes_window: u32,
    frames_window: u32,
    stats_t: f64,
    pub stats_kbps: f32,
    pub stats_fps: f32,
    // Entrada del invitado (repetición de flancos)
    dash_ticks: u8,
    interact_ticks: u8,
    in_seq: u32,
    // Ventana / diagnóstico
    win_title: String,
    win_pos: Option<(f32, f32)>,
    win_pos_t: f32,
    last_input_send: f64,
    packets_window: u32,
    net_log: Option<String>,
}

impl Net {
    pub fn new() -> Self {
        let sock = UdpSocket::bind("0.0.0.0:0").expect("no se pudo abrir el socket UDP");
        let _ = sock.set_nonblocking(true);
        let _ = sock.set_broadcast(true);
        tune_udp(&sock);
        Self {
            sock,
            port: DEFAULT_PORT,
            role: Role::None,
            disc: None,
            host_session: false,
            live: false,
            guest_addr: None,
            guest_name: String::new(),
            guest_seen: 0.0,
            host_input: InputState::default(),
            autostart_t: 0.0,
            pending_host: false,
            host_addr: None,
            host_name: String::new(),
            host_class: Class::Knight,
            local_name: String::new(),
            local_class: Class::Archer,
            connecting: false,
            join_t: 0.0,
            join_retry: 0.0,
            join_timeout: 6.0,
            last_recv: 0.0,
            lost_t: 0.0,
            lost_reason: String::new(),
            env_host_autostart: false,
            env_host_bot: false,
            env_lan_demo_room: false,
            env_guest_auto: false,
            env_auto_join: None,
            auto_join_until: 0.0,
            auto_join_next: 0.0,
            bot_auto_t: 0.0,
            disc_send_t: 0.0,
            discover_burst: false,
            asm: FrameAsm::default(),
            tex: None,
            rgba: Vec::new(),
            rgb: Vec::new(),
            rle: Vec::new(),
            tx_queue: Vec::new(),
            tx_pos: 0,
            frame_dirty: false,
            frame_id: 0,
            last_frame_send: 0.0,
            last_state_send: 0.0,
            state: StateMsg::default(),
            state_seen: false,
            bytes_window: 0,
            frames_window: 0,
            stats_t: get_time(),
            stats_kbps: 0.0,
            stats_fps: 0.0,
            dash_ticks: 0,
            interact_ticks: 0,
            in_seq: 0,
            win_title: std::env::var("CRIPTA_TITLE").unwrap_or_else(|_| "CRIPTA".to_owned()),
            win_pos: std::env::var("CRIPTA_WIN_POS").ok().and_then(|v| {
                let mut it = v.split(',');
                let x = it.next()?.trim().parse::<f32>().ok()?;
                let y = it.next()?.trim().parse::<f32>().ok()?;
                Some((x, y))
            }),
            win_pos_t: 0.0,
            last_input_send: 0.0,
            packets_window: 0,
            net_log: std::env::var("CRIPTA_NET_LOG").ok().filter(|v| !v.trim().is_empty()),
        }
    }

    /// Lee variables de entorno de QA/grabación (no afectan al juego normal).
    pub fn apply_env(&mut self, game: &mut Game) {
        if let Ok(v) = std::env::var("CRIPTA_PORT") {
            if let Ok(p) = v.trim().parse::<u16>() {
                if p > 0 {
                    self.port = p;
                }
            }
        }
        let host_class = std::env::var("CRIPTA_HOST_CLASS").ok().map(|v| parse_class(&v));
        let join_class = std::env::var("CRIPTA_JOIN_CLASS").ok().map(|v| parse_class(&v));
        if let Some(c) = host_class {
            game.lan_ui.host_class = c.index();
        }
        if let Some(c) = join_class {
            game.lan_ui.guest_class = c.index();
        }
        self.env_host_autostart = env_flag("CRIPTA_HOST_AUTOSTART");
        self.env_host_bot = env_flag("CRIPTA_HOST_BOT");
        self.env_lan_demo_room = env_flag("CRIPTA_LAN_DEMO_ROOM");
        self.env_guest_auto = env_flag("CRIPTA_GUEST_AUTO");
        if env_flag("CRIPTA_HOST") {
            game.screen = Screen::Lan;
            game.lan_ui.editing_ip = false;
            game.lan_ui.tick = 0.0;
            self.pending_host = true;
        }
        // QA/grabación: abrir directamente el vestíbulo LAN (modo invitado).
        if env_flag("CRIPTA_LAN") && game.screen == Screen::Menu {
            game.screen = Screen::Lan;
            game.lan_ui.editing_ip = false;
            game.lan_ui.tick = 0.0;
        }
        // Nombre para QA/grabación (en el juego normal se edita en el menú).
        if let Ok(v) = std::env::var("CRIPTA_NAME") {
            let n = clean_name(&v);
            if !n.is_empty() {
                game.meta.name = n.clone();
                game.name_buffer = n;
            }
        }
        if let Ok(ip) = std::env::var("CRIPTA_JOIN") {
            game.screen = Screen::Lan;
            game.lan_ui.ip = ip.clone();
            game.lan_ui.editing_ip = false;
            game.lan_ui.connecting = false;
            game.lan_ui.hosting = false;
            self.local_class = join_class.unwrap_or_else(|| Class::ALL[game.lan_ui.guest_class.min(6)]);
            self.env_auto_join = Some(ip);
            let now = get_time();
            self.auto_join_until = now + 25.0;
            self.auto_join_next = 0.0;
        }
    }

    pub fn is_client(&self, game: &Game) -> bool {
        self.role == Role::Client || game.screen == Screen::Guest
    }

    fn send(&self, addr: SocketAddr, msg: &Msg) -> u32 {
        let data = encode_msg(msg);
        self.sock.send_to(&data, addr).unwrap_or(0) as u32
    }

    fn send_x3(&self, addr: SocketAddr, msg: &Msg) {
        for _ in 0..3 {
            self.send(addr, msg);
        }
    }

    /// Manda la siguiente tanda de paquetes del fotograma en cola.
    fn flush_tx(&mut self, addr: SocketAddr) {
        if self.tx_queue.is_empty() || self.tx_pos >= self.tx_queue.len() {
            self.tx_queue.clear();
            self.tx_pos = 0;
            return;
        }
        let end = (self.tx_pos + TX_BURST).min(self.tx_queue.len());
        let mut bytes = 0u32;
        for p in &self.tx_queue[self.tx_pos..end] {
            if let Ok(n) = self.sock.send_to(p, addr) {
                bytes += n as u32;
            }
        }
        self.bytes_window = self.bytes_window.saturating_add(bytes);
        self.packets_window += (end - self.tx_pos) as u32;
        self.tx_pos = end;
        if self.tx_pos >= self.tx_queue.len() {
            self.tx_queue.clear();
            self.tx_pos = 0;
        }
    }

    fn start_host(&mut self, game: &mut Game, sfx: &mut Sfx, _now: f64) {
        if self.host_session || self.role != Role::None {
            return;
        }
        let bind = format!("0.0.0.0:{}", self.port);
        match UdpSocket::bind(&bind) {
            Ok(s) => {
                let _ = s.set_nonblocking(true);
                tune_udp(&s);
                self.disc = Some(s);
                self.host_session = true;
                self.live = false;
                self.role = Role::Host;
                self.guest_addr = None;
                self.guest_name.clear();
                self.guest_seen = 0.0;
                self.host_input = InputState::default();
                self.autostart_t = 0.0;
                self.tx_queue.clear();
                self.tx_pos = 0;
                self.asm.reset();
                game.lan_ui.hosting = true;
                game.lan_ui.connecting = false;
                game.lan_ui.host_guest = None;
                game.lan_ui.editing_ip = false;
                game.lan_ui.status_host = format!(
                    "Sala creada en {}:{} (UDP). Esperando a un invitado en la red local...",
                    local_ip(),
                    self.port
                );
                sfx.play(SfxKind::Click, 0.35);
            }
            Err(_) => {
                game.lan_ui.hosting = false;
                game.lan_ui.status_host = format!(
                    "No se pudo abrir el puerto UDP {}. Puede estar en uso por otro programa.",
                    self.port
                );
                sfx.play(SfxKind::Lock, 0.3);
            }
        }
    }

    fn close_host(&mut self, game: &mut Game, reason: &str) {
        if let Some(addr) = self.guest_addr.take() {
            self.send_x3(addr, &Msg::Closed { reason: reason.to_owned() });
        }
        self.guest_addr = None;
        self.guest_name.clear();
        self.live = false;
        self.host_session = false;
        self.disc = None;
        self.autostart_t = 0.0;
        self.tx_queue.clear();
        self.tx_pos = 0;
        if self.role == Role::Host {
            self.role = Role::None;
        }
        game.lan_ui.hosting = false;
        game.lan_ui.host_guest = None;
        game.remove_guest();
    }

    fn start_host_run(&mut self, game: &mut Game, sfx: &mut Sfx, now: f64) {
        if self.role != Role::Host || !self.host_session {
            return;
        }
        let Some(addr) = self.guest_addr else {
            game.lan_ui.status_host = "Espera a que se una un invitado antes de iniciar.".to_owned();
            sfx.play(SfxKind::Lock, 0.25);
            return;
        };
        let class = Class::ALL[game.lan_ui.host_class.min(Class::ALL.len() - 1)];
        game.start_run(class);
        self.live = true;
        self.tx_queue.clear();
        self.tx_pos = 0;
        self.last_frame_send = now;
        self.last_state_send = 0.0;
        self.send_x3(addr, &Msg::Start);
        if self.env_lan_demo_room {
            game.lan_demo_setup();
        }
    }

    fn start_join(&mut self, game: &mut Game, addr: SocketAddr, now: f64, auto: bool) {
        if self.role != Role::None || self.host_session || self.connecting {
            return;
        }
        self.role = Role::Client;
        self.connecting = true;
        self.host_addr = Some(addr);
        self.join_t = 0.0;
        self.join_retry = 0.0;
        self.join_timeout = if auto { 2.5 } else { 6.0 };
        self.local_name = clean_name(&game.meta.name);
        self.local_class = Class::ALL[game.lan_ui.guest_class.min(Class::ALL.len() - 1)];
        self.host_name.clear();
        self.state = StateMsg::default();
        self.state_seen = false;
        self.lost_t = 0.0;
        self.asm.reset();
        self.tex = None;
        self.frame_dirty = false;
        self.rgba.clear();
        self.dash_ticks = 0;
        self.interact_ticks = 0;
        self.last_recv = now;
        game.lan_ui.connecting = true;
        game.lan_ui.hosting = false;
        game.lan_ui.status_client = format!("Conectando con {}...", addr);
        let _ = now;
    }

    fn cancel_join(&mut self, game: &mut Game) {
        self.role = Role::None;
        self.connecting = false;
        self.host_addr = None;
        self.join_t = 0.0;
        self.auto_join_until = 0.0;
        game.lan_ui.connecting = false;
        game.lan_ui.status_client = "Conexión cancelada".to_owned();
        game.lan_ui.esc_guard = 0.25;
    }

    fn fail_join(&mut self, game: &mut Game, msg: &str) {
        self.role = Role::None;
        self.connecting = false;
        self.host_addr = None;
        self.join_t = 0.0;
        self.join_retry = 0.0;
        game.lan_ui.connecting = false;
        game.lan_ui.status_client = msg.to_owned();
    }

    fn leave_client(&mut self, game: &mut Game) {
        if let Some(addr) = self.host_addr.take() {
            self.send_x3(addr, &Msg::Bye);
        }
        self.role = Role::None;
        self.connecting = false;
        self.lost_t = 0.0;
        self.auto_join_until = 0.0;
        self.tex = None;
        self.frame_dirty = false;
        self.rgba.clear();
        self.asm.reset();
        self.state = StateMsg::default();
        self.state_seen = false;
        game.screen = Screen::Lan;
        game.lan_ui.connecting = false;
        game.lan_ui.status_client = "Has salido de la partida".to_owned();
        game.lan_ui.esc_guard = 0.25;
    }

    fn connection_lost(&mut self, game: &mut Game, reason: &str) {
        self.role = Role::None;
        self.connecting = false;
        self.host_addr = None;
        self.lost_reason = reason.to_owned();
        self.lost_t = 2.6;
        game.lan_ui.connecting = false;
        game.lan_ui.status_client = reason.to_owned();
        self.asm.reset();
    }

    fn drop_guest(&mut self, game: &mut Game, sfx: &mut Sfx, reason: &str) {
        let name = if self.guest_name.is_empty() { "El invitado".to_owned() } else { self.guest_name.clone() };
        self.guest_addr = None;
        self.guest_name.clear();
        self.guest_seen = 0.0;
        self.live = false;
        self.host_input = InputState::default();
        self.tx_queue.clear();
        self.tx_pos = 0;
        game.lan_ui.host_guest = None;
        game.remove_guest();
        if game.screen == Screen::Playing || game.screen == Screen::LevelUp {
            game.toast(&format!("{}: {}", name, reason), C_RED);
        }
        if game.screen == Screen::Lan {
            game.lan_ui.status_host = format!("{} {}. Esperando invitado...", name, reason);
            self.autostart_t = 0.0;
        }
        sfx.play(SfxKind::Hurt, 0.25);
    }

    fn handle_msg(&mut self, msg: Msg, from: SocketAddr, game: &mut Game, sfx: &mut Sfx, now: f64) {
        match msg {
            Msg::Discover => {
                if self.role == Role::Host
                    && self.host_session
                    && game.screen == Screen::Lan
                    && self.guest_addr.is_none()
                {
                    let offer = Msg::Offer {
                        name: clean_name(&game.meta.name),
                        class: game.lan_ui.host_class.min(Class::ALL.len() - 1) as u8,
                        players: 1,
                        in_run: false,
                    };
                    self.send(from, &offer);
                }
            }
            Msg::Join { name, class } => {
                if self.role == Role::Host && self.host_session {
                    if self.guest_addr == Some(from) {
                        // Reenvío del WELCOME por si se perdió el primero.
                        let w = Msg::Welcome {
                            host_name: clean_name(&game.meta.name),
                            host_class: game.lan_ui.host_class.min(Class::ALL.len() - 1) as u8,
                        };
                        self.send(from, &w);
                    } else if self.guest_addr.is_some() {
                        self.send(from, &Msg::Reject { reason: "La sala ya está completa".to_owned() });
                    } else if game.screen != Screen::Lan {
                        self.send(from, &Msg::Reject { reason: "La partida ya ha comenzado".to_owned() });
                    } else {
                        let cls = Class::ALL[(class as usize).min(Class::ALL.len() - 1)];
                        let name = clean_name(&name);
                        self.guest_addr = Some(from);
                        self.guest_name = name.clone();
                        self.guest_seen = now;
                        self.host_input = InputState::default();
                        self.autostart_t = 0.0;
                        game.set_guest(cls.index() as u8, &name);
                        game.lan_ui.host_guest = Some((name.clone(), cls.index() as u8));
                        game.lan_ui.status_host = format!(
                            "{} se ha unido como {}. Pulsa Iniciar partida (Enter).",
                            name,
                            cls.name()
                        );
                        let w = Msg::Welcome {
                            host_name: clean_name(&game.meta.name),
                            host_class: game.lan_ui.host_class.min(Class::ALL.len() - 1) as u8,
                        };
                        self.send(from, &w);
                        sfx.play(SfxKind::Pickup, 0.35);
                    }
                } else if self.role == Role::None {
                    self.send(from, &Msg::Reject { reason: "No hay ninguna sala abierta aquí".to_owned() });
                }
            }
            Msg::Input { seq, buttons } => {
                if self.role == Role::Host && self.guest_addr == Some(from) {
                    let fresh_seq = self.host_input.seen_at == 0.0
                        || seq.wrapping_sub(self.host_input.seq) < 0x8000_0000;
                    if fresh_seq {
                        self.host_input.seq = seq;
                        self.host_input.buttons = buttons;
                        self.host_input.seen_at = now;
                    }
                    self.guest_seen = now;
                }
            }
            Msg::Bye => {
                if self.role == Role::Host && self.guest_addr == Some(from) {
                    self.drop_guest(game, sfx, "ha salido de la partida");
                }
            }
            Msg::Offer { name, class, players, in_run } => {
                if self.role == Role::None && game.screen == Screen::Lan {
                    // En el mismo equipo la sala contesta dos veces (al BUSCAR
                    // por 127.0.0.1 y al broadcast de la IP de red): mismo
                    // puerto de origen pero IP loopback vs IP de LAN. Se
                    // deduplica por puerto + IP/loopback y se prefiere la IP
                    // de red para unirse.
                    if let Some(r) = game.lan_ui.rooms.iter_mut().find(|r| {
                        r.addr.port() == from.port()
                            && (r.addr.ip() == from.ip()
                                || r.addr.ip().is_loopback()
                                || from.ip().is_loopback())
                    }) {
                        r.name = name;
                        r.class = class;
                        r.players = players;
                        r.in_run = in_run;
                        r.seen_at = now;
                        if r.addr.ip().is_loopback() && !from.ip().is_loopback() {
                            r.addr = from;
                        }
                    } else {
                        game.lan_ui.rooms.push(LanRoom {
                            addr: from,
                            name,
                            class,
                            players,
                            in_run,
                            seen_at: now,
                        });
                    }
                }
            }
            Msg::Welcome { host_name, host_class } => {
                if self.role == Role::Client && self.connecting {
                    self.connecting = false;
                    self.host_addr = Some(from);
                    self.host_name = host_name;
                    self.host_class = Class::ALL[(host_class as usize).min(Class::ALL.len() - 1)];
                    self.last_recv = now;
                    self.lost_t = 0.0;
                    self.auto_join_until = 0.0;
                    self.state = StateMsg::default();
                    self.state_seen = false;
                    self.asm.reset();
                    self.tex = None;
                    self.frame_dirty = false;
                    game.lan_ui.connecting = false;
                    game.lan_ui.status_client = format!("Conectado a {}", self.host_name);
                    game.screen = Screen::Guest;
                    sfx.play(SfxKind::Portal, 0.3);
                }
            }
            Msg::Reject { reason } => {
                if self.role == Role::Client {
                    self.auto_join_until = 0.0;
                    self.fail_join(game, &format!("El anfitrión rechazó la conexión: {}", reason));
                    sfx.play(SfxKind::Lock, 0.3);
                }
            }
            Msg::Start => {
                // El arranque real lo confirma STATE (in_run): START puede
                // perderse sin consecuencias porque el anfitrión reenvía el
                // estado 10 veces por segundo.
            }
            Msg::Closed { reason } => {
                if self.role == Role::Client {
                    self.auto_join_until = 0.0;
                    self.connection_lost(game, &reason);
                    sfx.play(SfxKind::Hurt, 0.3);
                }
            }
            Msg::Frame { frame_id, idx, count, total, payload } => {
                if self.role == Role::Client && !self.connecting && self.host_addr == Some(from) {
                    self.last_recv = now;
                    self.bytes_window = self
                        .bytes_window
                        .saturating_add(payload.len() as u32 + FRAME_HEADER as u32);
                    self.packets_window += 1;
                    if let Some(rle) = self.asm.push(frame_id, idx, count, total, &payload) {
                        if decode_rle(&rle, (VW as usize) * (VH as usize), &mut self.rgb) {
                            self.rgba.resize((VW as usize) * (VH as usize) * 4, 255);
                            for (i, px) in self.rgb.chunks_exact(3).enumerate() {
                                let o = i * 4;
                                self.rgba[o] = px[0];
                                self.rgba[o + 1] = px[1];
                                self.rgba[o + 2] = px[2];
                                self.rgba[o + 3] = 255;
                            }
                            self.frame_dirty = true;
                            self.frames_window += 1;
                        }
                    }
                }
            }
            Msg::State(s) => {
                if self.role == Role::Client && !self.connecting && self.host_addr == Some(from) {
                    self.last_recv = now;
                    self.state = *s;
                    self.state_seen = true;
                }
            }
        }
    }

    fn push_guest_input(&mut self, game: &mut Game, now: f64) {
        let fresh = self.guest_addr.is_some() && now - self.host_input.seen_at <= 0.5;
        let b = if fresh { self.host_input.buttons } else { 0 };
        let mut dir = Vec2::ZERO;
        if b & B_UP != 0 {
            dir.y -= 1.0;
        }
        if b & B_DOWN != 0 {
            dir.y += 1.0;
        }
        if b & B_LEFT != 0 {
            dir.x -= 1.0;
        }
        if b & B_RIGHT != 0 {
            dir.x += 1.0;
        }
        if let Some(g) = game.guest.as_mut() {
            g.in_dir = dir;
            g.in_dash = b & B_DASH != 0;
            g.in_interact = b & B_INTERACT != 0;
        }
    }

    fn drive_host_bot(&mut self, game: &mut Game, sfx: &mut Sfx, dt: f32) {
        self.bot_auto_t += dt;
        if game.screen == Screen::LevelUp {
            if game.pending_replace.is_some() {
                game.demo_resolve_replace(1, sfx);
            } else {
                game.choose_level_choice(0, sfx);
            }
            return;
        }
        if game.screen != Screen::Playing {
            game.demo_input.dir = Vec2::ZERO;
            game.demo_input.dash = false;
            game.demo_input.interact = false;
            return;
        }
        if game.pending_replace.is_some() {
            game.demo_resolve_replace(1, sfx);
        }
        game.demo_input.active = true;
        let t = self.bot_auto_t;
        let mut dir = vec2((t * 0.9).cos(), (t * 1.2).sin());
        let p = game.player.pos;
        // Si el invitado está caído, el bot deja de pelear y va a reanimarlo.
        if let Some(gp) = game.guest.as_ref().filter(|g| g.downed).map(|g| g.pos) {
            let to = gp - p;
            let d = to.length();
            game.demo_input.dir = if d > 16.0 { safe_norm(to) } else { Vec2::ZERO };
            game.demo_input.dash = false;
            game.demo_input.interact = false;
            game.demo_input.buy = None;
            return;
        }
        let mut best: Option<(f32, Vec2)> = None;
        for e in &game.enemies {
            if e.dead || e.spawn_t > 0.0 {
                continue;
            }
            let d = e.pos.distance(p);
            if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                best = Some((d, e.pos));
            }
        }
        if let Some((d, ep)) = best {
            let to = ep - p;
            if d > 34.0 {
                dir = dir * 0.35 + safe_norm(to);
            } else {
                dir = vec2(-to.y, to.x) * 0.6;
            }
        }
        if p.x < 70.0 {
            dir.x += 0.8;
        } else if p.x > 410.0 {
            dir.x -= 0.8;
        }
        if p.y < 70.0 {
            dir.y += 0.8;
        } else if p.y > 230.0 {
            dir.y -= 0.8;
        }
        game.demo_input.dir = safe_norm(dir);
        game.demo_input.dash = (t * 1.35).sin() > 0.985;
        game.demo_input.interact = false;
        game.demo_input.buy = None;
    }

    pub fn poll(&mut self, game: &mut Game, sfx: &mut Sfx, dt: f32) {
        let now = get_time();
        if let Some((x, y)) = self.win_pos {
            self.win_pos_t += dt;
            if self.win_pos_t >= 0.35 {
                set_window_position(&self.win_title, x as i32, y as i32);
                self.win_pos = None;
            }
        }
        if self.pending_host {
            self.pending_host = false;
            self.start_host(game, sfx, now);
        }
        // Socket principal.
        let mut buf = [0u8; 2048];
        loop {
            match self.sock.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if let Some(msg) = decode_msg(&buf[..n]) {
                        self.handle_msg(msg, from, game, sfx, now);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        // Socket de descubrimiento (anfitrión).
        if self.disc.is_some() {
            let mut dbuf = [0u8; 512];
            let mut incoming: Vec<(Vec<u8>, SocketAddr)> = Vec::new();
            if let Some(s) = &self.disc {
                loop {
                    match s.recv_from(&mut dbuf) {
                        Ok((n, from)) => incoming.push((dbuf[..n].to_vec(), from)),
                        Err(_) => break,
                    }
                }
            }
            for (d, from) in incoming {
                if let Some(msg) = decode_msg(&d) {
                    self.handle_msg(msg, from, game, sfx, now);
                }
            }
        }
        // Acciones del vestíbulo.
        if let Some(action) = game.lan_ui.action.take() {
            match action {
                LanAction::Host => self.start_host(game, sfx, now),
                LanAction::CloseHost => self.close_host(game, "El anfitrión cerró la sala"),
                LanAction::Start => self.start_host_run(game, sfx, now),
                LanAction::Join => {
                    let ip = game.lan_ui.ip.trim().to_owned();
                    match parse_addr(&ip, self.port) {
                        Some(addr) => {
                            self.auto_join_until = 0.0;
                            self.start_join(game, addr, now, false);
                        }
                        None => {
                            game.lan_ui.status_client =
                                "Dirección no válida. Usa IP:puerto (ej. 192.168.1.50:47777)".to_owned();
                            sfx.play(SfxKind::Lock, 0.25);
                        }
                    }
                }
                LanAction::Discover => {
                    game.lan_ui.rooms.clear();
                    self.disc_send_t = 0.0;
                    self.discover_burst = true;
                }
            }
        }
        // Descubrimiento pasivo mientras el vestíbulo está abierto sin rol.
        if self.role == Role::None && game.screen == Screen::Lan {
            if now >= self.disc_send_t || self.discover_burst {
                self.discover_burst = false;
                self.disc_send_t = now + 1.0;
                let data = encode_msg(&Msg::Discover);
                if let Ok(a) = format!("255.255.255.255:{}", self.port).parse::<SocketAddr>() {
                    let _ = self.sock.send_to(&data, a);
                }
                if let Ok(a) = format!("127.0.0.1:{}", self.port).parse::<SocketAddr>() {
                    let _ = self.sock.send_to(&data, a);
                }
            }
            if !self.discover_burst {
                game.lan_ui.rooms.retain(|r| now - r.seen_at <= 3.5);
            }
        } else if self.role == Role::Host && game.screen == Screen::Lan {
            if !self.discover_burst {
                game.lan_ui.rooms.retain(|r| now - r.seen_at <= 3.5);
            }
        }
        // Auto-unión para QA y grabación.
        if self.env_auto_join.is_some()
            && self.role == Role::None
            && !self.connecting
            && game.screen == Screen::Lan
            && self.lost_t <= 0.0
            && now < self.auto_join_until
            && now >= self.auto_join_next
        {
            self.auto_join_next = now + 0.35;
            if let Some(ip) = self.env_auto_join.clone() {
                if let Some(addr) = parse_addr(&ip, self.port) {
                    self.start_join(game, addr, now, true);
                }
            }
        }
        // Mantenimiento según rol.
        match self.role {
            Role::Host => {
                if self.host_session {
                    if self.env_host_autostart
                        && self.guest_addr.is_some()
                        && !self.live
                        && game.screen == Screen::Lan
                    {
                        self.autostart_t += dt;
                        if self.autostart_t >= 0.4 {
                            self.start_host_run(game, sfx, now);
                        }
                    } else if game.screen != Screen::Lan || self.live {
                        self.autostart_t = 0.0;
                    }
                    let timed_out = self
                        .guest_addr
                        .map(|_| now - self.guest_seen > 6.0)
                        .unwrap_or(false);
                    if timed_out {
                        self.drop_guest(game, sfx, "se ha desconectado");
                    }
                    if game.screen == Screen::Menu {
                        self.close_host(game, "El anfitrión cerró la sala");
                    }
                }
            }
            Role::Client => {
                if self.connecting {
                    if is_key_pressed(KeyCode::Escape) && !game.lan_ui.editing_ip {
                        self.cancel_join(game);
                    } else {
                        self.join_t += dt;
                        self.join_retry -= dt;
                        if self.join_retry <= 0.0 {
                            self.join_retry = 0.45;
                            if let Some(addr) = self.host_addr {
                                let m = Msg::Join {
                                    name: self.local_name.clone(),
                                    class: self.local_class.index() as u8,
                                };
                                self.send(addr, &m);
                            }
                        }
                        if self.join_t >= self.join_timeout {
                            self.fail_join(
                                game,
                                "No se pudo conectar. Comprueba la IP y que la sala siga abierta.",
                            );
                        }
                    }
                } else if game.screen == Screen::Guest && self.lost_t <= 0.0 {
                    if now - self.last_recv > 4.0 {
                        self.connection_lost(game, "Se perdió la conexión con el anfitrión");
                    } else if is_key_pressed(KeyCode::Escape) {
                        self.leave_client(game);
                    }
                }
            }
            Role::None => {}
        }
        // Cuenta atrás del cartel de conexión perdida.
        if self.lost_t > 0.0 {
            self.lost_t -= dt;
            if self.lost_t <= 0.0 {
                self.lost_t = 0.0;
                game.screen = Screen::Lan;
                game.lan_ui.status_client = self.lost_reason.clone();
                game.lan_ui.esc_guard = 0.25;
                game.lan_ui.connecting = false;
                self.tex = None;
                self.frame_dirty = false;
                self.rgba.clear();
                self.asm.reset();
                self.state = StateMsg::default();
                self.state_seen = false;
            }
        }
        if self.role == Role::Host && self.host_session {
            self.push_guest_input(game, now);
        }
        if self.role == Role::Host && self.live && self.env_host_bot {
            self.drive_host_bot(game, sfx, dt);
        }
    }

    /// Se llama después de dibujar el fotograma. El anfitrión lee el render
    /// target y envía el mundo comprimido + el estado; el invitado manda su
    /// entrada. También cierra la ventana de estadísticas (1 s).
    pub fn after_draw(&mut self, game: &Game, target: &RenderTarget) {
        let now = get_time();
        let elapsed = now - self.stats_t;
        if elapsed >= 1.0 {
            let e = elapsed as f32;
            self.stats_kbps = self.bytes_window as f32 * 8.0 / 1000.0 / e;
            self.stats_fps = self.frames_window as f32 / e;
            if let Some(path) = &self.net_log {
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                {
                    let _ = writeln!(
                        f,
                        "t={:.1} role={:?} screen={:?} frames={} fps={:.1} kbps={:.0} bytes={} pkts={} fr={}",
                        now,
                        self.role,
                        game.screen,
                        self.frames_window,
                        self.stats_fps,
                        self.stats_kbps,
                        self.bytes_window,
                        self.packets_window,
                        self.frame_id
                    );
                }
            }
            self.bytes_window = 0;
            self.frames_window = 0;
            self.packets_window = 0;
            self.stats_t = now;
        }
        match self.role {
            Role::Host => {
                if !self.host_session {
                    self.tx_queue.clear();
                    self.tx_pos = 0;
                    return;
                }
                let Some(addr) = self.guest_addr else {
                    self.tx_queue.clear();
                    self.tx_pos = 0;
                    return;
                };
                if !self.live {
                    self.tx_queue.clear();
                    self.tx_pos = 0;
                    // El invitado ya está conectado esperando en el vestíbulo:
                    // se le manda STATE (in_run = false) como latido para que
                    // no salte el tiempo de espera de 4 s antes de empezar.
                    if now - self.last_state_send >= 0.4 {
                        self.last_state_send = now;
                        let s = build_state(game, false);
                        self.state = s.clone();
                        let bytes = self.send(addr, &Msg::State(Box::new(s)));
                        self.bytes_window = self.bytes_window.saturating_add(bytes + 64);
                        self.packets_window += 1;
                    }
                    return;
                }
                // Dosifica los paquetes del fotograma anterior en tandas.
                self.flush_tx(addr);
                let world_screen = matches!(
                    game.screen,
                    Screen::Playing
                        | Screen::LevelUp
                        | Screen::Paused
                        | Screen::Dead
                        | Screen::Victory
                );
                if world_screen
                    && self.tx_queue.is_empty()
                    && now - self.last_frame_send >= 1.0 / 24.0
                {
                    self.last_frame_send = now;
                    let pixels = (VW as usize) * (VH as usize);
                    let img = target.texture.get_texture_data();
                    if img.width as usize == VW as usize
                        && img.height as usize == VH as usize
                        && img.bytes.len() == pixels * 4
                    {
                        self.rgb.clear();
                        self.rgb.reserve(pixels * 3);
                        for px in img.bytes.chunks_exact(4) {
                            self.rgb.push(px[0]);
                            self.rgb.push(px[1]);
                            self.rgb.push(px[2]);
                        }
                        encode_rle(&self.rgb, &mut self.rle);
                        self.frame_id = self.frame_id.wrapping_add(1);
                        let packets = build_frame_packets(self.frame_id, &self.rle);
                        if packets.len() <= 65535 {
                            self.tx_queue = packets;
                            self.tx_pos = 0;
                            self.frames_window += 1;
                        }
                        self.flush_tx(addr);
                    }
                }
                if now - self.last_state_send >= 0.1 {
                    self.last_state_send = now;
                    let s = build_state(game, true);
                    self.state = s.clone();
                    let bytes = self.send(addr, &Msg::State(Box::new(s)));
                    self.bytes_window = self.bytes_window.saturating_add(bytes + 64);
                    self.packets_window += 1;
                }
            }
            Role::Client => {
                if self.connecting || self.host_addr.is_none() || game.screen != Screen::Guest {
                    return;
                }
                if now - self.last_input_send < 1.0 / 60.0 {
                    return;
                }
                self.last_input_send = now;
                let buttons = self.client_buttons(now);
                self.in_seq = self.in_seq.wrapping_add(1);
                if let Some(addr) = self.host_addr {
                    let bytes = self.send(
                        addr,
                        &Msg::Input {
                            seq: self.in_seq,
                            buttons,
                        },
                    );
                    self.bytes_window = self.bytes_window.saturating_add(bytes);
                    self.packets_window += 1;
                }
            }
            Role::None => {}
        }
    }

    /// Lee el teclado del invitado o genera una entrada automática (QA/vídeo).
    fn client_buttons(&mut self, now: f64) -> u8 {
        let mut held = 0u8;
        if self.env_guest_auto && self.state.in_run {
            let t = now as f32;
            let dx = (t * 0.85).cos();
            let dy = (t * 0.62).sin();
            if dy < -0.30 {
                held |= B_UP;
            } else if dy > 0.30 {
                held |= B_DOWN;
            }
            if dx < -0.30 {
                held |= B_LEFT;
            } else if dx > 0.30 {
                held |= B_RIGHT;
            }
            if self.state.guest_downed {
                held = 0;
            }
            if (t * 0.25).fract() < 0.02 {
                self.interact_ticks = 3;
            }
            if (t * 0.37 + 0.4).fract() < 0.016 {
                self.dash_ticks = 3;
            }
        } else {
            if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
                held |= B_UP;
            }
            if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
                held |= B_DOWN;
            }
            if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
                held |= B_LEFT;
            }
            if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
                held |= B_RIGHT;
            }
            if is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::LeftShift)
                || is_key_pressed(KeyCode::RightShift)
            {
                self.dash_ticks = 3;
            }
            if is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::F) {
                self.interact_ticks = 3;
            }
        }
        let mut b = held;
        if self.dash_ticks > 0 {
            b |= B_DASH;
            self.dash_ticks -= 1;
        }
        if self.interact_ticks > 0 {
            b |= B_INTERACT;
            self.interact_ticks -= 1;
        }
        b
    }

    /// Dibuja el fotograma recibido (mundo + post-proceso) y la interfaz
    /// propia del invitado: nombres, HUD cooperativo y avisos de estado.
    pub fn draw_client(
        &mut self,
        game: &Game,
        _sprites: &Sprites,
        fonts: &UiFonts,
        post: &PostFx,
    ) {
        let sw = screen_width();
        let sh = screen_height();
        let scale = ((sw / VW).min(sh / VH)).max(0.01);
        let ox = (sw - VW * scale) * 0.5;
        let oy = (sh - VH * scale) * 0.5;
        let size = vec2(VW * scale, VH * scale);

        let expected = (VW as usize) * (VH as usize) * 4;
        if self.frame_dirty && self.rgba.len() == expected {
            match &self.tex {
                Some(t) => t.update_from_bytes(VW as u32, VH as u32, &self.rgba),
                None => {
                    let t = Texture2D::from_rgba8(VW as u16, VH as u16, &self.rgba);
                    t.set_filter(FilterMode::Nearest);
                    self.tex = Some(t);
                }
            }
            self.frame_dirty = false;
        }

        clear_background(Color::from_rgba(5, 4, 8, 255));
        if let Some(t) = &self.tex {
            post.blit(t, ox, oy, size, true);
        } else {
            draw_rectangle(ox, oy, size.x, size.y, Color::from_rgba(10, 8, 14, 255));
        }

        let ui = Ui::new(fonts, scale, ox, oy, Vec2::ZERO);
        let s = self.state.clone();
        let host_cls = Class::ALL[(s.host_class as usize).min(Class::ALL.len() - 1)];
        let guest_cls = Class::ALL[(s.guest_class as usize).min(Class::ALL.len() - 1)];

        if self.state_seen && s.in_run {
            draw_client_world_ui(&ui, &s, &self.local_name, &self.host_name);
            draw_client_hud(
                &ui,
                &s,
                host_cls,
                guest_cls,
                &self.local_name,
                &self.host_name,
                game.fps,
                self.stats_kbps,
            );
            if s.screen == 0 && s.guest_downed {
                draw_client_downed(&ui, &s, get_time() as f32);
            }
            draw_client_overlay(&ui, s.screen);
        } else if self.lost_t <= 0.0 {
            ui.rect(0.0, 0.0, VW, VH, Color::new(0.016, 0.012, 0.028, 0.88));
            ui.panel(86.0, 70.0, 308.0, 128.0, with_alpha(C_CYAN, 0.80));
            ui.text_center_shadow("CONECTADO AL ANFITRIÓN", 92.0, 8.0, C_CYAN);
            let hn = if self.host_name.is_empty() { "Anfitrión" } else { &self.host_name };
            let title = format!("{} · {}", hn.to_uppercase(), host_cls.name().to_uppercase());
            ui.text_center_shadow(&title, 107.0, 7.0, C_GOLD);
            ui.wrap_center(
                "Esperando a que el anfitrión inicie la partida desde el vestíbulo LAN...",
                240.0,
                122.0,
                264.0,
                5.2,
                7.6,
                art::BONE2,
            );
            let ln = if self.local_name.is_empty() { "Tú" } else { &self.local_name };
            ui.text_center(
                &format!("Tú: {} · {}", ln, self.local_class.name()),
                160.0,
                5.0,
                C_CYAN,
            );
            ui.text_center_shadow("ESC para salir de la sala", 181.0, 4.8, C_BONE);
        }

        if self.lost_t > 0.0 {
            ui.rect(0.0, 0.0, VW, VH, Color::new(0.02, 0.01, 0.015, 0.86));
            ui.panel(80.0, 92.0, 320.0, 86.0, with_alpha(C_RED, 0.85));
            ui.text_center_shadow("CONEXIÓN PERDIDA", 114.0, 9.0, C_RED);
            ui.wrap_center(&self.lost_reason, 240.0, 128.0, 288.0, 5.2, 7.4, art::BONE2);
            ui.text_center("Volviendo al vestíbulo...", 164.0, 4.6, C_DIM);
        }
    }
}

// ===== Construcción de estado y utilidades =====

fn build_state(game: &Game, in_run: bool) -> StateMsg {
    let host_class = game.lan_ui.host_class.min(Class::ALL.len() - 1) as u8;
    let guest = game.guest.as_ref();
    StateMsg {
        host_hp: game.player.hp,
        host_max: game.player.max_hp,
        host_lvl: game.player.level.min(u16::MAX as u32) as u16,
        host_class,
        guest_hp: guest.map(|g| g.hp).unwrap_or(0.0),
        guest_max: guest.map(|g| g.max_hp).unwrap_or(0.0),
        guest_lvl: guest.map(|g| g.level.min(u16::MAX as u32) as u16).unwrap_or(1),
        guest_class: guest
            .map(|g| g.class.index() as u8)
            .unwrap_or(0),
        guest_downed: guest.map(|g| g.downed).unwrap_or(false),
        revive_pct: guest.map(|g| g.revive_pct).unwrap_or(0.0),
        floor: game.floor.min(u16::MAX as u32) as u16,
        room: room_label(game),
        screen: screen_code(game),
        host_pos: [game.player.pos.x, game.player.pos.y],
        guest_pos: guest.map(|g| [g.pos.x, g.pos.y]).unwrap_or([0.0, 0.0]),
        in_run,
        guest_present: guest.is_some(),
    }
}

fn local_ip() -> String {
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else {
        return "127.0.0.1".to_owned();
    };
    // UDP connect no envía nada: solo consulta la ruta de salida.
    if s.connect("8.8.8.8:80").is_ok() {
        if let Ok(a) = s.local_addr() {
            if !a.ip().is_loopback() && !a.ip().is_unspecified() {
                return a.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_owned()
}

fn draw_client_world_ui(ui: &Ui, s: &StateMsg, local_name: &str, host_name: &str) {
    if s.screen != 0 {
        return;
    }
    let hn = if host_name.is_empty() { "Anfitrión" } else { host_name };
    let gn = if local_name.is_empty() { "Tú" } else { local_name };
    for (name, pos, color) in [
        (hn, s.host_pos, C_GOLD),
        (gn, s.guest_pos, C_CYAN),
    ] {
        let w = ui.measure(name, 4.5, true);
        ui.text_shadow_world(name, pos[0] - w * 0.5, pos[1] - 43.0, 4.5, color, true);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_client_hud(
    ui: &Ui,
    s: &StateMsg,
    host_cls: Class,
    guest_cls: Class,
    local_name: &str,
    host_name: &str,
    fps: f32,
    kbps: f32,
) {
    let panel = Color::new(0.039, 0.031, 0.071, 0.97);
    // ===== Cabecera =====
    ui.rect(0.0, 0.0, VW, 29.0, panel);
    ui.rect(0.0, 28.0, VW, 1.0, with_alpha(C_GOLD, 0.55));
    ui.rect(0.0, 29.0, VW, 1.0, Color::new(0.0, 0.0, 0.0, 0.60));
    for (cx, left) in [(5.0f32, true), (475.0, false)] {
        let x = if left { cx } else { cx - 8.0 };
        ui.rect(x, 3.0, 8.0, 1.0, art::GOLD3);
        ui.rect(if left { cx } else { cx - 1.0 }, 3.0, 1.0, 6.0, art::GOLD3);
    }
    ui.text_shadow(&format!("PISO {}", s.floor), 16.0, 10.5, 8.0, art::GOLD3, true);
    ui.text(&format!("NV. {}", s.host_lvl), 16.0, 21.0, 5.2, art::BONE1);
    let room = s.room.to_uppercase();
    let rw = ui.measure(&room, 8.0, true);
    ui.text_shadow(&room, 240.0 - rw * 0.5, 10.5, 8.0, art::GOLD3, true);
    let sub = "COOPERATIVO · LAN";
    let sw = ui.measure(sub, 5.0, true);
    ui.text(sub, 240.0 - sw * 0.5, 21.0, 5.0, art::TEAL2);
    ui.text_right_shadow("SINCRONIZADO", 464.0, 10.5, 5.0, art::TEAL2, true);
    ui.text_right(
        &format!("{:.0} FPS · {:.1} Mbps", fps, kbps / 1000.0),
        464.0,
        21.0,
        4.6,
        art::BONE1,
        false,
    );

    // ===== Pie cooperativo: anfitrión (izq.) e invitado (der.) =====
    let by = 240.0;
    ui.rect(0.0, by, VW, VH - by, panel);
    ui.rect(0.0, by, VW, 1.0, with_alpha(C_GOLD, 0.60));
    ui.rect(0.0, by + 1.0, VW, 1.0, Color::new(0.0, 0.0, 0.0, 0.55));
    ui.rect(239.5, by + 5.0, 0.7, VH - by - 9.0, with_alpha(C_GOLD, 0.28));

    let hy = 253.5f32;
    let hh = 7.0f32;
    // Anfitrión.
    let hn = if host_name.is_empty() { "Anfitrión" } else { host_name };
    let hlabel = format!(
        "{} · {} · NV.{}",
        hn.to_uppercase(),
        host_cls.name().to_uppercase(),
        s.host_lvl
    );
    ui.text_shadow(&hlabel, 12.0, 250.0, 5.6, art::GOLD3, true);
    ui.text_right(
        &format!("{:.0}/{:.0}", s.host_hp.max(0.0), s.host_max.max(1.0)),
        228.0,
        250.0,
        5.2,
        art::BONE2,
        true,
    );
    let hfrac = (s.host_hp / s.host_max.max(1.0)).clamp(0.0, 1.0);
    ui.rect(12.0, hy, 216.0, hh, art::BLOOD0);
    let hcol = if hfrac < 0.30 {
        art::BLOOD3
    } else if hfrac < 0.55 {
        art::EMBER1
    } else {
        art::BLOOD2
    };
    ui.rect(12.0, hy, 216.0 * hfrac, hh, hcol);
    ui.rect(12.0, hy, 216.0 * hfrac, 1.5, with_alpha(art::BLOOD3, 0.85));
    for i in 1..10 {
        ui.rect(12.0 + i as f32 * 21.6 - 0.3, hy, 0.6, hh, with_alpha(art::INK, 0.85));
    }
    ui.rect_lines(12.0, hy, 216.0, hh, 0.5, with_alpha(art::INK, 0.95));
    ui.text("ANFITRIÓN · se controla en el otro equipo", 12.0, 266.4, 4.0, with_alpha(C_GOLD, 0.72));

    // Invitado (tú).
    let gn = if local_name.is_empty() { "Tú" } else { local_name };
    let gx = 252.0f32;
    let gw = 216.0f32;
    let gfrac = (s.guest_hp / s.guest_max.max(1.0)).clamp(0.0, 1.0);
    if s.guest_downed {
        let label = format!("{} · CAÍDO", gn.to_uppercase());
        ui.text_shadow(&label, gx, 250.0, 5.6, C_RED, true);
        ui.text_right("REANIMANDO...", 468.0, 250.0, 5.0, art::GOLD3, true);
        let pct = s.revive_pct.clamp(0.0, 1.0);
        ui.rect(gx, hy, gw, hh, art::BLOOD0);
        ui.rect(gx, hy, gw * pct, hh, art::TEAL2);
        ui.rect(gx, hy, gw * pct, 1.5, with_alpha(art::TEAL3, 0.90));
        for i in 1..10 {
            ui.rect(gx + i as f32 * 21.6 - 0.3, hy, 0.6, hh, with_alpha(art::INK, 0.85));
        }
        ui.rect_lines(gx, hy, gw, hh, 0.5, with_alpha(art::INK, 0.95));
        ui.text(
            &format!("Espera a que el anfitrión te reanime · {:.0}%", pct * 100.0),
            gx,
            266.4,
            4.0,
            art::BLOOD3,
        );
    } else {
        let label = format!(
            "TÚ · {} · {} · NV.{}",
            gn.to_uppercase(),
            guest_cls.name().to_uppercase(),
            s.guest_lvl
        );
        ui.text_shadow(&label, gx, 250.0, 5.6, art::TEAL3, true);
        ui.text_right(
            &format!("{:.0}/{:.0}", s.guest_hp.max(0.0), s.guest_max.max(1.0)),
            468.0,
            250.0,
            5.2,
            art::BONE2,
            true,
        );
        ui.rect(gx, hy, gw, hh, art::BLOOD0);
        let gcol = if gfrac < 0.30 {
            art::BLOOD3
        } else if gfrac < 0.55 {
            art::EMBER1
        } else {
            art::BLOOD2
        };
        ui.rect(gx, hy, gw * gfrac, hh, gcol);
        ui.rect(gx, hy, gw * gfrac, 1.5, with_alpha(art::BLOOD3, 0.85));
        for i in 1..10 {
            ui.rect(gx + i as f32 * 21.6 - 0.3, hy, 0.6, hh, with_alpha(art::INK, 0.85));
        }
        ui.rect_lines(gx, hy, gw, hh, 0.5, with_alpha(art::INK, 0.95));
        ui.text(
            "WASD mover · ESPACIO esquiva · E saludo · ESC salir",
            gx,
            266.4,
            4.0,
            with_alpha(art::TEAL2, 0.80),
        );
    }
}

fn draw_client_downed(ui: &Ui, s: &StateMsg, time: f32) {
    let y = 196.0 + (time * 4.0).sin() * 1.0;
    ui.rect(118.0, y - 12.0, 244.0, 26.0, Color::new(0.10, 0.03, 0.04, 0.88));
    ui.rect_lines(118.0, y - 12.0, 244.0, 26.0, 0.7, with_alpha(C_RED, 0.85));
    let msg = "¡ESTÁS CAÍDO!";
    let w = ui.measure(msg, 7.0, true);
    ui.text_shadow(msg, 240.0 - w * 0.5, y + 0.5, 7.0, C_RED, true);
    let sub = format!(
        "El anfitrión debe acercarse para reanimarte ({:.0}%)",
        s.revive_pct.clamp(0.0, 1.0) * 100.0
    );
    let sw = ui.measure(&sub, 4.6, false);
    ui.text(&sub, 240.0 - sw * 0.5, y + 9.5, 4.6, art::BONE2);
}

fn draw_client_overlay(ui: &Ui, code: u8) {
    match code {
        0 => {}
        1 => overlay_panel(
            ui,
            "EL ANFITRIÓN ELIGE UNA MEJORA",
            "La partida continúa en cuanto confirme su carta.",
            C_GOLD,
            0.62,
        ),
        2 => overlay_panel(
            ui,
            "PARTIDA EN PAUSA",
            "El anfitrión está en los menús. Espera un momento.",
            C_GOLD,
            0.62,
        ),
        3 => overlay_panel(
            ui,
            "EL ANFITRIÓN HA CAÍDO",
            "La incursión termina aquí. Pulsa Esc para volver al vestíbulo.",
            C_RED,
            0.72,
        ),
        4 => overlay_panel(
            ui,
            "¡VICTORIA!",
            "¡La cripta ha sido conquistada! Pulsa Esc para volver al vestíbulo.",
            art::GOLD3,
            0.72,
        ),
        _ => overlay_panel(
            ui,
            "ESPERANDO AL ANFITRIÓN",
            "La partida se está preparando...",
            C_CYAN,
            0.62,
        ),
    }
}

fn overlay_panel(ui: &Ui, title: &str, body: &str, accent: Color, dim: f32) {
    ui.rect(0.0, 0.0, VW, VH, Color::new(0.016, 0.012, 0.028, dim));
    ui.panel(70.0, 96.0, 340.0, 78.0, with_alpha(accent, 0.85));
    ui.text_center_shadow(title, 116.0, 8.4, accent);
    ui.wrap_center(body, 240.0, 130.0, 300.0, 5.0, 7.2, art::BONE2);
}

#[cfg(target_os = "windows")]
fn set_window_position(title: &str, x: i32, y: i32) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }
    let wide: Vec<u16> = std::ffi::OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
        if hwnd != 0 {
            // SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
            SetWindowPos(hwnd, 0, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn set_window_position(_title: &str, _x: i32, _y: i32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_roundtrip() {
        let pixels = VW as usize * VH as usize;
        let mut rgb = Vec::with_capacity(pixels * 3);
        for i in 0..pixels {
            let v = match i % 977 {
                0..=399 => [10, 20, 30],
                400..=402 => [7, 8, 9],
                403..=410 => [i as u8, (i * 3) as u8, (i * 7) as u8],
                _ => [(i % 251) as u8, (i % 253) as u8, (i % 255) as u8],
            };
            rgb.extend_from_slice(&v);
        }
        let mut enc = Vec::new();
        encode_rle(&rgb, &mut enc);
        let mut dec = Vec::new();
        assert!(decode_rle(&enc, pixels, &mut dec));
        assert_eq!(dec, rgb);
    }

    #[test]
    fn rle_long_runs_and_malformed() {
        let rgb = vec![200u8; 3 * 9000];
        let mut enc = Vec::new();
        encode_rle(&rgb, &mut enc);
        let mut dec = Vec::new();
        assert!(decode_rle(&enc, 9000, &mut dec));
        assert_eq!(dec, rgb);
        assert!(!decode_rle(&[0x01, 1, 2], 10, &mut dec)); // repetición truncada
        assert!(!decode_rle(&[0x00], 10, &mut dec)); // literal vacío
        assert!(!decode_rle(&[0x06, 1, 2, 3], 1, &mut dec)); // literal incompleto
        assert!(!decode_rle(&[0x02, 1, 2, 3, 4, 5, 6], 1, &mut dec)); // sobra
        assert!(!decode_rle(&[0x06, 1, 2, 3, 4, 5, 6], 2, &mut dec)); // falta
    }

    #[test]
    fn frame_packets_and_reassembly() {
        let mut rle = Vec::new();
        let mut state = 0x12345678u32;
        for _ in 0..9000 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            rle.push((state >> 24) as u8);
        }
        let pkts = build_frame_packets(7, &rle);
        assert!(pkts.len() > 1);
        assert!(pkts.iter().all(|p| p.len() <= MAX_PACKET));
        let mut asm = FrameAsm::default();
        let mut done = None;
        let mut order: Vec<usize> = (0..pkts.len()).collect();
        order.reverse();
        for (k, &i) in order.iter().enumerate() {
            let Msg::Frame {
                frame_id,
                idx,
                count,
                total,
                payload,
            } = decode_msg(&pkts[i]).unwrap()
            else {
                panic!("no es FRAME");
            };
            let r = asm.push(frame_id, idx, count, total, &payload);
            if k == 1 {
                // Duplicado: se ignora.
                assert!(asm
                    .push(frame_id, idx, count, total, &payload)
                    .is_none());
            }
            if let Some(v) = r {
                done = Some(v);
            }
        }
        assert_eq!(done.as_deref(), Some(rle.as_slice()));
        // Un fotograma viejo se ignora; uno nuevo a medias no completa.
        let Msg::Frame {
            idx,
            count,
            total,
            payload,
            ..
        } = decode_msg(&pkts[0]).unwrap()
        else {
            panic!("no es FRAME");
        };
        assert!(asm.push(6, idx, count, total, &payload).is_none());
        assert!(asm.push(8, idx, count, total, &payload).is_none());
    }

    #[test]
    fn msg_roundtrip() {
        let samples = vec![
            Msg::Discover,
            Msg::Bye,
            Msg::Start,
            Msg::Join {
                name: "Lyra".to_owned(),
                class: 1,
            },
            Msg::Input {
                seq: 42,
                buttons: 0b10101,
            },
            Msg::Offer {
                name: "Guille".to_owned(),
                class: 0,
                players: 1,
                in_run: false,
            },
            Msg::Welcome {
                host_name: "Ana".to_owned(),
                host_class: 3,
            },
            Msg::Reject {
                reason: "La sala ya está completa".to_owned(),
            },
            Msg::Closed {
                reason: "El anfitrión cerró la sala".to_owned(),
            },
            Msg::Frame {
                frame_id: 9,
                idx: 1,
                count: 3,
                total: 2500,
                payload: vec![1, 2, 3, 4],
            },
            Msg::State(Box::new(StateMsg {
                host_hp: 80.0,
                host_max: 100.0,
                host_lvl: 3,
                host_class: 2,
                guest_hp: 45.5,
                guest_max: 90.0,
                guest_lvl: 2,
                guest_class: 4,
                guest_downed: true,
                revive_pct: 0.42,
                floor: 4,
                room: "Cámara ritual".to_owned(),
                screen: 0,
                host_pos: [200.0, 150.0],
                guest_pos: [220.5, 160.25],
                in_run: true,
                guest_present: true,
            })),
        ];
        for m in samples {
            let enc = encode_msg(&m);
            let dec = decode_msg(&enc).expect("decodifica");
            assert_eq!(dec, m);
        }
        assert!(decode_msg(&[0, 0, 0]).is_none());
        assert!(decode_msg(&[0xC7, 0x1A, 0x55]).is_none());
        let short = encode_msg(&Msg::Discover);
        assert!(decode_msg(&short[..2]).is_none());
    }

    #[test]
    fn helpers() {
        assert_eq!(clean_name("  \n "), "Aventurero");
        assert_eq!(clean_name("  Lyra  "), "Lyra");
        assert_eq!(clean_name("12345678901234567890"), "1234567890123456");
        assert_eq!(parse_class("caballero"), Class::Knight);
        assert_eq!(parse_class("2"), Class::Mage);
        assert_eq!(parse_class("nada"), Class::Knight);
        assert_eq!(parse_addr("192.168.1.5", 47777), "192.168.1.5:47777".parse().ok());
        assert_eq!(parse_addr("192.168.1.5:5000", 47777), "192.168.1.5:5000".parse().ok());
        assert!(parse_addr("", 47777).is_none());
        assert!(parse_addr("no es ip", 47777).is_none());
    }
}
