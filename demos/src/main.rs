//! Desktop launcher for Contour Lab.
mod field;
mod gui;
mod scenes;
use eframe::egui;
use gui::{App, INK, TEAL};
use scenes::{Scene, SCENES};
fn main() -> eframe::Result {
    let scene = SCENES
        .iter()
        .find(|(_, _, flag)| std::env::args().any(|arg| arg == *flag))
        .map_or(Scene::Plate, |s| s.0);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([970., 845.])
            .with_min_inner_size([920., 645.]),
        ..Default::default()
    };
    eframe::run_native(
        "Contour lab",
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::light();
            visuals.override_text_color = Some(INK);
            visuals.selection.bg_fill = TEAL;
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(App::new(scene)))
        }),
    )
}
