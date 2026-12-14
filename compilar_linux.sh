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
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if ! command -v cargo >/dev/null 2>&1; then
  say "Instalando Rust (rustup) en tu carpeta de usuario"
  if command -v curl >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  elif command -v wget >/dev/null 2>&1; then
    wget -qO- https://sh.rustup.rs | sh -s -- -y
  else
    fail "Necesito curl o wget para descargar Rust."
  fi
  . "$HOME/.cargo/env"
fi

# ---------- 2. Compilador de C (enlazador) ----------
if ! command -v cc >/dev/null 2>&1 && ! command -v gcc >/dev/null 2>&1; then
  fail "Falta un compilador de C (gcc). Sin sudo no puedo instalarlo.
Pidele al administrador: sudo apt install build-essential
o usa micromamba:  micromamba create -n build gcc_linux-64 pkg-config"
fi

# ---------- 3. pkg-config + ALSA (sin root) ----------
SYSROOT="$HOME/.local/sysroot"
DEBS="$(mktemp -d)"
trap 'rm -rf "$DEBS"' EXIT
ARCH_DIR="$(gcc -dumpmachine 2>/dev/null || echo x86_64-linux-gnu)"

if ! command -v pkg-config >/dev/null 2>&1 && ! command -v pkgconf >/dev/null 2>&1; then
  say "pkg-config no esta instalado; descargandolo a $SYSROOT (sin root)"
  ( cd "$DEBS" && apt-get download pkgconf-bin libpkgconf3 ) \
    || fail "No pude descargar pkgconf. Instala pkg-config o usa micromamba."
  for d in "$DEBS"/*.deb; do dpkg -x "$d" "$SYSROOT"; done
  export PKG_CONFIG="$SYSROOT/usr/bin/pkgconf"
  export LD_LIBRARY_PATH="$SYSROOT/usr/lib/$ARCH_DIR:${LD_LIBRARY_PATH:-}"
fi

PKGCFG="${PKG_CONFIG:-pkg-config}"
command -v "$PKGCFG" >/dev/null 2>&1 || PKGCFG=pkgconf

if ! "$PKGCFG" --exists alsa 2>/dev/null; then
  say "Faltan las cabeceras de ALSA; descargandolas a $SYSROOT (sin root)"
  ( cd "$DEBS" && apt-get download libasound2-dev ) \
    || fail "No pude descargar libasound2-dev. Pidele al administrador: sudo apt install libasound2-dev"
  dpkg -x "$DEBS"/libasound2-dev_*.deb "$SYSROOT"
  LIBDIR="$SYSROOT/usr/lib/$ARCH_DIR"
  # el enlace .so del paquete -dev apunta a un fichero que no existe aqui; lo redirigimos a la lib del sistema
  SYSLIB="$(ls /usr/lib/"$ARCH_DIR"/libasound.so.2 /lib/"$ARCH_DIR"/libasound.so.2 2>/dev/null | head -n1)"
  [ -n "$SYSLIB" ] || fail "No encuentro libasound.so.2 en el sistema (paquete libasound2)."
  ln -sf "$SYSLIB" "$LIBDIR/libasound.so"
  export PKG_CONFIG_PATH="$LIBDIR/pkgconfig:${PKG_CONFIG_PATH:-}"
  export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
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
