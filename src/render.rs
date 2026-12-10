//! Dibujo de la mira (formas por defecto con tiny-skia e imágenes personalizadas).

use crate::config::{is_builtin, Config};
use image::{imageops::FilterType, RgbaImage};
use std::path::PathBuf;
use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, StrokeDash, Transform,
};

/// Caché de la imagen cargada y de su versión escalada.
#[derive(Default)]
pub struct ImageCache {
    path: Option<PathBuf>,
    orig: Option<RgbaImage>,
    scaled: Option<(u32, RgbaImage)>,
}

impl ImageCache {
    fn get(&mut self, path: &str, target: u32) -> Option<&RgbaImage> {
        let p = PathBuf::from(path);
        if self.path.as_ref() != Some(&p) {
            self.orig = match image::open(&p) {
                Ok(i) => Some(i.to_rgba8()),
                Err(e) => {
                    eprintln!("no se pudo cargar {path}: {e}");
                    None
                }
            };
            self.path = Some(p);
            self.scaled = None;
        }
        let orig = self.orig.as_ref()?;
        if self.scaled.as_ref().map(|(t, _)| *t) != Some(target) {
            let (w, h) = orig.dimensions();
            let k = target as f32 / w.max(h) as f32;
            let nw = ((w as f32 * k).round() as u32).max(1);
            let nh = ((h as f32 * k).round() as u32).max(1);
            let img = if (nw, nh) == (w, h) {
                orig.clone()
            } else {
                image::imageops::resize(orig, nw, nh, FilterType::Lanczos3)
            };
            self.scaled = Some((target, img));
        }
        self.scaled.as_ref().map(|(_, i)| i)
    }
}

enum Prim {
    Rect(f32, f32, f32, f32), // x, y, w, h relativos al centro
    Ring(f32, f32),           // radio, grosor
    Disc(f32),                // radio
    Line(f32, f32, f32, f32, f32), // x1,y1,x2,y2,grosor
}

fn prims(shape: &str, size: f32, t: f32, gap: f32) -> Vec<Prim> {
    let half = size / 2.0;
    let g = gap.clamp(0.0, half - 1.0);
    let full_h = Prim::Rect(-half, -t / 2.0, size, t);
    let full_v = Prim::Rect(-t / 2.0, -half, t, size);
    let arms = |g: f32| {
        vec![
            Prim::Rect(g, -t / 2.0, half - g, t),
            Prim::Rect(-half, -t / 2.0, half - g, t),
            Prim::Rect(-t / 2.0, -half, t, half - g),
            Prim::Rect(-t / 2.0, g, t, half - g),
        ]
    };
    match shape {
        "cross" => vec![full_h, full_v],
        "cross-gap" => arms(g),
        "cross-dot" => {
            let mut v = arms(g.max(t * 2.0));
            v.push(Prim::Disc((t * 0.9).max(1.0)));
            v
        }
        "t" => vec![
            full_h,
            Prim::Rect(-t / 2.0, g, t, half - g),
        ],
        "x" => vec![
            Prim::Line(-half, -half, half, half, t),
            Prim::Line(-half, half, half, -half, t),
        ],
        "dot" => vec![Prim::Disc((size * 0.125).max(t))],
        "circle" => vec![Prim::Ring(half - t / 2.0, t)],
        "circle-dot" => vec![Prim::Ring(half - t / 2.0, t), Prim::Disc((t * 1.2).max(1.5))],
        _ => vec![full_h, full_v],
    }
}

