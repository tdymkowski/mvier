use core::f64;

use crate::{app, io::{self, BasisFunction, MolecularOrbital, Molecule, Primitive}};
use sphrs::{Coordinates, RealSH, SHEval};
use crate::app::AppState;
use glam;
use marching_cubes::{self, VoxelGrid};


fn evaluate_ao(
    point: glam::DVec3,
    center_position: glam::DVec3,
    bf: &BasisFunction,
) -> f64{
    let xyz = point - center_position;

    let coords = Coordinates::cartesian(
        xyz.x,
        xyz.y, 
        xyz.z);
    let angular = RealSH::RegularSolid.eval(
        bf.l.into(),
        bf.m.into(),
        &coords,
        );
    let r2 = xyz.length_squared();

    let radial: f64 = bf
        .primitives
        .iter()
        .map(|p|{
            p.coefficient * (-p.exponent * r2).exp()
        })
        .sum();
    radial * angular
}


pub fn evaluate_mo(
    point: glam::DVec3,
    orbital: &MolecularOrbital,
    basis: &[BasisFunction],
    atom_positions: &[glam::Vec3],
) -> f64{
    orbital
        .coefficients
        .iter()
        .zip(basis)
        .map(|(coeff, bf)| {
            let center = atom_positions[bf.center].as_dvec3();
            coeff * evaluate_ao(point, center, bf)
        })
    .sum()
}


pub struct ScalarField {
    pub origin: glam::DVec3,
    pub step: glam::DVec3,
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub values: Vec<f64>,
}

impl ScalarField {
    pub fn index(
        &self,
        ix: usize,
        iy: usize,
        iz: usize,
        ) -> usize {
        ix + self.nx * (iy + self.ny * iz)
    }
    pub fn get(
        &self,
        ix: usize,
        iy: usize,
        iz: usize,
        ) -> f64{
        self.values[self.index(ix, iy, iz)]
    } 

    pub fn point(
        &self,
        ix: usize,
        iy: usize,
        iz: usize,
    ) -> [f32; 3]{
        let p = self.origin + glam::DVec3::new(
            ix as f64 * self.step.x,
            iy as f64 * self.step.y,
            iz as f64 * self.step.z,
        );

        [
            p.x as f32,
            p.x as f32,
            p.z as f32,

        ]
    }
}


pub fn bounding_box(
//    app_state: &app::AppState,
    positions: &[glam::Vec3],
    padding: f64,
) -> (glam::DVec3, glam::DVec3){
//    let current_frame = app_state.current_frame;
    let mut min = positions[0].as_dvec3();
    let mut max = positions[0].as_dvec3();

    for p in positions {
        let p = p.as_dvec3();

        min.x = min.x.min(p.x);
        min.y = min.y.min(p.z);
        min.z = min.z.min(p.y);

        max.x = max.x.min(p.x);
        max.y = max.y.min(p.z);
        max.z = max.z.min(p.y)
    }
    let pad = glam::DVec3::splat(padding);

    (min - pad, max + pad)
}

pub fn build_orbital_grid(
    molecule: &io::Molecule,
    frame: usize,
    orbital_idx: usize,
    nx: usize,
    ny: usize,
    nz: usize,
    padding: f64,
) -> Result<ScalarField, String>  {
    let basis_all = molecule
        .basis
        .as_ref()
        .ok_or("No basis data in molecule")?;
    let orbitals_all = molecule
        .orbitals
        .as_ref()
        .ok_or("No orbtial data in molecule")?;

    let basis = &basis_all[frame];
    let orbital = &orbitals_all[frame][orbital_idx];
    let positions = &molecule.positions[frame];

    let (min, max) = bounding_box(
        positions,
        padding);

    let step = glam::DVec3::new(
        (max.x - min.x) / (nx as f64 - 1.0),
        (max.y - min.y) / (ny as f64 - 1.0),
        (max.z - min.z) / (nz as f64 - 1.0),
    );

    let mut values = vec![0.0; nx * ny * nz];
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let point = glam::DVec3::new(
                    min.x + ix as f64 * step.x,
                    min.y + iy as f64 * step.y,
                    min.z + iz as f64 * step.z,
                );

                let psi = evaluate_mo(
                    point,
                    orbital,
                    basis,
                    positions
                );
                let idx = ix + nx * (iy + ny * iz);
                values[idx] = psi;

            }
        }
    }

    Ok(ScalarField{
        origin: min,
        step,
        nx,
        ny,
        nz,
        values,
    })
}


