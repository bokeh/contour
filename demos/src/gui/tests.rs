//! Exercise real egui controls with pointer events in an in-memory window.
use super::*;
use crate::scenes::{julia, terrain};
use egui::{pos2, Event, Pos2};
use plotters::style::RGBColor;

fn frame(app: &mut App, ctx: &egui::Context, events: Vec<Event>) -> egui::FullOutput {
    frame_at_scale(app, ctx, events, 1.)
}

fn frame_at_scale(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<Event>,
    scale: f32,
) -> egui::FullOutput {
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 790.))),
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    ctx.run(input, |ctx| app.show(ctx))
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn click(app: &mut App, ctx: &egui::Context, pos: Pos2) {
    frame(app, ctx, vec![Event::PointerMoved(pos), pointer(pos, true)]);
    frame(app, ctx, vec![pointer(pos, false)]);
}

fn find_label(app: &mut App, ctx: &egui::Context, name: &str) -> Option<Pos2> {
    frame(app, ctx, vec![])
        .shapes
        .into_iter()
        .find_map(|item| match item.shape {
            egui::Shape::Text(text) if text.galley.text() == name => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
}

fn label(app: &mut App, ctx: &egui::Context, name: &str) -> Pos2 {
    find_label(app, ctx, name).unwrap_or_else(|| panic!("Missing control {name}"))
}

#[test]
fn interactive_plate() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Plate);
    frame(&mut app, &ctx, vec![]);
    let before = app.pixels.clone();
    let initial_mesh = app.field.samples.clone();
    let (start, end) = (pos2(618., 310.), pos2(270., 200.));
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), pointer(start, true)],
    );
    frame(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    assert_eq!(app.options.source, app.field.mesh_source);
    assert_ne!(initial_mesh, app.field.samples);
    assert!(app.field.samples.contains(&app.options.source));
    frame(&mut app, &ctx, vec![pointer(end, false)]);
    assert!(app.options.source[0] < 0. && app.options.source[1] > 0.);
    assert!(before != app.pixels);
    let source = app.options.source;
    let bore = label(&mut app, &ctx, "BORE");
    click(&mut app, &ctx, bore);
    assert_eq!(app.options.source, source);
    let mesh = label(&mut app, &ctx, "Show mesh");
    click(&mut app, &ctx, mesh);
    assert!(!app.options.mesh);
    let lines = label(&mut app, &ctx, "Lines");
    click(&mut app, &ctx, lines);
    assert!(!app.options.lines);
    assert!(app.field.strokes.is_empty());
    let [w, h] = app.texture.as_ref().unwrap().size();
    let center = (w * (h / 2) + w / 2) * 3;
    assert_eq!(&app.pixels[center..center + 3], &PAPER.to_array()[..3]);
    let reset = label(&mut app, &ctx, "Reset");
    click(&mut app, &ctx, reset);
    assert!(before == app.pixels);
    assert_eq!(initial_mesh, app.field.samples);
}

#[test]
fn cylinder_grid_and_flow_controls_are_independent() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Waves);
    let tab = label(&mut app, &ctx, "Cylinder flow");
    click(&mut app, &ctx, tab);
    let grid = label(&mut app, &ctx, "Show grid");
    let samples = app.field.samples.clone();
    let strokes = app.field.strokes.clone();
    let rays = |app: &mut App| {
        frame(app, &ctx, vec![])
            .shapes
            .iter()
            .filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. }))
            .count()
    };
    let visible = rays(&mut app);
    click(&mut app, &ctx, grid);
    assert!(!app.options.mesh);
    assert_eq!(visible, rays(&mut app) + app.options.density - 1);
    assert_eq!(app.field.strokes, strokes);

    click(&mut app, &ctx, pos2(460., 230.));
    assert!((app.options.phase - 90.).abs() < 0.01);
    assert_ne!(app.field.strokes, strokes);
    let vertical = app.field.strokes.clone();
    let circulation = label(&mut app, &ctx, "Circulation");
    click(&mut app, &ctx, circulation - vec2(120., 0.));
    assert_ne!(app.options.circulation, 0.);
    assert_ne!(app.field.strokes, vertical);
    assert_eq!(app.field.samples, samples);

    let reset = label(&mut app, &ctx, "Reset");
    click(&mut app, &ctx, reset);
    assert_eq!(rays(&mut app), visible);
    assert_eq!(app.field.strokes, strokes);
}

