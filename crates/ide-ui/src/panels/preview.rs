use egui::{Color32, CornerRadius, RichText, ScrollArea, Ui};
use ide_core::UiLanguage;
use ide_designer::{FormDesign, Orientation, WidgetKind, WidgetNode};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Simulated UI state inside Live Preview (Ready / Loading / Empty / Error).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PreviewUiState {
    #[default]
    Ready,
    Loading,
    Empty,
    Error,
}

/// Simulated responsive viewport breakpoint inside Live Preview.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PreviewViewport {
    #[default]
    Auto,
    Mobile,
    Tablet,
    Desktop,
}

impl PreviewViewport {
    pub fn width_px(self, form_width: f32) -> f32 {
        match self {
            Self::Auto => form_width,
            Self::Mobile => 390.0,
            Self::Tablet => 768.0,
            Self::Desktop => 1280.0,
        }
    }

    pub fn is_compact(self, form_width: f32) -> bool {
        self.width_px(form_width) <= 600.0
    }
}

/// Runtime state powering Formix's instant zero-compile Live Preview window
/// (including interactive multi-form `navigate_to` routing, responsive breakpoints,
/// i18n locale switching & UI state simulation).
#[derive(Debug, Default)]
pub struct LivePreviewState {
    pub open: bool,
    texts: HashMap<String, String>,
    bools: HashMap<String, bool>,
    numbers: HashMap<String, f32>,
    indices: HashMap<String, usize>,
    event_log: Vec<String>,
    validation_errors: Vec<String>,
    validation_checked: bool,
    nav_stack: Vec<FormDesign>,
    active_override: Option<FormDesign>,
    pending_navigate: Option<String>,
    ui_state: PreviewUiState,
    viewport: PreviewViewport,
    active_locale: Option<String>,
}

impl LivePreviewState {
    /// Resets interactive widget values from the current `FormDesign` and opens the preview.
    pub fn open_for(&mut self, design: &FormDesign) {
        self.nav_stack.clear();
        self.active_override = None;
        self.pending_navigate = None;
        self.reset_runtime_for(design);
        self.open = true;
    }

    fn reset_runtime_for(&mut self, design: &FormDesign) {
        self.texts.clear();
        self.bools.clear();
        self.numbers.clear();
        self.indices.clear();
        self.event_log.clear();
        self.validation_errors.clear();
        self.validation_checked = false;
        self.seed_recursive(&design.root);
    }

    fn trigger_navigation(&mut self, widget_id: &str, route: &str) {
        let clean = route.trim();
        if !clean.is_empty() {
            self.event_log
                .push(format!("↪ {widget_id}.navigate_to → {clean}"));
            if self.event_log.len() > 25 {
                self.event_log.remove(0);
            }
            self.pending_navigate = Some(clean.to_string());
        }
    }

    fn run_validation(&mut self, design: &FormDesign) {
        self.validation_errors.clear();
        self.validation_checked = true;
        self.validate_recursive(&design.root);
    }

    fn validate_recursive(&mut self, node: &WidgetNode) {
        if !node.validation.is_empty() {
            let label = if !node.accessible_name.is_empty() {
                node.accessible_name.as_str()
            } else if !node.placeholder.is_empty() {
                node.placeholder.as_str()
            } else {
                node.id.as_str()
            };
            let text = self.texts.get(&node.id).map(String::as_str).unwrap_or("");
            if let Err(err) = node.validation.validate_text(text, label) {
                self.validation_errors.push(err);
            }
        }
        for child in &node.children {
            self.validate_recursive(child);
        }
    }

