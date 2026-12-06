use glium::{framebuffer::RenderBufferCreationError, glutin::api::glx::display};
use glium::{
    Frame,
    Program,
    Surface,
    VertexBuffer,
    implement_vertex,
    uniform, uniforms,
};
use crate::app::Camera;
use crate::io::Molecule;
use crate::orbitals::OrbitalSurface;

const VERTEX_SHADER: &str = r#"
    #version 140

    in vec3 position;
    in vec3 normal;

    in vec3 offset;
    in float radius;
    in vec3 color;

    out vec3 v_normal;
    out vec3 v_color;
    out vec3 v_position;

    uniform mat4 model;
    uniform mat4 view;
    uniform mat4 projection;

    void main() {
        vec3 world_pos = offset + position * radius;

        v_position = world_pos;
        v_normal = normalize(normal);
        v_color = color;

        gl_Position = projection * view * model * vec4(world_pos, 1.0);
    }
"#;

const FRAGMENT_SHADER: &str = r#"
    #version 140

    in vec3 v_normal;
    in vec3 v_color;
    in vec3 v_position;

    out vec4 f_color;

    void main() {
        vec3 light_dir = normalize(vec3(1.0, 1.0, 1.0));
        float diffuse = max(dot(normalize(v_normal), light_dir), 0.0);

        vec3 ambient = 0.25 * v_color;
        vec3 lit = ambient + 0.75 * diffuse * v_color;

        f_color = vec4(lit, 1.0);
    }
"#;

const ORBITAL_VERTEX_SHADER: &str = r"
#version 140

in vec3 position;
in vec3 normal;

out vec3 v_normal;

uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;

void main() {
    v_normal = mat3(model) * normal;

    gl_Position =
        projection
        * view
        * model
        * vec4(position, 1.0);
}";


const ORBITAL_FRAGMENT_SHADER: &str = r"
#version 140

in vec3 v_normal;

out vec4 color;

uniform vec3 surface_color;

void main() {
    vec3 n = normalize(v_normal);

    vec3 light_dir =
        normalize(vec3(0.4, 0.6, 1.0));

    float diffuse =
        max(dot(n, light_dir), 0.0);

    float lighting =
        0.25 + 0.75 * diffuse;

    color = vec4(
        surface_color * lighting,
        0.65
    );
}";


#[derive(Copy, Clone)]
pub struct SphereVertex {
    position: [f32; 3],
    normal: [f32; 3],
}

glium::implement_vertex!(SphereVertex, position, normal);

#[derive(Copy, Clone)]
pub struct OrbitalVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

glium::implement_vertex!(OrbitalVertex, position, normal);

#[derive(Copy, Clone)]
pub struct AtomInstance {
    offset: [f32; 3],
    radius: f32,
    color: [f32; 3],
}

glium::implement_vertex!(AtomInstance, offset, radius, color);




fn generate_sphere_mesh(
    stacks: usize,
    slices: usize,
) -> (Vec<SphereVertex>, Vec<u32>){
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for i in 0..=stacks {
        let phi = std::f32::consts::PI * i as f32 / stacks as f32;
        let y = phi.cos();
        let r = phi.sin();

        for j in 0..=slices {
            let theta = 
                2.0 * std::f32::consts::PI * j as f32 / slices as f32;
            let x = r * theta.cos();
            let z = r * theta.sin();

            vertices.push(SphereVertex {
                position: [x, y, z],
                normal: [x, y, z],
            });
        }
    }

    for i in 0..stacks {
        for j in 0..slices {
            let first = i * (slices + 1) + j;
            let second = first + slices + 1;

            indices.push(first as u32);
            indices.push(second as u32);
            indices.push((first + 1) as u32);

            indices.push(second as u32);
            indices.push((second + 1) as u32);
            indices.push((first + 1) as u32);
        }
    }
    (vertices, indices)
}

