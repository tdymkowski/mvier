use crate::app::AppState;
use crate::io

pub fn draw(ctx: &egui::Context, state: &mut AppState){
    menu_bar(ctx, state);
    side_panel(ctx, state);
    status_bar(ctx, state);
}


pub fn menu_bar(ctx: &egui::Context, state: &mut AppState){
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui|{
        egui::MenuBar::new().ui(ui, |ui|{
            ui.menu_button("File", |ui| {
                if ui.button("Open").clicked(){
                    println!("Open file");
                    ui.close();
                }
                if ui.button("Save").clicked(){
                    println!("Save file");
                    ui.close();
                }

                ui.menu_button("View", |ui|{
                    ui.checkbox(&mut state.show_atoms, "Atoms");
                    ui.checkbox(&mut state.show_bonds, "Bonds");
                });

                ui.menu_button("Render", |ui|{
                    if ui.button("Reset camera").clicked(){
                        println!("Reset camera");
                        ui.close();
                    }
                });
                ui.menu_button("Help", |ui|{
                    ui.label("God help up");
                });
            });
        });
    });
}


pub fn side_panel(ctx: &egui::Context, state: &mut AppState){
    egui::SidePanel::left("side_panel")
        .resizable(true)
        .default_width(220.)
        .show(ctx, |ui|{
            ui.heading("Molecule");

            ui.separator();

            ui.checkbox(&mut state.show_atoms, "Atoms");
            ui.checkbox(&mut state.show_bonds, "Bonds");

            ui.separator();
            
            ui.label("Atom size");
            ui.add(
                egui::Slider::new(
                    &mut state.atom_scale,
                    0.1..=3.0,
                ).show_value(true)
            );

            ui.label("Bond thickness");
            ui.add(
                egui::Slider::new(
                    &mut state.bond_scale,
                    0.1..=3.0,
                ).show_value(true)
            );

            ui.separator();

            ui.heading("Trajectory");

            if state.n_frames > 1 {
                ui.add(
                    egui::Slider::new(
                        &mut state.current_frame,
                        0..=state.n_frames - 1,
                    ).text("Frame")
                );
            } else if state.n_frames == 0 {
                ui.label("Single structure");
            } else {
                ui.label("No structure");
            }
        });
}


pub fn status_bar(ctx: &egui::Context, state: &mut AppState){
    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                    "Frame {} / {}", state.current_frame + 1,
                    state.n_frames
            ));
        });
        ui.separator();
        ui.horizontal( |ui| {
            ui.label(format!(
                    "Atoms: {}",
                    if state.show_atoms { "visible" } else { "hidden" }
            ));
            ui.label(format!(
                    "Bonds: {}",
                    if state.show_bonds {"visible"} else { "hidden" }
            ));
        });
    });
}