    fn collect_bound_values(&self, node: &WidgetNode, out: &mut Vec<(String, String)>) {
        let bind = node
            .bind_field
            .trim()
            .strip_prefix("model.")
            .unwrap_or(node.bind_field.trim());
        if !bind.is_empty() {
            let val = match node.kind {
                WidgetKind::CheckBox
                | WidgetKind::RadioButton
                | WidgetKind::ToggleSwitch
                | WidgetKind::ToggleButton => {
                    format!(
                        "{}",
                        self.bools.get(&node.id).copied().unwrap_or(node.checked)
                    )
                }
                WidgetKind::Slider | WidgetKind::NumericUpDown => {
                    format!(
                        "{:.1}",
                        self.numbers.get(&node.id).copied().unwrap_or(node.value)
                    )
                }
                WidgetKind::ComboBox | WidgetKind::ListBox => {
                    let idx = self
                        .indices
                        .get(&node.id)
                        .copied()
                        .unwrap_or(node.selected_index);
                    node.items
                        .get(idx)
                        .cloned()
                        .unwrap_or_else(|| idx.to_string())
                }
                _ => self
                    .texts
                    .get(&node.id)
                    .cloned()
                    .unwrap_or_else(|| node.text.clone()),
            };
            out.push((bind.to_string(), val));
        }
        for child in &node.children {
            self.collect_bound_values(child, out);
        }
    }

    fn seed_recursive(&mut self, node: &WidgetNode) {
        match node.kind {
            WidgetKind::TextBox
            | WidgetKind::TextArea
            | WidgetKind::PasswordBox
            | WidgetKind::DatePicker => {
                self.texts.insert(node.id.clone(), node.text.clone());
            }
            WidgetKind::CheckBox
            | WidgetKind::RadioButton
            | WidgetKind::ToggleButton
            | WidgetKind::ToggleSwitch => {
                self.bools.insert(node.id.clone(), node.checked);
            }
            WidgetKind::Slider | WidgetKind::NumericUpDown => {
                self.numbers.insert(node.id.clone(), node.value);
            }
            WidgetKind::ComboBox
            | WidgetKind::ListBox
            | WidgetKind::TreeView
            | WidgetKind::TabControl => {
                self.indices.insert(node.id.clone(), node.selected_index);
            }
            _ => {}
        }
        for child in &node.children {
            self.seed_recursive(child);
        }
    }

    fn push_event(&mut self, widget_id: &str, event_key: &str, handler: Option<&String>) {
        let entry = match handler {
            Some(h) if !h.trim().is_empty() => format!("▶ {widget_id}.{event_key} → {h}()"),
            _ => format!("▶ {widget_id}.{event_key}"),
        };
        self.event_log.push(entry);
        if self.event_log.len() > 25 {
            self.event_log.remove(0);
        }
    }
}