pub struct Renderer {
    atom_program: glium::Program,
    orbital_program: glium::Program,
    sphere_vertices: glium::VertexBuffer<SphereVertex>,
    sphere_indices: glium::IndexBuffer<u32>,
}

impl Renderer {
    pub fn new(
        display: &glium::Display<glium::glutin::surface::WindowSurface>) -> Self {
        let (vertices, indices) = generate_sphere_mesh(20, 20);
        let sphere_vertices = 
            glium::VertexBuffer::new(display, &vertices).unwrap();
        let sphere_indices = glium::IndexBuffer::new(
            display,
            glium::index::PrimitiveType::TrianglesList,
            &indices,
        ).unwrap();

        let atom_program = glium::Program::from_source(
            display,
            VERTEX_SHADER,
            FRAGMENT_SHADER,
            None,
        ).unwrap();
        let orbital_program = glium::Program::from_source(
            display,
            ORBITAL_VERTEX_SHADER,
            ORBITAL_FRAGMENT_SHADER,
            None).unwrap();
        Self {
            atom_program,
            orbital_program,
            sphere_vertices,
            sphere_indices,
        }
    }

    pub fn draw_molecule(
        &self,
        display: &glium::Display<glium::glutin::surface::WindowSurface>,
        frame: &mut impl glium::Surface,
        molecule: &Molecule,
        current_frame: usize,
        atoms_scale: f32,
        viewport: glium::Rect,
        camera: &Camera,
    ){
        let Some(positions) = molecule.positions.get(current_frame) else { return ;};
        let center = positions.iter()
            .copied()
            .sum::<glam::Vec3>()
            / positions.len() as f32;

        let instances: Vec<AtomInstance> = positions
            .iter()
            .zip(molecule.elements.iter())
            .map(|(pos, element)| {
                let (radius, color) = atom_style(element);
                AtomInstance {
                    offset: [
                        pos.x - center.x,
                        pos.y - center.y,
                        pos.z - center.z,
                    ],
                    radius: radius * atoms_scale,
                    color,
                }
            })
            .collect();
        let instance_buffer = glium::VertexBuffer::new(display, &instances).unwrap();
        let model = glam::Mat4::IDENTITY;
        let view = camera.view_matrix();
        let aspect = viewport.width as f32 / viewport.height as f32;

        let projection = glam::camera::rh::proj::opengl::perspective(
            45.0_f32.to_radians(),
            aspect,
            0.1,
            100.0
        );

    let uniforms = glium::uniform! {
        model: model.to_cols_array_2d(),
        view: view.to_cols_array_2d(),
        projection: projection.to_cols_array_2d(),
    };

    
    let params = glium::DrawParameters {
        viewport: Some(viewport),
        scissor: Some(viewport),
        depth: glium::Depth {
            test: glium::DepthTest::IfLess,
            write: true,
            ..Default::default()
        },
        backface_culling:
            glium::BackfaceCullingMode::CullCounterClockwise,
        ..Default::default()
    };

    frame.draw(
        (
            &self.sphere_vertices,
            instance_buffer.per_instance().unwrap(),
        ),
        &self.sphere_indices,
        &self.atom_program,
        &uniforms,
        &params,
    ).unwrap();
    }
    pub fn draw_orbital_mesh(
        &self,
        display: &glium::Display<glium::glutin::surface::WindowSurface>,
        frame: &mut impl glium::Surface,
        mesh: &marching_cubes::Mesh,
        camera: &Camera,
        viewport: glium::Rect,
        color: [f32; 3],
        molecular_center: glam::Vec3,
    ){
        let (vertices, indices) = mesh_to_glium(mesh);

        if vertices.is_empty(){
            return;
        }

        let vertex_buffer = glium::VertexBuffer::new(display, &vertices).unwrap();

        let index_buffer = glium::IndexBuffer::new(
            display,
            glium::index::PrimitiveType::TrianglesList,
            &indices,
        ).unwrap();

        //let model = glam::Mat4::IDENTITY;
        let model = glam::Mat4::from_translation(-molecular_center);
        let view = camera.view_matrix();

        let aspect = viewport.width as f32 / viewport.height as f32;

        let projection = glam::camera::rh::proj::opengl::perspective(
            45.0_f32.to_radians(),
            aspect,
            0.1,
            100.0
        );
        
        let uniforms = glium::uniform! {
            model: model.to_cols_array_2d(),
            view: view.to_cols_array_2d(),
            projection: projection.to_cols_array_2d(),
            surface_color: color,
        };
        
        let params = glium::DrawParameters {
            viewport: Some(viewport),
            scissor: Some(viewport),

            depth: glium::Depth{
                test: glium::DepthTest::IfLess,
                write: true,
                ..Default::default()
            },
//            backface_culling: glium::BackfaceCullingMode::CullCounterClockwise,
            backface_culling: glium::BackfaceCullingMode::CullingDisabled,
            ..Default::default()
        };

        frame.draw(
            &vertex_buffer,
            &index_buffer,
            &self.orbital_program,
            &uniforms,
            &params,
        ).unwrap();


    }