#[test]
fn dense_plate_previews_then_refines_on_release() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Plate);
    app.pending_density = LIVE_MESH_DENSITY + 1;
    frame(&mut app, &ctx, vec![]);
    let samples = app.field.samples.clone();
    let pixels = app.pixels.clone();
    let start = pos2(618., 310.);
    let end = pos2(245., 255.);
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), pointer(start, true)],
    );
    frame(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    assert_eq!(samples, app.field.samples);
    assert!(pixels != app.pixels);
    let preview = app.pixels.clone();
    frame(&mut app, &ctx, vec![pointer(end, false)]);
    assert!(app.field.samples.contains(&app.options.source));
    assert_ne!(samples, app.field.samples);
    assert!(preview != app.pixels);
}

#[test]
fn switch_play_pause_and_scrub() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Plate);
    let waves = label(&mut app, &ctx, "Wave interference");
    click(&mut app, &ctx, waves);
    assert!(app.options.scene == Scene::Waves);
    let before = app.pixels.clone();
    let play = label(&mut app, &ctx, "Play");
    click(&mut app, &ctx, play);
    assert!(app.playing);
    let pause = label(&mut app, &ctx, "Pause");
    click(&mut app, &ctx, pause);
    assert!(!app.playing && app.options.phase > 0.);
    assert!(app.pixels != before);
    let phase = app.options.phase;
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.options.phase, phase);
    click(&mut app, &ctx, play + vec2(190., 0.));
    assert!((120.0..220.0).contains(&app.options.phase));
    assert!(!app.playing);
}

#[test]
fn vortex_street_runs_until_paused_and_resumes_in_place() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Wake);
    assert!(app.playing);
    assert!(find_label(&mut app, &ctx, "Phase").is_none());
    let pause = label(&mut app, &ctx, "Pause");
    click(&mut app, &ctx, pause);
    let phase = app.options.phase;
    let pixels = app.pixels.clone();
    let play = label(&mut app, &ctx, "Play");
    assert!(!app.playing && phase > 0.);
    assert_eq!(app.options.phase, phase);
    assert!(app.pixels == pixels);
    click(&mut app, &ctx, play);
    assert!(app.playing && app.options.phase > phase);
    assert!(app.pixels != pixels);
    let waves = label(&mut app, &ctx, "Wave interference");
    click(&mut app, &ctx, waves);
    assert!(!app.playing);
    label(&mut app, &ctx, "Phase");
    let wake = label(&mut app, &ctx, "Vortex street");
    click(&mut app, &ctx, wake);
    assert!(app.playing);
}

#[test]
fn a_drag_stirs_the_wake_and_play_advects_the_disturbance() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Wake);
    app.playing = false;
    frame(&mut app, &ctx, vec![]);
    let before = app.pixels.clone();
    let start = pos2(420., 340.);
    let end = start + vec2(70., 40.);
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), pointer(start, true)],
    );
    let first = app.options.eddy.unwrap();
    frame(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    frame(&mut app, &ctx, vec![pointer(end, false)]);
    let stirred = app.options.eddy.unwrap();
    assert!(stirred.center[0] > first.center[0]);
    assert!(app.pixels != before);
    let play = label(&mut app, &ctx, "Play");
    assert!(app.options.eddy == Some(stirred));
    click(&mut app, &ctx, play);
    let moving = app.options.eddy.unwrap();
    assert!(moving.center[0] > stirred.center[0] && moving.strength < stirred.strength);
    assert!(moving.advance(6.).is_none());
    assert!(wake::wake(-33., 0., 0., Some(stirred)).is_nan());
    assert_eq!(
        wake::wake(40., 20., 0., Some(stirred)),
        wake::wake(40., 20., 0., None)
    );
    let reset = label(&mut app, &ctx, "Reset");
    click(&mut app, &ctx, reset);
    assert!(app.options.eddy.is_none());
}

