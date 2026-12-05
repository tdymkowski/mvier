use crate::io::Molecule;
use crate::orbitals::{OrbitalSurface, calculate_orbital_surface};
use std::time::{Duration, Instant};
use std::path::PathBuf;
use std::collections::{VecDeque, HashMap};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};


type FrameKey = (usize, usize, u64);

type PreparedFrame = (FrameKey, Result<Arc<OrbitalSurface>, String>);

fn prepare_frames(
    molecule: Arc<Molecule>,
    orbital: usize,
    iso: f64,
) -> Receiver<PreparedFrame>{

    // at most two completed surfaces wait in the channel
    let (tx, rx) = mpsc::sync_channel::<PreparedFrame>(2);

    std::thread::spawn(move || {
        for frame in 0..molecule.nframes{
            let key = (frame, orbital, iso.to_bits());

            let result = calculate_orbital_surface(
                &molecule,
                frame,
                orbital,
                iso).map(Arc::new);
            let failed = result.is_err();

            if tx.send((key, result)).is_err() || failed {
                break;
            }
        }
    });

    rx
}


struct GifExport {
    orbital_index: usize,
    path: PathBuf,
    width: u32,
    height: u32,
    frames: Vec<Vec<u8>>,
}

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
    pub orbital_surface: Option<Arc<OrbitalSurface>>,
    pub orbital_cache: HashMap<(usize, usize, u64), Arc<(OrbitalSurface)>>,
    pub orbital_preparation: Option<Receiver<PreparedFrame>>,
    pub orbital_surface_frame: Option<usize>,
    pub orbital_index: usize,
    pub atom_scale: f32,
    pub bond_scale: f32,
    pub current_frame: usize,
//    pub n_frames: usize,
    pub molecule: Option<Arc<Molecule>>,
    pub camera: Option<Camera>,
    pub update_orbitals: bool,
    pub iso: f64,
    pub orbital_movie_playing: bool,
    pub orbital_movie_fps: f32,
    orbital_movie_last_frame: Option<Instant>,
    gif_export: Option<GifExport>,
    gif_export_queue: VecDeque<(usize, PathBuf)>,
    pub gif_export_status: Option<String>,
    pub gif_queue_orbital_index: usize,
    pub sort_orbitals_by_occupation: bool,
}

impl AppState {
    fn validate_orbital_movie(&self, orbital_index: usize) -> Result<(), String> {
        let molecule = self.molecule.as_ref().ok_or("No molecule loaded")?;
        if molecule.nframes < 2 {
            return Err("An orbital movie requires at least two trajectory frames".into());
        }
        let orbitals = molecule
            .orbitals
            .as_ref()
            .ok_or("The loaded trajectory has no orbital data")?;
        if orbitals.len() < molecule.nframes {
            return Err("Orbital data is missing for one or more trajectory frames".into());
        }
        if let Some(frame) = orbitals
            .iter()
            .take(molecule.nframes)
            .position(|frame_orbitals| orbital_index >= frame_orbitals.len())
        {
            return Err(format!(
                "Orbital {orbital_index} is not available in trajectory frame {frame}"
            ));
        }
        Ok(())
    }

    /// Starts a looping movie of `orbital_index` over every trajectory frame.
    pub fn render_orbital_movie(&mut self, orbital_index: usize) -> Result<(), String> {
        self.validate_orbital_movie(orbital_index)?;
        
        let molecule = Arc::clone(self.molecule.as_ref().unwrap());
        self.orbital_preparation = Some(prepare_frames(
                molecule, 
                orbital_index,
                self.iso));
        self.orbital_index = orbital_index;
        self.current_frame = 0;
        self.show_orbitals = true;
        self.update_orbitals = true;
        self.orbital_surface_frame = None;
        self.orbital_movie_playing = true;
        self.orbital_movie_last_frame = Some(Instant::now());
        Ok(())
    }

    pub fn collect_prepared_frames(&mut self) -> Result<(), String>{
        let ready: Vec<PreparedFrame> = self
            .orbital_preparation
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();

        for (key, result) in ready {
            self.orbital_cache.insert(key, result?);
        }
        Ok(())
    }

    pub fn stop_orbital_movie(&mut self) {
        self.orbital_movie_playing = false;
        self.orbital_movie_last_frame = None;
    }

    /// Starts rendering every trajectory frame of an orbital to an animated GIF.
    pub fn save_orbital_movie_as_gif(
        &mut self,
        orbital_index: usize,
        path: PathBuf,
    ) -> Result<(), String> {
        self.schedule_orbital_gif(orbital_index, path)
    }

    /// Adds an orbital GIF to the FIFO export queue, or starts it immediately.
    pub fn schedule_orbital_gif(
        &mut self,
        orbital_index: usize,
        path: PathBuf,
    ) -> Result<(), String> {
        self.validate_orbital_movie(orbital_index)?;
        if self.gif_export.is_some() {
            self.gif_export_queue.push_back((orbital_index, path));
            self.gif_export_status = Some(format!(
                "Rendering orbital {}; {} GIF(s) queued",
                self.orbital_index,
                self.gif_export_queue.len()
            ));
            return Ok(());
        }
        self.start_gif_export(orbital_index, path)
    }

