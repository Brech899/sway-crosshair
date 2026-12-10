# sway-crosshair

[English](#-english) · [Español](#-español)

---

# English

A lightweight, customizable **crosshair overlay for Sway / Wayland**, written in Rust.

- Runs as a `wlr-layer-shell` overlay: it shows on top of everything, including fullscreen windows.
- **Click-through**: it never captures your mouse or keyboard.
- Built-in crosshairs **and your own images** (PNG with transparency recommended).
- Move it and resize it with commands, key bindings, or an interactive **edit mode** (drag with the mouse).
- Settings are saved automatically.

> Tested on Sway. It should also work on other compositors that implement `wlr-layer-shell` (Hyprland, river, labwc, Wayfire, niri…). It will **not** work on GNOME (Mutter), which does not support layer-shell.

## Features

| Feature | Details |
|---|---|
| Built-in crosshairs | `cross`, `cross-gap`, `cross-dot`, `t`, `x`, `dot`, `circle`, `circle-dot` |
| Custom images | png, jpg, webp, gif, bmp |
| Customization | color, size, thickness, center gap, opacity, black outline |
| Position | relative / absolute movement, center, mouse drag |
| HiDPI | respects the output scale factor |
| Persistence | `~/.config/sway-crosshair/config.toml` |

## 1. Install Rust

You need **Rust 1.85 or newer** (some dependencies use Rust edition 2024) and a C linker (`gcc`/`cc`). No extra system libraries are required.

Check what you already have:

```sh
rustc --version
cargo --version
```

If it is older than 1.85, or not installed, pick your distro below. **When in doubt, use `rustup`** (works everywhere and is always up to date).

### Any distro (recommended): rustup

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Make sure you have a linker/compiler first (see each distro below).

### Arch Linux / Manjaro / EndeavourOS

```sh
sudo pacman -S --needed base-devel rustup
rustup default stable
```

Or, without rustup (Arch ships a recent Rust): `sudo pacman -S --needed base-devel rust`

### Debian / Ubuntu / Linux Mint / Pop!_OS

```sh
sudo apt update
sudo apt install build-essential curl git
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

> The `rustc`/`cargo` packages in Debian 12 and Ubuntu 24.04 are too old for this project. Use rustup. (Debian 13 "trixie" and newer ship a recent enough version: `sudo apt install rustc cargo`.)

### Fedora

```sh
sudo dnf install gcc git rust cargo
```

### openSUSE

```sh
sudo zypper install gcc git rust cargo
```

### Alpine Linux

```sh
sudo apk add build-base git rust cargo
```

### Void Linux

```sh
sudo xbps-install -S base-devel git rust cargo
```

### Gentoo

```sh
sudo emerge --ask dev-lang/rust
```

### NixOS / Nix

```sh
nix-shell -p rustc cargo gcc git
```

### macOS / other

Not applicable: this program targets Linux/Wayland.

## 2. Build and install

```sh
git clone https://github.com/<your-user>/sway-crosshair.git
cd sway-crosshair
cargo build --release
install -Dm755 target/release/sway-crosshair ~/.local/bin/sway-crosshair
```

Make sure `~/.local/bin` is in your `PATH`.

## 3. Sway setup

Add this to `~/.config/sway/config`:

```
# Start the overlay
exec sway-crosshair

# Show / hide, change crosshair
bindsym $mod+F9        exec sway-crosshair toggle
bindsym $mod+F10       exec sway-crosshair next
bindsym $mod+Shift+F10 exec sway-crosshair prev

# Interactive edit mode
bindsym $mod+F11       exec sway-crosshair edit

# Fine adjustment
bindsym $mod+Ctrl+Up    exec sway-crosshair move 0 -1
bindsym $mod+Ctrl+Down  exec sway-crosshair move 0 1
bindsym $mod+Ctrl+Left  exec sway-crosshair move -1 0
bindsym $mod+Ctrl+Right exec sway-crosshair move 1 0
bindsym $mod+Ctrl+plus  exec sway-crosshair size +2
bindsym $mod+Ctrl+minus exec sway-crosshair size -2
```

Reload with `swaymsg reload`.

## 4. Usage

The first run (`sway-crosshair`) starts the overlay. Any later call with arguments just sends a command to the running instance.

### Custom images

```sh
sway-crosshair set ~/Pictures/my-crosshair.png    # load an image from any path
```

Or drop your images into `~/.config/sway-crosshair/crosshairs/` and cycle through them with `next` / `prev`, or select one by file name:

```sh
mkdir -p ~/.config/sway-crosshair/crosshairs
cp my-crosshair.png ~/.config/sway-crosshair/crosshairs/
sway-crosshair set my-crosshair.png
```

Images are scaled to fit the current `size` keeping their aspect ratio.

### Move and resize

```sh
sway-crosshair size 48        # absolute size
sway-crosshair size +4        # relative
sway-crosshair move 10 -5     # relative move
sway-crosshair pos 0 20       # absolute position from screen center
sway-crosshair center
```

### Edit mode

`sway-crosshair edit` toggles it. While active:

| Action | Effect |
|---|---|
| Left click + drag | Move the crosshair |
| Mouse wheel | Resize |
| Middle click | Center |
| Right click | Exit edit mode and save |

A dim veil, a yellow border and a dashed frame around the crosshair show that edit mode is on.

### All commands

| Command | Description |
|---|---|
| `toggle` / `show` / `hide` | Show or hide |
| `next` / `prev` | Cycle crosshairs (built-in + images in `crosshairs/`) |
| `set <name\|path>` | Choose a built-in crosshair or load an image |
| `list` | List available crosshairs |
| `size <N\|+N\|-N>` | Size in px |
| `move <dx> <dy>` | Relative move |
| `pos <x> <y>` | Absolute position from center |
| `center` | Reset to center |
| `color <#rrggbb[aa]>` | Color (built-in crosshairs) |
| `thickness <N\|+N\|-N>` | Line thickness |
| `gap <N\|+N\|-N>` | Center gap |
| `opacity <0..1\|+N\|-N>` | Opacity |
| `outline <on\|off>` | Black outline |
| `edit` | Toggle edit mode |
| `status` | Print current config |
| `save` | Save config |
| `quit` | Stop the overlay |
| `help` | Show help |

## Configuration file

`~/.config/sway-crosshair/config.toml` (created automatically):

```toml
shape = "cross-gap"
size = 32
thickness = 2.0
gap = 6.0
color = "#00ff00"
opacity = 1.0
outline = true
offset_x = 0
offset_y = 0
visible = true
```

## How it works

1. The daemon creates a fullscreen, transparent `layer-shell` surface on the Overlay layer with an **empty input region** (click-through).
2. The crosshair is drawn at the screen center plus an offset. Built-in shapes use [`tiny-skia`](https://crates.io/crates/tiny-skia); images are loaded with [`image`](https://crates.io/crates/image), scaled and cached.
3. It only redraws when something changes, synced with compositor frame callbacks.
4. Commands travel through a Unix socket at `$XDG_RUNTIME_DIR/sway-crosshair.sock`.
5. In edit mode the input region becomes the whole surface so it can receive pointer events; it goes back to click-through when you leave it.

## Troubleshooting

- **`el overlay no está corriendo` / overlay is not running**: start it with `sway-crosshair` (or add `exec sway-crosshair` to your Sway config).
- **`ya hay una instancia corriendo` / already running**: only one instance is allowed; use `sway-crosshair quit` first.
- **`el compositor no soporta wlr-layer-shell`**: your compositor does not implement layer-shell (e.g. GNOME).
- **My image does not show**: check the path and format, and run `sway-crosshair` from a terminal to see the error. A red crosshair means the image could not be loaded.
- **`feature edition2024 is required` when building**: your Rust is too old; install it with rustup (see above).
- **Edit mode has no keyboard control** on purpose, so the overlay never steals focus from your game. Use Sway key bindings for fine adjustments.

---

# Español

**Mira (crosshair) personalizable como overlay para Sway / Wayland**, escrita en Rust.

- Funciona como overlay `wlr-layer-shell`: se ve por encima de todo, incluso de ventanas en pantalla completa.
- **Click-through**: nunca captura el ratón ni el teclado.
- Miras por defecto **y tus propias imágenes** (se recomienda PNG con transparencia).
- Muévela y cambia su tamaño con comandos, atajos de teclado o un **modo edición** interactivo (arrastrando con el ratón).
- La configuración se guarda sola.

> Probado en Sway. Debería funcionar también en otros compositores con `wlr-layer-shell` (Hyprland, river, labwc, Wayfire, niri…). **No** funciona en GNOME (Mutter), que no soporta layer-shell.

## Características

| Característica | Detalle |
|---|---|
| Miras por defecto | `cross`, `cross-gap`, `cross-dot`, `t`, `x`, `dot`, `circle`, `circle-dot` |
| Imágenes propias | png, jpg, webp, gif, bmp |
| Personalización | color, tamaño, grosor, hueco central, opacidad, contorno negro |
| Posición | movimiento relativo / absoluto, centrar, arrastrar con el ratón |
| HiDPI | respeta el factor de escala de la salida |
| Persistencia | `~/.config/sway-crosshair/config.toml` |

## 1. Instalar Rust

Necesitas **Rust 1.85 o superior** (algunas dependencias usan la edición 2024 de Rust) y un enlazador C (`gcc`/`cc`). No hacen falta librerías de sistema adicionales.

Comprueba qué tienes:

```sh
rustc --version
cargo --version
```

Si es anterior a 1.85, o no está instalado, elige tu distro. **Ante la duda, usa `rustup`** (funciona en todas y siempre está actualizado).

### Cualquier distro (recomendado): rustup

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Antes instala un compilador/enlazador (mira cada distro abajo).

### Arch Linux / Manjaro / EndeavourOS

```sh
sudo pacman -S --needed base-devel rustup
rustup default stable
```

O sin rustup (Arch trae un Rust reciente): `sudo pacman -S --needed base-devel rust`

### Debian / Ubuntu / Linux Mint / Pop!_OS

```sh
sudo apt update
sudo apt install build-essential curl git
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

> Los paquetes `rustc`/`cargo` de Debian 12 y Ubuntu 24.04 son demasiado antiguos para este proyecto. Usa rustup. (Debian 13 "trixie" y posteriores traen una versión suficiente: `sudo apt install rustc cargo`.)

### Fedora

```sh
sudo dnf install gcc git rust cargo
```

### openSUSE

```sh
sudo zypper install gcc git rust cargo
```

### Alpine Linux

```sh
sudo apk add build-base git rust cargo
```

### Void Linux

```sh
sudo xbps-install -S base-devel git rust cargo
```

### Gentoo

```sh
sudo emerge --ask dev-lang/rust
```

### NixOS / Nix

```sh
nix-shell -p rustc cargo gcc git
```

### macOS / otros

No aplica: este programa es para Linux/Wayland.

## 2. Compilar e instalar

```sh
git clone https://github.com/<tu-usuario>/sway-crosshair.git
cd sway-crosshair
cargo build --release
install -Dm755 target/release/sway-crosshair ~/.local/bin/sway-crosshair
```

Asegúrate de que `~/.local/bin` esté en tu `PATH`.

## 3. Configuración en Sway

Agrega esto a `~/.config/sway/config`:

```
# Iniciar el overlay
exec sway-crosshair

# Mostrar / ocultar, cambiar de mira
bindsym $mod+F9        exec sway-crosshair toggle
bindsym $mod+F10       exec sway-crosshair next
bindsym $mod+Shift+F10 exec sway-crosshair prev

# Modo edición interactivo
bindsym $mod+F11       exec sway-crosshair edit

# Ajuste fino
bindsym $mod+Ctrl+Up    exec sway-crosshair move 0 -1
bindsym $mod+Ctrl+Down  exec sway-crosshair move 0 1
bindsym $mod+Ctrl+Left  exec sway-crosshair move -1 0
bindsym $mod+Ctrl+Right exec sway-crosshair move 1 0
bindsym $mod+Ctrl+plus  exec sway-crosshair size +2
bindsym $mod+Ctrl+minus exec sway-crosshair size -2
```

Recarga con `swaymsg reload`.

## 4. Uso

La primera ejecución (`sway-crosshair`) inicia el overlay. Cualquier llamada posterior con argumentos solo envía un comando a la instancia que ya está corriendo.

### Imágenes propias

```sh
sway-crosshair set ~/Imágenes/mi-mira.png    # cargar una imagen desde cualquier ruta
```

O deja tus imágenes en `~/.config/sway-crosshair/crosshairs/` y recórrelas con `next` / `prev`, o elige una por nombre de archivo:

```sh
mkdir -p ~/.config/sway-crosshair/crosshairs
cp mi-mira.png ~/.config/sway-crosshair/crosshairs/
sway-crosshair set mi-mira.png
```

Las imágenes se escalan al `size` actual conservando su proporción.

### Mover y cambiar tamaño

```sh
sway-crosshair size 48        # tamaño absoluto
sway-crosshair size +4        # relativo
sway-crosshair move 10 -5     # movimiento relativo
sway-crosshair pos 0 20       # posición absoluta desde el centro
sway-crosshair center
```

### Modo edición

`sway-crosshair edit` lo activa y desactiva. Mientras está activo:

| Acción | Efecto |
|---|---|
| Clic izquierdo + arrastrar | Mover la mira |
| Rueda del ratón | Cambiar tamaño |
| Clic central | Centrar |
| Clic derecho | Salir del modo edición y guardar |

Un velo oscuro leve, un borde amarillo y un marco discontinuo alrededor de la mira indican que estás en modo edición.

### Todos los comandos

| Comando | Descripción |
|---|---|
| `toggle` / `show` / `hide` | Mostrar u ocultar |
| `next` / `prev` | Recorrer miras (por defecto + imágenes en `crosshairs/`) |
| `set <nombre\|ruta>` | Elegir una mira por defecto o cargar una imagen |
| `list` | Listar miras disponibles |
| `size <N\|+N\|-N>` | Tamaño en px |
| `move <dx> <dy>` | Mover relativo |
| `pos <x> <y>` | Posición absoluta desde el centro |
| `center` | Volver al centro |
| `color <#rrggbb[aa]>` | Color (miras por defecto) |
| `thickness <N\|+N\|-N>` | Grosor de línea |
| `gap <N\|+N\|-N>` | Hueco central |
| `opacity <0..1\|+N\|-N>` | Opacidad |
| `outline <on\|off>` | Contorno negro |
| `edit` | Activar / desactivar modo edición |
| `status` | Mostrar la configuración actual |
| `save` | Guardar configuración |
| `quit` | Cerrar el overlay |
| `help` | Mostrar ayuda |

## Archivo de configuración

`~/.config/sway-crosshair/config.toml` (se crea automáticamente):

```toml
shape = "cross-gap"
size = 32
thickness = 2.0
gap = 6.0
color = "#00ff00"
opacity = 1.0
outline = true
offset_x = 0
offset_y = 0
visible = true
```

## Cómo funciona

1. El daemon crea una superficie `layer-shell` transparente a pantalla completa en la capa Overlay con una **región de entrada vacía** (click-through).
2. La mira se dibuja en el centro de la pantalla más un desplazamiento. Las formas por defecto usan [`tiny-skia`](https://crates.io/crates/tiny-skia); las imágenes se cargan con [`image`](https://crates.io/crates/image), se escalan y se guardan en caché.
3. Solo redibuja cuando algo cambia, sincronizado con los frame callbacks del compositor.
4. Los comandos viajan por un socket Unix en `$XDG_RUNTIME_DIR/sway-crosshair.sock`.
5. En modo edición la región de entrada pasa a ser toda la superficie para recibir eventos del puntero; al salir vuelve a ser click-through.

## Solución de problemas

- **`el overlay no está corriendo`**: inícialo con `sway-crosshair` (o agrega `exec sway-crosshair` a tu config de Sway).
- **`ya hay una instancia corriendo`**: solo se permite una instancia; usa `sway-crosshair quit` antes.
- **`el compositor no soporta wlr-layer-shell`**: tu compositor no implementa layer-shell (por ejemplo GNOME).
- **Mi imagen no aparece**: revisa la ruta y el formato, y ejecuta `sway-crosshair` desde una terminal para ver el error. Una mira roja significa que la imagen no se pudo cargar.
- **`feature edition2024 is required` al compilar**: tu Rust es muy antiguo; instálalo con rustup (ver arriba).
- **El modo edición no tiene control por teclado** a propósito, para que el overlay nunca le quite el foco a tu juego. Usa atajos de Sway para el ajuste fino.
