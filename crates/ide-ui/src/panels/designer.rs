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

        ui.separator();

        ui.checkbox(&mut doc.show_grid, lang.t("Grid", "Izgara"));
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
        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(18, 20, 25),
        ThemeMode::Light => Color32::from_rgb(220, 224, 232),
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

/// Returns `true` when the user double-clicked a widget to jump directly to its event handler code.
fn render_interactive_canvas(
    ui: &mut Ui,
    doc: &mut DesignerDocument,
    state: &mut DesignerCanvasState,
    theme_mode: ThemeMode,
    palette: &ThemePalette,
) -> bool {
    let mut double_click_generate = false;
    let zoom = doc.zoom;
    let form_w = doc.design.root.width * zoom;
    let form_h = doc.design.root.height * zoom;
    let title_h = TITLE_BAR_HEIGHT * zoom;

    let desired_size = Vec2::new(
        (form_w + CANVAS_PADDING * 2.0).max(ui.available_width()),
        (form_h + title_h + CANVAS_PADDING * 2.0).max(ui.available_height()),
    );

    let (canvas_rect, response) = ui.allocate_exact_size(desired_size, Sense::click_and_drag());
    let painter = ui.painter_at(canvas_rect);

    let form_origin = Pos2::new(
        canvas_rect.min.x + CANVAS_PADDING,
        canvas_rect.min.y + CANVAS_PADDING + title_h,
    );
    let form_surface_rect = Rect::from_min_size(form_origin, Vec2::new(form_w, form_h));
    let title_bar_rect = Rect::from_min_size(
        Pos2::new(form_origin.x, form_origin.y - title_h),
        Vec2::new(form_w, title_h),
    );
    let outer_window_rect = title_bar_rect.union(form_surface_rect);

    let to_screen = |cx: f32, cy: f32| -> Pos2 {
        Pos2::new(form_origin.x + cx * zoom, form_origin.y + cy * zoom)
    };
    let to_canvas = |sp: Pos2| -> Pos2 {
        Pos2::new((sp.x - form_origin.x) / zoom, (sp.y - form_origin.y) / zoom)
    };

    let layout_rects = compute_layout_rects(&doc.design.root);

    // 1. Draw window drop shadow, title bar, and interior form surface.
    let shadow_rect = outer_window_rect.translate(Vec2::new(4.0, 6.0));
    painter.rect_filled(
        shadow_rect,
        CornerRadius::same(6),
        Color32::from_black_alpha(70),
    );

    let (title_bg, surface_bg, border_col, grid_col, text_col) = match theme_mode {
        ThemeMode::Dark | ThemeMode::HighContrast => (
            Color32::from_rgb(42, 47, 58),
            Color32::from_rgb(31, 35, 43),
            Color32::from_rgb(68, 76, 92),
            Color32::from_rgb(46, 52, 64),
            Color32::from_rgb(226, 230, 238),
        ),
        ThemeMode::Light => (
            Color32::from_rgb(232, 236, 244),
            Color32::from_rgb(248, 249, 252),
            Color32::from_rgb(176, 184, 198),
            Color32::from_rgb(220, 224, 234),
            Color32::from_rgb(30, 34, 42),
        ),
    };

    painter.rect_filled(outer_window_rect, CornerRadius::same(4), surface_bg);
    painter.rect_filled(title_bar_rect, CornerRadius::same(4), title_bg);

    painter.text(
        Pos2::new(
            title_bar_rect.min.x + 10.0 * zoom,
            title_bar_rect.center().y,
        ),
        Align2::LEFT_CENTER,
        &doc.design.root.text,
        FontId::proportional((13.0 * zoom).clamp(9.0, 20.0)),
        text_col,
    );
    let dot_y = title_bar_rect.center().y;
    let dot_r = (4.5 * zoom).clamp(2.5, 6.5);
    for (idx, col) in [
        Color32::from_rgb(224, 108, 117),
        Color32::from_rgb(229, 192, 123),
        Color32::from_rgb(152, 195, 121),
    ]
    .iter()
    .enumerate()
    {
        let dot_x = title_bar_rect.max.x - (14.0 + idx as f32 * 15.0) * zoom;
        painter.circle_filled(Pos2::new(dot_x, dot_y), dot_r, *col);
    }

    // 2. Draw snap grid inside form surface.
    if doc.show_grid {
        let step = (doc.design.grid_size * zoom).max(4.0);
        let mut gx = form_surface_rect.min.x + step;
        while gx < form_surface_rect.max.x {
            let mut gy = form_surface_rect.min.y + step;
            while gy < form_surface_rect.max.y {
                painter.circle_filled(Pos2::new(gx, gy), 1.0, grid_col);
                gy += step;
            }
            gx += step;
        }
    }

    painter.rect_stroke(
        outer_window_rect,
        CornerRadius::same(4),
        Stroke::new(1.2_f32, border_col),
        StrokeKind::Outside,
    );

    // 3. Render widget hierarchy using the responsive layout rects.
    for child in &doc.design.root.children {
        paint_widget_recursive(
            &painter,
            child,
            &layout_rects,
            zoom,
            &to_screen,
            doc,
            theme_mode,
            palette,
        );
    }

    // 4. Draw smart alignment guides while dragging.
    let guide_color = Color32::from_rgb(56, 217, 245);
    for guide in &state.active_guides {
        match *guide {
            SnapGuide::Vertical(cx) => {
                let sx = form_origin.x + cx * zoom;
                painter.line_segment(
                    [
                        Pos2::new(sx, form_surface_rect.min.y),
                        Pos2::new(sx, form_surface_rect.max.y),
                    ],
                    Stroke::new(1.0_f32, guide_color),
                );
            }
            SnapGuide::Horizontal(cy) => {
                let sy = form_origin.y + cy * zoom;
                painter.line_segment(
                    [
                        Pos2::new(form_surface_rect.min.x, sy),
                        Pos2::new(form_surface_rect.max.x, sy),
                    ],
                    Stroke::new(1.0_f32, guide_color),
                );
            }
        }
    }

    // 5. Draw selection outlines for ALL selected widgets + 8 resize handles on primary selection.
    let accent = color32(palette.accent);
    if state.show_tab_order {
        for entry in doc.outline_entries() {
            if let Some(tab_idx) = entry.tab_index {
                if let Some(&r) = layout_rects.get(&entry.id) {
                    let badge_pos = to_screen(r.x, r.y);
                    let badge_rect = Rect::from_min_size(badge_pos, egui::vec2(20.0, 16.0));
                    painter.rect_filled(
                        badge_rect,
                        CornerRadius::same(3),
                        Color32::from_rgb(14, 165, 233),
                    );
                    painter.text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{tab_idx}"),
                        egui::FontId::proportional(10.0),
                        Color32::WHITE,
                    );
                }
            }
        }
    }
    for sel_id in &doc.selected_ids {
        if let Some(&r) = layout_rects.get(sel_id) {
            let s_rect = Rect::from_min_max(to_screen(r.x, r.y), to_screen(r.right(), r.bottom()));
            painter.rect_stroke(
                s_rect,
                CornerRadius::ZERO,
                Stroke::new(1.5_f32, accent),
                StrokeKind::Outside,
            );
        }
    }

    let primary_canvas_rect = doc
        .selected_id
        .as_deref()
        .and_then(|id| layout_rects.get(id).copied());

    if let Some(sel_rect) = primary_canvas_rect {
        let sel_screen = Rect::from_min_max(
            to_screen(sel_rect.x, sel_rect.y),
            to_screen(sel_rect.right(), sel_rect.bottom()),
        );
        let is_root = doc.selected_id.as_deref() == Some(doc.design.root.id.as_str());
        for handle in ResizeHandle::ALL {
            if is_root
                && !matches!(
                    handle,
                    ResizeHandle::East | ResizeHandle::South | ResizeHandle::SouthEast
                )
            {
                continue;
            }
            let hr = handle_screen_rect(sel_screen, handle);
            painter.rect_filled(hr, CornerRadius::same(1), Color32::WHITE);
            painter.rect_stroke(
                hr,
                CornerRadius::same(1),
                Stroke::new(1.2_f32, accent),
                StrokeKind::Inside,
            );
        }

        if matches!(
            state.drag_mode,
            DesignerDragMode::Moving { .. } | DesignerDragMode::Resizing { .. }
        ) {
            let badge_text = format!(
                "X: {:.0}, Y: {:.0}  |  {:.0} × {:.0}",
                sel_rect.x, sel_rect.y, sel_rect.width, sel_rect.height
            );
            let badge_pos = Pos2::new(sel_screen.min.x, sel_screen.max.y + 8.0);
            let galley =
                painter.layout_no_wrap(badge_text, FontId::monospace(12.0), Color32::WHITE);
            let badge_bg = Rect::from_min_size(badge_pos, galley.size() + Vec2::new(10.0, 4.0));
            painter.rect_filled(
                badge_bg,
                CornerRadius::same(3),
                Color32::from_rgb(20, 24, 32),
            );
            painter.rect_stroke(
                badge_bg,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, accent),
                StrokeKind::Inside,
            );
            painter.galley(badge_pos + Vec2::new(5.0, 2.0), galley, Color32::WHITE);
        }
    }

    // Highlight target container when dragging widgets over a different parent container.
    if let Some((ref target_id, target_crect)) = state.drop_target_container {
        let target_screen = Rect::from_min_max(
            to_screen(target_crect.x, target_crect.y),
            to_screen(
                target_crect.x + target_crect.width,
                target_crect.y + target_crect.height,
            ),
        );
        let drop_col = Color32::from_rgb(63, 185, 80);
        painter.rect_filled(
            target_screen,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(63, 185, 80, 26),
        );
        painter.rect_stroke(
            target_screen,
            CornerRadius::same(4),
            Stroke::new(2.0_f32, drop_col),
            StrokeKind::Inside,
        );
        let label = format!("↳ {target_id}");
        let galley = painter.layout_no_wrap(label, FontId::monospace(11.0), Color32::WHITE);
        let tag_pos = Pos2::new(target_screen.min.x + 4.0, target_screen.min.y + 4.0);
        let tag_bg = Rect::from_min_size(tag_pos, galley.size() + Vec2::new(8.0, 3.0));
        painter.rect_filled(tag_bg, CornerRadius::same(3), drop_col);
        painter.galley(tag_pos + Vec2::new(4.0, 1.5), galley, Color32::WHITE);
    }

    // Draw active marquee multi-selection rectangle.
    if let DesignerDragMode::Marquee {
        start_canvas,
        current_canvas,
    } = state.drag_mode
    {
        let p1 = to_screen(
            start_canvas.x.min(current_canvas.x),
            start_canvas.y.min(current_canvas.y),
        );
        let p2 = to_screen(
            start_canvas.x.max(current_canvas.x),
            start_canvas.y.max(current_canvas.y),
        );
        let m_rect = Rect::from_min_max(p1, p2);
        painter.rect_filled(
            m_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(86, 156, 214, 40),
        );
        painter.rect_stroke(
            m_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, accent),
            StrokeKind::Inside,
        );
    }

    // 6. Handle Toolbox drag-and-drop ghost preview & drop onto canvas.
    if let Some(kind) = state.dragging_toolbox_kind {
        if let Some(pointer) = ui.ctx().pointer_interact_pos() {
            if form_surface_rect.contains(pointer) {
                let (dw, dh) = kind.default_size();
                let ghost = Rect::from_center_size(pointer, Vec2::new(dw * zoom, dh * zoom));
                painter.rect_filled(
                    ghost,
                    CornerRadius::same(3),
                    Color32::from_rgba_unmultiplied(86, 156, 214, 48),
                );
                painter.rect_stroke(
                    ghost,
                    CornerRadius::same(3),
                    Stroke::new(1.5_f32, accent),
                    StrokeKind::Inside,
                );
                painter.text(
                    ghost.center(),
                    Align2::CENTER_CENTER,
                    format!("+ {}", kind.display_name()),
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }

            if ui.input(|i| i.pointer.any_released()) {
                if form_surface_rect.contains(pointer) {
                    let canvas_pt = to_canvas(pointer);
                    doc.add_widget_at(kind, canvas_pt.x, canvas_pt.y);
                }
                state.dragging_toolbox_kind = None;
            }
        } else if !ui.input(|i| i.pointer.any_down()) {
            state.dragging_toolbox_kind = None;
        }
        return false;
    }

    // 7. Hover cursor over resize handles.
    if let Some(hover_pos) = response.hover_pos() {
        if let Some(sel_rect) = primary_canvas_rect {
            let sel_screen = Rect::from_min_max(
                to_screen(sel_rect.x, sel_rect.y),
                to_screen(sel_rect.right(), sel_rect.bottom()),
            );
            let is_root = doc.selected_id.as_deref() == Some(doc.design.root.id.as_str());
            if let Some(handle) = hit_test_resize_handle(sel_screen, hover_pos, is_root) {
                ui.ctx().set_cursor_icon(resize_cursor_icon(handle));
            }
        }
    }

    // 8. Double-click on a widget -> auto-bind primary event & jump to code.
    if response.double_clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let canvas_pt = to_canvas(pointer);
            if let Some(hit_id) = doc.hit_test(canvas_pt.x, canvas_pt.y) {
                if hit_id != doc.design.root.id {
                    doc.select(Some(hit_id.clone()));
                    if let Some(kind) = doc.find_widget(&hit_id).map(|w| w.kind) {
                        if let Some((ev_key, suffix)) = primary_event_for_kind(kind) {
                            let already_bound = doc
                                .find_widget(&hit_id)
                                .is_some_and(|w| w.events.contains_key(ev_key));
                            if !already_bound {
                                doc.push_undo_snapshot();
                                if let Some(widget) = doc.find_widget_mut(&hit_id) {
                                    widget.events.insert(
                                        ev_key.to_string(),
                                        format!("{}_{suffix}", widget.id),
                                    );
                                }
                            }
                            double_click_generate = true;
                            state.drag_mode = DesignerDragMode::None;
                            state.active_guides.clear();
                        }
                    }
                }
            }
        }
    }

    let shift_held = ui.input(|i| i.modifiers.shift);

    // 9. Pointer press -> resize, select/toggle-select, group move, or marquee selection.
    if !double_click_generate && (response.drag_started() || response.clicked()) {
        if let Some(pointer) = response.interact_pointer_pos() {
            let mut started_resize = false;
            if let (Some(sel_id), Some(sel_rect)) = (doc.selected_id.clone(), primary_canvas_rect) {
                let sel_screen = Rect::from_min_max(
                    to_screen(sel_rect.x, sel_rect.y),
                    to_screen(sel_rect.right(), sel_rect.bottom()),
                );
                let is_root = sel_id == doc.design.root.id;
                if let Some(handle) = hit_test_resize_handle(sel_screen, pointer, is_root) {
                    if let Some(local_rect) = doc.find_widget(&sel_id).map(|w| CanvasRect {
                        x: w.x,
                        y: w.y,
                        width: w.width,
                        height: w.height,
                    }) {
                        doc.push_undo_snapshot();
                        state.drag_mode = DesignerDragMode::Resizing {
                            id: sel_id,
                            handle,
                            start_local_rect: local_rect,
                            drag_origin_canvas: to_canvas(pointer),
                        };
                        started_resize = true;
                    }
                }
            }

            if !started_resize {
                let canvas_pt = to_canvas(pointer);
                if title_bar_rect.contains(pointer) {
                    doc.select(Some(doc.design.root.id.clone()));
                } else if let Some(hit_id) = doc.hit_test(canvas_pt.x, canvas_pt.y) {
                    if hit_id == doc.design.root.id {
                        if response.drag_started() {
                            state.drag_mode = DesignerDragMode::Marquee {
                                start_canvas: canvas_pt,
                                current_canvas: canvas_pt,
                            };
                        } else {
                            doc.select(Some(doc.design.root.id.clone()));
                        }
                    } else {
                        if shift_held {
                            doc.toggle_select(hit_id.clone());
                        } else if !doc.is_selected(&hit_id) {
                            doc.select(Some(hit_id.clone()));
                        }

                        if response.drag_started() {
                            let mut start_positions = Vec::new();
                            // Put clicked widget first so it drives alignment snapping.
                            if let Some((lx, ly)) = doc.find_widget(&hit_id).map(|w| (w.x, w.y)) {
                                start_positions.push((hit_id.clone(), lx, ly));
                            }
                            for other_id in doc.selected_non_root_ids() {
                                if other_id != hit_id {
                                    if let Some((lx, ly)) =
                                        doc.find_widget(&other_id).map(|w| (w.x, w.y))
                                    {
                                        start_positions.push((other_id, lx, ly));
                                    }
                                }
                            }
                            if !start_positions.is_empty() {
                                doc.push_undo_snapshot();
                                state.drag_mode = DesignerDragMode::Moving {
                                    start_positions,
                                    drag_origin_canvas: canvas_pt,
                                };
                            }
                        }
                    }
                } else if response.drag_started() {
                    state.drag_mode = DesignerDragMode::Marquee {
                        start_canvas: canvas_pt,
                        current_canvas: canvas_pt,
                    };
                } else {
                    doc.select(Some(doc.design.root.id.clone()));
                }
            }
        }
    }

    // 10. Active drag update.
    if response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let current_canvas = to_canvas(pointer);
            match &mut state.drag_mode {
                DesignerDragMode::Moving {
                    start_positions,
                    drag_origin_canvas,
                } => {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    let dx = current_canvas.x - drag_origin_canvas.x;
                    let dy = current_canvas.y - drag_origin_canvas.y;
                    state.active_guides = doc.move_group_from(start_positions, dx, dy);
                    let moving_ids: Vec<String> = start_positions
                        .iter()
                        .map(|(id, _, _)| id.clone())
                        .collect();
                    let current_parent = moving_ids.first().and_then(|id| doc.find_parent_id(id));
                    state.drop_target_container = doc
                        .find_drop_container_for(&moving_ids, current_canvas.x, current_canvas.y)
                        .filter(|(cid, _)| current_parent.as_deref() != Some(cid.as_str()));
                }
                DesignerDragMode::Resizing {
                    id,
                    handle,
                    start_local_rect,
                    drag_origin_canvas,
                } => {
                    ui.ctx().set_cursor_icon(resize_cursor_icon(*handle));
                    let dx = current_canvas.x - drag_origin_canvas.x;
                    let dy = current_canvas.y - drag_origin_canvas.y;
                    doc.resize_widget_from(id, *start_local_rect, *handle, dx, dy);
                    state.active_guides.clear();
                }
                DesignerDragMode::Marquee {
                    current_canvas: cur,
                    ..
                } => {
                    *cur = current_canvas;
                }
                DesignerDragMode::None => {}
            }
        }
    }

    if response.drag_stopped() {
        match &state.drag_mode {
            DesignerDragMode::Moving {
                start_positions, ..
            } => {
                if let Some((target_id, _)) = state.drop_target_container.take() {
                    let moving_ids: Vec<String> = start_positions
                        .iter()
                        .map(|(id, _, _)| id.clone())
                        .collect();
                    let _ = doc.reparent_widgets(&moving_ids, &target_id);
                }
            }
            DesignerDragMode::Marquee {
                start_canvas,
                current_canvas,
            } => {
                let marquee = CanvasRect {
                    x: start_canvas.x.min(current_canvas.x),
                    y: start_canvas.y.min(current_canvas.y),
                    width: (current_canvas.x - start_canvas.x).abs(),
                    height: (current_canvas.y - start_canvas.y).abs(),
                };
                if marquee.width > 4.0 || marquee.height > 4.0 {
                    doc.select_in_rect(marquee);
                }
            }
            DesignerDragMode::Resizing { .. } | DesignerDragMode::None => {}
        }
        state.drag_mode = DesignerDragMode::None;
        state.active_guides.clear();
        state.drop_target_container = None;
    }

    double_click_generate
}