fn draw_prims(pm: &mut Pixmap, list: &[Prim], cx: f32, cy: f32, grow: f32, color: Color) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    for p in list {
        match *p {
            Prim::Rect(x, y, w, h) => {
                if let Some(r) = Rect::from_xywh(
                    cx + x - grow,
                    cy + y - grow,
                    (w + 2.0 * grow).max(0.1),
                    (h + 2.0 * grow).max(0.1),
                ) {
                    pm.fill_rect(r, &paint, Transform::identity(), None);
                }
            }
            Prim::Disc(r) => {
                if let Some(path) = PathBuilder::from_circle(cx, cy, r + grow) {
                    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
            Prim::Ring(r, w) => {
                if let Some(path) = PathBuilder::from_circle(cx, cy, r.max(0.5)) {
                    let stroke = Stroke { width: w + 2.0 * grow, ..Stroke::default() };
                    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }
            Prim::Line(x1, y1, x2, y2, w) => {
                let mut pb = PathBuilder::new();
                pb.move_to(cx + x1, cy + y1);
                pb.line_to(cx + x2, cy + y2);
                if let Some(path) = pb.finish() {
                    let stroke = Stroke { width: w + 2.0 * grow, ..Stroke::default() };
                    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }
        }
    }
}

/// Dibuja el frame completo. `w`/`h` son píxeles físicos; `scale` el factor de escala de la salida.
pub fn render(
    cfg: &Config,
    cache: &mut ImageCache,
    w: u32,
    h: u32,
    scale: u32,
    edit: bool,
) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    let s = scale as f32;

    if edit {
        // Velo tenue para indicar el modo edición.
        pm.fill(Color::from_rgba8(0, 0, 0, 60));
    }

    // Tamaño par para que los bordes caigan sobre píxeles enteros.
    let size_px = (((cfg.size as f32 * s).round() as u32).max(2) & !1) as f32;
    let t = (cfg.thickness * s).round().max(1.0);
    let gap = cfg.gap * s;

    let mut cx = (w / 2) as f32 + cfg.offset_x as f32 * s;
    let mut cy = (h / 2) as f32 + cfg.offset_y as f32 * s;

    let show = cfg.visible || edit;
    if show {
        let alpha = cfg.opacity.clamp(0.0, 1.0);
        if is_builtin(&cfg.shape) {
            // Líneas de grosor impar centradas en .5 quedan nítidas.
            if (t as u32) % 2 == 1 {
                cx += 0.5;
                cy += 0.5;
            }
            let list = prims(&cfg.shape, size_px, t, gap);
            if cfg.outline {
                draw_prims(&mut pm, &list, cx, cy, 1.0 * s.max(1.0), Color::from_rgba(0.0, 0.0, 0.0, 0.85 * alpha).unwrap());
            }
            let [r, g, b, a] = cfg.rgba();
            draw_prims(
                &mut pm,
                &list,
                cx,
                cy,
                0.0,
                Color::from_rgba8(r, g, b, (a as f32 * alpha).round() as u8),
            );
        } else if let Some(img) = cache.get(&cfg.shape, size_px as u32) {
            blit(&mut pm, img, cx.floor() as i32, cy.floor() as i32, alpha);
        } else {
            // Imagen inválida: mira de emergencia.
            let list = prims("cross-gap", size_px, t, gap);
            draw_prims(&mut pm, &list, cx, cy, 0.0, Color::from_rgba8(255, 0, 0, 255));
        }
    }

    if edit {
        // Marco discontinuo alrededor de la mira.
        let half = size_px / 2.0 + 6.0 * s;
        if let Some(r) = Rect::from_xywh(cx - half, cy - half, half * 2.0, half * 2.0) {
            let path = PathBuilder::from_rect(r);
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(255, 255, 255, 220));
            let stroke = Stroke {
                width: (2.0 * s).max(1.0),
                dash: StrokeDash::new(vec![8.0 * s, 6.0 * s], 0.0),
                ..Stroke::default()
            };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
        // Borde de pantalla.
        if let Some(r) = Rect::from_xywh(2.0, 2.0, w as f32 - 4.0, h as f32 - 4.0) {
            let path = PathBuilder::from_rect(r);
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(255, 200, 0, 230));
            let stroke = Stroke { width: 4.0 * s, ..Stroke::default() };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
    Some(pm)
}

/// Copia una imagen RGBA (no premultiplicada) centrada en (cx, cy).
fn blit(pm: &mut Pixmap, img: &RgbaImage, cx: i32, cy: i32, opacity: f32) {
    let (iw, ih) = img.dimensions();
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let x0 = cx - iw as i32 / 2;
    let y0 = cy - ih as i32 / 2;
    let data = pm.data_mut();
    for (x, y, px) in img.enumerate_pixels() {
        let dx = x0 + x as i32;
        let dy = y0 + y as i32;
        if dx < 0 || dy < 0 || dx >= pw || dy >= ph {
            continue;
        }
        let a = px[3] as f32 / 255.0 * opacity;
        let i = ((dy * pw + dx) * 4) as usize;
        data[i] = (px[0] as f32 * a).round() as u8;
        data[i + 1] = (px[1] as f32 * a).round() as u8;
        data[i + 2] = (px[2] as f32 * a).round() as u8;
        data[i + 3] = (a * 255.0).round() as u8;
    }
}
