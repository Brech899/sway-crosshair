//! Configuración persistente y utilidades de rutas.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Miras incluidas por defecto.
pub const BUILTINS: &[&str] = &[
    "cross",
    "cross-gap",
    "cross-dot",
    "t",
    "x",
    "dot",
    "circle",
    "circle-dot",
];

pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Nombre de una mira por defecto o ruta absoluta a una imagen.
    pub shape: String,
    /// Tamaño total en píxeles lógicos.
    pub size: u32,
    /// Grosor de las líneas (miras por defecto).
    pub thickness: f32,
    /// Hueco central (cross-gap, cross-dot, t).
    pub gap: f32,
    /// Color "#rrggbb" o "#rrggbbaa".
    pub color: String,
    /// Opacidad global 0.0 - 1.0 (también aplica a imágenes).
    pub opacity: f32,
    /// Contorno negro alrededor de las miras por defecto.
    pub outline: bool,
    /// Desplazamiento respecto al centro de la pantalla.
    pub offset_x: i32,
    pub offset_y: i32,
    pub visible: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            shape: "cross-gap".into(),
            size: 32,
            thickness: 2.0,
            gap: 6.0,
            color: "#00ff00".into(),
            opacity: 1.0,
            outline: true,
            offset_x: 0,
            offset_y: 0,
            visible: true,
        }
    }
}

pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("sway-crosshair")
}

/// Carpeta donde puedes dejar imágenes para que `next`/`prev` las recorran.
pub fn crosshairs_dir() -> PathBuf {
    config_dir().join("crosshairs")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("sway-crosshair.sock")
}

impl Config {
    pub fn load() -> Self {
        match std::fs::read_to_string(config_path()) {
            Ok(s) => toml::from_str(&s).unwrap_or_else(|e| {
                eprintln!("config inválida ({e}), usando valores por defecto");
                Config::default()
            }),
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        match toml::to_string_pretty(self) {
            Ok(s) => {
                if let Err(e) = std::fs::write(config_path(), s) {
                    eprintln!("no se pudo guardar la config: {e}");
                }
            }
            Err(e) => eprintln!("no se pudo serializar la config: {e}"),
        }
    }

    pub fn rgba(&self) -> [u8; 4] {
        parse_color(&self.color).unwrap_or([0, 255, 0, 255])
    }

    /// Lista de todas las miras disponibles: por defecto + imágenes en la carpeta crosshairs.
    pub fn all_shapes() -> Vec<String> {
        let mut v: Vec<String> = BUILTINS.iter().map(|s| s.to_string()).collect();
        if let Ok(rd) = std::fs::read_dir(crosshairs_dir()) {
            let mut files: Vec<String> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| IMAGE_EXTS.contains(&e.to_lowercase().as_str()))
                        .unwrap_or(false)
                })
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            files.sort();
            v.extend(files);
        }
        v
    }

    pub fn cycle(&mut self, dir: i32) {
        let all = Self::all_shapes();
        let idx = all.iter().position(|s| *s == self.shape).unwrap_or(0) as i32;
        let n = all.len() as i32;
        self.shape = all[(((idx + dir) % n + n) % n) as usize].clone();
    }
}

pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let h = s.trim().trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

/// Resuelve el argumento de `set`/`load`: nombre builtin, ruta o nombre de archivo en crosshairs/.
pub fn resolve_shape(arg: &str) -> Result<String, String> {
    if is_builtin(arg) {
        return Ok(arg.to_string());
    }
    let expanded = if let Some(rest) = arg.strip_prefix("~/") {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(rest))
            .unwrap_or_else(|| PathBuf::from(arg))
    } else {
        PathBuf::from(arg)
    };
    for cand in [expanded.clone(), crosshairs_dir().join(arg)] {
        if cand.is_file() {
            return std::fs::canonicalize(&cand)
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(|e| e.to_string());
        }
    }
    Err(format!(
        "'{arg}' no es una mira por defecto ni un archivo existente (miras: {})",
        BUILTINS.join(", ")
    ))
}

/// Aplica un valor absoluto ("48") o relativo ("+4", "-4").
pub fn apply_f32(cur: f32, arg: &str) -> Result<f32, String> {
    let v: f32 = arg.parse().map_err(|_| format!("número inválido: {arg}"))?;
    Ok(if arg.starts_with('+') || arg.starts_with('-') { cur + v } else { v })
}