    fn start_gif_export(&mut self, orbital_index: usize, path: PathBuf) -> Result<(), String> {
        self.render_orbital_movie(orbital_index)?;
        self.orbital_movie_playing = false;
        self.gif_export = Some(GifExport {
            orbital_index,
            path,
            width: 0,
            height: 0,
            frames: Vec::new(),
        });
        self.gif_export_status = Some(format!("Rendering orbital {orbital_index}, frame 1…"));
        Ok(())
    }

    pub fn gif_export_in_progress(&self) -> bool {
        self.gif_export.is_some()
    }

    /// Keeps UI changes from altering the orbital of the active export job.
    pub fn sync_active_gif_orbital(&mut self) {
        if let Some(export) = &self.gif_export {
            if self.orbital_index != export.orbital_index {
                self.orbital_index = export.orbital_index;
                self.orbital_surface_frame = None;
                self.update_orbitals = true;
            }
        }
    }

    pub fn queued_gif_count(&self) -> usize {
        self.gif_export_queue.len()
    }

    pub fn fail_gif_export(&mut self, error: impl std::fmt::Display) {
        self.gif_export = None;
        self.gif_export_status = Some(format!("GIF export failed: {error}"));
        if let Some((orbital_index, path)) = self.gif_export_queue.pop_front() {
            if let Err(next_error) = self.start_gif_export(orbital_index, path) {
                self.gif_export_status = Some(format!(
                    "GIF export failed: {error}; next export failed: {next_error}"
                ));
            }
        }
    }

    /// Adds the rendered viewport to the GIF and selects the next trajectory frame.
    pub fn capture_gif_frame(
        &mut self,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<(), String> {
        let export = self.gif_export.as_mut().ok_or("No GIF export is active")?;
        if export.frames.is_empty() {
            export.width = width;
            export.height = height;
        } else if export.width != width || export.height != height {
            return Err("The render viewport changed size during GIF export".into());
        }
        export.frames.push(rgba);

        let nframes = self.molecule.as_ref().map_or(0, |molecule| molecule.nframes);
        if export.frames.len() < nframes {
            self.current_frame += 1;
            self.update_orbitals = true;
            self.orbital_surface_frame = None;
            self.gif_export_status = Some(format!(
                "Rendering GIF frame {} / {nframes}…",
                export.frames.len() + 1
            ));
            return Ok(());
        }

        let export = self.gif_export.take().unwrap();
        let file = std::fs::File::create(&export.path).map_err(|err| err.to_string())?;
        let mut encoder = image::codecs::gif::GifEncoder::new(std::io::BufWriter::new(file));
        encoder
            .set_repeat(image::codecs::gif::Repeat::Infinite)
            .map_err(|err| err.to_string())?;
        let delay_ms = (1000.0 / self.orbital_movie_fps.max(0.1)).round() as u32;
        for pixels in export.frames {
            let buffer = image::RgbaImage::from_raw(export.width, export.height, pixels)
                .ok_or("Invalid GIF frame buffer")?;
            let frame = image::Frame::from_parts(
                buffer,
                0,
                0,
                image::Delay::from_numer_denom_ms(delay_ms.max(1), 1),
            );
            encoder.encode_frame(frame).map_err(|err| err.to_string())?;
        }
        let saved_path = export.path.display().to_string();
        self.gif_export_status = Some(format!("Saved GIF to {saved_path}"));
        if let Some((orbital_index, path)) = self.gif_export_queue.pop_front() {
            self.start_gif_export(orbital_index, path)?;
            self.gif_export_status = Some(format!(
                "Saved {saved_path}; rendering queued orbital {orbital_index}, frame 1…"
            ));
        }
        Ok(())
    }

    /// Advances playback when the configured frame interval has elapsed.
    pub fn update_orbital_movie(&mut self, now: Instant) {
        if !self.orbital_movie_playing || self.update_orbitals {
            return;
        }
        let Some(last_frame) = self.orbital_movie_last_frame else {
            self.orbital_movie_last_frame = Some(now);
            return;
        };
        let interval = Duration::from_secs_f32(1.0 / self.orbital_movie_fps.max(0.1));
        if now.duration_since(last_frame) < interval {
            return;
        }

        let nframes = self.molecule.as_ref().map_or(0, |molecule| molecule.nframes);
        if nframes < 2 {
            self.stop_orbital_movie();
            return;
        }
        let next_frame = (self.current_frame + 1) % nframes;
        let key = (next_frame, self.orbital_index, self.iso.to_bits());

        if !self.orbital_cache.contains_key(&key){
            return;
        }


        self.current_frame = (self.current_frame + 1) % nframes;
        self.update_orbitals = true;
        self.orbital_movie_last_frame = Some(now);
    }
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
            orbital_cache: HashMap::new(),
            orbital_preparation: None,
            orbital_surface_frame: None,
            orbital_index: 0,
            update_orbitals: false,
            iso: 0.05,
            orbital_movie_playing: false,
            orbital_movie_fps: 10.0,
            orbital_movie_last_frame: None,
            gif_export: None,
            gif_export_queue: VecDeque::new(),
            gif_export_status: None,
            gif_queue_orbital_index: 0,
            sort_orbitals_by_occupation: false,
        }
    }
}
