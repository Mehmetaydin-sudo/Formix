use crate::panels::editor::CenterMode;
use egui::{Color32, RichText, ScrollArea, Ui};
use ide_core::{ProfileRegistry, ThemePalette, UiLanguage};
use ide_designer::{
    default_event_handler_name, DesignerDocument, DockMode, Orientation, WidgetKind,
};
use ide_editor::EditorTab;

#[derive(Debug, Default)]
pub struct InspectorPanelState {
    id_buffer: String,
    id_buffer_for: Option<String>,
    id_error: Option<String>,
    custom_event_key: String,
    custom_event_handler: String,
    new_model_field_name: String,
    new_model_field_type: ide_designer::ModelFieldType,
    new_model_field_default: String,
}

#[allow(clippy::too_many_arguments)]
pub fn render_inspector_panel(
    ui: &mut Ui,
    state: &mut InspectorPanelState,
    center_mode: CenterMode,
    active_tab: Option<&EditorTab>,
    designer_doc: Option<&mut DesignerDocument>,
    profiles: &ProfileRegistry,
    lang: UiLanguage,
    palette: &ThemePalette,
) {
    let muted = color32(palette.text_muted);
    let accent = color32(palette.accent);
    let err_col = color32(palette.error_color);

    ui.label(RichText::new(lang.t("Properties Inspector", "Özellikler Paneli")).strong());
    ui.separator();

    ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| match center_mode {
            CenterMode::Designer => {
                if let Some(doc) = designer_doc {
                    render_designer_properties(ui, state, doc, lang, muted, accent, err_col);
                } else {
                    ui.label(
                        RichText::new(lang.t(
                            "No form open. Open or create a .uidesign.json file to edit properties.",
                            "Açık form yok. Özellikleri düzenlemek için bir .uidesign.json dosyası açın veya oluşturun.",
                        ))
                        .small()
                        .italics()
                        .color(muted),
                    );
                }
            }
            CenterMode::Code => {
                render_code_document_properties(ui, active_tab, profiles, lang, muted, accent);
            }
        });
}

