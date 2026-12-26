//! Sample the active scene and prepare its contour geometry without a window.
use crate::scenes::{
    cylinder, electrodes, fem, julia, membrane, stress, terrain, wake, Controls, Scene,
};
use contour::{Engine, Layers, Point};
use contour_demo::graded::{radial_mesh, terrain_mesh, thermal_plate};
use contour_demo::plot;
use contour_demo::{plate, waves};
use contour_tools::{axis, surface, Plate, LEVELS};
use plotters::prelude::*;

pub const WIRE_SIZE: [usize; 2] = [1200, 840];

pub struct Field {
    pub mesh_source: Point,
    engine: Engine,
    responses: Option<fem::Responses>,
    pub samples: Vec<Point>,
    pub triangle_count: usize,
    pub mesh_mask: Vec<u8>,
    pub strokes: Vec<(bool, Vec<Point>)>,
    pub values: Vec<f64>,
    pub colors: &'static [RGBColor],
    pub levels: Vec<f64>,
    pub terrain: Option<terrain::Terrain>,
}

impl Field {
    pub fn new(options: Controls) -> Self {
        let Controls {
            scene,
            density,
            source,
            ..
        } = options;
        let mut mesh_mask = Vec::new();
        let (levels, colors) = match scene {
            Scene::Plate => (&LEVELS[..], plate::HEAT),
            Scene::Stress => (stress::STRESS, stress::LOAD),
            Scene::River => (terrain::RELIEF, terrain::ROCK),
            Scene::Electrodes => (electrodes::LEVELS, electrodes::COLORS),
            Scene::Membrane => (membrane::LEVELS, membrane::COLORS),
            Scene::Tides => (terrain::HEIGHTS, terrain::COAST),
            Scene::Julia => (julia::ESCAPE, julia::CORAL),
            Scene::Wake => (wake::VORTICITY, wake::FLOW),
            Scene::Cylinder => (cylinder::LEVELS, cylinder::COLORS),
            Scene::Waves => (waves::WAVE_LEVELS, waves::WAVE),
        };
        let mut responses = None;
        let (engine, samples, triangle_count) = if scene.triangular() {
            let Plate { x, y, faces } = if !options.graded {
                surface(
                    density,
                    matches!(scene, Scene::Plate | Scene::Stress | Scene::Membrane),
                )
            } else {
                match scene {
                    Scene::Plate => thermal_plate(density, source),
                    Scene::Stress => radial_mesh(density, true, &[]),
                    Scene::Electrodes => electrodes::mesh(density),
                    Scene::Membrane => radial_mesh(density * 7 / 8, true, &membrane::PADS),
                    Scene::River => terrain_mesh(density, |x, y| terrain::CANYON.relief(x, y)),
                    _ => unreachable!(),
                }
            };
            let samples: Vec<_> = x.iter().zip(&y).map(|(&x, &y)| [x, y]).collect();
            responses = match scene {
                Scene::Electrodes => Some(electrodes::responses(&samples, &faces)),
                Scene::Membrane => Some(membrane::responses(&samples, &faces)),
                _ => None,
            };
            // Cache the wireframe while the mesh is fixed, including during
            // drag previews on dense plates.
            let mut rgb = vec![255; WIRE_SIZE[0] * WIRE_SIZE[1] * 3];
            let area =
                BitMapBackend::with_buffer(&mut rgb, (WIRE_SIZE[0] as u32, WIRE_SIZE[1] as u32))
                    .into_drawing_area();
            plot::mesh(
                &area,
                faces.iter().map(|face| face.map(|i| samples[i as usize])),
                BLACK,
            )
            .unwrap();
            drop(area);
            mesh_mask = rgb.into_iter().step_by(3).collect();
            let count = faces.len();
            (
                Engine::triangulation(x, y, faces, None).unwrap(),
                samples,
                count,
            )
        } else if scene == Scene::Cylinder {
            let ny = scene.grid_height(density);
            let samples = cylinder::grid(density, ny);
            let (x, y) = samples.iter().map(|&[x, y]| (x, y)).unzip();
            (Engine::grid(density, ny, x, y).unwrap(), samples, 0)
        } else {
            let (x, y) = (axis(50., density), axis(35., scene.grid_height(density)));
            let samples = y
                .iter()
                .flat_map(|&v| x.iter().map(move |&u| [u, v]))
                .collect();
            (Engine::grid(x.len(), y.len(), x, y).unwrap(), samples, 0)
        };
        Self {
            engine,
            responses,
            mesh_source: source,
            values: vec![0.; samples.len()],
            samples,
            triangle_count,
            mesh_mask,
            strokes: vec![],
            levels: levels.to_vec(),
            colors,
            terrain: scene.terrain(),
        }
    }

    pub fn land_levels(&self, relative: bool) -> &[f64] {
        match &self.terrain {
            Some(terrain) if relative => terrain.heights,
            _ => &self.levels,
        }
    }

