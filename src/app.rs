use crate::io::Molecule;
use crate::orbitals::OrbitalSurface;

pub struct Camera {
    pub target: glam::Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl Camera {
    pub fn position(&self) -> glam::Vec3 {
        let x = self.distance * self.pitch.cos() * self.yaw.sin();
        let y = self.distance * self.pitch.sin();
        let z = self.distance * self.pitch.cos() * self.yaw.cos();
        self.target + glam::Vec3::new(x, y, z)
    }
    pub fn view_matrix(&self) -> glam::Mat4{
        glam::camera::rh::view::look_at_mat4(
            self.position(),
            self.target,
            glam::Vec3::Y)
    }
}


pub struct CameraController {
    pub rotating: bool,
    pub last_cursor: Option<(f64, f64)>,
    pub cursor: Option<(f64, f64)>,
}


pub struct AppState {
    pub show_atoms: bool,
    pub show_bonds: bool,
    pub show_orbitals: bool,
    pub orbital_surface: Option<OrbitalSurface>,
    pub orbital_index: usize,
    pub atom_scale: f32,
    pub bond_scale: f32,
    pub current_frame: usize,
//    pub n_frames: usize,
    pub molecule: Option<Molecule>,
    pub camera: Option<Camera>,
    pub update_orbitals: bool,
    pub iso: f64,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            show_atoms: true,
            show_bonds: true,
            show_orbitals: false,
            atom_scale: 1.,
            bond_scale: 1.,
            current_frame: 0,
//           n_frames: 1,
            molecule: None,
            camera: None,
            orbital_surface: None,
            orbital_index: 0,
            update_orbitals: false,
            iso: 0.05,
        }
    }
}