#[test]
fn mesh_density_rebuilds_on_release() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Plate);
    let initial = app.field.triangle_count;
    let start = label(&mut app, &ctx, "Mesh density") + vec2(105., 0.);
    let end = start + vec2(270., 0.);
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), pointer(start, true)],
    );
    frame(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    assert_eq!(app.field.triangle_count, initial);
    assert_eq!(app.pending_density, 860);
    frame(&mut app, &ctx, vec![pointer(end, false)]);
    assert!((900_000..1_100_000).contains(&app.field.triangle_count));
    let reset = label(&mut app, &ctx, "Reset");
    click(&mut app, &ctx, reset);
    assert_eq!(app.field.triangle_count, initial);
}

#[test]
fn grading_redistributes_the_same_mesh_budget() {
    for scene in [
        Scene::Plate,
        Scene::Stress,
        Scene::Electrodes,
        Scene::Membrane,
        Scene::River,
    ] {
        let ctx = egui::Context::default();
        let mut app = App::new(scene);
        let grade = label(&mut app, &ctx, "Graded mesh");
        assert!(app.options.graded);
        let features = |field: &Field| {
            field
                .samples
                .iter()
                .filter(|&&[x, y]| match scene {
                    Scene::Plate | Scene::Stress | Scene::Membrane => x.hypot(y) < 12.,
                    Scene::Electrodes => crate::scenes::electrodes::boundary_distance(x, y) < 1.5,
                    Scene::River => terrain::CANYON.relief(x, y) >= 15.,
                    _ => unreachable!(),
                })
                .count()
        };
        let count = app.field.triangle_count;
        let samples = app.field.samples.clone();
        let refined = features(&app.field);
        click(&mut app, &ctx, grade);
        assert!(!app.options.graded);
        assert_eq!(app.options.density, scene.density());
        assert!(
            app.field.triangle_count.abs_diff(count) < count / 20,
            "graded {count} uniform {}",
            app.field.triangle_count
        );
        assert!(refined > features(&app.field) * 2);
        click(&mut app, &ctx, grade);
        assert!(app.options.graded);
        assert_eq!(app.field.samples, samples);
    }
}

#[test]
fn uniform_plate_keeps_the_mesh_when_moving_the_source() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Plate);
    let grade = label(&mut app, &ctx, "Graded mesh");
    click(&mut app, &ctx, grade);
    let samples = app.field.samples.clone();
    let pixels = app.pixels.clone();
    click(&mut app, &ctx, pos2(270., 200.));
    assert_eq!(app.field.samples, samples);
    assert!(app.pixels != pixels);
    let reset = label(&mut app, &ctx, "Reset");
    click(&mut app, &ctx, reset);
    assert!(app.options.graded && app.field.samples != samples);
}

#[test]
fn sampled_fields_update_in_place() {
    for scene in [
        Scene::Tides,
        Scene::Wake,
        Scene::Cylinder,
        Scene::Stress,
        Scene::Julia,
        Scene::Electrodes,
        Scene::Membrane,
        Scene::River,
    ] {
        let mut options = Controls::new(scene);
        let mut field = Field::new(options);
        assert_eq!(field.colors.len() + 1, field.levels.len());
        let mut pixels = vec![];
        field.paint(options, [640, 448], &mut pixels);
        let initial = pixels.clone();
        for t in 0..=6 {
            let fraction = t as f64 / 6.;
            options.water = if scene == Scene::River {
                1220. + 220. * fraction
            } else {
                1.5 + 18.5 * fraction
            };
            let bound = if scene == Scene::Membrane { 300. } else { 10. };
            options.loads = [bound * (2. * fraction - 1.); 3];
            options.phase = 43. * t as f64 + 22.;
            field.paint(options, [640, 448], &mut pixels);
            assert!(initial != pixels);
            assert!(field.values.iter().all(|v| v.is_nan()
                || ((scene.terrain().is_some() || *v > field.levels[0])
                    && *v <= *field.levels.last().unwrap())));
            assert_eq!(
                field.values.iter().any(|z| z.is_nan()),
                scene == Scene::Wake
            );
        }
    }
}