#[allow(clippy::too_many_arguments)]
fn paint_widget_recursive(
    painter: &egui::Painter,
    node: &WidgetNode,
    layout_rects: &HashMap<String, CanvasRect>,
    zoom: f32,
    to_screen: &dyn Fn(f32, f32) -> Pos2,
    doc: &DesignerDocument,
    theme_mode: ThemeMode,
    palette: &ThemePalette,
) {
    let Some(&crect) = layout_rects.get(&node.id) else {
        return;
    };
    let rect = Rect::from_min_max(
        to_screen(crect.x, crect.y),
        to_screen(crect.right(), crect.bottom()),
    );

    let alpha_scale = if !node.style.visible {
        0.35
    } else if !node.style.enabled {
        0.55
    } else {
        1.0
    };

    let default_fg = match theme_mode {
        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(228, 232, 240),
        ThemeMode::Light => Color32::from_rgb(30, 34, 42),
    };
    let fg = apply_alpha(
        node.style.foreground.map(color32).unwrap_or(default_fg),
        alpha_scale,
    );
    let accent = apply_alpha(color32(palette.accent), alpha_scale);
    let muted = apply_alpha(color32(palette.text_muted), alpha_scale);
    let font = FontId::proportional((node.style.font_size * zoom).clamp(8.0, 40.0));

    match node.kind {
        WidgetKind::Panel => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(38, 43, 54),
                        ThemeMode::Light => Color32::from_rgb(236, 240, 248),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, Color32::from_rgb(90, 100, 120)),
                StrokeKind::Inside,
            );
            if !node.text.is_empty() {
                painter.text(
                    Pos2::new(rect.min.x + 6.0 * zoom, rect.min.y + 4.0 * zoom),
                    Align2::LEFT_TOP,
                    &node.text,
                    FontId::proportional((12.0 * zoom).clamp(9.0, 18.0)),
                    muted,
                );
            }
        }
        WidgetKind::StackPanel => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(34, 44, 52),
                        ThemeMode::Light => Color32::from_rgb(232, 242, 248),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, Color32::from_rgb(86, 182, 194)),
                StrokeKind::Inside,
            );
            let dir_tag = match node.layout_props.stack_panel.orientation {
                Orientation::Vertical => "StackPanel (V)",
                Orientation::Horizontal => "StackPanel (H)",
            };
            painter.text(
                Pos2::new(rect.min.x + 5.0 * zoom, rect.min.y + 3.0 * zoom),
                Align2::LEFT_TOP,
                dir_tag,
                FontId::proportional((11.5 * zoom).clamp(8.5, 16.0)),
                muted,
            );
        }
        WidgetKind::Grid => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(42, 38, 54),
                        ThemeMode::Light => Color32::from_rgb(240, 236, 248),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            let grid_stroke = Stroke::new(1.0_f32, Color32::from_rgb(160, 120, 200));
            painter.rect_stroke(rect, CornerRadius::same(4), grid_stroke, StrokeKind::Inside);

            // Draw visual cell dividers for the Grid tracks.
            let gp = &node.layout_props.grid;
            let row_tracks =
                resolve_grid_tracks(&gp.rows, (crect.height - 12.0).max(20.0), gp.row_spacing);
            let col_tracks =
                resolve_grid_tracks(&gp.columns, (crect.width - 12.0).max(20.0), gp.col_spacing);
            let cell_line =
                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(160, 120, 200, 90));
            for &(ry, _) in row_tracks.iter().skip(1) {
                let sy = to_screen(crect.x, crect.y + 6.0 + ry).y;
                painter.line_segment(
                    [Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)],
                    cell_line,
                );
            }
            for &(cx, _) in col_tracks.iter().skip(1) {
                let sx = to_screen(crect.x + 6.0 + cx, crect.y).x;
                painter.line_segment(
                    [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)],
                    cell_line,
                );
            }
        }
        WidgetKind::GroupBox => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(35, 40, 50),
                        ThemeMode::Light => Color32::from_rgb(240, 243, 250),
                    }),
                alpha_scale,
            );
            let title_h = (16.0 * zoom).clamp(10.0, 24.0);
            let box_rect =
                Rect::from_min_max(Pos2::new(rect.min.x, rect.min.y + title_h * 0.5), rect.max);
            painter.rect_filled(box_rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(4),
                Stroke::new(1.1_f32, Color32::from_rgb(104, 118, 144)),
                StrokeKind::Inside,
            );
            let header_text = if node.text.is_empty() {
                "GroupBox"
            } else {
                node.text.as_str()
            };
            let galley = painter.layout_no_wrap(
                header_text.to_string(),
                FontId::proportional((11.0 * zoom).clamp(8.0, 18.0)),
                fg,
            );
            let label_pos = Pos2::new(rect.min.x + 10.0 * zoom, rect.min.y);
            let chip_rect = Rect::from_min_size(
                Pos2::new(label_pos.x - 4.0 * zoom, rect.min.y),
                Vec2::new(galley.size().x + 8.0 * zoom, galley.size().y),
            );
            painter.rect_filled(chip_rect, CornerRadius::same(2), bg);
            painter.galley(label_pos, galley, fg);
        }
        WidgetKind::ScrollViewer => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(28, 32, 42),
                        ThemeMode::Light => Color32::from_rgb(242, 245, 252),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, Color32::from_rgb(86, 130, 170)),
                StrokeKind::Inside,
            );
            let sb_w = (8.0 * zoom).clamp(4.0, 12.0);
            let track = Rect::from_min_max(
                Pos2::new(rect.max.x - sb_w - 2.0, rect.min.y + 3.0),
                Pos2::new(rect.max.x - 2.0, rect.max.y - 3.0),
            );
            painter.rect_filled(
                track,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(120, 130, 150, 45),
            );
            let thumb = Rect::from_min_size(
                Pos2::new(track.min.x + 1.0, track.min.y + 4.0),
                Vec2::new(
                    (track.width() - 2.0).max(2.0),
                    (track.height() * 0.42).max(12.0),
                ),
            );
            painter.rect_filled(
                thumb,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(140, 160, 190, 130),
            );
            painter.text(
                Pos2::new(rect.min.x + 6.0 * zoom, rect.min.y + 4.0 * zoom),
                Align2::LEFT_TOP,
                &node.text,
                FontId::proportional((10.0 * zoom).clamp(7.0, 15.0)),
                muted,
            );
        }
        WidgetKind::TabControl => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(32, 36, 46),
                        ThemeMode::Light => Color32::from_rgb(242, 245, 250),
                    }),
                alpha_scale,
            );
            let tab_h = (24.0 * zoom).clamp(14.0, 34.0);
            let body_rect = Rect::from_min_max(Pos2::new(rect.min.x, rect.min.y + tab_h), rect.max);
            painter.rect_filled(body_rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                body_rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );

            let tabs: Vec<&str> = if node.items.is_empty() {
                vec!["Tab 1", "Tab 2"]
            } else {
                node.items.iter().map(String::as_str).collect()
            };
            let active_idx = node.selected_index.min(tabs.len().saturating_sub(1));
            let mut tx = rect.min.x + 2.0 * zoom;
            let tab_font = FontId::proportional((11.0 * zoom).clamp(8.0, 16.0));
            for (idx, title) in tabs.iter().enumerate() {
                let tw =
                    ((title.len() as f32 * 7.0 + 22.0) * zoom).clamp(42.0 * zoom, 120.0 * zoom);
                if tx + 20.0 > rect.max.x {
                    break;
                }
                let t_rect = Rect::from_min_size(
                    Pos2::new(tx, rect.min.y),
                    Vec2::new(tw.min(rect.max.x - tx), tab_h),
                );
                let is_active = idx == active_idx;
                let t_bg = if is_active {
                    bg
                } else {
                    match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(24, 27, 35),
                        ThemeMode::Light => Color32::from_rgb(222, 227, 236),
                    }
                };
                painter.rect_filled(
                    t_rect,
                    CornerRadius::same(3),
                    apply_alpha(t_bg, alpha_scale),
                );
                painter.rect_stroke(
                    t_rect,
                    CornerRadius::same(3),
                    Stroke::new(
                        1.0_f32,
                        if is_active {
                            accent
                        } else {
                            Color32::from_rgb(76, 84, 100)
                        },
                    ),
                    StrokeKind::Inside,
                );
                painter.text(
                    t_rect.center(),
                    Align2::CENTER_CENTER,
                    *title,
                    tab_font.clone(),
                    if is_active { fg } else { muted },
                );
                tx += t_rect.width() + 2.0 * zoom;
            }
        }
        WidgetKind::Button => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(56, 68, 88),
                        ThemeMode::Light => Color32::from_rgb(224, 230, 240),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, accent),
                StrokeKind::Inside,
            );
            painter.text(rect.center(), Align2::CENTER_CENTER, &node.text, font, fg);
        }
        WidgetKind::ToggleButton => {
            let bg = apply_alpha(
                node.style.background.map(color32).unwrap_or_else(|| {
                    if node.checked {
                        color32(palette.accent)
                    } else {
                        match theme_mode {
                            ThemeMode::Dark | ThemeMode::HighContrast => {
                                Color32::from_rgb(46, 54, 68)
                            }
                            ThemeMode::Light => Color32::from_rgb(224, 230, 240),
                        }
                    }
                }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(if node.checked { 1.6_f32 } else { 1.0_f32 }, accent),
                StrokeKind::Inside,
            );
            let label_col = if node.checked && node.style.foreground.is_none() {
                Color32::WHITE
            } else {
                fg
            };
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &node.text,
                font,
                label_col,
            );
        }
        WidgetKind::LinkButton => {
            let link_col = apply_alpha(
                node.style.foreground.map(color32).unwrap_or(accent),
                alpha_scale,
            );
            let galley = painter.layout_no_wrap(node.text.clone(), font, link_col);
            let text_pos = Pos2::new(
                rect.min.x + 2.0 * zoom,
                rect.center().y - galley.size().y * 0.5,
            );
            let underline_y = text_pos.y + galley.size().y + 1.0;
            let underline_w = galley.size().x.min(rect.width() - 4.0 * zoom).max(0.0);
            painter.galley(text_pos, galley, link_col);
            painter.line_segment(
                [
                    Pos2::new(text_pos.x, underline_y),
                    Pos2::new(text_pos.x + underline_w, underline_y),
                ],
                Stroke::new(1.0_f32, link_col),
            );
        }
        WidgetKind::Label => {
            if let Some(custom_bg) = node.style.background {
                painter.rect_filled(
                    rect,
                    CornerRadius::same(2),
                    apply_alpha(color32(custom_bg), alpha_scale),
                );
            }
            painter.text(
                Pos2::new(rect.min.x + 2.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                &node.text,
                font,
                fg,
            );
        }
        WidgetKind::TextBox => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let (display, col) = if node.text.is_empty() {
                (node.placeholder.as_str(), muted)
            } else {
                (node.text.as_str(), fg)
            };
            painter.text(
                Pos2::new(rect.min.x + 7.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                display,
                font,
                col,
            );
        }
        WidgetKind::TextArea => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let (display, col) = if node.text.is_empty() {
                (node.placeholder.as_str(), muted)
            } else {
                (node.text.as_str(), fg)
            };
            painter.text(
                Pos2::new(rect.min.x + 7.0 * zoom, rect.min.y + 6.0 * zoom),
                Align2::LEFT_TOP,
                display,
                font,
                col,
            );
            // Subtle resize/scroll grip indicator in bottom-right
            let sb_x = rect.max.x - 5.0 * zoom;
            painter.line_segment(
                [
                    Pos2::new(sb_x, rect.min.y + 6.0 * zoom),
                    Pos2::new(sb_x, rect.min.y + (rect.height() * 0.45).max(10.0)),
                ],
                Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(120, 130, 150, 110)),
            );
        }
        WidgetKind::PasswordBox => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let masked: String;
            let (display, col) = if node.text.is_empty() {
                (node.placeholder.as_str(), muted)
            } else {
                masked = "•".repeat(node.text.chars().count().max(6));
                (masked.as_str(), fg)
            };
            painter.text(
                Pos2::new(rect.min.x + 7.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                display,
                font,
                col,
            );
            painter.text(
                Pos2::new(rect.max.x - 8.0 * zoom, rect.center().y),
                Align2::RIGHT_CENTER,
                "***",
                FontId::monospace((10.0 * zoom).clamp(7.0, 14.0)),
                muted,
            );
        }
        WidgetKind::NumericUpDown => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let val_str = format!("{:.0}", node.value);
            painter.text(
                Pos2::new(rect.min.x + 8.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                val_str,
                font,
                fg,
            );
            let spin_w = (18.0 * zoom).clamp(12.0, 24.0);
            let div_x = rect.max.x - spin_w;
            let border = Stroke::new(1.0_f32, Color32::from_rgb(80, 90, 110));
            painter.line_segment(
                [
                    Pos2::new(div_x, rect.min.y + 1.0),
                    Pos2::new(div_x, rect.max.y - 1.0),
                ],
                border,
            );
            painter.line_segment(
                [
                    Pos2::new(div_x, rect.center().y),
                    Pos2::new(rect.max.x - 1.0, rect.center().y),
                ],
                border,
            );
            let cx = div_x + spin_w * 0.5;
            let up_y = rect.min.y + rect.height() * 0.28;
            let dn_y = rect.min.y + rect.height() * 0.72;
            let s = (3.0 * zoom).clamp(2.0, 5.0);
            let arrow_st = Stroke::new((1.2_f32 * zoom).clamp(1.0, 2.0), muted);
            painter.line_segment(
                [
                    Pos2::new(cx - s, up_y + s * 0.4),
                    Pos2::new(cx, up_y - s * 0.5),
                ],
                arrow_st,
            );
            painter.line_segment(
                [
                    Pos2::new(cx, up_y - s * 0.5),
                    Pos2::new(cx + s, up_y + s * 0.4),
                ],
                arrow_st,
            );
            painter.line_segment(
                [
                    Pos2::new(cx - s, dn_y - s * 0.4),
                    Pos2::new(cx, dn_y + s * 0.5),
                ],
                arrow_st,
            );
            painter.line_segment(
                [
                    Pos2::new(cx, dn_y + s * 0.5),
                    Pos2::new(cx + s, dn_y - s * 0.4),
                ],
                arrow_st,
            );
        }
        WidgetKind::CheckBox => {
            let box_sz = (16.0 * zoom).clamp(10.0, 24.0);
            let box_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 2.0 * zoom, rect.center().y - box_sz * 0.5),
                Vec2::splat(box_sz),
            );
            let box_bg = match theme_mode {
                ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(22, 26, 34),
                ThemeMode::Light => Color32::WHITE,
            };
            painter.rect_filled(
                box_rect,
                CornerRadius::same(3),
                apply_alpha(box_bg, alpha_scale),
            );
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(3),
                Stroke::new(1.2_f32, accent),
                StrokeKind::Inside,
            );
            if node.checked {
                let p1 = Pos2::new(
                    box_rect.min.x + box_rect.width() * 0.22,
                    box_rect.min.y + box_rect.height() * 0.54,
                );
                let p2 = Pos2::new(
                    box_rect.min.x + box_rect.width() * 0.44,
                    box_rect.min.y + box_rect.height() * 0.76,
                );
                let p3 = Pos2::new(
                    box_rect.min.x + box_rect.width() * 0.80,
                    box_rect.min.y + box_rect.height() * 0.26,
                );
                let stroke = Stroke::new((1.8_f32 * zoom).clamp(1.2, 3.0), accent);
                painter.line_segment([p1, p2], stroke);
                painter.line_segment([p2, p3], stroke);
            }
            painter.text(
                Pos2::new(box_rect.max.x + 6.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                &node.text,
                font,
                fg,
            );
        }
        WidgetKind::RadioButton => {
            let r = (8.0 * zoom).clamp(5.0, 12.0);
            let center = Pos2::new(rect.min.x + r + 2.0 * zoom, rect.center().y);
            let bg = match theme_mode {
                ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(22, 26, 34),
                ThemeMode::Light => Color32::WHITE,
            };
            painter.circle_filled(center, r, apply_alpha(bg, alpha_scale));
            painter.circle_stroke(center, r, Stroke::new(1.3_f32, accent));
            if node.checked {
                painter.circle_filled(center, r * 0.5, accent);
            }
            painter.text(
                Pos2::new(center.x + r + 6.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                &node.text,
                font,
                fg,
            );
        }
        WidgetKind::ToggleSwitch => {
            let pill_w = (34.0 * zoom).clamp(22.0, 48.0);
            let pill_h = (18.0 * zoom).clamp(12.0, 26.0);
            let pill = Rect::from_min_size(
                Pos2::new(rect.min.x + 2.0 * zoom, rect.center().y - pill_h * 0.5),
                Vec2::new(pill_w, pill_h),
            );
            let rounding = CornerRadius::same((pill_h * 0.5).round() as u8);
            let track_col = if node.checked {
                accent
            } else {
                Color32::from_rgb(70, 78, 94)
            };
            painter.rect_filled(pill, rounding, apply_alpha(track_col, alpha_scale));
            let knob_r = (pill_h * 0.36).max(3.0);
            let knob_x = if node.checked {
                pill.max.x - pill_h * 0.5
            } else {
                pill.min.x + pill_h * 0.5
            };
            painter.circle_filled(Pos2::new(knob_x, pill.center().y), knob_r, Color32::WHITE);
            painter.text(
                Pos2::new(pill.max.x + 8.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                &node.text,
                font,
                fg,
            );
        }
        WidgetKind::DatePicker => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let display = if node.text.is_empty() {
                "YYYY-MM-DD"
            } else {
                node.text.as_str()
            };
            painter.text(
                Pos2::new(rect.min.x + 7.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                display,
                font,
                if node.text.is_empty() { muted } else { fg },
            );
            // Mini calendar glyph on right
            let cal_sz = (12.0 * zoom).clamp(8.0, 18.0);
            let cal_rect = Rect::from_center_size(
                Pos2::new(rect.max.x - cal_sz * 0.9 - 3.0 * zoom, rect.center().y),
                Vec2::splat(cal_sz),
            );
            painter.rect_stroke(
                cal_rect,
                CornerRadius::same(2),
                Stroke::new(1.1_f32, muted),
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(cal_rect.min.x, cal_rect.min.y + cal_sz * 0.32),
                    Pos2::new(cal_rect.max.x, cal_rect.min.y + cal_sz * 0.32),
                ],
                Stroke::new(1.0_f32, accent),
            );
        }
        WidgetKind::Image => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(26, 30, 38),
                        ThemeMode::Light => Color32::from_rgb(232, 236, 244),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            // Mountain + sun placeholder illustration
            let cx = rect.center().x;
            let cy = rect.center().y;
            let icon_w = (rect.width() * 0.45).min(48.0 * zoom);
            let icon_h = (rect.height() * 0.35).min(30.0 * zoom);
            let base_y = cy + icon_h * 0.35;
            let st = Stroke::new(1.3_f32, muted);
            painter.line_segment(
                [
                    Pos2::new(cx - icon_w * 0.5, base_y),
                    Pos2::new(cx - icon_w * 0.12, base_y - icon_h * 0.75),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(cx - icon_w * 0.12, base_y - icon_h * 0.75),
                    Pos2::new(cx + icon_w * 0.15, base_y - icon_h * 0.25),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(cx + icon_w * 0.15, base_y - icon_h * 0.25),
                    Pos2::new(cx + icon_w * 0.3, base_y - icon_h * 0.55),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(cx + icon_w * 0.3, base_y - icon_h * 0.55),
                    Pos2::new(cx + icon_w * 0.5, base_y),
                ],
                st,
            );
            painter.circle_stroke(
                Pos2::new(cx + icon_w * 0.28, base_y - icon_h * 0.8),
                (3.5 * zoom).clamp(2.0, 6.0),
                Stroke::new(1.2_f32, accent),
            );
            if !node.text.is_empty() {
                painter.text(
                    Pos2::new(cx, rect.max.y - 8.0 * zoom),
                    Align2::CENTER_BOTTOM,
                    &node.text,
                    FontId::proportional((10.0 * zoom).clamp(7.0, 14.0)),
                    muted,
                );
            }
        }
        WidgetKind::Separator => {
            let line_col = apply_alpha(
                node.style
                    .foreground
                    .map(color32)
                    .unwrap_or(Color32::from_rgb(96, 106, 126)),
                alpha_scale,
            );
            let cy = rect.center().y;
            painter.line_segment(
                [
                    Pos2::new(rect.min.x + 2.0, cy),
                    Pos2::new(rect.max.x - 2.0, cy),
                ],
                Stroke::new((1.5_f32 * zoom).clamp(1.0, 3.0), line_col),
            );
        }
        WidgetKind::ComboBox => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(24, 28, 36),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let display = node
                .items
                .get(node.selected_index)
                .map(String::as_str)
                .or_else(|| node.items.first().map(String::as_str))
                .unwrap_or(node.text.as_str());
            painter.text(
                Pos2::new(rect.min.x + 7.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                display,
                font,
                fg,
            );
            let cx = rect.max.x - 10.0 * zoom;
            let cy = rect.center().y;
            let s = (3.5 * zoom).clamp(2.5, 6.0);
            let arrow_stroke = Stroke::new((1.4_f32 * zoom).clamp(1.0, 2.4), muted);
            painter.line_segment(
                [Pos2::new(cx - s, cy - s * 0.4), Pos2::new(cx, cy + s * 0.5)],
                arrow_stroke,
            );
            painter.line_segment(
                [Pos2::new(cx, cy + s * 0.5), Pos2::new(cx + s, cy - s * 0.4)],
                arrow_stroke,
            );
        }
        WidgetKind::Slider => {
            let cy = rect.center().y;
            let track_h = (4.0 * zoom).clamp(2.0, 8.0);
            let track = Rect::from_min_size(
                Pos2::new(rect.min.x + 6.0 * zoom, cy - track_h * 0.5),
                Vec2::new((rect.width() - 12.0 * zoom).max(8.0), track_h),
            );
            painter.rect_filled(track, CornerRadius::same(2), Color32::from_rgb(56, 62, 74));
            let ratio = node.normalized_value_ratio();
            let fill =
                Rect::from_min_size(track.min, Vec2::new(track.width() * ratio, track.height()));
            painter.rect_filled(fill, CornerRadius::same(2), accent);
            let thumb_x = track.min.x + track.width() * ratio;
            painter.circle_filled(
                Pos2::new(thumb_x, cy),
                (7.0 * zoom).clamp(4.0, 12.0),
                Color32::WHITE,
            );
            painter.circle_stroke(
                Pos2::new(thumb_x, cy),
                (7.0 * zoom).clamp(4.0, 12.0),
                Stroke::new(1.5_f32, accent),
            );
        }
        WidgetKind::ProgressBar => {
            let track_bg = match theme_mode {
                ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(24, 28, 36),
                ThemeMode::Light => Color32::from_rgb(218, 224, 234),
            };
            painter.rect_filled(
                rect,
                CornerRadius::same(4),
                apply_alpha(track_bg, alpha_scale),
            );
            let fill_ratio = node.normalized_value_ratio();
            if fill_ratio > 0.0 {
                let fill_rect = Rect::from_min_size(
                    rect.min,
                    Vec2::new(rect.width() * fill_ratio, rect.height()),
                );
                let fill_col = node.style.background.map(color32).unwrap_or(accent);
                painter.rect_filled(
                    fill_rect,
                    CornerRadius::same(4),
                    apply_alpha(fill_col, alpha_scale),
                );
            }
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, Color32::from_rgb(80, 90, 108)),
                StrokeKind::Inside,
            );
        }
        WidgetKind::ListBox => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let row_h = (20.0 * zoom).clamp(12.0, 32.0);
            for (idx, item) in node.items.iter().enumerate() {
                let y = rect.min.y + 4.0 * zoom + idx as f32 * row_h;
                if y + row_h > rect.max.y {
                    break;
                }
                if idx == node.selected_index {
                    let row_r = Rect::from_min_size(
                        Pos2::new(rect.min.x + 2.0, y),
                        Vec2::new((rect.width() - 4.0).max(4.0), row_h),
                    );
                    painter.rect_filled(
                        row_r,
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(86, 156, 214, 60),
                    );
                }
                painter.text(
                    Pos2::new(rect.min.x + 8.0 * zoom, y + row_h * 0.5),
                    Align2::LEFT_CENTER,
                    item,
                    FontId::proportional((12.0 * zoom).clamp(8.0, 20.0)),
                    fg,
                );
            }
        }
        WidgetKind::TreeView => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(20, 23, 30),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(96, 106, 126)),
                StrokeKind::Inside,
            );
            let row_h = (20.0 * zoom).clamp(12.0, 32.0);
            for (idx, item) in node.items.iter().enumerate() {
                let y = rect.min.y + 4.0 * zoom + idx as f32 * row_h;
                if y + row_h > rect.max.y {
                    break;
                }
                if idx == node.selected_index {
                    let row_r = Rect::from_min_size(
                        Pos2::new(rect.min.x + 2.0, y),
                        Vec2::new((rect.width() - 4.0).max(4.0), row_h),
                    );
                    painter.rect_filled(
                        row_r,
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(86, 156, 214, 60),
                    );
                }
                let is_child = item.starts_with("  ");
                let prefix = if is_child { "  └ " } else { "▾ " };
                let label = format!("{prefix}{}", item.trim());
                painter.text(
                    Pos2::new(rect.min.x + 8.0 * zoom, y + row_h * 0.5),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional((12.0 * zoom).clamp(8.0, 20.0)),
                    fg,
                );
            }
        }
        WidgetKind::StatusBar => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(34, 39, 50),
                        ThemeMode::Light => Color32::from_rgb(228, 232, 240),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(2), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, Color32::from_rgb(76, 86, 104)),
                StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(rect.min.x + 8.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                &node.text,
                FontId::proportional((11.5 * zoom).clamp(8.0, 18.0)),
                muted,
            );
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let is_menu = node.kind == WidgetKind::MenuBar;
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => {
                            if is_menu {
                                Color32::from_rgb(30, 35, 46)
                            } else {
                                Color32::from_rgb(38, 44, 58)
                            }
                        }
                        ThemeMode::Light => Color32::from_rgb(232, 236, 244),
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(3), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, Color32::from_rgb(76, 86, 104)),
                StrokeKind::Inside,
            );
            let mut cursor_x = rect.min.x + 8.0 * zoom;
            let items: Vec<&str> = if node.items.is_empty() {
                if is_menu {
                    vec!["File", "Edit", "View", "Help"]
                } else {
                    vec!["New", "Open", "Save", "Run"]
                }
            } else {
                node.items.iter().map(String::as_str).collect()
            };
            let font = FontId::proportional((11.5 * zoom).clamp(8.0, 18.0));
            for item in items {
                let galley = painter.layout_no_wrap(item.to_string(), font.clone(), fg);
                let pill_w = galley.size().x + if is_menu { 10.0 } else { 14.0 } * zoom;
                if cursor_x + pill_w > rect.max.x - 4.0 {
                    break;
                }
                if !is_menu {
                    let pill = Rect::from_min_size(
                        Pos2::new(cursor_x, rect.min.y + 4.0 * zoom),
                        Vec2::new(pill_w, (rect.height() - 8.0 * zoom).max(12.0)),
                    );
                    painter.rect_filled(
                        pill,
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(120, 140, 170, 45),
                    );
                    painter.rect_stroke(
                        pill,
                        CornerRadius::same(3),
                        Stroke::new(1.0_f32, Color32::from_rgb(90, 105, 130)),
                        StrokeKind::Inside,
                    );
                }
                painter.galley(
                    Pos2::new(
                        cursor_x + if is_menu { 4.0 } else { 7.0 } * zoom,
                        rect.center().y - galley.size().y * 0.5,
                    ),
                    galley,
                    fg,
                );
                cursor_x += pill_w + 6.0 * zoom;
            }
        }
        WidgetKind::Card => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(36, 42, 54),
                        ThemeMode::Light => Color32::from_rgb(252, 253, 255),
                    }),
                alpha_scale,
            );
            let shadow = rect.translate(Vec2::new(0.0, 3.0 * zoom));
            painter.rect_filled(
                shadow,
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(0, 0, 0, 55),
            );
            painter.rect_filled(rect, CornerRadius::same(8), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, Color32::from_rgb(84, 98, 122)),
                StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(rect.min.x + 12.0 * zoom, rect.min.y + 16.0 * zoom),
                Align2::LEFT_CENTER,
                &node.text,
                FontId::proportional((13.0 * zoom).clamp(9.0, 20.0)),
                fg,
            );
            let div_y = rect.min.y + 29.0 * zoom;
            if div_y < rect.max.y {
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x + 8.0 * zoom, div_y),
                        Pos2::new(rect.max.x - 8.0 * zoom, div_y),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(120, 136, 162, 65)),
                );
            }
        }
        WidgetKind::Icon => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| Color32::from_rgba_unmultiplied(59, 130, 246, 40)),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(6), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, accent),
                StrokeKind::Inside,
            );
            let icon_lbl = if node.icon_name.is_empty() {
                node.text.as_str()
            } else {
                node.icon_name.as_str()
            };
            let badge: String = icon_lbl.chars().take(4).collect();
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                badge.to_ascii_uppercase(),
                FontId::monospace((9.5 * zoom).clamp(7.0, 15.0)),
                fg,
            );
        }
        WidgetKind::DataGrid => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(24, 28, 37),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(4), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, Color32::from_rgb(80, 92, 112)),
                StrokeKind::Inside,
            );
            let hdr_h = (24.0 * zoom).min(rect.height());
            let hdr_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), hdr_h));
            painter.rect_filled(
                hdr_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(59, 130, 246, 52),
            );
            let cols: Vec<&str> = if node.columns.is_empty() {
                vec!["ID", "Name", "Status"]
            } else {
                node.columns.iter().map(String::as_str).collect()
            };
            let col_w = rect.width() / (cols.len().max(1) as f32);
            let cell_font = FontId::proportional((10.5 * zoom).clamp(7.5, 16.0));
            for (ci, col) in cols.iter().enumerate() {
                painter.text(
                    Pos2::new(
                        rect.min.x + (ci as f32) * col_w + 6.0 * zoom,
                        hdr_rect.center().y,
                    ),
                    Align2::LEFT_CENTER,
                    *col,
                    cell_font.clone(),
                    fg,
                );
            }
            let row_h = (20.0 * zoom).max(12.0);
            for (ri, row) in node.rows.iter().enumerate() {
                let ry = rect.min.y + hdr_h + (ri as f32) * row_h;
                if ry + row_h * 0.5 > rect.max.y {
                    break;
                }
                if ri % 2 == 1 {
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 1.0, ry),
                            Vec2::new((rect.width() - 2.0).max(1.0), row_h),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(120, 140, 175, 18),
                    );
                }
                for (ci, cell) in row.iter().take(cols.len()).enumerate() {
                    painter.text(
                        Pos2::new(
                            rect.min.x + (ci as f32) * col_w + 6.0 * zoom,
                            ry + row_h * 0.5,
                        ),
                        Align2::LEFT_CENTER,
                        cell,
                        cell_font.clone(),
                        muted,
                    );
                }
            }
        }
        WidgetKind::Chart => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark | ThemeMode::HighContrast => Color32::from_rgb(24, 28, 37),
                        ThemeMode::Light => Color32::WHITE,
                    }),
                alpha_scale,
            );
            painter.rect_filled(rect, CornerRadius::same(6), bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, Color32::from_rgb(80, 92, 112)),
                StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(rect.min.x + 10.0 * zoom, rect.min.y + 14.0 * zoom),
                Align2::LEFT_CENTER,
                format!("{} ({})", node.text, node.chart_kind.label()),
                FontId::proportional((11.5 * zoom).clamp(8.0, 16.0)),
                fg,
            );
            let series = node.chart_series();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
            let plot = Rect::from_min_max(
                Pos2::new(rect.min.x + 12.0 * zoom, rect.min.y + 28.0 * zoom),
                Pos2::new(rect.max.x - 12.0 * zoom, rect.max.y - 18.0 * zoom),
            );
            if plot.width() > 16.0 && plot.height() > 16.0 {
                let slot_w = plot.width() / (series.len().max(1) as f32);
                let mut pts = Vec::with_capacity(series.len());
                for (idx, (lbl, val)) in series.iter().enumerate() {
                    let frac = (val / max_v).clamp(0.05, 1.0);
                    let bh = plot.height() * frac;
                    let cx = plot.min.x + (idx as f32 + 0.5) * slot_w;
                    let top_y = plot.max.y - bh;
                    pts.push(Pos2::new(cx, top_y));
                    if matches!(
                        node.chart_kind,
                        ide_designer::ChartKind::Bar | ide_designer::ChartKind::Pie
                    ) {
                        let bw = (slot_w * 0.62).max(4.0);
                        let bar_rect = Rect::from_min_max(
                            Pos2::new(cx - bw * 0.5, top_y),
                            Pos2::new(cx + bw * 0.5, plot.max.y),
                        );
                        painter.rect_filled(bar_rect, CornerRadius::same(2), accent);
                    }
                    painter.text(
                        Pos2::new(cx, rect.max.y - 8.0 * zoom),
                        Align2::CENTER_CENTER,
                        lbl,
                        FontId::proportional((9.0 * zoom).clamp(7.0, 13.0)),
                        muted,
                    );
                }
                if node.chart_kind == ide_designer::ChartKind::Line && pts.len() >= 2 {
                    for win in pts.windows(2) {
                        painter.line_segment([win[0], win[1]], Stroke::new(2.0 * zoom, accent));
                    }
                    for p in pts {
                        painter.circle_filled(p, (3.5 * zoom).max(2.0), accent);
                    }
                }
            }
        }
        WidgetKind::Window => {}
    }

    if doc.is_selected(&node.id) {
        painter.text(
            Pos2::new(rect.min.x, rect.min.y - 3.0),
            Align2::LEFT_BOTTOM,
            &node.id,
            FontId::monospace(11.5),
            accent,
        );
    }

    for child in &node.children {
        paint_widget_recursive(
            painter,
            child,
            layout_rects,
            zoom,
            to_screen,
            doc,
            theme_mode,
            palette,
        );
    }
}

