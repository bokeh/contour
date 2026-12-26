//! Shared by the SVG and desktop demos.
use contour::{Output, Point};
use plotters::{coord::Shift, prelude::*};
use std::ops::Range;

fn span(offsets: &[u32], i: usize) -> Range<usize> {
    offsets[i] as usize..offsets[i + 1] as usize
}

pub const INK: RGBColor = RGBColor(19, 42, 57);
pub const PAPER: RGBColor = RGBColor(251, 250, 246);

pub fn mesh<DB: DrawingBackend>(
    area: &DrawingArea<DB, Shift>,
    triangles: impl Iterator<Item = [Point; 3]>,
    color: RGBColor,
) -> Result<(), DrawingAreaErrorKind<DB::ErrorType>> {
    let chart = ChartBuilder::on(area).build_cartesian_2d(-50.0..50.0, -35.0..35.0)?;
    for [a, b, c] in triangles {
        let path = [a, b, c, a].map(|[x, y]| (x, y));
        chart
            .plotting_area()
            .draw(&PathElement::new(path.to_vec(), color.mix(0.12)))?;
    }
    Ok(())
}

pub fn render<DB: DrawingBackend>(
    area: &DrawingArea<DB, Shift>,
    levels: &[f64],
    colors: &[RGBColor],
    output: &Output,
    lines: bool,
) -> Result<(), DrawingAreaErrorKind<DB::ErrorType>> {
    area.fill(&PAPER)?;
    let chart = ChartBuilder::on(area).build_cartesian_2d(-50.0..50.0, -35.0..35.0)?;
    let field = chart.plotting_area();
    let xy = |&[x, y]: &Point| (x, y);
    // Plotters accepts a single ring per polygon. Draw enclosing shells first
    // and clear their holes before painting smaller islands within them.
    // Joining rings with a retraced edge leaves seams on bitmap backends.
    let ring = |r| &output.fills[span(&output.rings, r)];
    let mut shells = Vec::new();
    for (i, &color) in colors.iter().enumerate() {
        for polygon in span(&output.bands, i) {
            let rings = span(&output.polygons, polygon);
            let area = ring(rings.start)
                .windows(2)
                .map(|p| p[0][0] * p[1][1] - p[1][0] * p[0][1])
                .sum::<f64>()
                .abs();
            shells.push((area, rings, color));
        }
    }
    shells.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, rings, color) in shells {
        for (i, r) in rings.enumerate() {
            let path = ring(r).iter().map(xy).collect::<Vec<_>>();
            let fill = if i == 0 { color } else { PAPER };
            field.draw(&Polygon::new(path, fill.filled()))?;
        }
    }
    if !lines {
        return Ok(());
    }
    for (i, &level) in levels.iter().enumerate() {
        for j in span(&output.levels, i) {
            let points = &output.lines[span(&output.paths, j)];
            let style = if level == 0. {
                INK.stroke_width(2)
            } else {
                INK.mix(0.75).stroke_width(1)
            };
            field.draw(&PathElement::new(
                points.iter().map(xy).collect::<Vec<_>>(),
                style,
            ))?;
        }
    }
    Ok(())
}
