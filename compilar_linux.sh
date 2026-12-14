#!/usr/bin/env bash
# Compila CRIPTA en Linux sin necesitar sudo.
# Uso: colocalo en la carpeta del juego (donde esta Cargo.toml) y ejecuta:
#   chmod +x compilar_linux.sh && ./compilar_linux.sh
set -e
cd "$(dirname "$(readlink -f "$0")")"

say()  { printf '\n\033[1;36m==> %s\033[0m\n' "$*"; }
fail() { printf '\n\033[1;31mERROR: %s\033[0m\n' "$*" >&2; exit 1; }

[ -f Cargo.toml ] || fail "No encuentro Cargo.toml. Pon este script dentro de la carpeta del juego."

# ---------- 1. Rust ----------
export PATH="$HOME/.cargo/bin:$PATH"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

# Cargo.lock usa formato 4: hace falta Cargo 1.78 o posterior.
need_rust=0
if ! command -v cargo >/dev/null 2>&1; then
  need_rust=1
else
  CV="$(cargo --version 2>/dev/null | awk '{print $2}')"
  if [ -z "$CV" ] || [ "$(printf '1.78\n%s\n' "$CV" | sort -V | head -n1)" != "1.78" ]; then
    need_rust=1
  fi
fi

if [ "$need_rust" = 1 ]; then
  if command -v rustup >/dev/null 2>&1; then
    say "Actualizando Rust a la ultima version estable"
    rustup update stable
    rustup default stable >/dev/null 2>&1 || true
  else
    say "Instalando Rust (rustup) en tu carpeta de usuario"
    if command -v curl >/dev/null 2>&1; then
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    elif command -v wget >/dev/null 2>&1; then
      wget -qO- https://sh.rustup.rs | sh -s -- -y
    else
      fail "Necesito curl o wget para descargar Rust."
    fi
  fi
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
fi

# ---------- 2. Compilador de C (enlazador) ----------
CC_BIN="$(command -v cc || command -v gcc || true)"
if [ -z "$CC_BIN" ]; then
  fail "Falta un compilador de C (gcc). Sin sudo no puedo instalarlo.
Pidele al administrador: sudo apt install build-essential
o usa micromamba:  micromamba create -n build gcc_linux-64 pkg-config"
fi

# ---------- 3. ALSA (sin root) ----------
# macroquad enlaza -lasound. El paquete libasound2 solo trae libasound.so.2;
# si falta el enlace libasound.so (paquete -dev), lo creamos en $HOME y lo
# anadimos a la busqueda del enlazador. No hacen falta cabeceras ni pkg-config.
ARCH_DIR="$("$CC_BIN" -dumpmachine 2>/dev/null || echo x86_64-linux-gnu)"
SYSLIB="$(ls /usr/lib/"$ARCH_DIR"/libasound.so.2 /lib/"$ARCH_DIR"/libasound.so.2 /usr/lib64/libasound.so.2 /usr/lib/libasound.so.2 2>/dev/null | head -n1)"
[ -n "$SYSLIB" ] || fail "No encuentro libasound.so.2 en el sistema (paquete libasound2). Pidele al administrador: sudo apt install libasound2"

if [ "$("$CC_BIN" -print-file-name=libasound.so 2>/dev/null)" = "libasound.so" ]; then
  say "Falta libasound2-dev; preparando el enlace en \$HOME/.local/sysroot (sin root)"
  LINKLIB="$HOME/.local/sysroot/lib"
  mkdir -p "$LINKLIB"
  ln -sf "$SYSLIB" "$LINKLIB/libasound.so"
  export LIBRARY_PATH="$LINKLIB:${LIBRARY_PATH:-}"
fi

# ---------- 4. Compilar ----------
say "Compilando en modo release (la primera vez tarda unos minutos)"
cargo build --release

# ---------- 5. Dejar el ejecutable a mano ----------
NAME="$(awk -F'"' '/^name *=/{print $2; exit}' Cargo.toml)"
NAME="${NAME:-cripta}"
BIN="target/release/$NAME"
[ -f "$BIN" ] || fail "La compilacion termino pero no encuentro $BIN"

mkdir -p dist
cp "$BIN" "dist/${NAME}-linux-x64"
chmod +x "dist/${NAME}-linux-x64"

say "Listo"
echo "Ejecutable: $(pwd)/dist/${NAME}-linux-x64"
echo "Ejecutalo con:  ./dist/${NAME}-linux-x64"
