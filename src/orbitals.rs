use glam;

fn angular(
    xyz: glam::Vec3,
    l: i32,
    m: i32,
    cart: Option<bool>,
) -> f32 {
    if cart.unwrap_or(false) {
        let value = 8 + (m + l) + 1;

        let mut ly =
            (((value as f32).sqrt() - 1.0) / 2.0).floor() as i32;

        let lz = m + l - ly * (ly + 1) / 2;
        let lx = l - ly;

        ly -= lz;

        assert!(lx >= 0);
        assert!(ly >= 0);
        assert!(lz >= 0);

        let base = 2.0_f32.powi(l).sqrt();

        base
            * xyz.x.powi(lx)
            * xyz.y.powi(ly)
            * xyz.z.powi(lz)
    } else {
        0.0
    }
}

pub fn evaluate_aos(){
    return;
}

pub fn evalute_mos(){
    return;
}


