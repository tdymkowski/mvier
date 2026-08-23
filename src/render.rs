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
        frame: &mut glium::Frame,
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
        frame: &mut glium::Frame,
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
            backface_culling: glium::BackfaceCullingMode::CullCounterClockwise,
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
}

fn atom_style(element: &str) -> (f32, [f32; 3]){
    match element {
        "H" => (0.2, [0.9, 0.9, 0.9]),
        "C" => (0.3, [0.2, 0.2, 0.2]),
        "O" => (0.3, [0.9, 0.1, 0.1]),
        _ => (0.35, [0.7, 0.7, 0.7]),
    }
}


fn mesh_to_glium(
    mesh: &marching_cubes::Mesh,
) -> (Vec<OrbitalVertex>, Vec<u32>){
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for (tri_idx, tri) in mesh.tris.iter().enumerate(){
        let a = mesh.vertices[tri[0]];
        let b = mesh.vertices[tri[1]];
        let c = mesh.vertices[tri[2]];

        let pa = glam::Vec3::new(
            a.x as f32,
            a.y as f32,
            a.z as f32,
        );
        let pb = glam::Vec3::new(
            b.x as f32,
            b.y as f32,
            b.z as f32,
        );
        let pc = glam::Vec3::new(
            c.x as f32,
            c.y as f32,
            c.z as f32,
        );

        let normal = (pb - pa).cross(pc - pa).normalize_or_zero();
        let base = vertices.len() as u32;

        vertices.push(OrbitalVertex{
            position: pa.to_array(),
            normal: normal.to_array(),
        });
        vertices.push(OrbitalVertex{
            position: pb.to_array(),
            normal: normal.to_array(),
        });
        vertices.push(OrbitalVertex{
            position: pc.to_array(),
            normal: normal.to_array(),
        });
        
        indices.extend_from_slice(&[
            base,
            base + 1,
            base + 2,
        ]);
    }
    (vertices, indices)
}