fn render_designer_properties(
    ui: &mut Ui,
    state: &mut InspectorPanelState,
    doc: &mut DesignerDocument,
    lang: UiLanguage,
    muted: Color32,
    accent: Color32,
    err_col: Color32,
) {
    let Some(sel_id) = doc.selected_id.clone() else {
        ui.label(
            RichText::new(lang.t(
                "Select a widget on the canvas to edit its properties.",
                "Özelliklerini düzenlemek için tuvalden bir bileşen seçin.",
            ))
            .small()
            .italics()
            .color(muted),
        );
        return;
    };

    if state.id_buffer_for.as_deref() != Some(sel_id.as_str()) {
        state.id_buffer = sel_id.clone();
        state.id_buffer_for = Some(sel_id.clone());
        state.id_error = None;
    }

    let is_root = sel_id == doc.design.root.id;
    let Some(kind) = doc.find_widget(&sel_id).map(|w| w.kind) else {
        return;
    };

    // --- 1. Identity ---
    ui.label(RichText::new(lang.t("Identity", "Kimlik")).strong());
    ui.add_space(4.0);
    egui::Grid::new("widget_identity_grid")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(RichText::new(lang.t("Type", "Tür")).small().color(muted));
            ui.label(RichText::new(kind.display_name()).small().color(accent));
            ui.end_row();

            ui.label(
                RichText::new(lang.t("ID", "Kimlik (ID)"))
                    .small()
                    .color(muted),
            );
            ui.horizontal(|ui| {
                let resp =
                    ui.add(egui::TextEdit::singleline(&mut state.id_buffer).desired_width(110.0));
                let apply = ui.small_button(lang.t("Set", "Uygula")).clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if apply {
                    match doc.rename_widget_id(&sel_id, &state.id_buffer) {
                        Ok(()) => {
                            state.id_buffer_for = doc.selected_id.clone();
                            state.id_error = None;
                        }
                        Err(err) => {
                            state.id_error = Some(err.to_string());
                        }
                    }
                }
            });
            ui.end_row();

            if !is_root {
                ui.label(
                    RichText::new(lang.t("Bind Field", "Veri Alanı"))
                        .small()
                        .color(muted),
                );
                let mut bind_changed = false;
                if let Some(w) = doc.find_widget_mut(&sel_id) {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut w.bind_field)
                                .desired_width(130.0)
                                .hint_text("model.field"),
                        )
                        .changed()
                    {
                        bind_changed = true;
                    }
                }
                if bind_changed {
                    doc.mark_dirty();
                }
                ui.end_row();
            }
        });

    if let Some(err) = &state.id_error {
        ui.label(RichText::new(err).small().color(err_col));
    }

    // --- 2. Form Settings (when root Window is selected) ---
    if is_root {
        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new(lang.t("Form Settings", "Form Ayarları")).strong());
        ui.add_space(4.0);
        egui::Grid::new("form_settings_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.t("Form Name", "Form Adı"))
                        .small()
                        .color(muted),
                );
                if ui
                    .add(egui::TextEdit::singleline(&mut doc.design.name).desired_width(140.0))
                    .changed()
                {
                    doc.mark_dirty();
                }
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Grid Size", "Izgara Boyutu"))
                        .small()
                        .color(muted),
                );
                if ui
                    .add(
                        egui::DragValue::new(&mut doc.design.grid_size)
                            .range(2.0..=32.0)
                            .speed(1.0)
                            .suffix(" px"),
                    )
                    .changed()
                {
                    doc.mark_dirty();
                }
                ui.end_row();
            });

        // --- 2b. Design Tokens (Global Theme Palette) ---
        ui.add_space(6.0);
        egui::CollapsingHeader::new(
            RichText::new(lang.t("🎨 Design Tokens", "🎨 Tasarım Token'ları")).strong(),
        )
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.small_button(lang.t("Dark Preset", "Koyu")).clicked() {
                    doc.design.tokens = ide_designer::DesignTokens::dark_preset();
                    doc.mark_dirty();
                }
                if ui.small_button(lang.t("Light Preset", "Açık")).clicked() {
                    doc.design.tokens = ide_designer::DesignTokens::light_preset();
                    doc.mark_dirty();
                }
            });
            egui::Grid::new("design_tokens_grid")
                .num_columns(2)
                .spacing([10.0, 5.0])
                .show(ui, |ui| {
                    let t = &mut doc.design.tokens;
                    let mut changed = false;
                    ui.label(
                        RichText::new(lang.t("Primary", "Ana Renk"))
                            .small()
                            .color(muted),
                    );
                    changed |= ui.color_edit_button_srgb(&mut t.primary_color).changed();
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Surface", "Yüzey"))
                            .small()
                            .color(muted),
                    );
                    changed |= ui.color_edit_button_srgb(&mut t.surface_color).changed();
                    ui.end_row();

                    ui.label(RichText::new(lang.t("Text", "Metin")).small().color(muted));
                    changed |= ui.color_edit_button_srgb(&mut t.text_color).changed();
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Accent", "Vurgu"))
                            .small()
                            .color(muted),
                    );
                    changed |= ui.color_edit_button_srgb(&mut t.accent_color).changed();
                    ui.end_row();

                    ui.label(RichText::new(lang.t("Danger", "Hata")).small().color(muted));
                    changed |= ui.color_edit_button_srgb(&mut t.danger_color).changed();
                    ui.end_row();

                    ui.label(RichText::new(lang.t("Radius", "Köşe")).small().color(muted));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut t.border_radius)
                                .range(0.0..=24.0)
                                .suffix("px"),
                        )
                        .changed();
                    ui.end_row();

                    if changed {
                        doc.mark_dirty();
                    }
                });
        });

        // --- 2c. Data Model (`model_fields`) ---
        ui.add_space(4.0);
        egui::CollapsingHeader::new(
            RichText::new(format!(
                "📦 {} ({})",
                lang.t("Data Model", "Veri Modeli"),
                doc.design.model_fields.len()
            ))
            .strong(),
        )
        .default_open(false)
        .show(ui, |ui| {
            let mut remove_idx = None;
            for (idx, field) in doc.design.model_fields.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} : {:?}", field.name, field.field_type))
                            .monospace()
                            .small()
                            .color(accent),
                    );
                    if !field.default_value.is_empty() {
                        ui.label(
                            RichText::new(format!("= {}", field.default_value))
                                .small()
                                .color(muted),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                });
            }
            if let Some(idx) = remove_idx {
                doc.design.model_fields.remove(idx);
                doc.mark_dirty();
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_model_field_name)
                        .desired_width(82.0)
                        .hint_text(lang.t("field_name", "alan_adi")),
                );
                egui::ComboBox::from_id_salt("new_model_field_type_combo")
                    .width(58.0)
                    .selected_text(format!("{:?}", state.new_model_field_type))
                    .show_ui(ui, |ui| {
                        for ft in [
                            ide_designer::ModelFieldType::String,
                            ide_designer::ModelFieldType::Int,
                            ide_designer::ModelFieldType::Float,
                            ide_designer::ModelFieldType::Bool,
                        ] {
                            ui.selectable_value(
                                &mut state.new_model_field_type,
                                ft,
                                format!("{ft:?}"),
                            );
                        }
                    });
                if ui.small_button("+").clicked() {
                    let clean = state.new_model_field_name.trim().to_string();
                    if !clean.is_empty() && !doc.design.model_fields.iter().any(|f| f.name == clean)
                    {
                        doc.design.model_fields.push(ide_designer::ModelField {
                            name: clean,
                            field_type: state.new_model_field_type,
                            default_value: state.new_model_field_default.clone(),
                        });
                        state.new_model_field_name.clear();
                        state.new_model_field_default.clear();
                        doc.mark_dirty();
                    }
                }
            });
        });
    }

    // --- 3. Layout (X, Y, Width, Height + Alignment) ---
    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new(lang.t("Layout", "Yerleşim")).strong());
    ui.add_space(4.0);

    let (min_w, min_h) = kind.min_size();
    let mut geometry_changed = false;
    if let Some(widget) = doc.find_widget_mut(&sel_id) {
        egui::Grid::new("widget_layout_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                if !is_root {
                    ui.label(RichText::new("X").small().color(muted));
                    if ui
                        .add(
                            egui::DragValue::new(&mut widget.x)
                                .range(0.0..=4000.0)
                                .speed(1.0),
                        )
                        .changed()
                    {
                        geometry_changed = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Y").small().color(muted));
                    if ui
                        .add(
                            egui::DragValue::new(&mut widget.y)
                                .range(0.0..=4000.0)
                                .speed(1.0),
                        )
                        .changed()
                    {
                        geometry_changed = true;
                    }
                    ui.end_row();
                }

                ui.label(
                    RichText::new(lang.t("Width", "Genişlik"))
                        .small()
                        .color(muted),
                );
                if ui
                    .add(
                        egui::DragValue::new(&mut widget.width)
                            .range(min_w..=4000.0)
                            .speed(1.0),
                    )
                    .changed()
                {
                    geometry_changed = true;
                }
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Height", "Yükseklik"))
                        .small()
                        .color(muted),
                );
                if ui
                    .add(
                        egui::DragValue::new(&mut widget.height)
                            .range(min_h..=4000.0)
                            .speed(1.0),
                    )
                    .changed()
                {
                    geometry_changed = true;
                }
                ui.end_row();
            });
    }
    if geometry_changed {
        doc.mark_dirty();
    }

    if !is_root {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(lang.t("Center H", "Yatay Ortala"))
                .clicked()
            {
                doc.center_selected_horizontally();
            }
            if ui.small_button(lang.t("Front", "Öne Al")).clicked() {
                doc.bring_selected_to_front();
            }
            if ui.small_button(lang.t("Back", "Arkaya Al")).clicked() {
                doc.send_selected_to_back();
            }
        });
    }

    // --- 4. Content & Appearance ---
    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new(lang.t("Appearance & Content", "Görünüm ve İçerik")).strong());
    ui.add_space(4.0);

    let mut content_changed = false;
    if let Some(widget) = doc.find_widget_mut(&sel_id) {
        egui::Grid::new("widget_appearance_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new(lang.t("Text", "Metin")).small().color(muted));
                if ui
                    .add(egui::TextEdit::singleline(&mut widget.text).desired_width(140.0))
                    .changed()
                {
                    content_changed = true;
                }
                ui.end_row();

                if matches!(
                    widget.kind,
                    WidgetKind::TextBox
                        | WidgetKind::TextArea
                        | WidgetKind::PasswordBox
                        | WidgetKind::LinkButton
                ) {
                    let ph_label = if widget.kind == WidgetKind::LinkButton {
                        lang.t("Target URL", "Hedef URL")
                    } else {
                        lang.t("Placeholder", "Yer Tutucu")
                    };
                    ui.label(RichText::new(ph_label).small().color(muted));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut widget.placeholder)
                                .desired_width(140.0),
                        )
                        .changed()
                    {
                        content_changed = true;
                    }
                    ui.end_row();
                }

                if matches!(
                    widget.kind,
                    WidgetKind::CheckBox
                        | WidgetKind::RadioButton
                        | WidgetKind::ToggleSwitch
                        | WidgetKind::ToggleButton
                ) {
                    ui.label(
                        RichText::new(lang.t("Checked", "İşaretli"))
                            .small()
                            .color(muted),
                    );
                    if ui.checkbox(&mut widget.checked, "").changed() {
                        content_changed = true;
                    }
                    ui.end_row();
                }

                if matches!(
                    widget.kind,
                    WidgetKind::ProgressBar | WidgetKind::Slider | WidgetKind::NumericUpDown
                ) {
                    ui.label(
                        RichText::new(lang.t("Min / Max", "Min / Maks"))
                            .small()
                            .color(muted),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::DragValue::new(&mut widget.min_value).speed(1.0))
                            .changed()
                        {
                            content_changed = true;
                        }
                        if ui
                            .add(egui::DragValue::new(&mut widget.max_value).speed(1.0))
                            .changed()
                        {
                            content_changed = true;
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new(lang.t("Value", "Değer")).small().color(muted));
                    let lo = widget.min_value;
                    let hi = widget.max_value.max(lo + 1.0);
                    if ui
                        .add(egui::Slider::new(&mut widget.value, lo..=hi).show_value(true))
                        .changed()
                    {
                        widget.progress = widget.normalized_value_ratio();
                        content_changed = true;
                    }
                    ui.end_row();
                }

                if matches!(
                    widget.kind,
                    WidgetKind::ComboBox
                        | WidgetKind::ListBox
                        | WidgetKind::TabControl
                        | WidgetKind::TreeView
                ) {
                    let items_label = if widget.kind == WidgetKind::TabControl {
                        lang.t("Tabs", "Sekmeler")
                    } else {
                        lang.t("Items", "Öğeler")
                    };
                    ui.label(RichText::new(items_label).small().color(muted));
                    let mut joined = widget.items.join(", ");
                    if ui
                        .add(egui::TextEdit::singleline(&mut joined).desired_width(140.0))
                        .changed()
                    {
                        widget.items = joined
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        content_changed = true;
                    }
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Selected", "Seçili"))
                            .small()
                            .color(muted),
                    );
                    let max_idx = widget.items.len().saturating_sub(1);
                    if ui
                        .add(egui::DragValue::new(&mut widget.selected_index).range(0..=max_idx))
                        .changed()
                    {
                        content_changed = true;
                    }
                    ui.end_row();
                }

                if widget.kind == WidgetKind::StackPanel {
                    ui.label(
                        RichText::new(lang.t("Orientation", "Yön"))
                            .small()
                            .color(muted),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_value(
                                &mut widget.layout_props.stack_panel.orientation,
                                Orientation::Vertical,
                                lang.t("V", "D"),
                            )
                            .on_hover_text(lang.t("Vertical", "Dikey"))
                            .changed()
                        {
                            content_changed = true;
                        }
                        if ui
                            .selectable_value(
                                &mut widget.layout_props.stack_panel.orientation,
                                Orientation::Horizontal,
                                lang.t("H", "Y"),
                            )
                            .on_hover_text(lang.t("Horizontal", "Yatay"))
                            .changed()
                        {
                            content_changed = true;
                        }
                    });
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Spacing / Pad", "Aralık / Dolgu"))
                            .small()
                            .color(muted),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::DragValue::new(&mut widget.layout_props.stack_panel.spacing)
                                    .range(0.0..=64.0),
                            )
                            .changed()
                        {
                            content_changed = true;
                        }
                        if ui
                            .add(
                                egui::DragValue::new(&mut widget.layout_props.stack_panel.padding)
                                    .range(0.0..=64.0),
                            )
                            .changed()
                        {
                            content_changed = true;
                        }
                    });
                    ui.end_row();
                }

                if widget.kind == WidgetKind::Grid {
                    ui.label(
                        RichText::new(lang.t("Rows", "Satırlar"))
                            .small()
                            .color(muted),
                    );
                    let mut rows_str = widget.layout_props.grid.rows.join(", ");
                    if ui
                        .add(egui::TextEdit::singleline(&mut rows_str).desired_width(140.0))
                        .changed()
                    {
                        widget.layout_props.grid.rows = rows_str
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        content_changed = true;
                    }
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Columns", "Sütunlar"))
                            .small()
                            .color(muted),
                    );
                    let mut cols_str = widget.layout_props.grid.columns.join(", ");
                    if ui
                        .add(egui::TextEdit::singleline(&mut cols_str).desired_width(140.0))
                        .changed()
                    {
                        widget.layout_props.grid.columns = cols_str
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        content_changed = true;
                    }
                    ui.end_row();
                }

                if !is_root {
                    ui.label(
                        RichText::new(lang.t("Dock", "Yaslama"))
                            .small()
                            .color(muted),
                    );
                    egui::ComboBox::from_id_salt("widget_dock_combo")
                        .width(100.0)
                        .selected_text(dock_mode_label(widget.layout_props.dock, lang))
                        .show_ui(ui, |ui| {
                            for mode in DockMode::ALL {
                                if ui
                                    .selectable_value(
                                        &mut widget.layout_props.dock,
                                        mode,
                                        dock_mode_label(mode, lang),
                                    )
                                    .changed()
                                {
                                    content_changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Anchor", "Sabitleme"))
                            .small()
                            .color(muted),
                    );
                    ui.horizontal(|ui| {
                        content_changed |= ui
                            .checkbox(&mut widget.layout_props.anchor.left, lang.t("L", "Sol"))
                            .changed();
                        content_changed |= ui
                            .checkbox(&mut widget.layout_props.anchor.top, lang.t("T", "Üst"))
                            .changed();
                        content_changed |= ui
                            .checkbox(&mut widget.layout_props.anchor.right, lang.t("R", "Sağ"))
                            .changed();
                        content_changed |= ui
                            .checkbox(&mut widget.layout_props.anchor.bottom, lang.t("B", "Alt"))
                            .changed();
                    });
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Grid Row/Col", "Izgara Sat/Süt"))
                            .small()
                            .color(muted),
                    );
                    ui.horizontal(|ui| {
                        content_changed |= ui
                            .add(
                                egui::DragValue::new(&mut widget.layout_props.grid_row)
                                    .range(0..=16),
                            )
                            .changed();
                        content_changed |= ui
                            .add(
                                egui::DragValue::new(&mut widget.layout_props.grid_col)
                                    .range(0..=16),
                            )
                            .changed();
                    });
                    ui.end_row();
                }

                ui.label(
                    RichText::new(lang.t("Font Size", "Yazı Boyutu"))
                        .small()
                        .color(muted),
                );
                if ui
                    .add(
                        egui::DragValue::new(&mut widget.style.font_size)
                            .range(8.0..=48.0)
                            .speed(0.5),
                    )
                    .changed()
                {
                    content_changed = true;
                }
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Enabled", "Etkin"))
                        .small()
                        .color(muted),
                );
                if ui.checkbox(&mut widget.style.enabled, "").changed() {
                    content_changed = true;
                }
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Visible", "Görünür"))
                        .small()
                        .color(muted),
                );
                if ui.checkbox(&mut widget.style.visible, "").changed() {
                    content_changed = true;
                }
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Background", "Arka Plan"))
                        .small()
                        .color(muted),
                );
                ui.horizontal(|ui| {
                    let mut has_bg = widget.style.background.is_some();
                    if ui.checkbox(&mut has_bg, "").changed() {
                        widget.style.background = if has_bg { Some([56, 68, 88]) } else { None };
                        content_changed = true;
                    }
                    if let Some(rgb) = widget.style.background.as_mut() {
                        if ui.color_edit_button_srgb(rgb).changed() {
                            content_changed = true;
                        }
                    }
                });
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Foreground", "Ön Plan"))
                        .small()
                        .color(muted),
                );
                ui.horizontal(|ui| {
                    let mut has_fg = widget.style.foreground.is_some();
                    if ui.checkbox(&mut has_fg, "").changed() {
                        widget.style.foreground = if has_fg { Some([228, 232, 240]) } else { None };
                        content_changed = true;
                    }
                    if let Some(rgb) = widget.style.foreground.as_mut() {
                        if ui.color_edit_button_srgb(rgb).changed() {
                            content_changed = true;
                        }
                    }
                });
                ui.end_row();
            });
    }
    if content_changed {
        doc.mark_dirty();
    }

    // --- 4b. Validation, Accessibility, Layer & Image Asset (for non-root widgets) ---
    if !is_root {
        ui.add_space(6.0);
        egui::CollapsingHeader::new(
            RichText::new(lang.t("Validation & Accessibility", "Doğrulama & Erişilebilirlik"))
                .strong(),
        )
        .default_open(false)
        .show(ui, |ui| {
            let mut extra_changed = false;
            if let Some(widget) = doc.find_widget_mut(&sel_id) {
                egui::Grid::new("widget_validation_grid")
                    .num_columns(2)
                    .spacing([10.0, 5.0])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(lang.t("Locked", "Kilitli"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui.checkbox(&mut widget.locked, "").changed();
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("Tab Order", "Tab Sırası"))
                                .small()
                                .color(muted),
                        );
                        let mut tab_val = widget.tab_index.unwrap_or(0) as i32;
                        if ui
                            .add(egui::DragValue::new(&mut tab_val).range(0..=999))
                            .changed()
                        {
                            widget.tab_index = if tab_val > 0 {
                                Some(tab_val as u32)
                            } else {
                                None
                            };
                            extra_changed = true;
                        }
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("ARIA Label", "Erişim Adı"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut widget.accessible_name)
                                    .desired_width(120.0),
                            )
                            .changed();
                        ui.end_row();

                        if widget.kind == WidgetKind::Image {
                            ui.label(
                                RichText::new(lang.t("Image Path", "Görsel Yolu"))
                                    .small()
                                    .color(muted),
                            );
                            extra_changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut widget.image_path)
                                        .desired_width(120.0)
                                        .hint_text("assets/logo.png"),
                                )
                                .changed();
                            ui.end_row();
                        }

                        ui.label(
                            RichText::new(lang.t("Required", "Zorunlu"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui.checkbox(&mut widget.validation.required, "").changed();
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("Min Len", "Min Uzunluk"))
                                .small()
                                .color(muted),
                        );
                        let mut min_v = widget.validation.min_length.unwrap_or(0) as i32;
                        if ui
                            .add(egui::DragValue::new(&mut min_v).range(0..=512))
                            .changed()
                        {
                            widget.validation.min_length = if min_v > 0 {
                                Some(min_v as usize)
                            } else {
                                None
                            };
                            extra_changed = true;
                        }
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("Pattern", "Regex/Desen"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut widget.validation.pattern)
                                    .desired_width(120.0)
                                    .hint_text("@ or ^[0-9]+$"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("Error Msg", "Hata Mesajı"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut widget.validation.error_message)
                                    .desired_width(120.0),
                            )
                            .changed();
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("Navigate To", "Yönlendir (Form)"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut widget.navigate_to)
                                    .desired_width(120.0)
                                    .hint_text("SettingsForm"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label(
                            RichText::new(lang.t("Hide Compact", "Mobilde Gizle"))
                                .small()
                                .color(muted),
                        );
                        extra_changed |= ui
                            .checkbox(&mut widget.responsive.hide_on_compact, "")
                            .changed();
                        ui.end_row();

                        if widget.kind == WidgetKind::Icon {
                            ui.label(
                                RichText::new(lang.t("Icon Name", "İkon Adı"))
                                    .small()
                                    .color(muted),
                            );
                            egui::ComboBox::from_id_salt("inspector_icon_picker")
                                .width(120.0)
                                .selected_text(if widget.icon_name.is_empty() {
                                    "star"
                                } else {
                                    widget.icon_name.as_str()
                                })
                                .show_ui(ui, |ui| {
                                    for &icon_name in ide_designer::BUILTIN_ICON_NAMES {
                                        if ui
                                            .selectable_label(
                                                widget.icon_name == icon_name,
                                                icon_name,
                                            )
                                            .clicked()
                                        {
                                            widget.icon_name = icon_name.to_string();
                                            widget.text = icon_name.to_string();
                                            extra_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();
                        }

                        if widget.kind == WidgetKind::Chart {
                            ui.label(
                                RichText::new(lang.t("Chart Type", "Grafik Türü"))
                                    .small()
                                    .color(muted),
                            );
                            egui::ComboBox::from_id_salt("inspector_chart_kind")
                                .width(120.0)
                                .selected_text(widget.chart_kind.label())
                                .show_ui(ui, |ui| {
                                    for ck in ide_designer::ChartKind::ALL {
                                        if ui
                                            .selectable_value(
                                                &mut widget.chart_kind,
                                                ck,
                                                ck.label(),
                                            )
                                            .changed()
                                        {
                                            extra_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();
                        }

                        if widget.kind == WidgetKind::DataGrid {
                            ui.label(
                                RichText::new(lang.t("Columns", "Sütunlar"))
                                    .small()
                                    .color(muted),
                            );
                            let mut cols_csv = widget.columns.join(", ");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut cols_csv)
                                        .desired_width(120.0)
                                        .hint_text("ID, Name, Status"),
                                )
                                .changed()
                            {
                                widget.columns = cols_csv
                                    .split(',')
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                extra_changed = true;
                            }
                            ui.end_row();
                        }
                    });
            }
            if extra_changed {
                doc.mark_dirty();
            }
        });
    }

    // --- 5. Events (`events` BTreeMap) ---
    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new(lang.t("Events", "Olaylar")).strong());
    ui.add_space(4.0);

    let mut events_changed = false;
    let supported = kind.supported_events();
    if let Some(widget) = doc.find_widget_mut(&sel_id) {
        let mut all_event_keys: Vec<String> = supported.iter().map(|s| (*s).to_string()).collect();
        for existing_key in widget.events.keys() {
            if !all_event_keys.contains(existing_key) {
                all_event_keys.push(existing_key.clone());
            }
        }

        for event_name in all_event_keys {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&event_name).small().color(muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text(lang.t("Clear event", "Olayı temizle"))
                        .clicked()
                    {
                        widget.events.remove(&event_name);
                        events_changed = true;
                    }
                    if ui
                        .small_button(lang.t("Auto", "Otomatik"))
                        .on_hover_text(lang.t("Generate handler name", "Olay işleyici adı üret"))
                        .clicked()
                    {
                        let auto_name = default_event_handler_name(&widget.id, &event_name);
                        widget.events.insert(event_name.clone(), auto_name);
                        events_changed = true;
                    }
                });
            });

            let mut handler_val = widget.events.get(&event_name).cloned().unwrap_or_default();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut handler_val)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t("Handler function name...", "İşleyici fonksiyon adı...")),
                )
                .changed()
            {
                if handler_val.trim().is_empty() {
                    widget.events.remove(&event_name);
                } else {
                    widget.events.insert(event_name.clone(), handler_val);
                }
                events_changed = true;
            }
            ui.add_space(3.0);
        }

        // Custom event adder
        ui.add_space(4.0);
        ui.label(
            RichText::new(lang.t("Add Custom Event", "Özel Olay Ekle"))
                .small()
                .color(muted),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.custom_event_key)
                    .desired_width(86.0)
                    .hint_text("on_hover"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.custom_event_handler)
                    .desired_width(86.0)
                    .hint_text("OnHover"),
            );
            if ui.small_button("+").clicked() {
                let k = state.custom_event_key.trim().to_string();
                let v = state.custom_event_handler.trim().to_string();
                if !k.is_empty() && !v.is_empty() {
                    widget.events.insert(k, v);
                    state.custom_event_key.clear();
                    state.custom_event_handler.clear();
                    events_changed = true;
                }
            }
        });
    }
    if events_changed {
        doc.mark_dirty();
    }
}