#[test]
fn density_and_native_resolution_in_all_scenes() {
    for (scene, _, _) in SCENES {
        let ctx = egui::Context::default();
        let mut app = App::new(scene);
        let triangles = app.field.triangle_count > 0;
        label(
            &mut app,
            &ctx,
            if triangles {
                "Marching triangles"
            } else {
                "Marching squares"
            },
        );
        let knob = label(
            &mut app,
            &ctx,
            if triangles {
                "Mesh density"
            } else {
                "Grid width"
            },
        ) + vec2(65., 0.);
        let size = app.texture.as_ref().unwrap().size();
        assert_eq!(!app.field.strokes.is_empty(), app.options.lines);
        let start = app.field.samples.len();
        click(&mut app, &ctx, knob);
        assert!(app.field.samples.len() < start);
        if !triangles {
            assert!(find_label(&mut app, &ctx, "Graded mesh").is_none());
            assert_eq!(
                app.field.samples.len(),
                app.options.density * scene.grid_height(app.options.density)
            );
        }
        frame_at_scale(&mut app, &ctx, vec![], 2.);
        let retina = app.texture.as_ref().unwrap().size();
        assert!(
            retina[0].abs_diff(size[0] * 2) <= 2,
            "{size:?} -> {retina:?}"
        );
    }
}

#[test]
fn julia_navigation_resamples_and_resets() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Julia);
    frame(&mut app, &ctx, vec![]);
    let original = app.field.values.clone();
    let cursor = pos2(320., 360.);
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(cursor), Event::Zoom(2.)],
    );
    assert_eq!(app.options.zoom, 2.);
    assert!(app.options.center[0] < 0. && app.options.center[1] > 0.);
    assert!(app.field.values != original);
    let center = app.options.center;
    frame(&mut app, &ctx, vec![pointer(cursor, true)]);
    let end = cursor + vec2(52., 37.);
    frame(&mut app, &ctx, vec![Event::PointerMoved(end)]);
    frame(&mut app, &ctx, vec![pointer(end, false)]);
    assert!(app.options.center[0] < center[0] && app.options.center[1] > center[1]);
    frame(
        &mut app,
        &ctx,
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., 40.),
            modifiers: Default::default(),
        }],
    );
    assert!(app.options.zoom > 2.);
    let reset = label(&mut app, &ctx, "Reset");
    click(&mut app, &ctx, reset);
    assert_eq!(app.options.zoom, 1.);
    assert_eq!(app.options.center, [0., 0.]);
    assert!(app.field.values == original);
    assert_eq!(app.field.levels, julia::ESCAPE);
}

#[test]
fn deep_zoom_resolves_late_escapes() {
    let options = Controls {
        center: [-19.232, 4.],
        zoom: 2048.,
        ..Controls::new(Scene::Julia)
    };
    let mut field = Field::new(options);
    field.paint(options, [500, 350], &mut vec![]);
    assert!(field.levels[1] > 20.);
    assert!(field.levels.windows(2).all(|w| w[0] < w[1]));
    assert!(field.values.iter().any(|&v| v > 194. && v < 324.));
    assert!(field
        .values
        .iter()
        .all(|v| v < field.levels.last().unwrap()));
    // A view with no escapes must stay in the last band.
    julia::julia_levels(&mut field.levels, &[325.], 324);
    assert!(field.levels.windows(2).all(|w| w[0] < w[1]));
    assert!(field.levels[field.levels.len() - 2] < 325.);
}

#[test]
fn julia_zoom_anchor_is_invariant() {
    let mut options = Controls::new(Scene::Julia);
    let anchor = [22.5, -13.];
    for factor in [16., 0.25, 100000., 0.0000001] {
        let point = options.fractal_point(anchor);
        options.zoom_at(anchor, factor);
        assert_eq!(options.fractal_point(anchor), point);
        assert!((0.5..=262144.).contains(&options.zoom));
    }
}

#[test]
fn group_headings_do_not_change_scenes() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Waves);
    for title in ["GRIDS", "MESHES"] {
        let pos = label(&mut app, &ctx, title);
        click(&mut app, &ctx, pos);
        assert!(app.options.scene == Scene::Waves);
    }
    let pos = label(&mut app, &ctx, "Plate stress");
    click(&mut app, &ctx, pos);
    assert!(app.options.scene == Scene::Stress);
}