    pub fn draw_orientation_gizmo(
        &self,
        ctx: &egui::Context,
        viewport: egui::Rect,
        camera: &Camera,
    ){
        if viewport.width() < 128. || viewport.height() < 128.{
            return;
        }

        let origin = viewport.left_bottom() + egui::vec2(64., -64.);
        let length = 40.;

        let painter = ctx
            .layer_painter(
                egui::LayerId::new(
                    egui::Order::Background,
                    egui::Id::new("orientation_gizmo"),
                )
            )
            .with_clip_rect(viewport);
        let view = camera.view_matrix();

        let mut axes = [
            ("X", glam::Vec3::X, egui::Color32::from_rgb(240, 80, 80)),
            ("Y", glam::Vec3::Y, egui::Color32::from_rgb(90, 210, 110)),
            ("Z", glam::Vec3::Z, egui::Color32::from_rgb(90, 150, 250)),
        ]
            .map(
                |(label, direction, color)| {
                    let direction = view.transform_vector3(direction);

                    let endpoint = origin + egui::vec2(direction.x, -direction.y) * length;

                    (label, endpoint, direction.z, color)
        }
            );

        axes.sort_by(|a, b| a.2.total_cmp(&b.2));

        painter.circle_filled(origin, 56., egui::Color32::from_black_alpha(70));

        for &(_, endpoint, _, color) in &axes{
            painter.line_segment([origin, endpoint], egui::Stroke::new(2.5, color));
        }

        for &(label, endpoint, _, color) in &axes{
            painter.circle_filled(endpoint, 10., color);
            painter.text(
                endpoint,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(13.0),
                egui::Color32::BLACK,
            );
        }
    }

    /// Renders a scene into an off-screen texture and returns top-to-bottom RGBA pixels.
    pub fn render_gif_frame(
        &self,
        display: &glium::Display<glium::glutin::surface::WindowSurface>,
        molecule: &Molecule,
        current_frame: usize,
        atom_scale: f32,
        show_atoms: bool,
        surface: &OrbitalSurface,
        camera: &Camera,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let color = glium::texture::Texture2d::empty(display, width, height)
            .map_err(|err| err.to_string())?;
        let depth = glium::framebuffer::DepthRenderBuffer::new(
            display,
            glium::texture::DepthFormat::I24,
            width,
            height,
        )
        .map_err(|err| err.to_string())?;
        let mut target = glium::framebuffer::SimpleFrameBuffer::with_depth_buffer(
            display,
            &color,
            &depth,
        )
        .map_err(|err| err.to_string())?;
        target.clear_color_and_depth((0.2, 0.2, 0.3, 1.0), 1.0);

        let viewport = glium::Rect {
            left: 0,
            bottom: 0,
            width,
            height,
        };
        if show_atoms {
            self.draw_molecule(
                display,
                &mut target,
                molecule,
                current_frame,
                atom_scale,
                viewport,
                camera,
            );
        }

        let positions = molecule
            .positions
            .get(current_frame)
            .ok_or("No coordinates for GIF frame")?;
        if positions.is_empty() {
            return Err("GIF frame has no atoms".into());
        }
        let center = positions.iter().copied().sum::<glam::Vec3>() / positions.len() as f32;
        self.draw_orbital_mesh(
            display,
            &mut target,
            &surface.positive,
            camera,
            viewport,
            [0.2, 0.4, 1.0],
            center,
        );
        self.draw_orbital_mesh(
            display,
            &mut target,
            &surface.negative,
            camera,
            viewport,
            [1.0, 0.2, 0.2],
            center,
        );

        let pixels: Vec<Vec<(u8, u8, u8, u8)>> = color.read();
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in pixels.iter().rev() {
            for &(r, g, b, a) in row {
                rgba.extend_from_slice(&[r, g, b, a]);
            }
        }
        Ok(rgba)
    }
}


