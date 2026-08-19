//#![allow(deprecated)]
mod app;
mod ui;
mod io;
mod render;
mod orbitals;

use glium::{Surface, framebuffer, winit};

use crate::app::{AppState, Camera, CameraController};
use crate::render::Renderer;
use crate::orbitals::evaluate_mo;


fn main() {
    let event_loop = winit::event_loop::EventLoop::builder()
        .build()
        .expect("event loop building");

    let (window, display) =
        glium::backend::glutin::SimpleWindowBuilder::new()
            .with_title("mvieR")
            .with_inner_size(1000, 800)
            .build(&event_loop);
    let mut egui_renderer = egui_glium::EguiGlium::new(
        egui_glium::egui_winit::egui::ViewportId::ROOT,
        &display,
        &window,
        &event_loop,
    );

    let mut app_state = AppState::default();
    
    // create renderer
    let renderer = Renderer::new(&display);
    // create camera
    let mut camera = Camera {
        target: glam::Vec3::ZERO,
        distance: 15.,
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut camera_controller = CameraController{
        rotating: false,
        last_cursor: None,
        cursor: None,
    };
    // main loop
    let mut render_rect = egui::Rect::NOTHING;
    let _ = event_loop.run(move |event, window_target| {
        match event {
            winit::event::Event::WindowEvent { event, window_id } if window_id == window.id() => {
                let response = egui_renderer.on_event(&window, &event);
                if response.repaint {
                    window.request_redraw();
                }
                match event {
                    winit::event::WindowEvent::Resized(size) => {
                        if size.width > 0 && size.height > 0 {
                            display.resize((size.width, size.height));
                        }
                        window.request_redraw();
                    }
                    winit::event::WindowEvent::MouseInput {
                        state,
                        button: winit::event::MouseButton::Left,
                        ..
                    } => {
                        if let Some((x, y)) = camera_controller.cursor {
                            let scale = window.scale_factor();

                            let x = x / scale;
                            let y = y / scale;

                            let inside = 
                                x >= render_rect.left() as f64 &&
                                x <= render_rect.right() as f64 &&
                                y >= render_rect.top() as f64 &&
                                y <= render_rect.bottom() as f64;

                            camera_controller.rotating = inside && state == winit::event::ElementState::Pressed;
                        }
                    }
                    winit::event::WindowEvent::CursorMoved { position, .. } => {
                        camera_controller.cursor = Some((position.x, position.y));
                        if let Some((last_x, last_y)) = camera_controller.last_cursor {
                            if camera_controller.rotating {
                                let dx = position.x - last_x;
                                let dy = position.y - last_y;

                                let sensivity = 0.005;

                                camera.yaw -= dx as f32 * sensivity;
                                camera.pitch -= dy as f32 * sensivity;

                                camera.pitch = camera.pitch.clamp(
                                    -std::f32::consts::FRAC_PI_2 + 0.01,
                                    std::f32::consts::FRAC_PI_2 - 0.01,
                                );
                                window.request_redraw();
                            }
                        }
                        camera_controller.last_cursor = Some((position.x, position.y));
                    }
                    winit::event::WindowEvent::MouseWheel { delta, ..} => {
                        let scroll = match delta {
                            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                            winit::event::MouseScrollDelta::PixelDelta(pos) => {
                                pos.y as f32 * 0.01
                            }
                        };
                        camera.distance -= scroll;
                        camera.distance = camera.distance.clamp(1., 100.);
                        window.request_redraw();
                    }

                    winit::event::WindowEvent::CloseRequested => {
                        window_target.exit();
                    }
                    winit::event::WindowEvent::RedrawRequested => {

                        // build UI
                        egui_renderer.run(&window, |ctx| {
                            render_rect = ui::draw(ctx, &mut app_state);
                        });
 //                       if let Some(molecule) = &app_state.molecule {
 //                           for frame in &molecule.positions{
 //                               for p in &frame.iter() {
 //                                   println!("{} {} {}", p[0], p[1], p[2]);
 //                               }
 //                           }
 //                       }
                        let scale_factor = window.scale_factor() as f32;
                        let left = (render_rect.left() * scale_factor) as u32;
                        let top = (render_rect.top() * scale_factor) as u32;
                        let width = (render_rect.width() * scale_factor) as u32;
                        let height = (render_rect.height() * scale_factor) as u32;
                        
                        let framebuffer_size = display.get_framebuffer_dimensions();
                        let bottom = framebuffer_size.1.saturating_sub(top).saturating_sub(height);

                        let viewport = glium::Rect {
                            left,
                            bottom,
                            width,
                            height,
                        };

                        let mut frame = display.draw();

                        frame.clear_color_and_depth(
                            (0.2, 0.2, 0.3, 1.0),
                            1.0,
                            );
                        if let Some(molecule) = &app_state.molecule {
                            if let (Some(basis), Some(orbitals)) = 
                                (&molecule.basis, &molecule.orbitals) {
                                    let frame = app_state.current_frame;
                                    let orbital_idx = 30;
                                    let point = glam::DVec3::new(1., 0., 0.);
                                    match orbitals::build_orbital_grid(
                                        molecule,
                                        0,
                                        30,
                                        50,
                                        50,
                                        50,
                                        3.0,
                                    ) {
                                        Ok(field) => {
                                            println!("origin = {:?}", field.origin);
                                            println!("step = {:?}", field.step);
                                            println!("n= {}, {}, {}", field.nx, field.ny, field.nz);
        
                                            let min = field.values.iter().cloned().fold(f64::INFINITY, f64::min);
                                            let max = field.values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                                            
                                            println!("orbital min = {min}");
                                            println!("orbital max = {max}");
                                            let positive = field.values.iter().filter(|&&v| v > 0.005).count();
                                            let negative = field.values.iter().filter(|&&v| v < -0.005).count();
                                            
                                            println!("positive voxels: {positive}");
                                            println!("negative voxels: {negative}");
                                        }
                                        Err(err) => {
                                            eprintln!("Could not calc orb: {err}");
                                        }
                                }
                            }
                            if app_state.show_atoms {
                                renderer.draw_molecule(
                                    &display,
                                    &mut frame,
                                    molecule,
                                    app_state.current_frame,
                                    app_state.atom_scale,
                                    viewport,
                                    &camera,
                                );
                            }
                        }

                        egui_renderer.paint(&display, &mut frame);
                        frame.finish().unwrap();
                    }

                    _ => (),
                }
            }

            winit::event::Event::AboutToWait => {
                window.request_redraw();
            }

            _ => (),
        }
    });
}