#[test]
fn physical_fields_respect_their_boundaries() {
    use std::f64::consts::{FRAC_PI_2, TAU};
    assert_eq!(stress::stress(8., 0., 0., 0.), 1.);
    assert_eq!(stress::stress(0., 8., 0., 0.), 3.);
    assert_eq!(stress::stress(8., 0., FRAC_PI_2, 0.), 3.);
    assert!(wake::wake(-33., 0., 0., None).is_nan());
    for (x, y) in [(5., 3.), (48., 20.), (-25., -6.)] {
        assert!((wake::wake(x, y, 0., None) - wake::wake(x, y, TAU, None)).abs() < 1e-10);
    }
}

#[test]
fn biaxial_loads_change_the_rim_stress_and_equal_tension_is_radial() {
    for load in [-100_f64, -60., 0., 20., 100.] {
        let far = (10000. - 100. * load + load * load).sqrt();
        let rim = stress::stress(0., 8., 0., load);
        assert!((far * rim - (300. - load)).abs() < 1e-10);
        assert!((stress::stress(1e8, 1e8, 0.5, load) - 1.).abs() < 1e-10);
    }
    for angle in [0., 0.3, 0.8, 1.5] {
        assert_eq!(stress::stress(8., 0., angle, 100.), 2.);
        assert_eq!(
            stress::stress(12., 0., angle, 100.),
            stress::stress(0., 12., 0., 100.)
        );
    }
}

#[test]
fn rotate_and_compress_the_plate_without_remeshing() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Stress);
    let center = label(&mut app, &ctx, "Rim peak\n360 MPa");
    let samples = app.field.samples.clone();
    let pixels = app.pixels.clone();
    click(&mut app, &ctx, center - vec2(0., 160.));
    assert!((app.options.phase - 90.).abs() < 1.);
    assert!(pixels != app.pixels);
    let control = label(&mut app, &ctx, "Cross load");
    click(&mut app, &ctx, control - vec2(104., 0.));
    assert!(app.options.transverse > 0.);
    assert!(app.field.samples == samples);
}

#[test]
fn terrain_covers_the_full_domain() {
    for terrain in [terrain::ISLANDS, terrain::CANYON] {
        for x in [-50., 50.] {
            for y in [-35., 35.] {
                assert!(terrain.elevation(x, y).is_finite());
            }
        }
        let step = 100. / 499.;
        let mid = terrain.elevation(-50. + step / 2., 35.);
        let ends = terrain.elevation(-50., 35.) + terrain.elevation(-50. + step, 35.);
        assert!((mid * 2. - ends).abs() < 1e-10);
    }
    let options = Controls {
        density: 40,
        ..Controls::new(Scene::River)
    };
    let mut canyon = Field::new(options);
    let mut pixels = vec![];
    canyon.paint(options, [500, 350], &mut pixels);
    let i = (500 * 175 + 250) * 3;
    assert_ne!(&pixels[i..i + 3], &PAPER.to_array()[..3]);
}

#[test]
fn hillshade_is_independent_of_contour_geometry() {
    let ctx = egui::Context::default();
    let mut app = App::new(Scene::Tides);
    let toggle = label(&mut app, &ctx, "Hillshade");
    assert!(app.overlays.relief.is_some());
    let paths = app.field.strokes.clone();
    click(&mut app, &ctx, toggle);
    assert!(app.overlays.relief.is_none());
    assert_eq!(paths, app.field.strokes);
    assert!(terrain::ISLANDS.shading(2.).any(|s| s != 0.));
    assert!(terrain::ISLANDS.shading(50.).all(|s| s == 0.));
}

