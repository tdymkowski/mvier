use faer;
use crate::io::Molecule;


// TODO: symmetry search https://link.springer.com/article/10.1186/s13321-017-0193-3


pub fn get_symmetry(
    molecule: &Molecule,
    frame: usize,
    ) -> Result<String, String>{
    let (moments, axes) = principal_axes(molecule, frame)?;
    let rotor = characterize_moments(moments);
    rotor
}


fn characterize_moments(mut moments: [f64; 3]) -> Result<String, String>{
    if moments.iter().any(|x| !x.is_finite()){
        return Err("Moment of inertia must be finite".into());
    } 

    moments.sort_by(f64::total_cmp);

    let [a, b, c] = moments;

    if c <= 0.0 {
        return Err("No nonzero moment of inertia".into());
    }

    let tolerance = 1e-6 * c;
    let close = |x: f64, y: f64| (x - y).abs() <= tolerance;
 
    if a < -tolerance {
        return Err("Negative principal moment of inertia".into());
    }

    let rotor = if close(a, 0.0) && close(b, c){
        "Linear"
    } else if close(a, c){
        "Spherical top"
    } else if close(b, c){
        "Prolate symmetric top"
    } else if close(a, b){
        "Oblate symmetric top"
    } else {
        "Assymetric top"
    };

    Ok(rotor.to_owned())
}

pub fn principal_axes(
    molecule: &Molecule,
    frame: usize,
    ) -> Result<([f64;3], [glam::DVec3; 3]), String>{
    let (tensor, com) = intertia_tensor(molecule, frame)?;
    
    let eigen = tensor
        .self_adjoint_eigen(faer::Side::Lower)
        .map_err(|e| format!("Eigendecomposition failes: {e:?}"))?;

    let s = eigen.S();
    let u = eigen.U();

    let moments: [f64; 3] = std::array::from_fn(|i| s[i]);

    let mut axes: [glam::DVec3; 3] = std::array::from_fn(|i|{
        glam::DVec3::new(
            u[(0, i)],
            u[(1, i)],
            u[(2, i)],
        )
    });

    if axes[0].cross(axes[1]).dot(axes[2]) < 0.0 {
        axes[2] = -axes[2];
    }

    Ok((moments, axes))

}

pub fn intertia_tensor(molecule: &Molecule, frame: usize) -> Result<(faer::Mat<f64>, glam::DVec3), String>{

    let mut total_mass = 0.;

    let positions = molecule.positions.get(frame).ok_or("Frame not found")?;
    assert!(positions.len() == molecule.elements.len());

    let mut tensor = faer::Mat::<f64>::zeros(3, 3);
    
    let mut weighted_position = glam::DVec3::ZERO;

    for (element, position) in molecule.elements.iter().zip(positions){
        let mass = atomic_mass(element)
            .ok_or_else(|| format!("Unknown element"))?;

        let p = position.as_dvec3();

        total_mass += mass;
        weighted_position += mass * p;

        let squared_distance = p.length_squared();

        for i in 0..3{
            for j in 0..3{
                let diagonal = if i == j{
                    squared_distance
                } else {
                    0.0
                };

                tensor[(i, j)] += mass * (diagonal - p[i] * p[j] );
            }
        }
    }
    assert!(total_mass > 0.0);

    let com = weighted_position / total_mass;
    let com_squared = com.length_squared();

    // shift the tensor
    for i in 0..3{
        for j in 0..3{
            let diagonal = if i == j{
                com_squared
            } else {
                0.0
            };

            tensor[(i, j)] -= total_mass * (diagonal - com[i] * com[j]);
        }
    }
    Ok((tensor, com))
}


pub fn molecular_mass(molecule: &Molecule) -> Option<f64> {
    molecule.elements.iter().map(|e| atomic_mass(e)).sum()
}

