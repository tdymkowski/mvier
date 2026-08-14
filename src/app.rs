use crate::io::Molecule;

pub struct AppState {
    pub show_atoms: bool,
    pub show_bonds: bool,
    pub atom_scale: f32,
    pub bond_scale: f32,
    pub current_frame: usize,
//    pub n_frames: usize,
    pub molecule: Option<Molecule>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            show_atoms: true,
            show_bonds: true,
            atom_scale: 1.,
            bond_scale: 1.,
            current_frame: 0,
//           n_frames: 1,
            molecule: None,
        }
    }
}
