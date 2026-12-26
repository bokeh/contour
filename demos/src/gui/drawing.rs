//! Texture caches, annotations and legends for the desktop view.
use super::{Controls, Scene, INK, PAPER};
use crate::field::WIRE_SIZE;
use crate::{
    field::Field,
    scenes::{cylinder, stress, terrain},
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, TextureHandle, Vec2};
use plotters::style::RGBColor;

#[derive(Default)]
pub(super) struct Overlays {
    overlay: Option<TextureHandle>,
    pub(super) relief: Option<TextureHandle>,
}

impl Overlays {
    pub(super) fn details(&mut self, field: &Field, ui: &egui::Ui, rect: Rect, options: Controls) {
        let painter = ui.painter().with_clip_rect(rect);
        let uv = Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.));
        if let Some(terrain) = field.terrain.as_ref().filter(|_| options.hillshade) {
            let relief = self.relief.get_or_insert_with(|| {
                let pixels = terrain
                    .shading(options.water)
                    .map(|s| {
                        if s > 0. {
                            Color32::WHITE.gamma_multiply(s * 0.38)
                        } else {
                            Color32::from_black_alpha((-s * 95.) as u8)
                        }
                    })
                    .collect();
                let image = egui::ColorImage {
                    size: terrain::DEM_SIZE,
                    pixels,
                };
                ui.ctx()
                    .load_texture("hillshade", image, egui::TextureOptions::LINEAR)
            });
            painter.image(relief.id(), rect, uv, Color32::WHITE);
        }
        if options.mesh && field.triangle_count > 0 {
            let mask = self.overlay.get_or_insert_with(|| {
                let pixels = field
                    .mesh_mask
                    .iter()
                    .map(|&v| Color32::from_black_alpha(255 - v))
                    .collect();
                let image = egui::ColorImage {
                    size: WIRE_SIZE,
                    pixels,
                };
                ui.ctx()
                    .load_texture("triangles", image, egui::TextureOptions::LINEAR)
            });
            painter.image(mask.id(), rect, uv, Color32::WHITE);
        }
        let project = |&[x, y]: &contour::Point| {
            rect.center() + vec2(x as f32, -y as f32) * rect.width() / 100.
        };
        if options.scene == Scene::Cylinder && options.mesh {
            let nx = options.density;
            let stroke = (0.8, INK.gamma_multiply(0.35));
            for row in field.samples.chunks_exact(nx) {
                painter.add(egui::Shape::line(row.iter().map(project).collect(), stroke));
            }
            // Each column is straight. The last ray coincides with the first.
            let last = field.samples.len() - nx;
            for i in 0..nx - 1 {
                painter.line_segment(
                    [
                        project(&field.samples[i]),
                        project(&field.samples[last + i]),
                    ],
                    stroke,
                );
            }
        }
        for (highlight, path) in &field.strokes {
            let points = path.iter().map(project).collect();
            let line = if field.terrain.is_some() {
                if *highlight {
                    (1.25, INK.gamma_multiply(0.88))
                } else {
                    (0.8, INK.gamma_multiply(0.38))
                }
            } else if *highlight {
                (1.7, INK)
            } else {
                (0.95, INK.gamma_multiply(0.78))
            };
            painter.add(egui::Shape::line(points, line));
        }
        if options.scene == Scene::Cylinder {
            let radius = cylinder::RADIUS as f32 * rect.width() / 100.;
            painter.circle(rect.center(), radius, PAPER, (1.8, INK));
            let (sin, cos) = (options.phase as f32).to_radians().sin_cos();
            let arrow = vec2(cos, -sin) * radius * 1.1;
            painter.arrow(rect.center() - arrow * 0.5, arrow, (3., INK));
        }
    }
}