pub fn render_live_preview_window(
    ctx: &egui::Context,
    base_design: &FormDesign,
    workspace_forms: &[PathBuf],
    state: &mut LivePreviewState,
    lang: UiLanguage,
) {
    if !state.open {
        return;
    }

    let design = state
        .active_override
        .clone()
        .unwrap_or_else(|| base_design.clone());

    let title = format!(
        "▶ {} — {}",
        lang.t("Live Preview", "Canlı Önizleme"),
        if design.root.text.is_empty() {
            &design.name
        } else {
            &design.root.text
        }
    );

    let mut keep_open = state.open;
    let mut reset_requested = false;
    let mut go_back_requested = false;

    egui::Window::new(title)
        .open(&mut keep_open)
        .resizable(true)
        .default_size([
            design.root.width.clamp(360.0, 920.0),
            (design.root.height + 110.0).clamp(280.0, 720.0),
        ])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if !state.nav_stack.is_empty() {
                    if ui.small_button(lang.t("← Back", "← Geri")).clicked() {
                        go_back_requested = true;
                    }
                    let trail: Vec<&str> = state
                        .nav_stack
                        .iter()
                        .map(|f| f.name.as_str())
                        .chain(std::iter::once(design.name.as_str()))
                        .collect();
                    ui.label(
                        RichText::new(trail.join(" › "))
                            .small()
                            .strong()
                            .color(Color32::from_rgb(96, 165, 250)),
                    );
                } else {
                    ui.label(
                        RichText::new(lang.t(
                            "Interactive runtime preview — click, type, toggle & test events live.",
                            "Etkileşimli önizleme — tıklayın, yazın ve olayları canlı test edin.",
                        ))
                        .small()
                        .weak(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(lang.t("Reset", "Sıfırla")).clicked() {
                        reset_requested = true;
                    }
                    if ui
                        .small_button(lang.t("✓ Validate", "✓ Doğrula"))
                        .clicked()
                    {
                        state.run_validation(&design);
                    }
                });
            });

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(lang.t("State:", "Durum:")).small().weak());
                for (st, lbl) in [
                    (PreviewUiState::Ready, lang.t("Ready", "Hazır")),
                    (PreviewUiState::Loading, lang.t("Loading", "Yükleniyor")),
                    (PreviewUiState::Empty, lang.t("Empty", "Boş")),
                    (PreviewUiState::Error, lang.t("Error", "Hata")),
                ] {
                    ui.selectable_value(&mut state.ui_state, st, RichText::new(lbl).small());
                }
                ui.separator();
                ui.label(RichText::new(lang.t("Viewport:", "Ekran:")).small().weak());
                for (vp, lbl) in [
                    (PreviewViewport::Auto, "Auto"),
                    (PreviewViewport::Mobile, "Mobile 390"),
                    (PreviewViewport::Tablet, "Tablet 768"),
                    (PreviewViewport::Desktop, "Desktop"),
                ] {
                    ui.selectable_value(&mut state.viewport, vp, RichText::new(lbl).small());
                }
                if !design.i18n_strings.is_empty() {
                    ui.separator();
                    let cur_loc = state
                        .active_locale
                        .as_deref()
                        .unwrap_or("Default");
                    egui::ComboBox::from_id_salt("preview_locale_combo")
                        .width(74.0)
                        .selected_text(format!("🌐 {cur_loc}"))
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(state.active_locale.is_none(), "Default")
                                .clicked()
                            {
                                state.active_locale = None;
                            }
                            for loc in design.available_locales() {
                                let sel = state.active_locale.as_deref() == Some(loc.as_str());
                                if ui.selectable_label(sel, &loc).clicked() {
                                    state.active_locale = Some(loc);
                                }
                            }
                        });
                }
            });

            if state.validation_checked {
                if state.validation_errors.is_empty() {
                    ui.colored_label(
                        Color32::from_rgb(52, 211, 153),
                        lang.t("✓ All validation rules passed!", "✓ Tüm doğrulama kuralları geçti!"),
                    );
                } else {
                    egui::Frame::group(ui.style())
                        .fill(Color32::from_rgba_unmultiplied(220, 38, 38, 28))
                        .show(ui, |ui| {
                            for err in &state.validation_errors {
                                ui.colored_label(Color32::from_rgb(248, 113, 113), format!("• {err}"));
                            }
                        });
                }
            }
            ui.separator();

            let is_compact = state.viewport.is_compact(design.root.width);
            let target_w = state.viewport.width_px(design.root.width).clamp(320.0, 1280.0);

            ScrollArea::both()
                .id_salt("live_preview_body_scroll")
                .max_height((ui.available_height() - 105.0).max(150.0))
                .show(ui, |ui| {
                    ui.set_max_width(target_w);
                    match state.ui_state {
                        PreviewUiState::Loading => {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.spinner();
                                ui.add_space(6.0);
                                ui.label(lang.t(
                                    "Loading form data...",
                                    "Form verileri yükleniyor...",
                                ));
                            });
                            ui.add_space(32.0);
                        }
                        PreviewUiState::Empty => {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(lang.t("No records yet", "Henüz kayıt yok"))
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(lang.t(
                                        "Simulated empty state — switch back to Ready to interact.",
                                        "Simüle edilmiş boş durum — etkileşim için Hazır'a dönün.",
                                    ))
                                    .small()
                                    .weak(),
                                );
                            });
                            ui.add_space(32.0);
                        }
                        PreviewUiState::Error => {
                            egui::Frame::group(ui.style())
                                .fill(Color32::from_rgba_unmultiplied(220, 38, 38, 32))
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        Color32::from_rgb(248, 113, 113),
                                        RichText::new(lang.t(
                                            "⚠ Simulated Error State: Backend request timed out (503).",
                                            "⚠ Simüle Edilmiş Hata Durumu: Sunucu isteği zaman aşımına uğradı (503).",
                                        ))
                                        .strong(),
                                    );
                                    if ui.small_button(lang.t("Retry", "Tekrar Dene")).clicked() {
                                        state.ui_state = PreviewUiState::Ready;
                                    }
                                });
                        }
                        PreviewUiState::Ready => {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                for child in &design.root.children {
                                    render_preview_widget(ui, child, &design, is_compact, state);
                                }
                            });
                        }
                    }
                });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(lang.t("Event Trace", "Olay Günlüğü"))
                        .small()
                        .strong(),
                );
                if ui
                    .small_button(lang.t("Clear", "Temizle"))
                    .clicked()
                {
                    state.event_log.clear();
                }
            });
            let mut bound_pairs = Vec::new();
            state.collect_bound_values(&design.root, &mut bound_pairs);
            if !bound_pairs.is_empty() {
                egui::CollapsingHeader::new(
                    RichText::new(format!(
                        "📦 {} ({})",
                        lang.t("Live Data Model", "Canlı Veri Modeli"),
                        bound_pairs.len()
                    ))
                    .small()
                    .strong(),
                )
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (k, v) in &bound_pairs {
                            ui.label(
                                RichText::new(format!("{k} = \"{v}\""))
                                    .monospace()
                                    .small()
                                    .color(Color32::from_rgb(96, 165, 250)),
                            );
                        }
                    });
                });
                ui.separator();
            }

            ScrollArea::vertical()
                .id_salt("live_preview_events_scroll")
                .max_height(60.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if state.event_log.is_empty() {
                        ui.label(
                            RichText::new(lang.t(
                                "Interact with controls above to see triggered events...",
                                "Tetiklenen olayları görmek için yukarıdaki bileşenlerle etkileşime girin...",
                            ))
                            .small()
                            .weak(),
                        );
                    } else {
                        for line in &state.event_log {
                            ui.label(RichText::new(line).monospace().small());
                        }
                    }
                });
        });

    state.open = keep_open;
    if go_back_requested {
        if let Some(prev) = state.nav_stack.pop() {
            let is_root = state.nav_stack.is_empty() && prev.name == base_design.name;
            state.reset_runtime_for(&prev);
            state.active_override = if is_root { None } else { Some(prev) };
        }
    } else if let Some(route) = state.pending_navigate.take() {
        if let Some(target_path) = resolve_preview_route(&route, workspace_forms) {
            match std::fs::read_to_string(&target_path)
                .ok()
                .and_then(|raw| FormDesign::from_json(&raw).ok())
            {
                Some(next_form) => {
                    state.nav_stack.push(design.clone());
                    state.reset_runtime_for(&next_form);
                    state
                        .event_log
                        .push(format!("✓ Navigated → {}", next_form.name));
                    state.active_override = Some(next_form);
                }
                None => {
                    state
                        .event_log
                        .push(format!("⚠ Failed to load form '{}'", target_path.display()));
                }
            }
        } else {
            state.event_log.push(format!(
                "⚠ Route '{route}' not found in workspace (.uidesign.json)"
            ));
        }
    } else if reset_requested {
        state.open_for(base_design);
    }
}

