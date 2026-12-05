use core::f32;
use std::path::{Path,PathBuf};
use std::fs;


pub struct FileReader;

impl FileReader {
    pub fn read(path: &Path) -> Result<Molecule, String> {
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or("File has no extension")?;

        match extension {
            "xyz" => read_xyz(path),
            "h5" => read_hdf(path),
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
        let mut all_basis = Vec::new();
        let mut all_orbitals = Vec::new();

        for (i, filepath) in files.iter().enumerate() {
            let file = hdf5::File::open(filepath)
                .map_err(|e| e.to_string())?;
            
            println!("Reading basis set...");
            let basis = read_basis(&file)?;
            println!("Reading orbitals...");
            let orbitals = read_orbitlas(&file, 
                basis.len())?;
            all_basis.push(basis);
            all_orbitals.push(orbitals);

            println!("Reading coordinates...");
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
        println!("Molecule loaded.");
        Ok(Molecule {
            natoms: natoms,
            positions: positions,
            elements: elements,
            nframes: frames,
            basis: Some(all_basis),
            orbitals: Some(all_orbitals),
        })
    }
}


fn read_basis(file: &hdf5::File) -> Result<Vec<BasisFunction>, String> {
    let primitives_raw = file
        .dataset("PRIMITIVES")
        .map_err(|e| e.to_string())?
        .read_2d::<f64>()
        .map_err(|e| e.to_string())?;
    
    let primitives_ids = file
        .dataset("PRIMITIVE_IDS")
        .map_err(|e| e.to_string())?
        .read_2d::<i32>()
        .map_err(|e| e.to_string())?;
    
    let basis_ids = file
        .dataset("BASIS_FUNCTION_IDS")
        .map_err(|e| e.to_string())?
        .read_2d::<i32>()
        .map_err(|e| e.to_string())?;
    assert_eq!(primitives_raw.nrows(), primitives_ids.nrows());

    let mut basis = Vec::new();

    for bf in basis_ids.rows() {
        let center = bf[0];
        let shell = bf[1];
        let l_raw = bf[2];
        let m = bf[3];

        let l = l_raw.abs();

        let mut primitives = Vec::new();

        for (prim_id, prim) in primitives_ids
            .rows()
            .into_iter()
            .zip(primitives_raw.rows()){
                let prim_center = prim_id[0];
                let prim_l = prim_id[1];
                let prim_shell = prim_id[2];

                if prim_center == center && prim_l == l && prim_shell == shell {
                    primitives.push(
                        Primitive {
                            exponent: prim[0],
                            coefficient: prim[1],
                    });
                }

        }
        basis.push(BasisFunction {
            center: (center - 1) as usize,
            shell: (shell - 1) as usize,
            l: l_raw,
            m: m,
            primitives: primitives,
        });
    }
    Ok(basis)
}

fn read_orbitlas(
    file: &hdf5::File,
    nbas: usize,
) -> Result<Vec<MolecularOrbital>, String>{
    let energies = file
        .dataset("MO_ENERGIES")
        .map_err(|e| e.to_string())?
        .read_1d::<f64>()
        .map_err(|e| e.to_string())?;
    
    let occupations = file
        .dataset("MO_OCCUPATIONS")
        .map_err(|e| e.to_string())?
        .read_1d::<f64>()
        .map_err(|e| e.to_string())?;
    
    let coeffs = file
        .dataset("MO_VECTORS")
        .map_err(|e| e.to_string())?
        .read_1d::<f64>()
        .map_err(|e| e.to_string())?
        .to_vec();
    let nmo = energies.len();

    if coeffs.len() != nmo * nbas {
        return Err(format!(
                "Unexpected MO_VECTOR size: {}, expected {}x{}={}",
                coeffs.len(),
                nmo,
                nbas,
                nmo * nbas,
        ));
    }
    let mut orbitlas = Vec::with_capacity(nmo);

    for i in 0..nmo {
        let start = i * nbas;
        let end = start + nbas;

        orbitlas.push(MolecularOrbital{
            energy: energies[i],
            occupation: occupations[i],
            coefficients: coeffs[start..end].to_vec(),
        });
    }
    Ok(orbitlas)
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

pub fn background_color(mo_type: &str) -> (f32, f32, f32, f32) {
    let alpha = 0.9;
    match mo_type{
        "I" => (0.0, 1.0, 0.0, alpha),
        "1" => (0.9, 0.0, 0.1, alpha),
        "2" => (1.0, 0.0, 0.0, alpha),
        "3" => (0.9, 0.1, 0.0, alpha),
        "S" => (0.0, 0.0, 1.0, alpha),
         _  => (0.2, 0.2, 0.3, alpha),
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


fn read_xyz(path: &Path) -> Result<Molecule, String> {
    let contents = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?;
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
        basis: None,
        orbitals: None,
    })
}


pub struct Molecule {
    pub natoms: usize,
    pub positions: Vec<Vec<glam::Vec3>>,
    pub elements: std::vec::Vec<String>,
    pub nframes: usize,

    pub basis: Option<Vec<Vec<BasisFunction>>>,
    pub orbitals: Option<Vec<Vec<MolecularOrbital>>>,
}


pub struct Primitive {
    pub exponent: f64,
    pub coefficient: f64,
}


pub struct BasisFunction {
    pub center: usize,
    pub shell: usize,
    pub l: i32,
    pub m: i32,
    pub primitives: Vec<Primitive>,
}


pub struct MolecularOrbital {
    pub energy: f64,
    pub occupation: f64,
    pub coefficients: Vec<f64>,
}


fn read_hdf(path: &Path) -> Result<Molecule, String>{
    let file = hdf5::File::open(path)
        .map_err(|e| e.to_string())?;
            
    println!("Reading basis set...");
    let basis = vec![read_basis(&file)?];

    println!("Reading orbitals...");
//    let mut orbitals = Vec::new();
    let orbitals = vec![
        read_orbitlas(
            &file,
            basis[0].len())?];
//    orbitals.push(orbitals_i);

    println!("Reading coordinates...");
    let coordinates = file
        .dataset("CENTER_COORDINATES")
        .map_err(|e| e.to_string())?
        .read_2d::<f64>()
        .map_err(|e| e.to_string())?;
    let mut positions = Vec::new();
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

    let atomic_numbers = file
        .dataset("CENTER_ATNUMS")
        .map_err(|e| e.to_string())?
        .read_1d::<i64>()
        .map_err(|e| e.to_string())?;

    let elements = atomic_numbers
        .iter()
        .map(|&z| element_symbol(z).to_string())
        .collect();

    let natoms = positions[0].len();
    Ok(Molecule {
        natoms: natoms,
        elements: elements,
        positions: positions,
        nframes: 1,
        basis: Some(basis),
        orbitals: Some(orbitals),
    })
   
}
