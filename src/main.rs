mod config;
mod render;

use config::{apply_f32, resolve_shape, socket_path, Config, BUILTINS};
use render::ImageCache;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction},
        calloop_wayland_source::WaylandSource,
        client::{
            globals::registry_queue_init,
            protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
            Connection, QueueHandle,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

const HELP: &str = "\
sway-crosshair - mira personalizable para Sway/Wayland

USO:
  sway-crosshair [daemon]        Inicia el overlay (déjalo corriendo, p.ej. con `exec` en sway)
  sway-crosshair <comando>       Controla el overlay en ejecución

COMANDOS:
  toggle | show | hide           Mostrar / ocultar
  next | prev                    Cambiar de mira (por defecto + imágenes en ~/.config/sway-crosshair/crosshairs/)
  set <nombre|ruta>              Elegir mira por defecto o cargar una imagen (png, jpg, webp, gif, bmp)
  list                           Listar miras disponibles
  size <N|+N|-N>                 Tamaño en px
  move <dx> <dy>                 Mover relativo (px)
  pos <x> <y>                    Posición absoluta respecto al centro
  center                         Volver al centro
  color <#rrggbb[aa]>            Color (miras por defecto)
  thickness <N|+N|-N>            Grosor de línea
  gap <N|+N|-N>                  Hueco central
  opacity <0..1|+N|-N>           Opacidad
  outline <on|off>               Contorno negro
  edit                           Modo edición: arrastra con el ratón, rueda = tamaño,
                                 clic central = centrar, clic derecho = salir
  status                         Ver configuración actual
  save                           Guardar configuración
  quit                           Cerrar el overlay

MIRAS POR DEFECTO:";

// ───────────────────────────── App / Wayland ─────────────────────────────

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    qh: QueueHandle<App>,
    pointer: Option<wl_pointer::WlPointer>,

    width: u32,  // lógico
    height: u32, // lógico
    scale: u32,
    configured: bool,
    dirty: bool,
    frame_pending: bool,
    exit: bool,

    cfg: Config,
    image: ImageCache,

    edit: bool,
    pointer_pos: (f64, f64),
    drag: Option<((f64, f64), (i32, i32))>, // (pos al pulsar, offset al pulsar)
}

impl App {
    fn request_redraw(&mut self) {
        self.dirty = true;
        if !self.frame_pending {
            self.draw();
        }
    }