pub fn atomic_mass(element: &str) -> Option<f64> {
    Some(match element {
        "H"  => 1.008,
        "He" => 4.002602,
        "Li" => 6.94,
        "Be" => 9.0121831,
        "B"  => 10.81,
        "C"  => 12.011,
        "N"  => 14.007,
        "O"  => 15.999,
        "F"  => 18.998403163,
        "Ne" => 20.1797,
        "Na" => 22.98976928,
        "Mg" => 24.305,
        "Al" => 26.9815384,
        "Si" => 28.085,
        "P"  => 30.973761998,
        "S"  => 32.06,
        "Cl" => 35.45,
        "Ar" => 39.95,
        "K"  => 39.0983,
        "Ca" => 40.078,
        "Sc" => 44.955907,
        "Ti" => 47.867,
        "V"  => 50.9415,
        "Cr" => 51.9961,
        "Mn" => 54.938043,
        "Fe" => 55.845,
        "Co" => 58.933194,
        "Ni" => 58.6934,
        "Cu" => 63.546,
        "Zn" => 65.38,
        "Ga" => 69.723,
        "Ge" => 72.630,
        "As" => 74.921595,
        "Se" => 78.971,
        "Br" => 79.904,
        "Kr" => 83.798,
        "Rb" => 85.4678,
        "Sr" => 87.62,
        "Y"  => 88.905838,
        "Zr" => 91.222,
        "Nb" => 92.90637,
        "Mo" => 95.95,
        "Tc" => 97.0,
        "Ru" => 101.07,
        "Rh" => 102.90549,
        "Pd" => 106.42,
        "Ag" => 107.8682,
        "Cd" => 112.414,
        "In" => 114.818,
        "Sn" => 118.710,
        "Sb" => 121.760,
        "Te" => 127.60,
        "I"  => 126.90447,
        "Xe" => 131.293,
        "Cs" => 132.90545196,
        "Ba" => 137.327,
        "La" => 138.90547,
        "Ce" => 140.116,
        "Pr" => 140.90766,
        "Nd" => 144.242,
        "Pm" => 145.0,
        "Sm" => 150.36,
        "Eu" => 151.964,
        "Gd" => 157.249,
        "Tb" => 158.925354,
        "Dy" => 162.500,
        "Ho" => 164.930329,
        "Er" => 167.259,
        "Tm" => 168.934219,
        "Yb" => 173.045,
        "Lu" => 174.96669,
        "Hf" => 178.486,
        "Ta" => 180.94788,
        "W"  => 183.84,
        "Re" => 186.207,
        "Os" => 190.23,
        "Ir" => 192.217,
        "Pt" => 195.084,
        "Au" => 196.966570,
        "Hg" => 200.592,
        "Tl" => 204.38,
        "Pb" => 207.2,
        "Bi" => 208.98040,
        "Po" => 209.0,
        "At" => 210.0,
        "Rn" => 222.0,
        "Fr" => 223.0,
        "Ra" => 226.0,
        "Ac" => 227.0,
        "Th" => 232.0377,
        "Pa" => 231.03588,
        "U"  => 238.02891,
        "Np" => 237.0,
        "Pu" => 244.0,
        "Am" => 243.0,
        "Cm" => 247.0,
        "Bk" => 247.0,
        "Cf" => 251.0,
        "Es" => 252.0,
        "Fm" => 257.0,
        "Md" => 258.0,
        "No" => 259.0,
        "Lr" => 266.0,
        "Rf" => 267.0,
        "Db" => 268.0,
        "Sg" => 269.0,
        "Bh" => 270.0,
        "Hs" => 269.0,
        "Mt" => 277.0,
        "Ds" => 281.0,
        "Rg" => 282.0,
        "Cn" => 285.0,
        "Nh" => 286.0,
        "Fl" => 289.0,
        "Mc" => 290.0,
        "Lv" => 293.0,
        "Ts" => 294.0,
        "Og" => 294.0,
        _ => return None,
    })
}