fn mesh_to_glium(
    mesh: &marching_cubes::Mesh,
) -> (Vec<OrbitalVertex>, Vec<u32>) {
    use std::collections::HashMap;

    let positions: Vec<glam::Vec3> = mesh.vertices
        .iter()
        .map(|p| glam::Vec3::new(p.x as f32, p.y as f32, p.z as f32))
        .collect();

    // Marching cubes duplicates vertices between triangles.
    // Group positions within a small tolerance for normal averaging.
    let key = |p: glam::Vec3| -> [i64; 3] {
        [
            (p.x as f64 * 100_000.0).round() as i64,
            (p.y as f64 * 100_000.0).round() as i64,
            (p.z as f64 * 100_000.0).round() as i64,
        ]
    };

    let mut normals = HashMap::<[i64; 3], glam::Vec3>::new();

    for tri in &mesh.tris {
        let a = positions[tri[0]];
        let b = positions[tri[1]];
        let c = positions[tri[2]];

        // Unnormalized cross product weights the contribution by area.
        let normal = (b - a).cross(c - a);

        for &index in tri {
            *normals.entry(key(positions[index])).or_default() += normal;
        }
    }

    let vertices = positions
        .iter()
        .map(|&position| {
            let normal = normals
                .get(&key(position))
                .copied()
                .unwrap_or(glam::Vec3::ZERO)
                .normalize_or_zero();

            OrbitalVertex {
                position: position.to_array(),
                normal: normal.to_array(),
            }
        })
        .collect();

    let indices = mesh.tris
        .iter()
        .flat_map(|tri| tri.iter().map(|&i| i as u32))
        .collect();

    (vertices, indices)
}


#[derive(Copy, Clone)]
pub struct Axis {
    origin: [f32; 3],
    direction: [f32; 3],
    length: f32,
    radius: f32,
    color: [f32; 3],
}

glium::implement_vertex!(
    Axis,
    origin,
    direction,
    length,
    radius,
    color
);


