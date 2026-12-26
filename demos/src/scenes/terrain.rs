//! Elevation, erosion and shading for the two topographic maps.
use plotters::style::RGBColor;
// Both DEM cutouts are north-up. See data/README.md for sources and encoding.
const WIDTH: usize = 500;
const HEIGHT: usize = 350;
pub const DEM_SIZE: [usize; 2] = [WIDTH, HEIGHT];

pub struct Terrain {
    data: &'static [u8; WIDTH * HEIGHT],
    base: f64,
    step: f64,
    erosion: f64,
    eroded: Vec<f32>,
    pub depths: &'static [f64],
    pub heights: &'static [f64],
}

impl Terrain {
    fn sample(&self, i: usize) -> f32 {
        if self.eroded.is_empty() {
            f32::from(self.data[i])
        } else {
            self.eroded[i]
        }
    }

    // Recompute from the survey so the slider is reversible. Water level is
    // a separate display control and never changes the drainage network.
    pub fn erode(&mut self, strength: f64) {
        if self.erosion == strength {
            return;
        }
        self.erosion = strength;
        self.eroded.clear();
        if strength == 0. {
            return;
        }
        let data = self.data;
        self.eroded.extend(data.iter().copied().map(f32::from));
        let mut order: Vec<_> = (WIDTH..data.len() - WIDTH)
            .filter(|&i| {
                i % WIDTH != 0
                    && i % WIDTH != WIDTH - 1
                    && self.base + self.step * f64::from(data[i]) > 0.
            })
            .collect();
        order.sort_unstable_by_key(|&i| data[i]);

        // Divide runoff between all downhill neighbours in proportion to
        // slope. Picking a single receiver cuts parallel grooves into cliffs.
        // Keep the original drainage network for both passes.
        let downhill = |i: usize| {
            [i - WIDTH, i, i + WIDTH].into_iter().flat_map(move |row| {
                [row - 1, row, row + 1].into_iter().filter_map(move |j| {
                    if data[j] >= data[i] {
                        return None;
                    }
                    let length = if row == i || j == row {
                        1.
                    } else {
                        std::f32::consts::SQRT_2
                    };
                    let slope = f32::from(data[i] - data[j]) / length;
                    Some((j, slope, length))
                })
            })
        };
        let mut area = vec![1_f32; data.len()];
        for &i in order.iter().rev() {
            let total: f32 = downhill(i).map(|(_, slope, _)| slope).sum();
            for (j, slope, _) in downhill(i) {
                area[j] += area[i] * slope / total;
            }
        }

        // One implicit stream-power step, starting at the outlets. Incision
        // scales with the flow-weighted slope and square root of catchment
        // area. Flats, pits, the survey boundary and seabed stay fixed.
        let sea = (-self.base / self.step) as f32;
        for i in order {
            let mut total = 0.;
            let mut weight = 0.;
            let mut drop = 0.;
            for (j, slope, length) in downhill(i) {
                total += slope;
                weight += slope / length;
                drop += (self.eroded[i] - self.eroded[j].max(sea)) * slope / length;
            }
            if total > 0. {
                let k = strength as f32 * area[i].sqrt();
                self.eroded[i] -= k * drop / (total + k * weight);
            }
        }
    }

