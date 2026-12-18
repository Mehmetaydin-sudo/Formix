use egui::{Color32, RichText, ScrollArea, Ui};
use ide_core::{ProfileRegistry, ThemePalette};
use ide_editor::EditorTab;

pub fn render_inspector_panel(
    ui: &mut Ui,
    active_tab: Option<&EditorTab>,
    profiles: &ProfileRegistry,
    palette: &ThemePalette,
) {
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);

    ui.label(RichText::new("Properties Inspector").strong());
    ui.separator();

    ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(tab) = active_tab {
                ui.label(RichText::new("Active Document").strong().small());
                ui.add_space(4.0);

                egui::Grid::new("doc_properties_grid")
                    .num_columns(2)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Title").small().color(muted));
                        ui.label(RichText::new(&tab.title).small());
                        ui.end_row();

                        ui.label(RichText::new("Lines").small().color(muted));
                        ui.label(RichText::new(tab.line_count().to_string()).small());
                        ui.end_row();

                        ui.label(RichText::new("Chars").small().color(muted));
                        ui.label(RichText::new(tab.buffer.len_chars().to_string()).small());
                        ui.end_row();

                        ui.label(RichText::new("Modified").small().color(muted));
                        ui.label(
                            RichText::new(if tab.is_dirty() { "Yes" } else { "No" }).small(),
                        );
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Matched Language Profile").strong().small());
                ui.add_space(4.0);

                if let Some(profile) = tab
                    .path
                    .as_deref()
                    .and_then(|p| profiles.find_for_path(p))
                {
                    egui::Grid::new("profile_properties_grid")
                        .num_columns(2)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Language").small().color(muted));
                            ui.label(RichText::new(&profile.name).small().color(accent));
                            ui.end_row();

                            ui.label(RichText::new("Extensions").small().color(muted));
                            ui.label(RichText::new(profile.extensions.join(", ")).small());
                            ui.end_row();

                            ui.label(RichText::new("LSP").small().color(muted));
                            ui.label(RichText::new(&profile.lsp_command).small());
                            ui.end_row();

                            ui.label(RichText::new("Build").small().color(muted));
                            ui.label(
                                RichText::new(profile.build_command.as_display_string()).small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Run").small().color(muted));
                            ui.label(
                                RichText::new(profile.run_command.as_display_string()).small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Designer").small().color(muted));
                            ui.label(
                                RichText::new(if profile.supports_designer {
                                    "Supported"
                                } else {
                                    "Disabled"
                                })
                                .small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Codegen").small().color(muted));
                            ui.label(RichText::new(&profile.codegen_target).small());
                            ui.end_row();
                        });
                } else {
                    ui.label(
                        RichText::new("No TOML language profile matched this file extension.")
                            .small()
                            .italics()
                            .color(muted),
                    );
                }
            } else {
                ui.label(
                    RichText::new("Select a file or form widget to inspect its properties.")
                        .small()
                        .italics()
                        .color(muted),
                );
            }

            ui.add_space(12.0);
            ui.separator();
            ui.label(RichText::new("Loaded Profiles").strong().small());
            ui.add_space(4.0);
            if profiles.is_empty() {
                ui.label(
                    RichText::new("No profiles loaded from profiles/*.toml")
                        .small()
                        .color(muted),
                );
            } else {
                for profile in profiles.profiles() {
                    ui.label(
                        RichText::new(format!(
                            "• {} ({})",
                            profile.name,
                            profile.extensions.join(", ")
                        ))
                        .small(),
                    );
                }
            }
        });
}