    fn draw(&mut self) {
        if !self.configured {
            return;
        }
        self.dirty = false;
        let scale = self.scale.max(1);
        let (bw, bh) = (self.width * scale, self.height * scale);
        if bw == 0 || bh == 0 {
            return;
        }
        let Some(pm) = render::render(&self.cfg, &mut self.image, bw, bh, scale, self.edit) else {
            return;
        };

        let stride = bw as i32 * 4;
        let (buffer, canvas) = match self.pool.create_buffer(
            bw as i32,
            bh as i32,
            stride,
            wl_shm::Format::Argb8888,
        ) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("error creando buffer: {e}");
                return;
            }
        };

        // tiny-skia: RGBA premultiplicado → ARGB8888 little-endian (B, G, R, A).
        for (dst, src) in canvas.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }

        let surface = self.layer.wl_surface();
        let _ = surface.set_buffer_scale(scale as i32);
        surface.damage_buffer(0, 0, bw as i32, bh as i32);
        surface.frame(&self.qh, surface.clone());
        if buffer.attach_to(surface).is_ok() {
            self.frame_pending = true;
        }
        self.layer.commit();
    }

    /// Click-through cuando no se edita; en modo edición la superficie recibe el puntero.
    fn apply_input_region(&mut self) {
        if self.edit {
            self.layer.wl_surface().set_input_region(None);
        } else if let Ok(region) = Region::new(&self.compositor) {
            self.layer.wl_surface().set_input_region(Some(region.wl_region()));
        }
    }

    fn set_edit(&mut self, on: bool) {
        if self.edit == on {
            return;
        }
        self.edit = on;
        self.drag = None;
        self.apply_input_region();
        if !on {
            self.cfg.save();
        }
        self.request_redraw();
    }

    /// Ejecuta un comando recibido por el socket y devuelve la respuesta.
    fn run_command(&mut self, line: &str) -> Result<String, String> {
        let mut it = line.split_whitespace();
        let cmd = it.next().ok_or("comando vacío")?;
        let args: Vec<&str> = it.collect();
        let arg = |i: usize| -> Result<&str, String> {
            args.get(i).copied().ok_or_else(|| format!("falta argumento para '{cmd}'"))
        };
        let mut changed = true;

        let reply = match cmd {
            "toggle" => {
                self.cfg.visible = !self.cfg.visible;
                String::new()
            }
            "show" => {
                self.cfg.visible = true;
                String::new()
            }
            "hide" => {
                self.cfg.visible = false;
                String::new()
            }
            "next" => {
                self.cfg.cycle(1);
                self.cfg.shape.clone()
            }
            "prev" => {
                self.cfg.cycle(-1);
                self.cfg.shape.clone()
            }
            "set" | "load" => {
                // Permite rutas con espacios.
                self.cfg.shape = resolve_shape(&args.join(" "))?;
                self.cfg.shape.clone()
            }
            "list" => {
                changed = false;
                Config::all_shapes().join("\n")
            }
            "size" => {
                let v = apply_f32(self.cfg.size as f32, arg(0)?)?;
                self.cfg.size = v.round().clamp(4.0, 4096.0) as u32;
                self.cfg.size.to_string()
            }
            "move" => {
                let dx: i32 = arg(0)?.parse().map_err(|_| "dx inválido")?;
                let dy: i32 = arg(1)?.parse().map_err(|_| "dy inválido")?;
                self.cfg.offset_x += dx;
                self.cfg.offset_y += dy;
                format!("{} {}", self.cfg.offset_x, self.cfg.offset_y)
            }
            "pos" => {
                self.cfg.offset_x = arg(0)?.parse().map_err(|_| "x inválido")?;
                self.cfg.offset_y = arg(1)?.parse().map_err(|_| "y inválido")?;
                String::new()
            }
            "center" => {
                self.cfg.offset_x = 0;
                self.cfg.offset_y = 0;
                String::new()
            }
            "color" => {
                let c = arg(0)?;
                config::parse_color(c).ok_or("color inválido, usa #rrggbb o #rrggbbaa")?;
                self.cfg.color = c.to_string();
                String::new()
            }
            "thickness" => {
                self.cfg.thickness = apply_f32(self.cfg.thickness, arg(0)?)?.clamp(1.0, 64.0);
                self.cfg.thickness.to_string()
            }
            "gap" => {
                self.cfg.gap = apply_f32(self.cfg.gap, arg(0)?)?.clamp(0.0, 2048.0);
                self.cfg.gap.to_string()
            }
            "opacity" => {
                self.cfg.opacity = apply_f32(self.cfg.opacity, arg(0)?)?.clamp(0.0, 1.0);
                self.cfg.opacity.to_string()
            }
            "outline" => {
                self.cfg.outline = match arg(0)? {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => return Err("usa on/off".into()),
                };
                String::new()
            }
            "edit" => {
                changed = false;
                let on = !self.edit;
                self.set_edit(on);
                String::new()
            }
            "status" => {
                changed = false;
                toml::to_string_pretty(&self.cfg).unwrap_or_default()
            }
            "save" => {
                changed = false;
                self.cfg.save();
                String::new()
            }
            "quit" | "exit" => {
                changed = false;
                self.cfg.save();
                self.exit = true;
                String::new()
            }
            _ => return Err(format!("comando desconocido: '{cmd}' (prueba `sway-crosshair help`)")),
        };

        if changed {
            self.cfg.save();
            self.request_redraw();
        }
        Ok(reply)
    }
}

fn handle_client(app: &mut App, mut stream: UnixStream) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return;
    }
    let reply = match app.run_command(line.trim()) {
        Ok(s) => format!("ok\n{s}"),
        Err(e) => format!("error\n{e}"),
    };
    let _ = stream.write_all(reply.as_bytes());
}