#[test]
fn depth_and_land_contours_share_a_fixed_shoreline() {
    // A closed coastline may start at a different vertex when the set of
    // levels changes. Compare the directed segments, including duplicates.
    let shoreline = |field: &Field| {
        let mut edges: Vec<_> = field
            .strokes
            .iter()
            .filter(|(shore, _)| *shore)
            .flat_map(|(_, path)| path.windows(2))
            .map(|p| [p[0], p[1]].map(|point| point.map(f64::to_bits)))
            .collect();
        edges.sort_unstable();
        edges
    };
    for scene in [Scene::Tides, Scene::River] {
        let ctx = egui::Context::default();
        let mut app = App::new(scene);
        let checkbox = label(&mut app, &ctx, "Depth contours");
        let before = shoreline(&app.field);
        let all = app.field.strokes.len();
        let survey = app.field.values.clone();
        let pixels = app.pixels.clone();
        assert!(!before.is_empty());
        if scene == Scene::Tides {
            assert!(survey.iter().any(|&v| v < -35.));
            assert!(survey.iter().any(|&v| v > 40.));
        }
        let terrain = app.field.terrain.as_ref().unwrap();
        assert_eq!(terrain.depths.len(), terrain::BLUES.len() + 1);
        assert_eq!(terrain.heights.len(), app.field.colors.len() + 1);
        click(&mut app, &ctx, checkbox);
        assert!(!app.options.depths);
        assert!(before == shoreline(&app.field));
        assert!(app.field.strokes.len() < all);
        click(&mut app, &ctx, checkbox);
        assert!(app.pixels == pixels);
        let relative = label(&mut app, &ctx, "Relative");
        click(&mut app, &ctx, relative);
        assert!(app.options.relative && app.pixels != pixels);
        assert!(before == shoreline(&app.field));
        assert!(app.field.values == survey);
        label(&mut app, &ctx, "Height above water (m)");
        let absolute = label(&mut app, &ctx, "Absolute");
        click(&mut app, &ctx, absolute);
        assert!(app.pixels == pixels);
    }
}

#[test]
fn runoff_changes_terrain_reversibly_and_leaves_the_seabed_alone() {
    for scene in [Scene::Tides, Scene::River] {
        let mut options = Controls::new(scene);
        let mut field = Field::new(options);
        let mut pixels = vec![];
        field.paint(options, [500, 350], &mut pixels);
        let survey = field.values.clone();
        let lines = field.strokes.clone();
        options.erosion = 3.;
        field.paint(options, [500, 350], &mut pixels);
        assert!(field.strokes != lines);
        let eroded = field.values.clone();
        assert!(survey.iter().zip(&eroded).any(|(&a, &b)| a > b + 1.));
        for (&a, &b) in survey.iter().zip(&eroded) {
            assert!(b.is_finite() && b <= a + 1e-9);
            if a < -1. {
                assert!((a - b).abs() < 1e-9);
            }
        }
        options.water += 5.;
        field.paint(options, [500, 350], &mut pixels);
        assert_eq!(field.values, eroded);
        options.erosion = 0.;
        field.paint(options, [500, 350], &mut pixels);
        assert_eq!(field.values, survey);
    }
}

#[test]
fn rising_water_preserves_exposed_land() {
    let RGBColor(r, g, b) = terrain::WATER;
    let water = [r, g, b];
    for (scene, high) in [(Scene::Tides, 11.), (Scene::River, 1360.)] {
        let mut options = Controls::new(scene);
        options.depths = false;
        let mut field = Field::new(options);
        let mut low_pixels = vec![];
        field.paint(options, [800, 560], &mut low_pixels);
        let elevations = field.values.clone();
        let low_lines = field.strokes.clone();

        // The shoreline replaces a land contour when the two coincide.
        assert!(field.levels.contains(&high));
        options.water = high;
        let mut high_pixels = vec![];
        field.paint(options, [800, 560], &mut high_pixels);
        assert_eq!(field.values, elevations);
        assert!(field.strokes.iter().any(|(shore, _)| *shore));
        let inland = field
            .strokes
            .iter()
            .rev()
            .find(|(shore, _)| !*shore)
            .unwrap();
        assert!(low_lines.contains(inland));

        // Check the high ground away from pixels antialiased along the new shore.
        let RGBColor(r, g, b) = *field.colors.last().unwrap();
        let summit = [r, g, b];
        let mut flooded = 0;
        let mut unchanged = 0;
        for (&low, &high) in low_pixels
            .as_chunks::<3>()
            .0
            .iter()
            .zip(high_pixels.as_chunks::<3>().0)
        {
            if low == summit {
                assert_eq!(low, high);
                unchanged += 1;
            } else if low != water && high == water {
                flooded += 1;
            }
        }
        assert!(flooded > 0 && unchanged > 0);
    }
}
