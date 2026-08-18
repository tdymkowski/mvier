use crate::io::{BasisFunction, MolecularOrbital, Primitive};


fn radial(
    xyz: glam::DVec3,
    primitives: &[Primitive],
) -> f64 {
    let r2 = xyz.length_squared();

    primitives
        .iter()
        .map(|p| {
            p.coefficient * (-p.exponent * r2).exp()
        })
        .sum()
}

fn angular_cartesian(
    xyz: glam::DVec3,
    lx: i32,
    ly: i32,
    lz: i32,
) ->f64 {
    xyz.powi(lx) * xyz.powi(ly) * xyz.powi(lz)
}

fn evaluate_ao(
    point: glam::DVec3,
    center_position: glam::DVec3,
    bf: &BasisFunction,
    lx: i32,
    ly: i32,
    lz: i32,
) -> f64{
    let xyz = point - center_position;
    let r = radial(xyz, &bf.primitives);
    let a = angular_cartesian(xyz, lx, ly, lz);
    a * r
}

//fn evaluate_mo(
//    point: glam::DVec3,
//    orbital: &MolecularOrbital,
//    basis: &[BasisFunction],
//    atom_positions: &[glam::Vec3],
//) -> f64{
//    orbital
//        .coefficients
//        .iter()
//        .zip(basis.iter())
//        .map(|coeff, bf| {
//            let center = atom_positions[bf.center].as_dvec3();
//            let (lx, ly, lz) = 
//                cartesian_powers(bf.l, bf.m);
//            coeff * evaluate_ao(point, center_position, bf, lx, ly, lz)
//        })
//    .sum()
//}
//
//fn cartesian_powers(l, m){
//   return (1., 1., 1.);
//}