impl Field {
    pub(super) fn key(&self, ui: &egui::Ui, plot: Rect, options: Controls) {
        let y = plot.bottom() + if self.terrain.is_some() { 28. } else { 16. };
        let mut left = plot.left();
        let title = |x, text: &str| {
            ui.painter().text(
                pos2(x, y - 3.),
                Align2::CENTER_BOTTOM,
                text,
                FontId::proportional(13.),
                INK,
            );
        };
        if let Some(terrain) = self.terrain.as_ref().filter(|_| options.depths) {
            let right = left + plot.width() * 0.37;
            let depth = if options.scene == Scene::River {
                "Flood depth (m)"
            } else {
                "Depth below water (m)"
            };
            title((left + right) / 2., depth);
            Self::scale(ui, y, left, right, terrain.depths, terrain::BLUES);
            left = right + 32.;
        } else if self.terrain.is_some() {
            let RGBColor(r, g, b) = terrain::WATER;
            let swatch = Rect::from_min_size(pos2(left, y), vec2(46., 12.));
            ui.painter()
                .rect_filled(swatch, 0., Color32::from_rgb(r, g, b));
            ui.painter().text(
                pos2(swatch.center().x, y + 18.),
                Align2::CENTER_TOP,
                "Water",
                FontId::proportional(13.),
                INK,
            );
            left = swatch.right() + 24.;
        }
        if self.terrain.is_some() {
            let land = if options.relative {
                "Height above water (m)"
            } else if options.scene == Scene::Tides {
                "Land elevation (m NAVD88)"
            } else {
                "Land elevation (m)"
            };
            title((left + plot.right()) / 2., land);
        }
        Self::scale(
            ui,
            y,
            left,
            plot.right(),
            self.land_levels(options.relative),
            self.colors,
        );
    }

    fn scale(ui: &egui::Ui, y: f32, left: f32, right: f32, levels: &[f64], colors: &[RGBColor]) {
        let x = |i| left + i as f32 * (right - left) / colors.len() as f32;
        for (i, &RGBColor(r, g, b)) in colors.iter().enumerate() {
            ui.painter().rect_filled(
                Rect::from_min_max(pos2(x(i), y), pos2(x(i + 1), y + 12.)),
                0.,
                Color32::from_rgb(r, g, b),
            );
        }
        for (i, v) in levels.iter().enumerate() {
            // Leave room for four-digit elevations in a short window.
            if x(1) - left < 34. && i < colors.len() && (i % 2 == 1 || i + 1 == colors.len()) {
                continue;
            }
            ui.painter().text(
                pos2(x(i), y + 18.),
                Align2::CENTER_TOP,
                v.to_string(),
                FontId::proportional(13.),
                INK,
            );
        }
    }
}

impl Controls {
    pub(super) fn draw_loads(&self, painter: &egui::Painter, rect: Rect) {
        let (s, c) = (self.phase.to_radians() as f32).sin_cos();
        let cross = self.transverse;
        for (axis, load) in [(vec2(c, -s), stress::TENSION), (vec2(s, c), cross)] {
            if load == 0. {
                continue;
            }
            let ratio = (load / stress::TENSION) as f32;
            for sign in [-1., 1.] {
                let radius = axis * (sign * rect.width());
                let vector = radius * (0.03 * ratio.signum() + 0.05 * ratio);
                let start = rect.center() + 0.21 * radius - vector * 0.5;
                painter.arrow(start, vector, (5., PAPER));
                painter.arrow(start, vector, (2.5, INK));
                let label = rect.center() + 0.325 * radius;
                painter.rect_filled(Rect::from_center_size(label, vec2(72., 22.)), 4., PAPER);
                painter.text(
                    label,
                    Align2::CENTER_CENTER,
                    format!("{load:.0} MPa"),
                    FontId::proportional(13.),
                    INK,
                );
            }
        }
        // For |cross| <= tension, the maximum absolute hoop stress on the
        // rim occurs at right angles to the primary load.
        let peak = 3. * stress::TENSION - cross;
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("Rim peak\n{peak:.0} MPa"),
            FontId::proportional(15.),
            INK,
        );
    }
}
