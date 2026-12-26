//! Supply the browser demo with the same levels and colours as Contour Lab.
use contour_demo::{
    plate::HEAT,
    waves::{WAVE, WAVE_LEVELS},
};
use contour_tools::LEVELS;
use plotters::style::RGBColor;

fn palette(colors: &[RGBColor]) -> Vec<String> {
    colors
        .iter()
        .map(|RGBColor(r, g, b)| format!("#{r:02x}{g:02x}{b:02x}"))
        .collect()
}

fn main() {
    let source = [18., 10.];
    let heat = palette(HEAT);
    let wave = palette(WAVE);
    println!(
        r#"<script type="application/json" id="samples">
{{"plate":{{"source":{source:?},"levels":{LEVELS:?},"colors":{heat:?}}},
 "waves":{{"levels":{WAVE_LEVELS:?},"colors":{wave:?}}}}}
</script>"#
    );
}
