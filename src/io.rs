use core::f32;
use std::{fs::File, io::{self, BufRead}};
use std::path::Path;

use glium::program::OutputPrimitives::Lines;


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
            _ => Err(format!(
                    "Unsupported file type: {extension}"
            )),
        }
    }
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
        frames: nfrmaes,
    })
}


pub struct Molecule {
    pub natoms: usize,
    pub positions: Vec<Vec<glam::Vec3>>,
    pub elements: std::vec::Vec<String>,
    pub frames: usize,
}

