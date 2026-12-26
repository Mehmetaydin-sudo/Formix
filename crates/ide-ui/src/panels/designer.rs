mod canvas;
mod paint;

use canvas::render_interactive_canvas;
use paint::color32;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use ide_core::{ProfileRegistry, ThemeMode, ThemePalette, UiLanguage};
use ide_designer::{
    compute_layout_rects, resolve_grid_tracks, AlignOp, CanvasRect, ComponentLibrary,
    DesignerDocument, FormTemplateKind, Orientation, ResizeHandle, SnapGuide, WidgetKind,
    WidgetNode,
};
use std::collections::HashMap;
use std::path::PathBuf;

const TITLE_BAR_HEIGHT: f32 = 28.0;
const CANVAS_PADDING: f32 = 36.0;
const HANDLE_SIZE: f32 = 8.0;

#[derive(Debug, Default)]
pub enum DesignerDragMode {
    #[default]
    None,
    Moving {
        start_positions: Vec<(String, f32, f32)>,
        drag_origin_canvas: Pos2,
    },
    Resizing {
        id: String,
        handle: ResizeHandle,
        start_local_rect: CanvasRect,
        drag_origin_canvas: Pos2,
    },
    Marquee {
        start_canvas: Pos2,
        current_canvas: Pos2,
    },
}

#[derive(Debug)]
pub struct DesignerCanvasState {
    pub drag_mode: DesignerDragMode,
    pub active_guides: Vec<SnapGuide>,
    pub drop_target_container: Option<(String, CanvasRect)>,
    pub dragging_toolbox_kind: Option<WidgetKind>,
    pub show_json_preview: bool,
    pub show_tab_order: bool,
    pub show_rulers: bool,
    pub selected_codegen_target: String,
    pub auto_generate_on_save: bool,
    pub preview_theme_override: Option<ThemeMode>,
}

impl Default for DesignerCanvasState {
    fn default() -> Self {
        Self {
            drag_mode: DesignerDragMode::None,
            active_guides: Vec::new(),
            drop_target_container: None,
            dragging_toolbox_kind: None,
            show_json_preview: false,
            show_tab_order: false,
            show_rulers: true,
            selected_codegen_target: "csharp_avalonia".to_string(),
            auto_generate_on_save: true,
            preview_theme_override: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct DesignerAction {
    pub switch_to_code: bool,
    pub save_design: bool,
    pub new_form: bool,
    pub apply_template: Option<FormTemplateKind>,
    pub open_form_path: Option<PathBuf>,
    pub open_ai_prompt: bool,
    pub open_html_import: bool,
    pub open_live_preview: bool,
    pub insert_component_idx: Option<usize>,
    pub save_selected_as_component: bool,
    pub export_svg: bool,
    pub export_markdown: bool,
    pub open_flow_graph: bool,
    pub generate_code: bool,
    pub generate_and_open_stub: bool,
    pub notification_error: Option<String>,
}

/// Renders a clean placeholder when Designer mode is selected with no open `.uidesign.json` form.
pub fn render_empty_designer_panel(
    ui: &mut Ui,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> DesignerAction {
    let mut action = DesignerAction::default();
    let muted = color32(palette.text_muted);
    let accent = color32(palette.accent);

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(lang.t("Visual Form Designer", "Görsel Form Tasarımcısı"))
                .strong()
                .color(muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut is_designer = true;
            ui.selectable_value(&mut is_designer, true, lang.t("Designer", "Tasarımcı"));
            if ui.selectable_label(false, lang.t("Code", "Kod")).clicked() {
                action.switch_to_code = true;
            }
        });
    });
    ui.separator();

    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.25).max(24.0));
            ui.label(
                RichText::new(lang.t("No form file is open", "Açık bir form dosyası yok"))
                    .size(18.0)
                    .strong()
                    .color(accent),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(lang.t(
                    "Open a .uidesign.json file from Explorer or create a new form to start designing.",
                    "Tasarlamaya başlamak için Gezgin'den bir .uidesign.json dosyası açın veya yeni bir form oluşturun.",
                ))
                .color(muted),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui
                    .button(lang.t("+ New Form (.uidesign.json)", "+ Yeni Form (.uidesign.json)"))
                    .clicked()
                {
                    action.new_form = true;
                }
                if ui
                    .button(lang.t("✨ AI Form Generator", "✨ AI Form Oluşturucu"))
                    .clicked()
                {
                    action.open_ai_prompt = true;
                }
                ui.menu_button(lang.t("Templates ▾", "Şablonlar ▾"), |ui| {
                    for tpl in FormTemplateKind::ALL {
                        if ui.button(tpl.display_name()).clicked() {
                            action.apply_template = Some(tpl);
                            ui.close_menu();
                        }
                    }
                });
                if ui
                    .button(lang.t("Back to Code", "Koda Dön"))
                    .clicked()
                {
                    action.switch_to_code = true;
                }
            });
        });
    });

    action
}

