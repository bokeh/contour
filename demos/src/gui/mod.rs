//! Contour Lab window, scene controls and input handling.
mod drawing;
use crate::{
    field::Field,
    scenes::{electrodes, stress, wake, Controls, Scene, SCENES},
};
use drawing::Overlays;
use eframe::egui::{
    self, vec2, Align2, Color32, FontId, Rect, RichText, Sense, TextureHandle, Vec2,
};

pub const INK: Color32 = Color32::from_rgb(19, 42, 57);
pub const TEAL: Color32 = Color32::from_rgb(16, 102, 102);
const PAPER: Color32 = Color32::from_rgb(251, 250, 246);
const LIVE_MESH_DENSITY: usize = 125;

fn choice(active: bool, title: &str) -> egui::SelectableLabel {
    let text = RichText::new(title);
    egui::SelectableLabel::new(
        active,
        if active {
            text.strong().color(Color32::WHITE)
        } else {
            text
        },
    )
}

impl Controls {
    fn navigate(&mut self, mouse: egui::Response, rect: Rect) {
        let scale = 100. / f64::from(rect.width());
        if mouse.dragged() {
            let delta = mouse.drag_delta();
            self.center[0] -= f64::from(delta.x) * scale / self.zoom;
            self.center[1] += f64::from(delta.y) * scale / self.zoom;
        }
        if let Some(p) = mouse.hover_pos().filter(|p| rect.contains(*p)) {
            let zoom = mouse.ctx.input(|i| {
                if i.zoom_delta() != 1. {
                    i.zoom_delta()
                } else {
                    (i.smooth_scroll_delta.y / 180.).exp()
                }
            });
            if zoom != 1. {
                let offset = p - rect.center();
                self.zoom_at(
                    [f64::from(offset.x) * scale, -f64::from(offset.y) * scale],
                    f64::from(zoom),
                );
            }
        }
        let dragging = mouse.dragged();
        mouse.on_hover_cursor(if dragging {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }

    fn interact(&mut self, rect: Rect, pos: egui::Pos2) {
        let x = 100. * f64::from((pos.x - rect.center().x) / rect.width()).clamp(-0.49, 0.49);
        let y = 70. * f64::from((rect.center().y - pos.y) / rect.height()).clamp(-0.49, 0.49);
        match self.scene {
            Scene::Plate if x.hypot(y) > 8. => self.source = [x, y],
            Scene::Cylinder if x != 0. || y != 0. => self.phase = y.atan2(x).to_degrees(),
            Scene::Stress if x.hypot(y) > 8. => {
                self.phase = y.atan2(x).to_degrees().rem_euclid(180.)
            }
            Scene::Wake if (x + 33.).hypot(y) >= 6. => {
                self.eddy = Some(wake::Eddy {
                    center: [x, y],
                    strength: 1.,
                });
            }
            _ => (),
        }
    }
}

pub struct App {
    overlays: Overlays,
    options: Controls,
    playing: bool,
    field: Field,
    pending_density: usize,
    pixels: Vec<u8>,
    texture: Option<TextureHandle>,
}

impl App {
    pub fn new(scene: Scene) -> Self {
        let options = Controls::new(scene);
        Self {
            options,
            overlays: Overlays::default(),
            playing: scene == Scene::Wake,
            field: Field::new(options),
            pending_density: options.density,
            pixels: vec![],
            texture: None,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.show(ctx);
    }
}

impl App {
    fn rebuild(&mut self) {
        self.field = Field::new(self.options);
        self.overlays = Overlays::default();
    }

    fn reset(&mut self, scene: Scene) {
        self.options = Controls::new(scene);
        self.pending_density = scene.density();
        self.playing = scene == Scene::Wake;
    }

    fn density(&mut self, ui: &mut egui::Ui) {
        let scene = self.options.scene;
        let triangular = scene.triangular();
        let method = if triangular {
            "Marching triangles"
        } else {
            "Marching squares"
        };
        ui.label(RichText::new(method).strong().color(TEAL));
        ui.separator();
        ui.label(if triangular {
            "Mesh density"
        } else {
            "Grid width"
        });
        ui.spacing_mut().slider_width = if triangular { 120. } else { 180. };
        // Density changes in the FEM scenes solve three systems on the new mesh.
        let range = if scene == Scene::Cylinder {
            25..=241
        } else if scene.pads().is_some() {
            20..=110
        } else {
            20..=860
        };
        let slider = ui.add(egui::Slider::new(&mut self.pending_density, range).logarithmic(true));
        // Only the placement and density controls change the mesh here.
        let regrade = triangular
            && ui
                .checkbox(&mut self.options.graded, "Graded mesh")
                .on_hover_text(
                    "Concentrate triangles near features at a similar total triangle count",
                )
                .changed();
        if regrade || (!slider.dragged() && self.pending_density != self.options.density) {
            self.options.density = self.pending_density;
            self.rebuild();
        }
        if triangular {
            let n = self.field.triangle_count;
            let count = if n >= 1_000_000 {
                format!("{},{:03},{:03}", n / 1_000_000, n / 1000 % 1000, n % 1000)
            } else if n >= 1000 {
                format!("{},{:03}", n / 1000, n % 1000)
            } else {
                n.to_string()
            };
            ui.label(
                RichText::new(format!("{count} triangles"))
                    .color(TEAL)
                    .strong(),
            );
            ui.checkbox(&mut self.options.mesh, "Show mesh");
        } else {
            let nx = self.options.density;
            ui.label(
                RichText::new(format!("{nx} × {} grid", scene.grid_height(nx)))
                    .color(TEAL)
                    .strong(),
            );
            if scene == Scene::Cylinder {
                ui.checkbox(&mut self.options.mesh, "Show grid")
                    .on_hover_text("Draw the rings and rays used by marching squares");
            }
        }
        if self.field.terrain.is_some() {
            ui.checkbox(&mut self.options.hillshade, "Hillshade")
                .on_hover_text("Light exposed terrain from the northwest");
        }
        if self.pending_density != self.options.density {
            ui.label("Release to rebuild");
        } else if scene == Scene::Plate {
            if self.options.graded && self.options.source != self.field.mesh_source {
                ui.label("Release to refine");
            } else {
                ui.label("Drag source  /  °C");
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let scene = self.options.scene;
        match scene {
            Scene::Plate => (),
            Scene::Cylinder => {
                ui.spacing_mut().slider_width = 130.;
                ui.label("Drag to turn");
                ui.add(
                    egui::Slider::new(&mut self.options.phase, -180.0..=180.)
                        .text("Flow angle")
                        .suffix("°"),
                );
                ui.add(egui::Slider::new(&mut self.options.circulation, -1.0..=1.0)
                    .text("Circulation").fixed_decimals(2))
                    .on_hover_text("Circulation divided by 2π times flow speed and radius. Positive turns counterclockwise.");
                ui.label("Stream function ψ / (U R)");
            }
            Scene::Tides | Scene::River => {
                let (title, range) = if scene == Scene::Tides {
                    ("Stonington, Maine", -2.0..=20.)
                } else {
                    ("San Juan River, Utah", 1220.0..=1440.)
                };
                ui.spacing_mut().item_spacing.x = 8.;
                ui.strong(title).on_hover_text(if scene == Scene::Tides {
                    "NOAA CUDEM · Zero on the NAVD88 elevation scale can differ from local mean sea level."
                } else {
                    "Mapzen / USGS · Flood depth is the difference between water level and the terrain surface. Riverbed depths are unknown."
                });
                ui.spacing_mut().slider_width = 100.;
                ui.add(
                    egui::Slider::new(&mut self.options.water, range)
                        .text("Water level")
                        .suffix(" m"),
                );
                ui.add(
                    egui::Slider::new(&mut self.options.erosion, 0.0..=5.)
                        .text("Erosion")
                        .fixed_decimals(2),
                )
                .on_hover_text(
                    "Illustrative runoff erosion, from the original survey to stronger incision",
                );
                ui.checkbox(&mut self.options.depths, "Depth contours")
                    .on_hover_text("Show depth bands below the selected water level");
                ui.separator();
                ui.label("Land");
                for (relative, label) in [(false, "Absolute"), (true, "Relative")] {
                    let button = choice(self.options.relative == relative, label);
                    if ui.add(button).clicked() {
                        self.options.relative = relative;
                    }
                }
            }
            Scene::Stress => {
                ui.spacing_mut().slider_width = 124.;
                ui.label("Drag to rotate");
                ui.add(
                    egui::Slider::new(&mut self.options.phase, 0.0..=180.)
                        .text("Direction")
                        .suffix("°"),
                );
                ui.add(
                    egui::Slider::new(
                        &mut self.options.transverse,
                        -stress::TENSION..=stress::TENSION,
                    )
                    .text("Cross load")
                    .suffix(" MPa")
                    .integer(),
                )
                .on_hover_text("Negative loads push inward. Positive loads pull outward.");
                ui.label("von Mises / far field");
            }
            Scene::Electrodes | Scene::Membrane => {
                let (title, limit, legend) = if scene == Scene::Electrodes {
                    ("Contact voltage", 10., "Potential (V)")
                } else {
                    ("Pressure (Pa)", 300., "Deflection (mm)")
                };
                ui.strong("FEM")
                    .on_hover_text("Linear triangular elements · Rebuild the mesh to solve again");
                ui.label(title);
                ui.spacing_mut().slider_width = 105.;
                for (letter, load) in ["A", "B", "C"].into_iter().zip(&mut self.options.loads) {
                    ui.strong(letter);
                    ui.add(egui::Slider::new(load, -limit..=limit).integer());
                }
                ui.label(legend);
            }
            _ => {
                ui.label(match scene {
                    Scene::Wake => "Vorticity",
                    Scene::Julia => "Escape time",
                    _ => "Displacement",
                });
                if scene == Scene::Julia {
                    if ui.button("−").clicked() {
                        self.options.zoom_at([0., 0.], 0.5);
                    }
                    ui.monospace(format!("{:.1}×", self.options.zoom));
                    if ui.button("+").clicked() {
                        self.options.zoom_at([0., 0.], 2.);
                    }
                    ui.label("Scroll to zoom · Drag to pan");
                }
                if ui
                    .button(if self.playing { "Pause" } else { "Play" })
                    .clicked()
                {
                    self.playing = !self.playing;
                }
                if scene == Scene::Wake {
                    ui.label("Click or drag to stir the wake · Release to let the swirl drift");
                    return;
                }
                ui.spacing_mut().slider_width = (ui.available_width() - 160.).clamp(100., 350.);
                if ui
                    .add(
                        egui::Slider::new(&mut self.options.phase, 0.0..=360.)
                            .text("Phase")
                            .suffix("°"),
                    )
                    .changed()
                {
                    self.playing = false;
                }
            }
        }
    }

    fn scenes(&mut self, ui: &mut egui::Ui) {
        for (triangular, group) in [(false, "GRIDS"), (true, "MESHES")] {
            ui.horizontal(|ui| {
                let (heading, _) = ui.allocate_exact_size(vec2(76., 26.), Sense::hover());
                ui.painter()
                    .rect_filled(heading, 2., Color32::from_rgb(218, 234, 230));
                ui.painter().text(
                    heading.center(),
                    Align2::CENTER_CENTER,
                    group,
                    FontId::monospace(14.),
                    TEAL,
                );
                ui.separator();
                for (scene, title, _) in SCENES
                    .into_iter()
                    .filter(|(s, _, _)| s.triangular() == triangular)
                {
                    let active = scene == self.options.scene;
                    let button = choice(active, title);
                    if ui.add_sized([119., 26.], button).clicked() && !active {
                        self.reset(scene);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if triangular {
                        ui.checkbox(&mut self.options.lines, "Lines");
                    } else if ui.button("Reset").clicked() {
                        self.reset(self.options.scene);
                    }
                });
            });
        }
    }

    fn show(&mut self, ctx: &egui::Context) {
        let before = self.options;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(20).fill(PAPER))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(12., 8.);
                ui.spacing_mut().interact_size.y = 26.;
                self.scenes(ui);
                ui.separator();
                let plate = self.options.scene == Scene::Plate;
                if before.scene != self.options.scene
                    || before.density != self.options.density
                    || before.graded != self.options.graded
                {
                    self.rebuild();
                }
                ui.horizontal(|ui| self.density(ui));
                if !plate {
                    ui.horizontal(|ui| self.controls(ui));
                }
                if self.playing {
                    let dt = f64::from(ctx.input(|i| i.stable_dt.min(0.1)));
                    self.options.phase = (self.options.phase + 60. * dt) % 360.;
                    self.options.eddy = self.options.eddy.and_then(|eddy| eddy.advance(dt));
                    ctx.request_repaint();
                }
                let key_height = if self.field.terrain.is_some() {
                    67.
                } else {
                    55.
                };
                let width = ui
                    .available_width()
                    .min((ui.available_height() - key_height) / 0.7);
                let interactive = plate
                    || matches!(
                        self.options.scene,
                        Scene::Wake | Scene::Stress | Scene::Cylinder
                    );
                let (row, mouse) = ui.allocate_exact_size(
                    vec2(ui.available_width(), 0.7 * width),
                    if interactive || self.options.scene == Scene::Julia {
                        Sense::click_and_drag()
                    } else {
                        Sense::hover()
                    },
                );
                let rect = Rect::from_center_size(row.center(), vec2(width, width * 0.7));
                let dragging = mouse.is_pointer_button_down_on();
                if interactive {
                    if let Some(pos) = mouse.interact_pointer_pos().filter(|p| rect.contains(*p)) {
                        self.options.interact(rect, pos);
                    }
                    mouse.on_hover_cursor(egui::CursorIcon::Crosshair);
                } else if self.options.scene == Scene::Julia {
                    self.options.navigate(mouse, rect);
                }
                // Dense meshes preview the temperature on the previous triangulation
                // during a drag. Release must repaint even if the source hasn't moved.
                let remesh = plate
                    && self.options.graded
                    && self.options.source != self.field.mesh_source
                    && (self.options.density <= LIVE_MESH_DENSITY || !dragging);
                if remesh {
                    self.rebuild();
                    ctx.request_repaint(); // Refresh the triangle count above the plot.
                }
                let field = &mut self.field;
                let extent = rect.size() * ctx.pixels_per_point();
                let size = [extent.x.round() as usize, extent.y.round() as usize];
                if remesh
                    || before != self.options
                    || self.texture.as_ref().is_none_or(|t| t.size() != size)
                {
                    self.overlays.relief = None;
                    field.paint(self.options, size, &mut self.pixels);
                    let image = egui::ColorImage::from_rgb(size, &self.pixels);
                    if let Some(texture) = &mut self.texture {
                        texture.set(image, egui::TextureOptions::LINEAR);
                    } else {
                        self.texture =
                            Some(ctx.load_texture("field", image, egui::TextureOptions::LINEAR));
                    }
                }
                ui.painter().image(
                    self.texture.as_ref().unwrap().id(),
                    rect,
                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                    Color32::WHITE,
                );
                self.overlays.details(field, ui, rect, self.options);
                if plate {
                    let [x, y] = self.options.source;
                    let p = rect.center() + vec2(x as f32, -y as f32) * width / 100.;
                    ui.painter().circle_filled(p, 7., INK);
                    ui.painter().circle_stroke(p, 7., (2., Color32::WHITE));
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "BORE",
                        FontId::proportional(12.),
                        INK,
                    );
                }
                if let Some(pads) = self.options.scene.pads() {
                    for (letter, [x, y]) in ["A", "B", "C"].into_iter().zip(pads) {
                        let center = rect.center() + vec2(x as f32, -y as f32) * width / 100.;
                        if self.options.scene == Scene::Electrodes {
                            let half = vec2(electrodes::HALF_LENGTH as f32, 0.) * width / 100.;
                            let bar = [center - half, center + half];
                            ui.painter().line_segment(bar, (4., INK));
                            ui.painter().line_segment(bar, (1.5, PAPER));
                        }
                        ui.painter().circle(center, 11., PAPER, (1.4, INK));
                        ui.painter().text(
                            center,
                            Align2::CENTER_CENTER,
                            letter,
                            FontId::proportional(14.),
                            INK,
                        );
                    }
                    if self.options.scene == Scene::Membrane {
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            "Fixed",
                            FontId::proportional(14.),
                            INK,
                        );
                    }
                }
                if self.options.scene == Scene::Wake {
                    let center = rect.center() - vec2(0.33 * width, 0.);
                    ui.painter().circle(
                        center,
                        0.06 * width,
                        Color32::from_rgb(226, 231, 228),
                        (1.8, INK),
                    );
                    ui.painter()
                        .arrow(center - vec2(14., 0.), vec2(28., 0.), (2., INK));
                }
                if self.options.scene == Scene::Stress {
                    self.options.draw_loads(ui.painter(), rect);
                }
                field.key(ui, rect, self.options);
            });
    }
}

#[cfg(test)]
mod tests;
