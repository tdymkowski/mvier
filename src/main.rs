//#![allow(deprecated)]
mod app;
mod ui;
mod io;
mod render;
mod orbitals;
mod symmetry;

use egui::debug_text::print;
use glium::{Surface, framebuffer, winit};

use crate::app::{AppState, Camera, CameraController};
use crate::render::Renderer;
use crate::orbitals::{calculate_orbital_surface, evaluate_mo};
use std::time::Instant;

use std::sync::Arc;

// TODO: find homo lumo
// better shaders
// show bonds
// background color dependent on RAS space
// symmetry printing
// analyzing symmetries
// manipulating molecule
// camera adjustments
// show axes
// notes
// plotting occupation and total energies as function of chosen coordiante
// merge with spectR for spectra and JC model
// show vibrations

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
        distance: 30.,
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
                    winit::event::WindowEvent::MouseWheel { delta, ..}  => {

                        let over_viewport = camera_controller.cursor.is_some_and(|(x, y)| {
                            let scale = window.scale_factor();

                            render_rect.contains(egui::pos2((x / scale) as f32, (y / scale) as f32))
                        });
                        if over_viewport {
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
                    }

                    winit::event::WindowEvent::CloseRequested => {
                        window_target.exit();
                    }
                    winit::event::WindowEvent::RedrawRequested => {
                        if let Err(err) = app_state.collect_prepared_frames(){
                            app_state.orbital_preparation = None;
                            app_state.stop_orbital_movie();
                            app_state.update_orbitals = false;
                            app_state.orbital_surface = None;
                            app_state.orbital_surface_frame = None;

                            if app_state.gif_export_in_progress(){
                                app_state.fail_gif_export(err);
                            } else {
                                eprintln!("Orbital preparation failes: {err}");
                            }
                        }
                        app_state.update_orbital_movie(Instant::now());
                        app_state.sync_active_gif_orbital();

                        // build UI
                        egui_renderer.run(&window, |ctx| {
                            render_rect = ui::draw(ctx, &mut app_state);

                            renderer.draw_orientation_gizmo(ctx, render_rect, &camera);
                        });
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
                        let mut orbital_error = None;
                        if let Some(molecule) = &app_state.molecule {
                            let positions = &molecule.positions[app_state.current_frame];
                            let mol_center = positions.iter().copied().sum::<glam::Vec3>() / positions.len() as f32;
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
                            if app_state.show_orbitals && app_state.update_orbitals {
                                let key = (
                                    app_state.current_frame,
                                    app_state.orbital_index,
                                    app_state.iso.to_bits(),
                                );

                                if let Some(surface) = app_state.orbital_cache.get(&key) {
                                    app_state.orbital_surface = Some(Arc::clone(surface));
                                    app_state.orbital_surface_frame = Some(app_state.current_frame);
                                    app_state.update_orbitals = false;
                                }


                                let result = if let Some(surface) = app_state.orbital_cache.get(&key){
                                    Ok(Arc::clone(surface))
                                } else {
                                    calculate_orbital_surface(
                                        molecule,
                                        app_state.current_frame,
                                        app_state.orbital_index,
                                        app_state.iso,
                                        )
                                    .map(|surface| {
                                        let surface = Arc::new(surface);
                                        app_state.orbital_cache.insert(key, Arc::clone(&surface));
                                        surface
                                    })
                                };

                                match result {
                                    Ok(surface) => {
                                        app_state.orbital_surface = Some(surface);
                                        app_state.orbital_surface_frame = Some(app_state.current_frame);
                                        app_state.update_orbitals = false;
                                    }
                                    Err(err) => {
                                        eprintln!("failed to calculte orbital {err}");
                                        orbital_error = Some(err);
                                        app_state.orbital_surface = None;
                                        app_state.orbital_surface_frame = None;
                                        app_state.update_orbitals = false;
                                    }
                                }
                                
                            }
                            if app_state.show_orbitals {
                                if let Some(surface) = &app_state.orbital_surface{
                                    renderer.draw_orbital_mesh(
                                        &display,
                                        &mut frame,
                                        &surface.positive,
                                        &camera,
                                        viewport,
                                        [0.2, 0.4, 1.0],
                                        mol_center,
                                    );
                                    renderer.draw_orbital_mesh(
                                        &display,
                                        &mut frame,
                                        &surface.negative,
                                        &camera,
                                        viewport,
                                        [1.0, 0.2, 0.2],
                                        mol_center
                                    );

                                }
                            }
                        }

                        if let Some(err) = orbital_error {
                            if app_state.gif_export_in_progress() {
                                app_state.fail_gif_export(format!(
                                    "orbital calculation failed at frame {}: {err}",
                                    app_state.current_frame
                                ));
                            }
                        }

                        if app_state.gif_export_in_progress()
                            && app_state.orbital_surface_frame == Some(app_state.current_frame)
                            && viewport.width > 0
                            && viewport.height > 0
                        {
                            let capture = match (
                                app_state.molecule.as_ref(),
                                app_state.orbital_surface.as_ref(),
                            ) {
                                (Some(molecule), Some(surface)) => renderer.render_gif_frame(
                                    &display,
                                    molecule,
                                    app_state.current_frame,
                                    app_state.atom_scale,
                                    app_state.show_atoms,
                                    surface,
                                    &camera,
                                    viewport.width,
                                    viewport.height,
                                ),
                                _ => Err("orbital surface is unavailable".into()),
                            };
                            match capture {
                                Ok(rgba) => {
                                    if let Err(err) = app_state.capture_gif_frame(
                                        viewport.width,
                                        viewport.height,
                                        rgba,
                                    ) {
                                        app_state.fail_gif_export(err);
                                    }
                                }
                                Err(err) => {
                                    app_state.fail_gif_export(format!("frame capture failed: {err}"));
                                }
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
