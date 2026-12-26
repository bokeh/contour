//! Scene selection, defaults and data coordinates.
use contour::Point;

pub mod cylinder;
pub mod electrodes;
pub mod fem;
pub mod julia;
pub mod membrane;
pub mod stress;
pub mod terrain;
pub mod wake;

#[derive(Clone, Copy, PartialEq)]
pub enum Scene {
    Plate,
    Waves,
    Tides,
    Wake,
    Cylinder,
    Stress,
    Electrodes,
    Membrane,
    Julia,
    River,
}

pub const SCENES: [(Scene, &str, &str); 10] = [
    (Scene::Waves, "Wave interference", "--waves"),
    (Scene::Wake, "Vortex street", "--wake"),
    (Scene::Tides, "Maine islands", "--tides"),
    (Scene::Julia, "Julia set", "--julia"),
    (Scene::Cylinder, "Cylinder flow", "--cylinder"),
    (Scene::Plate, "Thermal plate", "--plate"),
    (Scene::Stress, "Plate stress", "--stress"),
    (Scene::River, "River canyon", "--river"),
    (Scene::Electrodes, "Electrodes", "--electrodes"),
    (Scene::Membrane, "Membrane", "--membrane"),
];

impl Scene {
    pub fn triangular(self) -> bool {
        matches!(
            self,
            Self::Plate | Self::Stress | Self::River | Self::Electrodes | Self::Membrane
        )
    }

    pub fn pads(self) -> Option<[Point; 3]> {
        match self {
            Self::Electrodes => Some(electrodes::PADS),
            Self::Membrane => Some(membrane::PADS),
            _ => None,
        }
    }
    pub fn terrain(self) -> Option<terrain::Terrain> {
        match self {
            Self::Tides => Some(terrain::ISLANDS),
            Self::River => Some(terrain::CANYON),
            _ => None,
        }
    }

    pub fn density(self) -> usize {
        match self {
            Self::Plate => 54,
            Self::Stress => 105,
            Self::Electrodes | Self::Membrane => 65,
            Self::River => 320,
            Self::Tides => 500,
            Self::Cylinder => 97,
            _ => 401,
        }
    }

    pub fn grid_height(self, nx: usize) -> usize {
        if self == Self::Cylinder {
            (nx - 1).div_ceil(4) + 1
        } else {
            (0.7 * nx as f64).round() as usize
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Controls {
    pub scene: Scene,
    pub source: Point,
    pub phase: f64,
    pub eddy: Option<wake::Eddy>,
    pub circulation: f64,
    pub transverse: f64,
    pub lines: bool,
    pub mesh: bool,
    pub graded: bool,
    pub density: usize,
    pub water: f64,
    pub depths: bool,
    pub relative: bool,
    pub erosion: f64,
    pub hillshade: bool,
    pub loads: [f64; 3],
    pub center: Point,
    pub zoom: f64,
}

impl Controls {
    pub fn new(scene: Scene) -> Self {
        Self {
            scene,
            source: [18., 10.],
            phase: match scene {
                Scene::Stress => 25.,
                Scene::Cylinder => 12.,
                _ => 0.,
            },
            lines: scene != Scene::Julia,
            eddy: None,
            circulation: 0.,
            transverse: -60.,
            mesh: matches!(scene, Scene::Plate | Scene::Cylinder),
            graded: scene.triangular(),
            density: scene.density(),
            water: if scene == Scene::River { 1240. } else { 0. },
            depths: matches!(scene, Scene::Tides | Scene::River),
            relative: false,
            erosion: 0.,
            loads: match scene {
                Scene::Electrodes => [10., -10., 7.],
                Scene::Membrane => [260., -220., 170.],
                _ => [0.; 3],
            },
            hillshade: true,
            center: [0., 0.],
            zoom: 1.,
        }
    }

    pub fn fractal_point(&self, [x, y]: Point) -> Point {
        [
            self.center[0] + x / self.zoom,
            self.center[1] + y / self.zoom,
        ]
    }

    pub fn zoom_at(&mut self, anchor: Point, factor: f64) {
        let [x, y] = self.fractal_point(anchor);
        self.zoom = (self.zoom * factor).clamp(0.5, 262144.);
        // Keep the sample under the pointer fixed while changing the viewport.
        self.center = [x - anchor[0] / self.zoom, y - anchor[1] / self.zoom];
    }
}
