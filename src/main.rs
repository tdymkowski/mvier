//#![allow(deprecated)]
mod app;
mod ui;
mod io;
mod render;

use glium::{Surface, winit};

use crate::app::AppState;
use crate::render::Renderer;


fn main() {
    let event_loop = winit::event_loop::EventLoop::builder()
        .build()
        .expect("event loop building");

    let (window, display) =
        glium::backend::glutin::SimpleWindowBuilder::new()
            .with_title("mvier")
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
    // main loop
    let _ = event_loop.run(move |event, window_target| {
        match event {
            winit::event::Event::WindowEvent { event, window_id } if window_id == window.id() => {
                let response = egui_renderer.on_event(&window, &event);
                if response.repaint {
                    window.request_redraw();
                }
                match event {
                    winit::event::WindowEvent::CloseRequested => {
                        window_target.exit();
                    }
                    winit::event::WindowEvent::RedrawRequested => {

                        // build UI
                        egui_renderer.run(&window, |ctx| {
                            ui::draw(ctx, &mut app_state);
                        });
                        if let Some(molecule) = &app_state.molecule {
                            for position in &molecule.positions{
                                println!("{:?}", position);
                            }
                        }

                        let mut frame = display.draw();

                        frame.clear_color_and_depth(
                            (0.2, 0.2, 0.3, 1.0),
                            1.0,
                            );
                        if let Some(molecule) = &app_state.molecule {
                            if app_state.show_atoms {
                                renderer.draw_molecule(
                                    &display,
                                    &mut frame,
                                    molecule,
                                    app_state.current_frame,
                                    app_state.atom_scale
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
