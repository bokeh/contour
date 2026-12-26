//! An illustrative temperature field over a perforated plate.
use contour::Point;
use plotters::style::RGBColor;
pub const HEAT: &[RGBColor] = &[
    RGBColor(35, 76, 112),
    RGBColor(60, 130, 155),
    RGBColor(113, 186, 187),
    RGBColor(187, 223, 199),
    RGBColor(253, 230, 157),
    RGBColor(251, 178, 101),
    RGBColor(227, 104, 66),
    RGBColor(160, 49, 63),
];
pub fn temperature(x: f64, y: f64, [cx, cy]: Point) -> f64 {
    let hot = ((x - cx) / 15.).powi(2) + ((y - cy) / 12.).powi(2);
    let warm = ((x + 26.) / 18.).powi(2) + ((y + 14.) / 13.).powi(2);
    let base = 33. + 0.18 * x + 0.08 * y + 37. * (-warm).exp();
    base + (98. - base).min(60.) * (-hot).exp()
}
