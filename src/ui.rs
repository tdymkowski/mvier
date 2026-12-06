use crate::app::AppState;
use crate::io::{self, DirReader, FileReader};
use std::sync::Arc;


pub fn draw(ctx: &egui::Context, state: &mut AppState) -> egui::Rect{
    menu_bar(ctx, state);
    side_panel(ctx, state);
    status_bar(ctx, state);
    let central = egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
        )
        .show(ctx, |_ui| {});
    central.response.rect
}


pub fn menu_bar(ctx: &egui::Context, state: &mut AppState) {
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {

            // File
            ui.menu_button("File", |ui| {
                if ui.button("Open").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(
                            "Molecule files",
                            &["xyz", "pdb", "molden", "h5"],
                        )
                        .pick_file()
                    {
                        println!("Selected: {:?}", path);

                        match FileReader::read(&path) {
                            Ok(molecule) => {
                                state.molecule = Some(Arc::new(molecule));
                            }

                            Err(err) => {
                                eprintln!(
                                    "Error while loading molecule: {err}"
                                );
                            }
                        }
                    }

                    ui.close();
                }
                if ui.button("Open HDF directory").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .pick_folder() {
                            println!("Selected {:?}", path);
                            match DirReader::read_hdf_directory(&path) {
                                Ok(molecule) => {
                                    state.molecule = Some(Arc::new(molecule));
                                    }
                                Err(err) => {
                                    eprintln!("Error while loading data: {err}");
                                }
                        }
                    }
                }

                if ui.button("Save").clicked() {
                    println!("Save file");
                    ui.close();
                }
            });

            // View
            ui.menu_button("View", |ui| {
                ui.checkbox(
                    &mut state.show_atoms,
                    "Atoms",
                );

                ui.checkbox(
                    &mut state.show_bonds,
                    "Bonds",
                );
                ui.checkbox(
                    &mut state.show_orbitals,
                    "Orbitals",
                );
            });



            // Render
            ui.menu_button("Render", |ui| {
                if ui.button("Reset camera").clicked() {
                    println!("Reset camera");
                    ui.close();
                }
            });

            // help
            ui.menu_button("Help", |ui| {
                ui.label("God help us");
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
            if let Some(molecule) = state.molecule.as_deref(){
                match crate::symmetry::get_symmetry(molecule, state.current_frame){
                    Ok(rotor) => {
                        ui.label(format!("Rotor: {rotor}"));
                    }
                    Err(error) => {
                        ui.label(format!("Rotor unavailable: {error}"));
                    }
                }
            } else {
                ui.label("Rotor: -");
            }
            ui.separator();

            ui.checkbox(&mut state.show_atoms, "Atoms");
            ui.checkbox(&mut state.show_bonds, "Bonds");
            if ui.checkbox(
                &mut state.show_orbitals, "Orbitals"
            ).changed() {
                if state.show_orbitals {
                    state.update_orbitals = true;
                }
            }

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
            ui.label("Isovalue");
            if ui.add(
                egui::Slider::new(
                    &mut state.iso,
                    0.0001..=0.4,
                ).show_value(true)
            ).changed(){
                state.update_orbitals = true;
            }

            ui.separator();

            ui.heading("Orbitals");
            ui.checkbox(&mut state.sort_orbitals_by_occupation, "Sort by occupation");
            if let Some(orbs) = state.molecule.as_ref().and_then(|molecule| molecule.orbitals.as_ref()){
                let max_orbitlas = orbs[state.current_frame].len().saturating_sub(1);

                if ui.add(
                    egui::Slider::new(
                        &mut state.orbital_index,
                        0..=max_orbitlas,
                    ).text("Orbital")
                ).changed(){
                    state.update_orbitals = true;
                }
            egui::ScrollArea::vertical()
                .max_height(400.0)
                .show(ui, |ui|{
                        let mut displayed: Vec<_> = orbs[state.current_frame]
                            .iter()
                            .enumerate()
                            .collect();

                        if state.sort_orbitals_by_occupation {
                            displayed.sort_by(|(_, a), (_, b)| {
                                b.occupation.total_cmp(&a.occupation)
                            });
                        }
                        for (i, orb) in displayed {
                            if ui.selectable_label(
                                state.orbital_index == i,
                                format!("Orb {i} occ: {:.4} E: {:.6} Ha", orb.occupation, orb.energy),
                            ).clicked(){
                                state.orbital_index = i;
                                state.update_orbitals = true;
                            }
                        }

                    }
                );
            }




            ui.heading("Trajectory");
            let n_frames = state
                .molecule
                .as_ref()
                .map_or(0, |molecule| molecule.nframes);
            if n_frames > 1 {
                if ui.add(
                    egui::Slider::new(
                        &mut state.current_frame,
                        0..=n_frames - 1,
                    ).text("Frame")
                ).changed(){
                    state.stop_orbital_movie();
  //                  state.orbital_cache.clear();
  //                  state.orbital_surface = None;
  //                  state.orbital_surface_frame = None;
  //                  state.current_frame = 0;
  //                  state.orbital_index = 0;
 ////                   state.molecule = Some(molecule);
                    state.update_orbitals = true;
                }

                ui.horizontal(|ui| {
                    let label = if state.orbital_movie_playing { "Stop movie" } else { "Play orbital movie" };
                    if ui.button(label).clicked() {
                        if state.orbital_movie_playing {
                            state.stop_orbital_movie();
                            state.orbital_cache.clear();
                            state.orbital_surface = None;
                            state.orbital_surface_frame = None;
//                            state.current_frame = 0;
 //                           state.orbital_index = 0;
//                            state.molecule = Some(molecule);
                        } else if let Err(err) = state.render_orbital_movie(state.orbital_index) {
                            eprintln!("Unable to render orbital movie: {err}");
                        }
                    }
                    ui.add(
                        egui::DragValue::new(&mut state.orbital_movie_fps)
                            .range(0.1..=60.0)
                            .suffix(" fps"),
                    );
                });
                if ui
                    .button(if state.gif_export_in_progress() {
                        "Queue this orbital as GIF…"
                    } else {
                        "Save movie as GIF…"
                    })
                    .clicked()
                {
                    let export_orbital = if state.gif_export_in_progress() {
                        state.gif_queue_orbital_index
                    } else {
                        state.orbital_index
                    };
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("GIF animation", &["gif"])
                        .set_file_name(format!("orbital-{export_orbital}.gif"))
                        .save_file()
                    {
                        if let Err(err) = state.schedule_orbital_gif(export_orbital, path) {
                            state.gif_export_status = Some(format!("GIF export failed: {err}"));
                        }
                    }
                }
                if state.gif_export_in_progress() {
                    let max_orbital = state
                        .molecule
                        .as_ref()
                        .and_then(|molecule| molecule.orbitals.as_ref())
                        .and_then(|orbitals| orbitals.first())
                        .map_or(0, |orbitals| orbitals.len().saturating_sub(1));
                    ui.add(
                        egui::Slider::new(
                            &mut state.gif_queue_orbital_index,
                            0..=max_orbital,
                        )
                        .text("Next orbital"),
                    );
                }
                if let Some(status) = &state.gif_export_status {
                    ui.small(status);
                }
                if state.queued_gif_count() > 0 {
                    ui.small(format!("{} GIF export(s) queued", state.queued_gif_count()));
                }
            } else if n_frames == 1 {
                ui.label("Single structure");
            } else {
                ui.label("No structure");
            }
        });
}


pub fn status_bar(ctx: &egui::Context, state: &mut AppState){
    let n_frames = state
        .molecule
        .as_ref()
        .map_or(0, |molecule| molecule.nframes);

    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                    "Frame {} / {}", state.current_frame,
                    n_frames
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