#[allow(clippy::too_many_arguments)]
pub fn render_designer_panel(
    ui: &mut Ui,
    doc: &mut DesignerDocument,
    state: &mut DesignerCanvasState,
    profiles: &ProfileRegistry,
    workspace_forms: &[PathBuf],
    component_lib: &ComponentLibrary,
    theme_mode: ThemeMode,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> DesignerAction {
    let mut action = DesignerAction::default();
    let effective_canvas_theme = state.preview_theme_override.unwrap_or(theme_mode);
    let muted = color32(palette.text_muted);
    let accent = color32(palette.accent);
    let dirty_color = color32(palette.dirty_indicator);

    // Top Designer toolbar
    ui.horizontal_wrapped(|ui| {
        let title_str = if doc.is_dirty() {
            format!("{} *", doc.design.name)
        } else {
            doc.design.name.clone()
        };
        let title_col = if doc.is_dirty() { dirty_color } else { accent };
        ui.label(RichText::new(title_str).strong().color(title_col));

        if workspace_forms.len() > 1 {
            let current_name = doc
                .file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("Forms");
            egui::ComboBox::from_id_salt("designer_form_switcher")
                .width(150.0)
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    for form_path in workspace_forms {
                        let label = form_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("form.uidesign.json");
                        let is_current = doc.file_path.as_ref() == Some(form_path);
                        if ui.selectable_label(is_current, label).clicked() && !is_current {
                            action.open_form_path = Some(form_path.clone());
                        }
                    }
                });
        } else if let Some(path) = &doc.file_path {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                ui.label(RichText::new(format!("({name})")).small().color(muted));
            }
        } else {
            ui.label(
                RichText::new(lang.t("(unsaved form)", "(kaydedilmemiş form)"))
                    .small()
                    .color(muted),
            );
        }

        ui.separator();

        if ui
            .small_button(lang.t("New Form", "Yeni Form"))
            .on_hover_text(lang.t(
                "Create a new .uidesign.json form",
                "Yeni bir .uidesign.json formu oluştur",
            ))
            .clicked()
        {
            action.new_form = true;
        }
        ui.menu_button(lang.t("Templates ▾", "Şablonlar ▾"), |ui| {
            for tpl in FormTemplateKind::ALL {
                if ui.button(tpl.display_name()).clicked() {
                    action.apply_template = Some(tpl);
                    ui.close_menu();
                }
            }
        });
        if ui
            .small_button(lang.t("✨ AI Form", "✨ AI Form"))
            .on_hover_text(lang.t(
                "Generate a visual form layout from a natural-language prompt",
                "Doğal dil komutuyla görsel form düzeni oluştur",
            ))
            .clicked()
        {
            action.open_ai_prompt = true;
        }
        if ui
            .small_button(lang.t("Import HTML", "HTML Aktar"))
            .on_hover_text(lang.t(
                "Reverse-import HTML form markup into editable Formix widgets",
                "HTML form kodunu düzenlenebilir Formix bileşenlerine aktar",
            ))
            .clicked()
        {
            action.open_html_import = true;
        }
        ui.menu_button(lang.t("Components ▾", "Bileşenler ▾"), |ui| {
            for (idx, comp) in component_lib.components.iter().enumerate() {
                if ui
                    .button(&comp.name)
                    .on_hover_text(&comp.description)
                    .clicked()
                {
                    action.insert_component_idx = Some(idx);
                    ui.close_menu();
                }
            }
            ui.separator();
            let can_save = doc
                .selected_widget()
                .is_some_and(|w| w.kind != WidgetKind::Window);
            if ui
                .add_enabled(
                    can_save,
                    egui::Button::new(lang.t(
                        "+ Save Selected as Component",
                        "+ Seçiliyi Bileşen Olarak Kaydet",
                    )),
                )
                .clicked()
            {
                action.save_selected_as_component = true;
                ui.close_menu();
            }
        });
        if ui
            .small_button(lang.t("▶ Preview", "▶ Önizle"))
            .on_hover_text(lang.t(
                "Open instant interactive Live Preview without compiling",
                "Derlemeden anında etkileşimli Canlı Önizleme aç",
            ))
            .clicked()
        {
            action.open_live_preview = true;
        }
        if ui
            .small_button(lang.t("Save", "Kaydet"))
            .on_hover_text(lang.t(
                "Save .uidesign.json (Ctrl+S)",
                ".uidesign.json dosyasını kaydet (Ctrl+S)",
            ))
            .clicked()
        {
            action.save_design = true;
        }

        ui.separator();

        if ui
            .add_enabled(
                doc.can_undo(),
                egui::Button::new(lang.t("Undo", "Geri Al")).small(),
            )
            .on_hover_text(lang.t("Undo (Ctrl+Z)", "Geri Al (Ctrl+Z)"))
            .clicked()
        {
            doc.undo();
        }
        if ui
            .add_enabled(
                doc.can_redo(),
                egui::Button::new(lang.t("Redo", "Yinele")).small(),
            )
            .on_hover_text(lang.t("Redo (Ctrl+Y)", "Yinele (Ctrl+Y)"))
            .clicked()
        {
            doc.redo();
        }

        let sel_count = doc.selected_non_root_ids().len();
        let has_child_selected = sel_count > 0;

        if ui
            .add_enabled(
                has_child_selected,
                egui::Button::new(lang.t("Copy", "Kopyala")).small(),
            )
            .on_hover_text(lang.t("Copy selected (Ctrl+C)", "Seçiliyi kopyala (Ctrl+C)"))
            .clicked()
        {
            doc.copy_selected();
        }
        if ui
            .add_enabled(
                doc.has_clipboard(),
                egui::Button::new(lang.t("Paste", "Yapıştır")).small(),
            )
            .on_hover_text(lang.t("Paste clipboard (Ctrl+V)", "Panodan yapıştır (Ctrl+V)"))
            .clicked()
        {
            doc.paste_clipboard();
        }
        if ui
            .add_enabled(
                has_child_selected,
                egui::Button::new(lang.t("Delete", "Sil")).small(),
            )
            .on_hover_text(lang.t("Delete selected (Del)", "Seçiliyi sil (Del)"))
            .clicked()
        {
            if let Err(err) = doc.delete_selected() {
                action.notification_error = Some(err.to_string());
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut is_designer = true;
            ui.selectable_value(&mut is_designer, true, lang.t("Designer", "Tasarımcı"));
            if ui.selectable_label(false, lang.t("Code", "Kod")).clicked() {
                action.switch_to_code = true;
            }
        });
    });

    // Second responsive toolbar row: alignment, grid, zoom, JSON preview, and codegen controls.
    ui.horizontal_wrapped(|ui| {
        let sel_count = doc.selected_non_root_ids().len();
        let has_child_selected = sel_count > 0;

        // Alignment toolbar
        if ui
            .add_enabled(has_child_selected, egui::Button::new("|<").small())
            .on_hover_text(lang.t("Align Left", "Sola Hizala"))
            .clicked()
        {
            doc.align_selected(AlignOp::Left);
        }
        if ui
            .add_enabled(has_child_selected, egui::Button::new("|.|").small())
            .on_hover_text(lang.t("Align Center Horizontal", "Yatay Ortala"))
            .clicked()
        {
            doc.align_selected(AlignOp::CenterH);
        }
        if ui
            .add_enabled(has_child_selected, egui::Button::new(">|").small())
            .on_hover_text(lang.t("Align Right", "Sağa Hizala"))
            .clicked()
        {
            doc.align_selected(AlignOp::Right);
        }
        if ui
            .add_enabled(sel_count >= 3, egui::Button::new("<->").small())
            .on_hover_text(lang.t(
                "Distribute Horizontally (3+ selected)",
                "Yatay Eşit Dağıt (3+ seçili)",
            ))
            .clicked()
        {
            doc.align_selected(AlignOp::DistributeH);
        }
        if ui
            .add_enabled(sel_count >= 3, egui::Button::new("^v").small())
            .on_hover_text(lang.t(
                "Distribute Vertically (3+ selected)",
                "Dikey Eşit Dağıt (3+ seçili)",
            ))
            .clicked()
        {
            doc.align_selected(AlignOp::DistributeV);
        }
        if ui
            .add_enabled(sel_count >= 2, egui::Button::new("=W").small())
            .on_hover_text(lang.t("Match Width (2+ selected)", "Genişliği Eşitle (2+ seçili)"))
            .clicked()
        {
            doc.align_selected(AlignOp::SameWidth);
        }
        if ui
            .add_enabled(sel_count >= 2, egui::Button::new("=H").small())
            .on_hover_text(lang.t(
                "Match Height (2+ selected)",
                "Yüksekliği Eşitle (2+ seçili)",
            ))
            .clicked()
        {
            doc.align_selected(AlignOp::SameHeight);
        }
        if ui
            .add_enabled(
                sel_count >= 1,
                egui::Button::new(lang.t("Group", "Grupla")).small(),
            )
            .on_hover_text(lang.t(
                "Group selected widgets into Panel (Ctrl+G)",
                "Seçili bileşenleri Panel içinde grupla (Ctrl+G)",
            ))
            .clicked()
        {
            doc.group_selected_into(WidgetKind::Panel);
        }
        if ui
            .add_enabled(
                sel_count == 1,
                egui::Button::new(lang.t("Ungroup", "Çöz")).small(),
            )
            .on_hover_text(lang.t(
                "Ungroup selected container (Ctrl+Shift+G)",
                "Seçili kapsayıcı grubunu çöz (Ctrl+Shift+G)",
            ))
            .clicked()
        {
            doc.ungroup_selected();
        }

        ui.separator();

        ui.checkbox(&mut doc.show_grid, lang.t("Grid", "Izgara"));
        ui.checkbox(&mut state.show_rulers, lang.t("Rulers", "Cetvel"));
        ui.checkbox(&mut doc.design.snap_to_grid, lang.t("Snap", "Hizala"));

        egui::ComboBox::from_id_salt("designer_grid_size")
            .width(54.0)
            .selected_text(format!("{}px", doc.design.grid_size as i32))
            .show_ui(ui, |ui| {
                for size in [4.0_f32, 8.0, 16.0] {
                    if ui
                        .selectable_label(
                            (doc.design.grid_size - size).abs() < 0.1,
                            format!("{}px", size as i32),
                        )
                        .clicked()
                    {
                        doc.design.grid_size = size;
                        doc.mark_dirty();
                    }
                }
            });

        if ui
            .small_button("-")
            .on_hover_text(lang.t("Zoom out", "Uzaklaştır"))
            .clicked()
        {
            doc.zoom = (doc.zoom - 0.1).clamp(0.5, 1.5);
        }
        if ui
            .small_button(format!("{}%", (doc.zoom * 100.0).round() as i32))
            .on_hover_text(lang.t("Reset zoom to 100%", "Yakınlaştırmayı %100 yap"))
            .clicked()
        {
            doc.zoom = 1.0;
        }
        if ui
            .small_button("+")
            .on_hover_text(lang.t("Zoom in", "Yakınlaştır"))
            .clicked()
        {
            doc.zoom = (doc.zoom + 0.1).clamp(0.5, 1.5);
        }

        ui.separator();
        ui.toggle_value(&mut state.show_json_preview, "JSON");
        ui.toggle_value(&mut state.show_tab_order, lang.t("Tab Order", "Tab Sırası"))
            .on_hover_text(lang.t(
                "Toggle visual Tab Order badges on canvas",
                "Tuvalde görsel Tab Sırası rozetlerini aç/kapat",
            ));
        if state.show_tab_order
            && ui
                .small_button(lang.t("Auto Tab", "Oto Tab"))
                .on_hover_text(lang.t(
                    "Auto-assign top-to-bottom tab order",
                    "Yukarıdan aşağıya otomatik tab sırası ata",
                ))
                .clicked()
        {
            doc.auto_assign_tab_order();
        }
        if ui
            .small_button("SVG")
            .on_hover_text(lang.t(
                "Export form design as vector SVG",
                "Form tasarımını vektör SVG olarak dışa aktar",
            ))
            .clicked()
        {
            action.export_svg = true;
        }
        if ui
            .small_button("MD")
            .on_hover_text(lang.t(
                "Export form specification as Markdown",
                "Form spesifikasyonunu Markdown olarak dışa aktar",
            ))
            .clicked()
        {
            action.export_markdown = true;
        }
        if ui
            .small_button(lang.t("🔀 Flow", "🔀 Akış"))
            .on_hover_text(lang.t(
                "Open Multi-Form Navigation Flow Graph",
                "Çoklu Form Gezinme Akış Diyagramını Aç",
            ))
            .clicked()
        {
            action.open_flow_graph = true;
        }

        ui.separator();

        // Data-driven codegen target selector from loaded TOML profiles.
        let targets: Vec<(String, String)> = profiles
            .profiles()
            .iter()
            .filter(|p| p.supports_designer && !p.codegen_target.eq_ignore_ascii_case("none"))
            .map(|p| {
                (
                    p.codegen_target.clone(),
                    format!("{} ({})", p.name, p.codegen_target),
                )
            })
            .collect();

        let current_target_label = targets
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&state.selected_codegen_target))
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| state.selected_codegen_target.clone());

        egui::ComboBox::from_id_salt("designer_codegen_target")
            .width(150.0)
            .selected_text(current_target_label)
            .show_ui(ui, |ui| {
                for (id, label) in &targets {
                    ui.selectable_value(&mut state.selected_codegen_target, id.clone(), label);
                }
            });

        if ui
            .small_button(lang.t("Generate Code", "Kod Üret"))
            .on_hover_text(lang.t(
                "Generate designer & user stub code from .uidesign.json",
                ".uidesign.json dosyasından tasarımcı ve kullanıcı kodu üret",
            ))
            .clicked()
        {
            action.generate_code = true;
        }
        ui.checkbox(
            &mut state.auto_generate_on_save,
            lang.t("Auto-Generate", "Otomatik Üret"),
        )
        .on_hover_text(lang.t(
            "Automatically generate code when saving the form",
            "Formu kaydederken kodu otomatik üret",
        ));

        ui.separator();

        ui.menu_button(lang.t("Viewport ▾", "Boyut ▾"), |ui| {
            for (label, w, h) in [
                ("Desktop (800×520)", 800.0, 520.0),
                ("Standard (640×420)", 640.0, 420.0),
                ("Dialog (480×360)", 480.0, 360.0),
                ("Compact (380×600)", 380.0, 600.0),
            ] {
                if ui.button(label).clicked() {
                    doc.push_undo_snapshot();
                    doc.design.root.width = w;
                    doc.design.root.height = h;
                    doc.mark_dirty();
                    ui.close_menu();
                }
            }
        });

        let preview_label = match state.preview_theme_override {
            Some(ThemeMode::Light) => lang.t("☀ Light", "☀ Açık"),
            Some(ThemeMode::Dark) => lang.t("🌙 Dark", "🌙 Koyu"),
            _ => lang.t("Theme", "Tema"),
        };
        if ui
            .small_button(preview_label)
            .on_hover_text(lang.t(
                "Toggle canvas preview surface (IDE / Light / Dark)",
                "Tuval önizleme temasını değiştir (IDE / Açık / Koyu)",
            ))
            .clicked()
        {
            state.preview_theme_override = match state.preview_theme_override {
                None => Some(ThemeMode::Light),
                Some(ThemeMode::Light) => Some(ThemeMode::Dark),
                Some(_) => None,
            };
        }
    });

    ui.separator();

    // Keyboard shortcuts when canvas does not have an inspector TextEdit focused.
    if !ui.ctx().wants_keyboard_input() {
        let (delete_key, dup_key, copy_key, paste_key, arrow_delta) = ui.input(|i| {
            let del = i.key_pressed(egui::Key::Delete);
            let dup = i.modifiers.command && i.key_pressed(egui::Key::D);
            let copy = i.modifiers.command && i.key_pressed(egui::Key::C);
            let paste = i.modifiers.command && i.key_pressed(egui::Key::V);
            let step = if i.modifiers.shift {
                1.0
            } else {
                doc.design.grid_size.max(1.0)
            };
            let mut dx = 0.0_f32;
            let mut dy = 0.0_f32;
            if i.key_pressed(egui::Key::ArrowLeft) {
                dx -= step;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                dx += step;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                dy -= step;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                dy += step;
            }
            (del, dup, copy, paste, (dx, dy))
        });

        if delete_key {
            let _ = doc.delete_selected();
        }
        if dup_key {
            doc.duplicate_selected();
        }
        if copy_key {
            doc.copy_selected();
        }
        if paste_key {
            doc.paste_clipboard();
        }
        if arrow_delta.0 != 0.0 || arrow_delta.1 != 0.0 {
            doc.nudge_selected(arrow_delta.0, arrow_delta.1);
        }
    }

    // Optional live `.uidesign.json` side drawer
    if state.show_json_preview {
        egui::SidePanel::right("designer_json_preview_drawer")
            .resizable(true)
            .default_width(300.0)
            .min_width(200.0)
            .max_width(480.0)
            .show_inside(ui, |ui| {
                ui.label(
                    RichText::new(lang.t("Live .uidesign.json (IR)", "Canlı .uidesign.json (IR)"))
                        .strong()
                        .small(),
                );
                ui.separator();
                let json_text = doc
                    .to_json_pretty()
                    .unwrap_or_else(|e| format!("// JSON error: {e}"));
                ScrollArea::both()
                    .id_salt("designer_json_preview_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(json_text)
                                    .font(FontId::monospace(12.0))
                                    .color(color32(palette.text_primary)),
                            )
                            .selectable(true),
                        );
                    });
            });
    }

    // Main scrollable visual form studio canvas
    let studio_bg = match effective_canvas_theme {
        ThemeMode::Light => Color32::from_rgb(220, 224, 232),
        _ => Color32::from_rgb(18, 20, 25),
    };

    egui::Frame::NONE.fill(studio_bg).show(ui, |ui| {
        ScrollArea::both()
            .id_salt("formix_designer_canvas_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if render_interactive_canvas(ui, doc, state, effective_canvas_theme, palette) {
                    action.generate_and_open_stub = true;
                }
            });
    });

    action
}