// ───────────────────────────── Handlers SCTK ─────────────────────────────

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        self.scale = new_factor.max(1) as u32;
        self.request_redraw();
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.frame_pending = false;
        if self.dirty {
            self.draw();
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (w, h) = configure.new_size;
        if w > 0 && h > 0 {
            self.width = w;
            self.height = h;
        }
        self.configured = true;
        self.request_redraw();
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        if !self.edit {
            return;
        }
        for ev in events {
            self.pointer_pos = ev.position;
            match ev.kind {
                PointerEventKind::Press { button, .. } => match button {
                    BTN_LEFT => {
                        self.drag = Some((ev.position, (self.cfg.offset_x, self.cfg.offset_y)));
                    }
                    BTN_MIDDLE => {
                        self.cfg.offset_x = 0;
                        self.cfg.offset_y = 0;
                        self.request_redraw();
                    }
                    BTN_RIGHT => {
                        self.set_edit(false);
                        return;
                    }
                    _ => {}
                },
                PointerEventKind::Release { button: BTN_LEFT, .. } => {
                    self.drag = None;
                    self.cfg.save();
                }
                PointerEventKind::Motion { .. } => {
                    if let Some((start, (ox, oy))) = self.drag {
                        self.cfg.offset_x = ox + (ev.position.0 - start.0).round() as i32;
                        self.cfg.offset_y = oy + (ev.position.1 - start.1).round() as i32;
                        self.request_redraw();
                    }
                }
                PointerEventKind::Axis { vertical, .. } => {
                    let step = if vertical.discrete != 0 {
                        -vertical.discrete as f32 * 2.0
                    } else {
                        -(vertical.absolute as f32) / 8.0
                    };
                    if step != 0.0 {
                        let new = (self.cfg.size as f32 + step).round().clamp(4.0, 4096.0);
                        self.cfg.size = new as u32;
                        self.request_redraw();
                    }
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_seat!(App);
delegate_pointer!(App);
delegate_layer!(App);
delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

// ───────────────────────────── main ─────────────────────────────

fn send_command(cmd: &str) -> Result<(), String> {
    let mut stream = UnixStream::connect(socket_path())
        .map_err(|_| "el overlay no está corriendo. Inícialo con `sway-crosshair`".to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
    stream.write_all(format!("{cmd}\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp).map_err(|e| e.to_string())?;
    let (status, body) = resp.split_once('\n').unwrap_or((resp.as_str(), ""));
    if status == "ok" {
        if !body.trim().is_empty() {
            println!("{}", body.trim_end());
        }
        Ok(())
    } else {
        Err(body.trim().to_string())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("daemon") => {
            if let Err(e) = run_daemon() {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        Some("help") | Some("-h") | Some("--help") => {
            println!("{HELP}\n  {}", BUILTINS.join(", "));
        }
        Some(_) => {
            if let Err(e) = send_command(&args.join(" ")) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
    }
}

fn run_daemon() -> Result<(), Box<dyn std::error::Error>> {
    // Instancia única.
    let sock = socket_path();
    if sock.exists() {
        if UnixStream::connect(&sock).is_ok() {
            return Err("ya hay una instancia corriendo".into());
        }
        let _ = std::fs::remove_file(&sock);
    }
    let listener = UnixListener::bind(&sock)?;
    listener.set_nonblocking(true)?;

    let conn = Connection::connect_to_env()?;
    let (globals, event_queue) = registry_queue_init(&conn)?;
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<App> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(handle.clone())?;

    let compositor = CompositorState::bind(&globals, &qh)?;
    let layer_shell = LayerShell::bind(&globals, &qh)
        .map_err(|_| "el compositor no soporta wlr-layer-shell")?;
    let shm = Shm::bind(&globals, &qh)?;

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("crosshair"), None);
    layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    layer.set_size(0, 0);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);

    let pool = SlotPool::new(1920 * 1080 * 4, &shm)?;

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        shm,
        pool,
        layer,
        qh: qh.clone(),
        pointer: None,
        width: 0,
        height: 0,
        scale: 1,
        configured: false,
        dirty: false,
        frame_pending: false,
        exit: false,
        cfg: Config::load(),
        image: ImageCache::default(),
        edit: false,
        pointer_pos: (0.0, 0.0),
        drag: None,
    };
    app.apply_input_region(); // vacía = click-through
    app.layer.commit();

    handle.insert_source(
        Generic::new(listener, Interest::READ, Mode::Level),
        |_, listener, app: &mut App| {
            loop {
                match listener.accept() {
                    Ok((stream, _)) => handle_client(app, stream),
                    Err(_) => break,
                }
            }
            Ok(PostAction::Continue)
        },
    )?;

    eprintln!("sway-crosshair listo. Socket: {}", sock.display());
    while !app.exit {
        event_loop.dispatch(None, &mut app)?;
    }
    let _ = std::fs::remove_file(&sock);
    Ok(())
}