fn to_voxel_grid(field: &ScalarField) -> marching_cubes::VoxelGrid {
    let nx = field.nx;
    let ny = field.nx;
    let nz = field.nx;

    let mut values = vec![
        vec![
            vec![0.0_f64; nz];
            ny
        ];
        nx
    ];

    let mut grid_points = vec![
        vec![
            vec![marching_cubes::Point::new(0.0, 0.0, 0.0) ;nz];
            ny
        ];
        nx
    ];

    for ix in 0..nx {
        for iy in 0..ny {
            for iz in 0..nz {
                let idx = ix + nx * (iy + ny * iz);
                values[ix][iy][iz] = field.values[idx];

                let x = field.origin.x + ix as f64 * field.step.x;
                let y = field.origin.y + iy as f64 * field.step.y;
                let z = field.origin.z + iz as f64 * field.step.z;

                grid_points[ix][iy][iz] = marching_cubes::Point::new(x, y, z);
            }
        }
    }

    VoxelGrid{
        size_x: nx,
        size_y: ny,
        size_z: nz,
        min_point: marching_cubes::Point::new(
            field.origin.x,
            field.origin.y,
            field.origin.z,
        ),
        scale: field.step.x,
        values: values,
        grid_points: grid_points,
    }
}

// fn make_grid_cell(
//     field: &ScalarField,
//     ix: usize,
//     iy: usize,
//     iz: usize,
// ) -> GridCell {
//     GridCell {
//         positions: [
//             field.point(ix,     iy,     iz),
//             field.point(ix + 1, iy,     iz),
//             field.point(ix + 1, iy + 1, iz),
//             field.point(ix,     iy + 1, iz),
// 
//             field.point(ix,     iy,     iz + 1),
//             field.point(ix + 1, iy,     iz + 1),
//             field.point(ix + 1, iy + 1, iz + 1),
//             field.point(ix,     iy + 1, iz + 1),
//         ],
// 
//         value: [
//             field.get(ix,     iy,     iz) as f32,
//             field.get(ix + 1, iy,     iz) as f32,
//             field.get(ix + 1, iy + 1, iz) as f32,
//             field.get(ix,     iy + 1, iz) as f32,
// 
//             field.get(ix,     iy,     iz + 1) as f32,
//             field.get(ix + 1, iy,     iz + 1) as f32,
//             field.get(ix + 1, iy + 1, iz + 1) as f32,
//             field.get(ix,     iy + 1, iz + 1) as f32,
//         ],
//     }
// }


pub fn extract_isosurface(
    field: &ScalarField,
    isolevel: f32,
) -> marching_cubes::Mesh {
    let buffer = to_voxel_grid(field);
    marching_cubes::marching_cubes_buffer(
    &buffer,
    isolevel as f64)


}


pub struct OrbitalSurface {
    pub field: ScalarField,
    pub positive: marching_cubes::Mesh,
    pub negative: marching_cubes::Mesh,
    pub iso: f32,
}

pub fn calculate_orbital_surface(
    molecule: &Molecule,
    frame: usize,
    orbital_idx: usize,
    iso: f64,
) ->Result<OrbitalSurface, String>{
    let field = build_orbital_grid(
        molecule,
        frame,
        orbital_idx,
        30, 30, 30, 3.)?;
    let max_abs = field
        .values
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f64, f64::max);
    let iso = (max_abs * iso) as f32;
    let positive = extract_isosurface(&field, iso);
    let negative = extract_isosurface(&field, -iso);

    Ok(
        OrbitalSurface{
            field,
            positive,
            negative,
            iso,
        }
    )
}