fn render_code_document_properties(
    ui: &mut Ui,
    active_tab: Option<&EditorTab>,
    profiles: &ProfileRegistry,
    lang: UiLanguage,
    muted: Color32,
    accent: Color32,
) {
    if let Some(tab) = active_tab {
        ui.label(
            RichText::new(lang.t("Active Document", "Aktif Belge"))
                .strong()
                .small(),
        );
        ui.add_space(4.0);

        egui::Grid::new("doc_properties_grid")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.t("Title", "Başlık"))
                        .small()
                        .color(muted),
                );
                ui.label(RichText::new(&tab.title).small());
                ui.end_row();

                ui.label(RichText::new(lang.t("Lines", "Satır")).small().color(muted));
                ui.label(RichText::new(tab.line_count().to_string()).small());
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Chars", "Karakter"))
                        .small()
                        .color(muted),
                );
                ui.label(RichText::new(tab.buffer.len_chars().to_string()).small());
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Modified", "Değiştirildi"))
                        .small()
                        .color(muted),
                );
                ui.label(
                    RichText::new(if tab.is_dirty() {
                        lang.t("Yes", "Evet")
                    } else {
                        lang.t("No", "Hayır")
                    })
                    .small(),
                );
                ui.end_row();
            });

        ui.add_space(10.0);
        ui.separator();
        ui.label(
            RichText::new(lang.t("Matched Language Profile", "Eşleşen Dil Profili"))
                .strong()
                .small(),
        );
        ui.add_space(4.0);

        if let Some(profile) = tab.path.as_deref().and_then(|p| profiles.find_for_path(p)) {
            egui::Grid::new("profile_properties_grid")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(lang.t("Language", "Dil"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(&profile.name).small().color(accent));
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Extensions", "Uzantılar"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(profile.extensions.join(", ")).small());
                    ui.end_row();

                    ui.label(RichText::new("LSP").small().color(muted));
                    ui.label(RichText::new(&profile.lsp_command).small());
                    ui.end_row();

                    ui.label(RichText::new(lang.t("Build", "Derle")).small().color(muted));
                    ui.label(RichText::new(profile.build_command.as_display_string()).small());
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Run", "Çalıştır"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(profile.run_command.as_display_string()).small());
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Designer", "Tasarımcı"))
                            .small()
                            .color(muted),
                    );
                    ui.label(
                        RichText::new(if profile.supports_designer {
                            lang.t("Supported", "Destekleniyor")
                        } else {
                            lang.t("Disabled", "Devre Dışı")
                        })
                        .small(),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Codegen", "Kod Üretimi"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(&profile.codegen_target).small());
                    ui.end_row();
                });
        } else {
            ui.label(
                RichText::new(lang.t(
                    "No TOML language profile matched this file extension.",
                    "Bu dosya uzantısıyla eşleşen bir TOML dil profili yok.",
                ))
                .small()
                .italics()
                .color(muted),
            );
        }
    } else {
        ui.label(
            RichText::new(lang.t(
                "Select a file or form widget to inspect its properties.",
                "Özelliklerini incelemek için bir dosya veya form bileşeni seçin.",
            ))
            .small()
            .italics()
            .color(muted),
        );
    }

    ui.add_space(12.0);
    ui.separator();
    ui.label(
        RichText::new(lang.t("Loaded Profiles", "Yüklü Profiller"))
            .strong()
            .small(),
    );
    ui.add_space(4.0);
    if profiles.is_empty() {
        ui.label(
            RichText::new(lang.t(
                "No profiles loaded from profiles/*.toml",
                "profiles/*.toml klasöründen profil yüklenmedi",
            ))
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
}

fn dock_mode_label(mode: DockMode, lang: UiLanguage) -> &'static str {
    match mode {
        DockMode::None => lang.t("None", "Yok"),
        DockMode::Top => lang.t("Top", "Üst"),
        DockMode::Bottom => lang.t("Bottom", "Alt"),
        DockMode::Left => lang.t("Left", "Sol"),
        DockMode::Right => lang.t("Right", "Sağ"),
        DockMode::Fill => lang.t("Fill", "Doldur"),
    }
}

fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
