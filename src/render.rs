#[derive(Copy, Clone)]

struct AtomVertex {
    positions: [f32; 3],
}

glium::implement_vertex!(AtomVertex, positions);