/// Resolves a `navigate_to` route (e.g. `"SettingsForm"`, `"modal:SettingsForm"`, or `"SettingsForm.uidesign.json"`)
/// to a matching `.uidesign.json` file in the workspace.
pub fn resolve_preview_route(route: &str, workspace_forms: &[PathBuf]) -> Option<PathBuf> {
    let clean = route
        .trim()
        .strip_prefix("modal:")
        .unwrap_or(route.trim())
        .trim_end_matches(".uidesign.json")
        .to_ascii_lowercase();
    if clean.is_empty() {
        return None;
    }

    // 1. Fast match by filename stem (e.g. `SettingsForm.uidesign.json` -> `settingsform`)
    for path in workspace_forms {
        if let Some(stem) = form_file_stem(path) {
            if stem == clean {
                return Some(path.clone());
            }
        }
    }

    // 2. Fallback match by `FormDesign.name` inside workspace forms
    for path in workspace_forms {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(form) = FormDesign::from_json(&raw) {
                if form.name.to_ascii_lowercase() == clean {
                    return Some(path.clone());
                }
            }
        }
    }
    None
}

fn form_file_stem(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    Some(
        lower
            .strip_suffix(".uidesign.json")
            .unwrap_or(&lower)
            .to_string(),
    )
}

fn render_preview_widget(
    ui: &mut Ui,
    node: &WidgetNode,
    design: &FormDesign,
    is_compact: bool,
    state: &mut LivePreviewState,
) {
    if !node.style.visible || (is_compact && node.responsive.hide_on_compact) {
        return;
    }
    let resolved_text: &str = state
        .active_locale
        .as_deref()
        .map(|loc| design.resolve_text(node, loc))
        .unwrap_or(node.text.as_str());

    ui.add_enabled_ui(node.style.enabled, |ui| match node.kind {
        WidgetKind::Window | WidgetKind::Panel => {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                for child in &node.children {
                    render_preview_widget(ui, child, design, is_compact, state);
                }
            });
        }
        WidgetKind::StackPanel => match node.layout_props.stack_panel.orientation {
            Orientation::Horizontal => {
                ui.horizontal(|ui| {
                    for child in &node.children {
                        render_preview_widget(ui, child, design, is_compact, state);
                    }
                });
            }
            Orientation::Vertical => {
                ui.vertical(|ui| {
                    for child in &node.children {
                        render_preview_widget(ui, child, design, is_compact, state);
                    }
                });
            }
        },
        WidgetKind::Grid => {
            let cols = node.layout_props.grid.columns.len().max(1);
            egui::Grid::new(("preview_grid", &node.id))
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    for (idx, child) in node.children.iter().enumerate() {
                        render_preview_widget(ui, child, design, is_compact, state);
                        if (idx + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                    if !node.children.len().is_multiple_of(cols) {
                        ui.end_row();
                    }
                });
        }
        WidgetKind::GroupBox => {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(resolved_text).strong());
                ui.separator();
                for child in &node.children {
                    render_preview_widget(ui, child, design, is_compact, state);
                }
            });
        }
        WidgetKind::ScrollViewer => {
            ScrollArea::both()
                .id_salt(("preview_scroll", &node.id))
                .max_height(node.height.max(100.0))
                .show(ui, |ui| {
                    for child in &node.children {
                        render_preview_widget(ui, child, design, is_compact, state);
                    }
                });
        }
        WidgetKind::TabControl => {
            let tabs = if node.items.is_empty() {
                vec!["Tab 1".to_string(), "Tab 2".to_string()]
            } else {
                node.items.clone()
            };
            let active = state.indices.entry(node.id.clone()).or_insert(0);
            let mut changed = false;
            ui.horizontal(|ui| {
                for (i, t) in tabs.iter().enumerate() {
                    if ui.selectable_value(active, i, t).changed() {
                        changed = true;
                    }
                }
            });
            if changed {
                state.push_event(
                    &node.id,
                    "on_selection_changed",
                    node.events.get("on_selection_changed"),
                );
            }
            egui::Frame::group(ui.style()).show(ui, |ui| {
                for child in &node.children {
                    render_preview_widget(ui, child, design, is_compact, state);
                }
            });
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let items = if node.items.is_empty() {
                if node.kind == WidgetKind::MenuBar {
                    vec!["File".into(), "Edit".into(), "View".into(), "Help".into()]
                } else {
                    vec!["New".into(), "Open".into(), "Save".into(), "Run".into()]
                }
            } else {
                node.items.clone()
            };
            let mut clicked_item = None;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for item in &items {
                        if ui.button(item).clicked() {
                            clicked_item = Some(item.clone());
                        }
                    }
                });
            });
            if let Some(item) = clicked_item {
                state.push_event(
                    &format!("{}[{item}]", node.id),
                    "on_click",
                    node.events.get("on_click"),
                );
            }
        }
        WidgetKind::Button => {
            if ui
                .add_sized(
                    [node.width.max(60.0), node.height.max(26.0)],
                    egui::Button::new(
                        RichText::new(resolved_text).size(node.style.font_size.max(11.0)),
                    ),
                )
                .clicked()
            {
                state.push_event(&node.id, "on_click", node.events.get("on_click"));
                if !node.navigate_to.trim().is_empty() {
                    state.trigger_navigation(&node.id, &node.navigate_to);
                }
            }
        }
        WidgetKind::ToggleButton => {
            let val = *state.bools.entry(node.id.clone()).or_insert(node.checked);
            if ui
                .add_sized(
                    [node.width.max(60.0), node.height.max(26.0)],
                    egui::Button::new(&node.text).selected(val),
                )
                .clicked()
            {
                state.bools.insert(node.id.clone(), !val);
                state.push_event(
                    &node.id,
                    "on_checked_changed",
                    node.events.get("on_checked_changed"),
                );
            }
        }
        WidgetKind::LinkButton => {
            if ui.link(resolved_text).clicked() {
                state.push_event(&node.id, "on_click", node.events.get("on_click"));
                if !node.navigate_to.trim().is_empty() {
                    state.trigger_navigation(&node.id, &node.navigate_to);
                }
            }
        }
        WidgetKind::TextBox => {
            let buf = state
                .texts
                .entry(node.id.clone())
                .or_insert_with(|| node.text.clone());
            if ui
                .add(
                    egui::TextEdit::singleline(buf)
                        .desired_width(node.width.max(120.0))
                        .hint_text(&node.placeholder),
                )
                .changed()
            {
                state.push_event(
                    &node.id,
                    "on_text_changed",
                    node.events.get("on_text_changed"),
                );
            }
        }
        WidgetKind::TextArea => {
            let buf = state
                .texts
                .entry(node.id.clone())
                .or_insert_with(|| node.text.clone());
            if ui
                .add(
                    egui::TextEdit::multiline(buf)
                        .desired_width(node.width.max(160.0))
                        .desired_rows(4)
                        .hint_text(&node.placeholder),
                )
                .changed()
            {
                state.push_event(
                    &node.id,
                    "on_text_changed",
                    node.events.get("on_text_changed"),
                );
            }
        }
        WidgetKind::PasswordBox => {
            let buf = state
                .texts
                .entry(node.id.clone())
                .or_insert_with(|| node.text.clone());
            if ui
                .add(
                    egui::TextEdit::singleline(buf)
                        .password(true)
                        .desired_width(node.width.max(120.0))
                        .hint_text(&node.placeholder),
                )
                .changed()
            {
                state.push_event(
                    &node.id,
                    "on_text_changed",
                    node.events.get("on_text_changed"),
                );
            }
        }
        WidgetKind::NumericUpDown => {
            let max_v = node.max_value.max(node.min_value + 1.0);
            let val = state.numbers.entry(node.id.clone()).or_insert(node.value);
            if ui
                .add(egui::DragValue::new(val).range(node.min_value..=max_v))
                .changed()
            {
                state.push_event(
                    &node.id,
                    "on_value_changed",
                    node.events.get("on_value_changed"),
                );
            }
        }
        WidgetKind::CheckBox => {
            let val = state.bools.entry(node.id.clone()).or_insert(node.checked);
            if ui.checkbox(val, &node.text).changed() {
                state.push_event(
                    &node.id,
                    "on_checked_changed",
                    node.events.get("on_checked_changed"),
                );
            }
        }
        WidgetKind::RadioButton => {
            let val = state.bools.entry(node.id.clone()).or_insert(node.checked);
            if ui.radio(*val, &node.text).clicked() {
                *val = !*val;
                state.push_event(
                    &node.id,
                    "on_checked_changed",
                    node.events.get("on_checked_changed"),
                );
            }
        }
        WidgetKind::ToggleSwitch => {
            let val = state.bools.entry(node.id.clone()).or_insert(node.checked);
            let mut toggled = false;
            ui.horizontal(|ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(36.0, 20.0), egui::Sense::click());
                if resp.clicked() {
                    *val = !*val;
                    toggled = true;
                }
                let radius = rect.height() * 0.5;
                let bg = if *val {
                    Color32::from_rgb(56, 139, 253)
                } else {
                    Color32::from_gray(90)
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(radius as u8), bg);
                let kx = if *val {
                    rect.right() - radius
                } else {
                    rect.left() + radius
                };
                ui.painter().circle_filled(
                    egui::pos2(kx, rect.center().y),
                    radius - 2.5,
                    Color32::WHITE,
                );
                ui.label(&node.text);
            });
            if toggled {
                state.push_event(
                    &node.id,
                    "on_checked_changed",
                    node.events.get("on_checked_changed"),
                );
            }
        }
        WidgetKind::ComboBox => {
            let items = if node.items.is_empty() {
                vec!["Option 1".to_string(), "Option 2".to_string()]
            } else {
                node.items.clone()
            };
            let sel = state
                .indices
                .entry(node.id.clone())
                .or_insert(node.selected_index);
            let current = items.get(*sel).cloned().unwrap_or_default();
            let mut changed = false;
            egui::ComboBox::from_id_salt(("preview_combo", &node.id))
                .width(node.width.max(120.0))
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (i, item) in items.iter().enumerate() {
                        if ui.selectable_value(sel, i, item).changed() {
                            changed = true;
                        }
                    }
                });
            if changed {
                state.push_event(
                    &node.id,
                    "on_selection_changed",
                    node.events.get("on_selection_changed"),
                );
            }
        }
        WidgetKind::DatePicker => {
            let buf = state
                .texts
                .entry(node.id.clone())
                .or_insert_with(|| node.text.clone());
            if ui
                .add(
                    egui::TextEdit::singleline(buf)
                        .desired_width(140.0)
                        .hint_text("YYYY-MM-DD"),
                )
                .changed()
            {
                state.push_event(
                    &node.id,
                    "on_date_changed",
                    node.events.get("on_date_changed"),
                );
            }
        }
        WidgetKind::Label => {
            ui.label(RichText::new(&node.text).size(node.style.font_size.max(10.0)));
        }
        WidgetKind::Image => {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(format!("🖼 {}", node.text));
            });
        }
        WidgetKind::Separator => {
            ui.separator();
        }
        WidgetKind::Slider => {
            let max_v = node.max_value.max(node.min_value + 1.0);
            let val = state.numbers.entry(node.id.clone()).or_insert(node.value);
            if ui
                .add(egui::Slider::new(val, node.min_value..=max_v))
                .changed()
            {
                state.push_event(
                    &node.id,
                    "on_value_changed",
                    node.events.get("on_value_changed"),
                );
            }
        }
        WidgetKind::ProgressBar => {
            ui.add(
                egui::ProgressBar::new(node.normalized_value_ratio())
                    .desired_width(node.width.max(140.0))
                    .show_percentage(),
            );
        }
        WidgetKind::ListBox => {
            let items = if node.items.is_empty() {
                vec!["Item 1".to_string(), "Item 2".to_string()]
            } else {
                node.items.clone()
            };
            let sel = state
                .indices
                .entry(node.id.clone())
                .or_insert(node.selected_index);
            let mut changed = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                for (i, item) in items.iter().enumerate() {
                    if ui.selectable_value(sel, i, item).changed() {
                        changed = true;
                    }
                }
            });
            if changed {
                state.push_event(
                    &node.id,
                    "on_selection_changed",
                    node.events.get("on_selection_changed"),
                );
            }
        }
        WidgetKind::TreeView => {
            let items = if node.items.is_empty() {
                vec!["Root".to_string(), "Child".to_string()]
            } else {
                node.items.clone()
            };
            let sel = state
                .indices
                .entry(node.id.clone())
                .or_insert(node.selected_index);
            let mut changed = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::CollapsingHeader::new(&node.text)
                    .default_open(true)
                    .show(ui, |ui| {
                        for (i, item) in items.iter().enumerate() {
                            if ui.selectable_value(sel, i, item).changed() {
                                changed = true;
                            }
                        }
                    });
            });
            if changed {
                state.push_event(
                    &node.id,
                    "on_selection_changed",
                    node.events.get("on_selection_changed"),
                );
            }
        }
        WidgetKind::Card => {
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    if !resolved_text.is_empty() {
                        ui.strong(resolved_text);
                        ui.separator();
                    }
                    for child in &node.children {
                        render_preview_widget(ui, child, design, is_compact, state);
                    }
                });
        }
        WidgetKind::Icon => {
            let icon_lbl = if node.icon_name.is_empty() {
                node.text.as_str()
            } else {
                node.icon_name.as_str()
            };
            if ui
                .button(RichText::new(format!("[{}]", icon_lbl.to_ascii_uppercase())).small())
                .clicked()
            {
                state.push_event(&node.id, "on_click", node.events.get("on_click"));
            }
        }
        WidgetKind::DataGrid => {
            let cols = if node.columns.is_empty() {
                vec!["ID".to_string(), "Name".to_string(), "Status".to_string()]
            } else {
                node.columns.clone()
            };
            let sel = state
                .indices
                .entry(node.id.clone())
                .or_insert(node.selected_index);
            let mut changed = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::Grid::new(("preview_datagrid", &node.id))
                    .striped(true)
                    .min_col_width(72.0)
                    .show(ui, |ui| {
                        for col in &cols {
                            ui.strong(col);
                        }
                        ui.end_row();
                        for (ri, row) in node.rows.iter().enumerate() {
                            for (ci, cell) in row.iter().take(cols.len()).enumerate() {
                                if ci == 0 {
                                    if ui.selectable_value(sel, ri, cell).changed() {
                                        changed = true;
                                    }
                                } else {
                                    ui.label(cell);
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
            if changed {
                state.push_event(
                    &node.id,
                    "on_selection_changed",
                    node.events.get("on_selection_changed"),
                );
            }
        }
        WidgetKind::Chart => {
            let series = node.chart_series();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.strong(format!("{} ({})", node.text, node.chart_kind.label()));
                for (lbl, val) in &series {
                    let frac = (val / max_v).clamp(0.0, 1.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lbl).monospace().small());
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width((node.width - 90.0).max(80.0))
                                .text(format!("{val:.0}")),
                        );
                    });
                }
            });
        }
        WidgetKind::StatusBar => {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(&node.text).small().weak());
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_preview_routes_by_stem_modal_prefix_and_case_insensitive() {
        let forms = vec![
            PathBuf::from("/ws/MainForm.uidesign.json"),
            PathBuf::from("/ws/sub/SettingsForm.uidesign.json"),
        ];
        assert_eq!(
            resolve_preview_route("SettingsForm", &forms),
            Some(PathBuf::from("/ws/sub/SettingsForm.uidesign.json"))
        );
        assert_eq!(
            resolve_preview_route("modal:settingsform", &forms),
            Some(PathBuf::from("/ws/sub/SettingsForm.uidesign.json"))
        );
        assert_eq!(
            resolve_preview_route("MainForm.uidesign.json", &forms),
            Some(PathBuf::from("/ws/MainForm.uidesign.json"))
        );
        assert_eq!(resolve_preview_route("MissingForm", &forms), None);
        assert_eq!(resolve_preview_route("   ", &forms), None);

        // Responsive viewport breakpoint logic
        assert!(PreviewViewport::Mobile.is_compact(1024.0));
        assert!(!PreviewViewport::Tablet.is_compact(1024.0));
        assert!(!PreviewViewport::Desktop.is_compact(390.0));
        assert!(PreviewViewport::Auto.is_compact(500.0));
        assert!(!PreviewViewport::Auto.is_compact(900.0));
    }
}
