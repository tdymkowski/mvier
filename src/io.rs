use core::f32;
use std::{fs::{self, File}, io::{self, BufRead}, path::PathBuf};
use std::path::Path;

use glium::{RawUniformValue::Vec3, program::OutputPrimitives::Lines};


pub struct FileReader;

impl FileReader {
    pub fn read(path: &Path) -> Result<Molecule, String> {
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or("File has no extension")?;
        let contents = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?;
        match extension {
            "xyz" => read_xyz(&contents),
//            "h5" => read_hdf(path),
            _ => Err(format!(
                    "Unsupported file type: {extension}"
            )),
        }
    }
}

pub struct DirReader;

impl DirReader {
    pub fn read_hdf_directory(path: &Path) -> Result<Molecule, String> {
        let mut files: Vec<PathBuf> = fs::read_dir(path)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    == Some("h5")
            })
            .collect();

        files.sort_by_key(|path| get_index(path).unwrap_or(0));

        if files.is_empty() {
            return Err("No HDF5 files found".to_string());
        }

        let mut positions: Vec<Vec<glam::Vec3>> = Vec::new();
        let mut elements: Vec<String> = Vec::new();

        for (i, filepath) in files.iter().enumerate() {
            let file = hdf5::File::open(filepath)
                .map_err(|e| e.to_string())?;

            let coordinates = file
                .dataset("CENTER_COORDINATES")
                .map_err(|e| e.to_string())?
                .read_2d::<f64>()
                .map_err(|e| e.to_string())?;

            let frame: Vec<glam::Vec3> = coordinates
                .rows()
                .into_iter()
                .map(|coord| {
                    glam::Vec3::new(
                        coord[0] as f32,
                        coord[1] as f32,
                        coord[2] as f32,
                    )
                })
                .collect();

            positions.push(frame);

            // Atom types are the same for every frame,
            // so only read them from the first HDF5 file.
            if i == 0 {
                let atomic_numbers = file
                    .dataset("CENTER_ATNUMS")
                    .map_err(|e| e.to_string())?
                    .read_1d::<i64>()
                    .map_err(|e| e.to_string())?;

                elements = atomic_numbers
                    .iter()
                    .map(|&z| element_symbol(z).to_string())
                    .collect();
            }
        }

        let frames = positions.len();
        let natoms = positions[0].len();

        Ok(Molecule {
            natoms: natoms,
            positions: positions,
            elements: elements,
            nframes: frames,
        })
    }
}


fn element_symbol(z: i64) -> &'static str {
    match z {
        1 => "H",
        6 => "C",
        7 => "N",
        8 => "O",
        _ => "X",
    }
}

fn get_index(path: &Path) -> Option<u32> {
    path.file_name()?
        .to_str()?
        .split('.')
        .next()?
        .rsplit('_')
        .next()?
        .parse()
        .ok()
}

fn read_xyz(contents: &str) -> Result<Molecule, String> {
    let mut lines = contents.lines();

    let mut frames = Vec::new();
    let mut elements = Vec::new();

    let mut expected_natoms: Option<usize> = None;

    loop {
        let Some(natoms_line) = lines.next() else {
            break;
        };

        let natoms_line = natoms_line.trim();

        if natoms_line.is_empty() {
            continue;
        }

        let natoms: usize = natoms_line
            .parse()
            .map_err(|e| {
                format!(
                    "Invalid atom count '{natoms_line}': {e}"
                )
            })?;

        // Check that all frames contain the same number of atoms
        if let Some(expected) = expected_natoms {
            if natoms != expected {
                return Err(format!(
                    "Number of atoms changed between frames: \
                     expected {expected}, found {natoms}"
                ));
            }
        } else {
            expected_natoms = Some(natoms);
        }

        // Skip XYZ comment line
        lines
            .next()
            .ok_or("Missing XYZ comment line")?;

        let mut positions = Vec::with_capacity(natoms);
        let mut frame_elements = Vec::with_capacity(natoms);

        for atom_idx in 0..natoms {
            let line = lines.next().ok_or_else(|| {
                format!(
                    "Unexpected end of file while reading atom {}",
                    atom_idx + 1
                )
            })?;

            let fields: Vec<&str> =
                line.split_whitespace().collect();

            if fields.len() < 4 {
                return Err(format!(
                    "Invalid XYZ atom line: {line}"
                ));
            }

            let element = fields[0].to_string();

            let x = fields[1]
                .parse::<f32>()
                .map_err(|e| {
                    format!("Invalid x coordinate: {e}")
                })?;

            let y = fields[2]
                .parse::<f32>()
                .map_err(|e| {
                    format!("Invalid y coordinate: {e}")
                })?;

            let z = fields[3]
                .parse::<f32>()
                .map_err(|e| {
                    format!("Invalid z coordinate: {e}")
                })?;

            frame_elements.push(element);
            positions.push(glam::Vec3::new(x, y, z));
        }

        if elements.is_empty() {
            elements = frame_elements;
        } else if frame_elements != elements {
            return Err(
                "Atom elements/order differ between XYZ frames"
                    .to_string(),
            );
        }

        frames.push(positions);
    }

    if frames.is_empty() {
        return Err(
            "XYZ file contains no frames".to_string()
        );
    }

    let natoms = expected_natoms.unwrap();
    let nfrmaes = frames.len();
    Ok(Molecule {
        natoms,
        elements,
        positions: frames,
        nframes: nfrmaes,
    })
}


pub struct Molecule {
    pub natoms: usize,
    pub positions: Vec<Vec<glam::Vec3>>,
    pub elements: std::vec::Vec<String>,
    pub nframes: usize,
}


pub struct Primitive {
    exponent: f64,
    coefficient: f64,
}


pub struct BasisFunction {
    center: usize,
    shell: usize,
    l: i32,
    m: i32,
    primitives: Vec<Primitive>,
}


pub struct MolecularOrbitlal {
    energy: f64,
    occupation: f64,
    coefficients: Vec<f64>,
}

