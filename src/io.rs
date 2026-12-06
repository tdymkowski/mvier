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
            // Use the same symmetry handling for single files and trajectories.
            let molecule = read_hdf(filepath)
                .map_err(|e| format!("{}: {e}", filepath.display()))?;
            if i == 0 {
                elements = molecule.elements;
            } else if molecule.elements != elements {
                return Err(format!(
                    "{}: atom elements/order differ between HDF5 frames",
                    filepath.display(),
                ));
            }
            positions.extend(molecule.positions);
            all_basis.extend(molecule.basis.ok_or("Missing HDF5 basis data")?);
            all_orbitals.extend(molecule.orbitals.ok_or("Missing HDF5 orbital data")?);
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


fn symmetry_count(file: &hdf5::File) -> Result<usize, String> {
    let nsym = file
        .attr("NSYM")
        .map_err(|e| e.to_string())?
        .read_scalar::<i64>()
        .map_err(|e| e.to_string())?;
    if nsym <= 0 {
        return Err("NSYM must be positive".into());
    }
    usize::try_from(nsym).map_err(|_| "NSYM is too large".into())
}

fn atom_basis_dataset(file: &hdf5::File, name: &str) -> Result<hdf5::Dataset, String> {
    let name = if symmetry_count(file)? > 1 {
        format!("DESYM_{name}")
    } else {
        name.to_string()
    };
    file.dataset(&name).map_err(|e| format!("{name}: {e}"))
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
    
    let basis_ids = atom_basis_dataset(file, "BASIS_FUNCTION_IDS")?
        .read_2d::<i32>()
        .map_err(|e| e.to_string())?;
    if primitives_raw.nrows() != primitives_ids.nrows()
        || primitives_raw.ncols() != 2
        || primitives_ids.ncols() != 3
        || basis_ids.ncols() != 4
    {
        return Err("Invalid primitive or basis function dataset dimensions".into());
    }

    let mut basis = Vec::new();

    for bf in basis_ids.rows() {
        let center = bf[0];
        let shell = bf[1];
        let l_raw = bf[2];
        let m = bf[3];

        if center <= 0 || shell <= 0 {
            return Err("Basis center and shell IDs must be positive".into());
        }
        let l = l_raw.checked_abs().ok_or("Invalid basis angular momentum")?;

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
        if primitives.is_empty() {
            return Err(format!(
                "No primitives for basis center {center}, shell {shell}, l={l}",
            ));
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
    let nsym = symmetry_count(file)?;
    let sizes_raw = file
        .attr("NBAS")
        .map_err(|e| e.to_string())?
        .read_1d::<i64>()
        .map_err(|e| e.to_string())?;

    // Empty irreps are valid; negative block sizes are not.
    if sizes_raw.len() != nsym || sizes_raw.iter().any(|&n| n < 0) {
        return Err("Invalid NBAS attribute".into());
    }

    let sizes: Vec<usize> = sizes_raw
        .iter()
        .map(|&n| usize::try_from(n).map_err(|_| "NBAS is too large".to_string()))
        .collect::<Result<_, _>>()?;

    let total = sizes.iter().try_fold(0_usize, |sum, &n| sum.checked_add(n))
        .ok_or("NBAS total is too large")?;
    let expected = sizes.iter().try_fold(0_usize, |sum, &n| {
        sum.checked_add(n.checked_mul(n)?)
    }).ok_or("NBAS blocks are too large")?;

    if total == 0
    || total != nbas
    || energies.len() != total
    || occupations.len() != total
    || coeffs.len() != expected
    {
        return Err(format!(
            "Inconsistent orbital data: NBAS={sizes:?}, \
             basis={nbas}, energies={}, occupations={}, \
             coefficients={} (expected {expected})",
            energies.len(),
            occupations.len(),
            coeffs.len(),
        ));
    }

    let mut orbitals = Vec::with_capacity(total);
    let mut packed_offset = 0;
    let mut basis_offset = 0;

    for size in sizes {
        for local_mo in 0..size {
            let mut coefficients = vec![0.0; total];

            let start = packed_offset + local_mo * size;
            coefficients[basis_offset..basis_offset + size]
                .copy_from_slice(&coeffs[start..start + size]);

            let mo_index = basis_offset + local_mo;

            orbitals.push(MolecularOrbital{
                energy: energies[mo_index],
                occupation: occupations[mo_index],
                coefficients,
            });
        }
        packed_offset += size * size;
        basis_offset += size;
    }

    if nsym > 1 {
        let desym = file
            .dataset("DESYM_MATRIX")
            .map_err(|e| e.to_string())?
            .read_raw::<f64>()
            .map_err(|e| e.to_string())?;

        let matrix_size = total.checked_mul(total).ok_or("DESYM_MATRIX is too large")?;
        if desym.len() != matrix_size {
            return Err("Invalid DESYM_MATRIX dimensions".into());
        }

        // Rows index symmetry-adapted functions; the fast index is the
        // desymmetrized atom-centered basis. Keep only exact nonzero entries
        // so identity/permutation matrices do not require dense products.
        let rows: Vec<Vec<(usize, f64)>> = desym.chunks_exact(total)
            .map(|row| row.iter().copied().enumerate()
                .filter(|&(_, value)| value != 0.0)
                .collect())
            .collect();

        for orbital in &mut orbitals {
            let mut transformed = vec![0.0; total];
            // Each orbital is a row vector: C_atom = C_sym * DESYM_MATRIX.
            for (&coefficient, row) in orbital.coefficients.iter().zip(&rows) {
                if coefficient == 0.0 {
                    continue;
                }
                for &(column, value) in row {
                    transformed[column] += coefficient * value;
                }
            }
            orbital.coefficients = transformed;
        }
    }
    Ok(orbitals)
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
    let coordinates = atom_basis_dataset(&file, "CENTER_COORDINATES")?
        .read_2d::<f64>()
        .map_err(|e| e.to_string())?;
    if coordinates.ncols() != 3 || coordinates.nrows() == 0 {
        return Err("Invalid center coordinate dimensions".into());
    }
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

    let atomic_numbers = atom_basis_dataset(&file, "CENTER_ATNUMS")?
        .read_1d::<i64>()
        .map_err(|e| e.to_string())?;
    if atomic_numbers.len() != coordinates.nrows() {
        return Err("Center coordinate and atomic number counts differ".into());
    }
    if basis[0].iter().any(|bf| bf.center >= coordinates.nrows()) {
        return Err("Basis function references an unavailable atom center".into());
    }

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


const fn element_symbol(z: i64) -> &'static str {
    match z {
        1 => "H",
        2 => "He",
        3 => "Li",
        4 => "Be",
        5 => "B",
        6 => "C",
        7 => "N",
        8 => "O",
        9 => "F",
        10 => "Ne",
        11 => "Na",
        12 => "Mg",
        13 => "Al",
        14 => "Si",
        15 => "P",
        16 => "S",
        17 => "Cl",
        18 => "Ar",
        19 => "K",
        20 => "Ca",
        21 => "Sc",
        22 => "Ti",
        23 => "V",
        24 => "Cr",
        25 => "Mn",
        26 => "Fe",
        27 => "Co",
        28 => "Ni",
        29 => "Cu",
        30 => "Zn",
        31 => "Ga",
        32 => "Ge",
        33 => "As",
        34 => "Se",
        35 => "Br",
        36 => "Kr",
        37 => "Rb",
        38 => "Sr",
        39 => "Y",
        40 => "Zr",
        41 => "Nb",
        42 => "Mo",
        43 => "Tc",
        44 => "Ru",
        45 => "Rh",
        46 => "Pd",
        47 => "Ag",
        48 => "Cd",
        49 => "In",
        50 => "Sn",
        51 => "Sb",
        52 => "Te",
        53 => "I",
        54 => "Xe",
        55 => "Cs",
        56 => "Ba",
        57 => "La",
        58 => "Ce",
        59 => "Pr",
        60 => "Nd",
        61 => "Pm",
        62 => "Sm",
        63 => "Eu",
        64 => "Gd",
        65 => "Tb",
        66 => "Dy",
        67 => "Ho",
        68 => "Er",
        69 => "Tm",
        70 => "Yb",
        71 => "Lu",
        72 => "Hf",
        73 => "Ta",
        74 => "W",
        75 => "Re",
        76 => "Os",
        77 => "Ir",
        78 => "Pt",
        79 => "Au",
        80 => "Hg",
        81 => "Tl",
        82 => "Pb",
        83 => "Bi",
        84 => "Po",
        85 => "At",
        86 => "Rn",
        87 => "Fr",
        88 => "Ra",
        89 => "Ac",
        90 => "Th",
        91 => "Pa",
        92 => "U",
        93 => "Np",
        94 => "Pu",
        95 => "Am",
        96 => "Cm",
        97 => "Bk",
        98 => "Cf",
        99 => "Es",
        100 => "Fm",
        101 => "Md",
        102 => "No",
        103 => "Lr",
        104 => "Rf",
        105 => "Db",
        106 => "Sg",
        107 => "Bh",
        108 => "Hs",
        109 => "Mt",
        110 => "Ds",
        111 => "Rg",
        112 => "Cn",
        113 => "Nh",
        114 => "Fl",
        115 => "Mc",
        116 => "Lv",
        117 => "Ts",
        118 => "Og",
        _ => "X",
    }
}