    pub fn paint(&mut self, options: Controls, size: [usize; 2], pixels: &mut Vec<u8>) {
        let phase = options.phase.to_radians();
        let flow = phase.sin_cos();
        let limit = 192 + (options.zoom.log2().max(0.) * 12.).round() as usize;
        if let Some(terrain) = &mut self.terrain {
            terrain.erode(options.erosion);
        }
        for (i, (&[x, y], z)) in self.samples.iter().zip(&mut self.values).enumerate() {
            *z = match options.scene {
                Scene::Julia => {
                    let [a, b] = options.fractal_point([x, y]);
                    julia::julia(a, b, phase, limit)
                }
                Scene::River | Scene::Tides => self.terrain.as_ref().unwrap().elevation(x, y),
                Scene::Stress => stress::stress(x, y, phase, options.transverse),
                Scene::Electrodes | Scene::Membrane => {
                    let [a, b, c] = self.responses.as_ref().unwrap();
                    let [x, y, z] = options.loads;
                    x * a[i] + y * b[i] + z * c[i]
                }
                Scene::Plate => plate::temperature(x, y, options.source),
                Scene::Waves => waves::displacement(x, y, phase),
                Scene::Wake => wake::wake(x, y, phase, options.eddy),
                Scene::Cylinder => cylinder::stream([x, y], flow, options.circulation),
            }
        }
        if options.scene == Scene::Julia {
            julia::julia_levels(&mut self.levels, &self.values, limit);
        }

        // Keep the upper edge and colour of every exposed band, even a
        // partially flooded one. Depths are measured below the current water.
        let mut elevations = Vec::new();
        let mut palette = Vec::new();
        let (levels, colors, highlight) = if let Some(terrain) = &self.terrain {
            if options.depths {
                elevations.extend(terrain.depths.iter().map(|d| options.water - d));
                palette.extend_from_slice(terrain::BLUES);
            } else {
                elevations.extend([f64::NEG_INFINITY, options.water]);
                palette.push(terrain::WATER);
            }
            let offset = if options.relative { options.water } else { 0. };
            for (&height, &color) in self.land_levels(options.relative)[1..]
                .iter()
                .zip(self.colors)
            {
                let upper = height + offset;
                if upper > options.water {
                    elevations.push(upper);
                    palette.push(color);
                }
            }
            (elevations.as_slice(), palette.as_slice(), options.water)
        } else {
            (self.levels.as_slice(), self.colors, 0.)
        };
        let layers = if options.lines {
            Layers::Both
        } else {
            Layers::Fills
        };
        let out = self.engine.contours(&self.values, levels, layers).unwrap();
        pixels.resize(size[0] * size[1] * 3, 0);
        let area = BitMapBackend::with_buffer(pixels, (size[0] as u32, size[1] as u32))
            .into_drawing_area();
        plot::render(&area, levels, colors, out, false).unwrap();

        // Keep vertices in data coordinates. Plotters rounds to pixel indices
        // before stroking, while egui antialiases paths at subpixel positions.
        self.strokes.clear();
        for (i, span) in out.levels.windows(2).enumerate() {
            for j in span[0] as usize..span[1] as usize {
                let points = &out.lines[out.paths[j] as usize..out.paths[j + 1] as usize];
                self.strokes.push((levels[i] == highlight, points.to_vec()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cylinder_bands_cover_the_seam_and_leave_the_center_empty() {
        let [width, height] = [500, 350];
        let RGBColor(r, g, b) = plot::PAPER;
        let paper = [r, g, b];
        let mut pixels = vec![];
        for density in [25, 97, 241] {
            let mut options = Controls {
                density,
                ..Controls::new(Scene::Cylinder)
            };
            let mut field = Field::new(options);
            for (angle, circulation) in [(0., 0.), (90., -1.), (-180., 1.)] {
                options.phase = angle;
                options.circulation = circulation;
                field.paint(options, [width, height], &mut pixels);
                // The repeated column lies along the positive x axis.
                let row = pixels.chunks_exact(3 * width).nth(height / 2).unwrap();
                let ray = &row.as_chunks::<3>().0[width / 2..];
                assert_eq!(ray[0], paper);
                let radius = (cylinder::RADIUS * width as f64 / 100.) as usize;
                assert!(!ray[radius + 1..].contains(&paper));
            }
        }
    }

    #[test]
    fn grounded_electrode_corners_use_a_neutral_band() {
        let controls = Controls::new(Scene::Electrodes);
        let mut field = Field::new(controls);
        let size = [1000, 700];
        let mut pixels = vec![];
        field.paint(controls, size, &mut pixels);
        let zero = field.levels.partition_point(|&level| level < 0.);
        let corner = (size[0] * (size[1] - 2) + 1) * 3;
        // Three grounded boundary vertices can enclose a small corner face.
        // Its exactly zero field belongs in the neutral colour interval.
        assert!(field.levels[zero - 1] < 0. && field.levels[zero] > 0.);
        let RGBColor(r, g, b) = field.colors[zero - 1];
        assert_eq!(&pixels[corner..corner + 3], &[r, g, b]);
    }

    #[test]
    fn fem_scenes_keep_the_frame_fixed_and_superpose_on_the_same_mesh() {
        for scene in [Scene::Electrodes, Scene::Membrane] {
            for graded in [false, true] {
                for density in [20, 110] {
                    let mut controls = Controls {
                        density,
                        graded,
                        ..Controls::new(scene)
                    };
                    let mut field = Field::new(controls);
                    let mut pixels = vec![];
                    field.paint(controls, [200, 140], &mut pixels);
                    let first = field.values.clone();
                    assert!(first.iter().any(|z| *z > 0.) && first.iter().any(|z| *z < 0.));
                    controls.loads = controls.loads.map(|v| -v);
                    field.paint(controls, [200, 140], &mut pixels);
                    for ((&p, &before), &after) in
                        field.samples.iter().zip(&first).zip(&field.values)
                    {
                        assert_eq!(before, -after);
                        if fem::frame(p)
                            || (scene == Scene::Membrane && p[0].hypot(p[1]) <= 8. + 1e-10)
                        {
                            assert_eq!(after, 0.);
                        }
                    }
                }
            }
        }
    }
}