    // Light exposed terrain from the northwest, with exaggerated relief.
    pub fn shading(&self, water: f64) -> impl Iterator<Item = f32> + '_ {
        let shore = ((water - self.base) / self.step) as f32;
        (0..self.data.len()).map(move |i| {
            if i < WIDTH
                || i >= self.data.len() - WIDTH
                || i % WIDTH == 0
                || i % WIDTH == WIDTH - 1
                || self.sample(i) <= shore
            {
                return 0.;
            }
            let slope = self.sample(i + 1) - self.sample(i - 1) + self.sample(i + WIDTH)
                - self.sample(i - WIDTH);
            slope / (12. + slope.abs())
        })
    }

    // Maximum one-sided slope over a two-pixel neighbourhood. Both slopes
    // count at a ridge or a narrow gully, where a central difference cancels.
    pub fn relief(&self, x: f64, y: f64) -> f64 {
        let col = (((x + 50.) * (WIDTH - 1) as f64 / 100.).round() as usize).clamp(2, WIDTH - 3);
        let row = (((35. - y) * (HEIGHT - 1) as f64 / 70.).round() as usize).clamp(2, HEIGHT - 3);
        let i = row * WIDTH + col;
        let max = [i - 2, i + 2, i - 2 * WIDTH, i + 2 * WIDTH]
            .into_iter()
            .map(|j| self.data[i].abs_diff(self.data[j]))
            .max()
            .unwrap();
        f64::from(max) * self.step / 2.
    }

    pub fn elevation(&self, x: f64, y: f64) -> f64 {
        // Stay on the last cell at the closed right and bottom edges.
        let u = (x + 50.) * (WIDTH - 1) as f64 / 100.;
        let v = (35. - y) * (HEIGHT - 1) as f64 / 70.;
        let col = (u as usize).min(WIDTH - 2);
        let row = (v as usize).min(HEIGHT - 2);
        let interpolate_row = |j: usize| {
            let i = j * WIDTH + col;
            let a = f64::from(self.sample(i));
            a + (f64::from(self.sample(i + 1)) - a) * (u - col as f64)
        };
        let a = interpolate_row(row);
        self.base + self.step * (a + (interpolate_row(row + 1) - a) * (v - row as f64))
    }
}
pub const ISLANDS: Terrain = Terrain {
    data: include_bytes!("../../data/stonington.bin"),
    base: -48.,
    step: 0.4,
    depths: &[65., 32., 24., 18., 12., 8., 5., 2., 0.],
    heights: &[0., 1., 2., 4., 6., 8., 11., 15., 20., 30., 50.],
    erosion: 0.,
    eroded: Vec::new(),
};
pub const CANYON: Terrain = Terrain {
    data: include_bytes!("../../data/goosenecks.bin"),
    base: 1180.,
    step: 2.,
    depths: &[260., 140., 75., 40., 26., 16., 9., 4., 0.],
    heights: &[
        0., 10., 20., 35., 55., 80., 110., 150., 200., 260., 335., 430.,
    ],
    erosion: 0.,
    eroded: Vec::new(),
};
pub const WATER: RGBColor = RGBColor(35, 112, 146);
pub const BLUES: &[RGBColor] = &[
    RGBColor(22, 42, 78),
    RGBColor(25, 62, 103),
    RGBColor(28, 88, 130),
    RGBColor(34, 119, 156),
    RGBColor(47, 149, 176),
    RGBColor(74, 178, 190),
    RGBColor(119, 203, 200),
    RGBColor(177, 224, 208),
];
pub const COAST: &[RGBColor] = &[
    RGBColor(251, 232, 185),
    RGBColor(236, 220, 157),
    RGBColor(195, 211, 146),
    RGBColor(151, 191, 130),
    RGBColor(109, 170, 116),
    RGBColor(77, 148, 106),
    RGBColor(51, 124, 98),
    RGBColor(34, 99, 88),
    RGBColor(19, 76, 72),
    RGBColor(12, 57, 61),
];
pub const HEIGHTS: &[f64] = &[-2., 2., 4., 6., 8., 11., 14., 18., 23., 30., 50.];

pub const ROCK: &[RGBColor] = &[
    RGBColor(254, 230, 173),
    RGBColor(246, 199, 136),
    RGBColor(231, 158, 99),
    RGBColor(212, 121, 78),
    RGBColor(179, 84, 58),
    RGBColor(153, 65, 51),
    RGBColor(187, 107, 78),
    RGBColor(222, 164, 117),
    RGBColor(247, 211, 159),
    RGBColor(254, 236, 195),
    RGBColor(244, 233, 210),
];
pub const RELIEF: &[f64] = &[
    1220., 1250., 1270., 1300., 1330., 1360., 1390., 1420., 1450., 1480., 1520., 1650.,
];