fn atom_style(element: &str) -> (f32, [f32; 3]) {
    match element {
        // Period 1
        "H"  => (0.31, [1.00, 1.00, 1.00]),
        "He" => (0.28, [0.85, 1.00, 1.00]),

        // Period 2
        "Li" => (1.28, [0.80, 0.50, 1.00]),
        "Be" => (0.96, [0.76, 1.00, 0.00]),
        "B"  => (0.84, [1.00, 0.71, 0.71]),
        "C"  => (0.76, [0.56, 0.56, 0.56]),
        "N"  => (0.71, [0.19, 0.31, 0.97]),
        "O"  => (0.66, [1.00, 0.05, 0.05]),
        "F"  => (0.57, [0.56, 0.88, 0.31]),
        "Ne" => (0.58, [0.70, 0.89, 0.96]),

        // Period 3
        "Na" => (1.66, [0.67, 0.36, 0.95]),
        "Mg" => (1.41, [0.54, 1.00, 0.00]),
        "Al" => (1.21, [0.75, 0.65, 0.65]),
        "Si" => (1.11, [0.94, 0.78, 0.63]),
        "P"  => (1.07, [1.00, 0.50, 0.00]),
        "S"  => (1.05, [1.00, 1.00, 0.19]),
        "Cl" => (1.02, [0.12, 0.94, 0.12]),
        "Ar" => (1.06, [0.50, 0.82, 0.89]),

        // Period 4
        "K"  => (2.03, [0.56, 0.25, 0.83]),
        "Ca" => (1.76, [0.24, 1.00, 0.00]),
        "Sc" => (1.70, [0.90, 0.90, 0.90]),
        "Ti" => (1.60, [0.75, 0.76, 0.78]),
        "V"  => (1.53, [0.65, 0.65, 0.67]),
        "Cr" => (1.39, [0.54, 0.60, 0.78]),
        "Mn" => (1.39, [0.61, 0.48, 0.78]),
        "Fe" => (1.32, [0.88, 0.40, 0.20]),
        "Co" => (1.26, [0.94, 0.56, 0.63]),
        "Ni" => (1.24, [0.31, 0.82, 0.31]),
        "Cu" => (1.32, [0.78, 0.50, 0.20]),
        "Zn" => (1.22, [0.49, 0.50, 0.69]),
        "Ga" => (1.22, [0.76, 0.56, 0.56]),
        "Ge" => (1.20, [0.40, 0.56, 0.56]),
        "As" => (1.19, [0.74, 0.50, 0.89]),
        "Se" => (1.20, [1.00, 0.63, 0.00]),
        "Br" => (1.20, [0.65, 0.16, 0.16]),
        "Kr" => (1.16, [0.36, 0.72, 0.82]),

        // Period 5
        "Rb" => (2.20, [0.44, 0.18, 0.69]),
        "Sr" => (1.95, [0.00, 1.00, 0.00]),
        "Y"  => (1.90, [0.58, 1.00, 1.00]),
        "Zr" => (1.75, [0.58, 0.88, 0.88]),
        "Nb" => (1.64, [0.45, 0.76, 0.79]),
        "Mo" => (1.54, [0.33, 0.71, 0.71]),
        "Tc" => (1.47, [0.23, 0.62, 0.62]),
        "Ru" => (1.46, [0.14, 0.56, 0.56]),
        "Rh" => (1.42, [0.04, 0.49, 0.55]),
        "Pd" => (1.39, [0.00, 0.41, 0.52]),
        "Ag" => (1.45, [0.75, 0.75, 0.75]),
        "Cd" => (1.44, [1.00, 0.85, 0.56]),
        "In" => (1.42, [0.65, 0.46, 0.45]),
        "Sn" => (1.39, [0.40, 0.50, 0.50]),
        "Sb" => (1.39, [0.62, 0.39, 0.71]),
        "Te" => (1.38, [0.83, 0.48, 0.00]),
        "I"  => (1.39, [0.58, 0.00, 0.58]),
        "Xe" => (1.40, [0.26, 0.62, 0.69]),

        // Period 6
        "Cs" => (2.44, [0.34, 0.09, 0.56]),
        "Ba" => (2.15, [0.00, 0.79, 0.00]),

        // Lanthanides
        "La" => (2.07, [0.44, 0.83, 1.00]),
        "Ce" => (2.04, [1.00, 1.00, 0.78]),
        "Pr" => (2.03, [0.85, 1.00, 0.78]),
        "Nd" => (2.01, [0.78, 1.00, 0.78]),
        "Pm" => (1.99, [0.64, 1.00, 0.78]),
        "Sm" => (1.98, [0.56, 1.00, 0.78]),
        "Eu" => (1.98, [0.38, 1.00, 0.78]),
        "Gd" => (1.96, [0.27, 1.00, 0.78]),
        "Tb" => (1.94, [0.19, 1.00, 0.78]),
        "Dy" => (1.92, [0.12, 1.00, 0.78]),
        "Ho" => (1.92, [0.00, 1.00, 0.61]),
        "Er" => (1.89, [0.00, 0.90, 0.46]),
        "Tm" => (1.90, [0.00, 0.83, 0.32]),
        "Yb" => (1.87, [0.00, 0.75, 0.22]),
        "Lu" => (1.87, [0.00, 0.67, 0.14]),

        // Period 6 continued
        "Hf" => (1.75, [0.30, 0.76, 1.00]),
        "Ta" => (1.70, [0.30, 0.65, 1.00]),
        "W"  => (1.62, [0.13, 0.58, 0.84]),
        "Re" => (1.51, [0.15, 0.49, 0.67]),
        "Os" => (1.44, [0.15, 0.40, 0.59]),
        "Ir" => (1.41, [0.09, 0.33, 0.53]),
        "Pt" => (1.36, [0.82, 0.82, 0.88]),
        "Au" => (1.36, [1.00, 0.82, 0.14]),
        "Hg" => (1.32, [0.72, 0.72, 0.82]),
        "Tl" => (1.45, [0.65, 0.33, 0.30]),
        "Pb" => (1.46, [0.34, 0.35, 0.38]),
        "Bi" => (1.48, [0.62, 0.31, 0.71]),
        "Po" => (1.40, [0.67, 0.36, 0.00]),
        "At" => (1.50, [0.46, 0.31, 0.27]),
        "Rn" => (1.50, [0.26, 0.51, 0.59]),

        // Period 7
        "Fr" => (2.60, [0.26, 0.00, 0.40]),
        "Ra" => (2.21, [0.00, 0.49, 0.00]),

        // Actinides
        "Ac" => (2.15, [0.44, 0.67, 0.98]),
        "Th" => (2.06, [0.00, 0.73, 1.00]),
        "Pa" => (2.00, [0.00, 0.63, 1.00]),
        "U"  => (1.96, [0.00, 0.56, 1.00]),
        "Np" => (1.90, [0.00, 0.50, 1.00]),
        "Pu" => (1.87, [0.00, 0.42, 1.00]),
        "Am" => (1.80, [0.33, 0.36, 0.95]),
        "Cm" => (1.69, [0.47, 0.36, 0.89]),
        "Bk" => (1.68, [0.54, 0.31, 0.89]),
        "Cf" => (1.68, [0.63, 0.21, 0.83]),
        "Es" => (1.65, [0.70, 0.12, 0.83]),
        "Fm" => (1.67, [0.70, 0.12, 0.73]),
        "Md" => (1.73, [0.70, 0.05, 0.65]),
        "No" => (1.76, [0.74, 0.05, 0.53]),
        "Lr" => (1.61, [0.78, 0.00, 0.40]),

        // Superheavy elements
        "Rf" => (1.57, [0.80, 0.00, 0.35]),
        "Db" => (1.49, [0.82, 0.00, 0.31]),
        "Sg" => (1.43, [0.85, 0.00, 0.27]),
        "Bh" => (1.41, [0.88, 0.00, 0.22]),
        "Hs" => (1.34, [0.90, 0.00, 0.18]),
        "Mt" => (1.29, [0.92, 0.00, 0.15]),
        "Ds" => (1.28, [0.94, 0.00, 0.12]),
        "Rg" => (1.21, [0.96, 0.00, 0.09]),
        "Cn" => (1.22, [0.98, 0.00, 0.06]),
        "Nh" => (1.36, [0.65, 0.33, 0.40]),
        "Fl" => (1.43, [0.45, 0.45, 0.55]),
        "Mc" => (1.62, [0.65, 0.31, 0.75]),
        "Lv" => (1.75, [0.75, 0.40, 0.00]),
        "Ts" => (1.65, [0.50, 0.20, 0.30]),
        "Og" => (1.57, [0.30, 0.60, 0.65]),

        // Unknown element
        _    => (1.35, [0.70, 0.70, 0.70]),
    }
}
