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
    prepared_primitives: &[PreparedPrimitive],
) -> f64{
    let xyz = point - center_position;

    let coords = Coordinates::cartesian(
        xyz.x,
        xyz.y, 
        xyz.z);

    let r2 = xyz.length_squared();

    let angular = if r2 < 1.0e-24 && bf.l != 0 {0.0} else {RealSH::RegularSolid.eval(
        bf.l.into(),
        bf.m.into(),
        &coords,
        )};

    let l = bf.l.abs();

    let radial: f64 = prepared_primitives
        .iter()
        .map(|p| p.weight * (-p.exponent * r2).exp())
        .sum();
    radial * angular
}

fn primitive_normalization(
    exponent: f64,
    l: i32,
) -> f64 {
    let mut integral = (std::f64::consts::PI / (2.0 * exponent)).powf(1.5);

    for k in 1..=l{
        integral *= (2 * k - 1) as f64 / (4.0 * exponent);
    }
    1.0 / integral.sqrt()
}

pub fn evaluate_mo(
    point: glam::DVec3,
    orbital: &MolecularOrbital,
    basis: &[BasisFunction],
    atom_positions: &[glam::Vec3],
    prepared_primitives: &[Vec<PreparedPrimitive>],
) -> f64{
    orbital
        .coefficients
        .iter()
        .zip(basis)
        .zip(prepared_primitives)
        .map(|((coeff, bf), primitives)| {
            let center = atom_positions[bf.center].as_dvec3();
            coeff * evaluate_ao(point, center, bf, primitives)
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
            p.y as f32,
            p.z as f32,

        ]
    }
}


pub fn bounding_box(
    positions: &[glam::Vec3],
    padding: f64,
) -> (glam::DVec3, glam::DVec3){
    let mut min = positions[0].as_dvec3();
    let mut max = positions[0].as_dvec3();

    for p in positions {
        let p = p.as_dvec3();

        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        min.z = min.z.min(p.z);

        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
        max.z = max.z.max(p.z)
    }
    let pad = glam::DVec3::splat(padding);

    (min - pad, max + pad)
}


struct PreparedPrimitive{
    exponent: f64,
    weight: f64,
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

    let basis = basis_all.get(frame).ok_or("No basis data for requested frame")?;
    let frame_orbitals = orbitals_all
        .get(frame)
        .ok_or("No orbital data for requested frame")?;
    let orbital = frame_orbitals
        .get(orbital_idx)
        .ok_or_else(|| format!("Orbital {orbital_idx} is not available in frame {frame}"))?;
    let positions = molecule
        .positions
        .get(frame)
        .ok_or("No coordinates for requested frame")?;
    if positions.is_empty() {
        return Err("Requested frame has no atoms".into());
    }

    let prepared: Vec<Vec<PreparedPrimitive>> = basis
        .iter()
        .map(|bf| {
            bf.primitives
                .iter()
                .map(|p| PreparedPrimitive {
                    exponent: p.exponent,
                    weight: p.coefficient
                        * primitive_normalization(p.exponent, bf.l.abs()),
                })
                .collect()
        })
        .collect();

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
                    positions,
                    &prepared,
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
    let ny = field.ny;
    let nz = field.nz;

    let mut values = vec![
        vec![
            vec![0.0_f64; nx];
            ny
        ];
        nz
    ];

    let mut grid_points = vec![
        vec![
            vec![marching_cubes::Point::new(0.0, 0.0, 0.0) ;nx];
            ny
        ];
        nz
    ];

    for ix in 0..nx {
        for iy in 0..ny {
            for iz in 0..nz {
                let idx = ix + nx * (iy + ny * iz);
                values[iz][iy][ix] = field.values[idx];

                let x = field.origin.x + ix as f64 * field.step.x;
                let y = field.origin.y + iy as f64 * field.step.y;
                let z = field.origin.z + iz as f64 * field.step.z;

                grid_points[iz][iy][ix] = marching_cubes::Point::new(x, y, z);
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
        40, 40, 40, 3.)?;
    let max_abs = field
        .values
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f64, f64::max);
    let positive = extract_isosurface(&field, iso as f32);
    let negative = extract_isosurface(&field, -iso as f32);
    let isof32 = iso as f32;
    Ok(
        OrbitalSurface{
            field,
            positive,
            negative,
            iso: isof32,
        }
    )
}
