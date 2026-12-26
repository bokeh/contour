//! Plot the two layers directly from the kernel's offset buffers.
use contour::{Output, Point};
use contour_demo::plot::{self, INK, PAPER};
use plotters::prelude::*;
use plotters::style::text_anchor::{HPos, Pos, VPos};

pub type Error = Box<dyn std::error::Error>;

pub fn draw(
    name: &str,
    title: &str,
    detail: &str,
    levels: &[f64],
    colors: &[RGBColor],
    output: &Output,
    triangles: &[[Point; 3]],
) -> Result<(), Error> {
    assert_eq!(colors.len() + 1, levels.len());
    std::fs::create_dir_all("outputs")?;
    let path = format!("outputs/{name}.svg");
    let root = SVGBackend::new(&path, (1100, 920)).into_drawing_area();
    root.fill(&PAPER)?;
    let font = |n| ("sans-serif", n).into_font();
    root.draw(&Text::new(
        title,
        (50, 25),
        font(34).style(FontStyle::Bold).color(&INK),
    ))?;
    root.draw(&Text::new(detail, (51, 71), font(19).color(&INK.mix(0.78))))?;
    let area = root.margin(110, 110, 50, 50);
    plot::render(&area, levels, colors, output, true)?;
    plot::mesh(&area, triangles.iter().copied(), INK)?;
    let center = Pos::new(HPos::Center, VPos::Center);
    if !triangles.is_empty() {
        root.draw(&Text::new(
            "BORE",
            (550, 460),
            font(15).style(FontStyle::Bold).color(&INK).pos(center),
        ))?;
    }
    let x = |i| 50 + (i * 1000 / colors.len()) as i32;
    for (i, color) in colors.iter().enumerate() {
        root.draw(&Rectangle::new(
            [(x(i), 840), (x(i + 1), 861)],
            color.filled(),
        ))?;
    }
    for (i, v) in levels.iter().enumerate() {
        root.draw(&Text::new(
            v.to_string(),
            (x(i), 884),
            font(17).color(&INK).pos(center),
        ))?;
    }
    root.present()?;
    println!("{path}");
    Ok(())
}