fn handle_screen_rect(rect: Rect, handle: ResizeHandle) -> Rect {
    let (u, v) = handle.normalized_pos();
    let center = Pos2::new(
        rect.min.x + rect.width() * u,
        rect.min.y + rect.height() * v,
    );
    Rect::from_center_size(center, Vec2::splat(HANDLE_SIZE))
}

fn hit_test_resize_handle(rect: Rect, pointer: Pos2, is_root: bool) -> Option<ResizeHandle> {
    for handle in ResizeHandle::ALL {
        if is_root
            && !matches!(
                handle,
                ResizeHandle::East | ResizeHandle::South | ResizeHandle::SouthEast
            )
        {
            continue;
        }
        if handle_screen_rect(rect, handle)
            .expand(3.0)
            .contains(pointer)
        {
            return Some(handle);
        }
    }
    None
}

fn resize_cursor_icon(handle: ResizeHandle) -> CursorIcon {
    match handle {
        ResizeHandle::NorthWest | ResizeHandle::SouthEast => CursorIcon::ResizeNwSe,
        ResizeHandle::NorthEast | ResizeHandle::SouthWest => CursorIcon::ResizeNeSw,
        ResizeHandle::North | ResizeHandle::South => CursorIcon::ResizeVertical,
        ResizeHandle::East | ResizeHandle::West => CursorIcon::ResizeHorizontal,
    }
}

fn primary_event_for_kind(kind: WidgetKind) -> Option<(&'static str, &'static str)> {
    match kind {
        WidgetKind::Button
        | WidgetKind::LinkButton
        | WidgetKind::Label
        | WidgetKind::Image
        | WidgetKind::Panel
        | WidgetKind::StackPanel
        | WidgetKind::Grid
        | WidgetKind::GroupBox
        | WidgetKind::ScrollViewer
        | WidgetKind::Card
        | WidgetKind::Icon
        | WidgetKind::Chart => Some(("on_click", "Click")),
        WidgetKind::TextBox | WidgetKind::TextArea | WidgetKind::PasswordBox => {
            Some(("on_text_changed", "TextChanged"))
        }
        WidgetKind::CheckBox
        | WidgetKind::RadioButton
        | WidgetKind::ToggleSwitch
        | WidgetKind::ToggleButton => Some(("on_checked_changed", "CheckedChanged")),
        WidgetKind::ComboBox
        | WidgetKind::ListBox
        | WidgetKind::DataGrid
        | WidgetKind::TabControl
        | WidgetKind::TreeView => Some(("on_selection_changed", "SelectionChanged")),
        WidgetKind::Slider | WidgetKind::NumericUpDown => {
            Some(("on_value_changed", "ValueChanged"))
        }
        WidgetKind::DatePicker => Some(("on_date_changed", "DateChanged")),
        WidgetKind::MenuBar | WidgetKind::ToolBar => Some(("on_click", "Click")),
        WidgetKind::Window
        | WidgetKind::ProgressBar
        | WidgetKind::Separator
        | WidgetKind::StatusBar => None,
    }
}

fn apply_alpha(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * factor).round() as u8)
}

fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
