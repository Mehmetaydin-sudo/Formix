use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use ide_core::{ProfileRegistry, ThemeMode, ThemePalette};
use ide_designer::{CanvasRect, DesignerDocument, ResizeHandle, SnapGuide, WidgetKind, WidgetNode};

const TITLE_BAR_HEIGHT: f32 = 28.0;
const CANVAS_PADDING: f32 = 36.0;
const HANDLE_SIZE: f32 = 8.0;

#[derive(Debug, Default)]
pub enum DesignerDragMode {
    #[default]
    None,
    Moving {
        id: String,
        start_local_x: f32,
        start_local_y: f32,
        drag_origin_canvas: Pos2,
    },
    Resizing {
        id: String,
        handle: ResizeHandle,
        start_local_rect: CanvasRect,
        drag_origin_canvas: Pos2,
    },
}

#[derive(Debug)]
pub struct DesignerCanvasState {
    pub drag_mode: DesignerDragMode,
    pub active_guides: Vec<SnapGuide>,
    pub dragging_toolbox_kind: Option<WidgetKind>,
    pub show_json_preview: bool,
    pub selected_codegen_target: String,
    pub auto_generate_on_save: bool,
}

impl Default for DesignerCanvasState {
    fn default() -> Self {
        Self {
            drag_mode: DesignerDragMode::None,
            active_guides: Vec::new(),
            dragging_toolbox_kind: None,
            show_json_preview: false,
            selected_codegen_target: "csharp_avalonia".to_string(),
            auto_generate_on_save: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct DesignerAction {
    pub switch_to_code: bool,
    pub save_design: bool,
    pub new_form: bool,
    pub generate_code: bool,
    pub generate_and_open_stub: bool,
    pub notification_error: Option<String>,
}

pub fn render_designer_panel(
    ui: &mut Ui,
    doc: &mut DesignerDocument,
    state: &mut DesignerCanvasState,
    profiles: &ProfileRegistry,
    theme_mode: ThemeMode,
    palette: &ThemePalette,
) -> DesignerAction {
    let mut action = DesignerAction::default();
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

        if let Some(path) = &doc.file_path {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                ui.label(RichText::new(format!("({name})")).small().color(muted));
            }
        } else {
            ui.label(RichText::new("(unsaved form)").small().color(muted));
        }

        ui.separator();

        if ui
            .small_button("New Form")
            .on_hover_text("Create a new .uidesign.json form")
            .clicked()
        {
            action.new_form = true;
        }
        if ui
            .small_button("Save")
            .on_hover_text("Save .uidesign.json (Ctrl+S)")
            .clicked()
        {
            action.save_design = true;
        }

        ui.separator();

        if ui
            .add_enabled(doc.can_undo(), egui::Button::new("Undo").small())
            .on_hover_text("Undo (Ctrl+Z)")
            .clicked()
        {
            doc.undo();
        }
        if ui
            .add_enabled(doc.can_redo(), egui::Button::new("Redo").small())
            .on_hover_text("Redo (Ctrl+Y)")
            .clicked()
        {
            doc.redo();
        }

        let has_child_selected = doc
            .selected_id
            .as_deref()
            .is_some_and(|id| id != doc.design.root.id);

        if ui
            .add_enabled(has_child_selected, egui::Button::new("Duplicate").small())
            .on_hover_text("Duplicate selected widget (Ctrl+D)")
            .clicked()
        {
            doc.duplicate_selected();
        }
        if ui
            .add_enabled(has_child_selected, egui::Button::new("Delete").small())
            .on_hover_text("Delete selected widget (Del)")
            .clicked()
        {
            if let Err(err) = doc.delete_selected() {
                action.notification_error = Some(err.to_string());
            }
        }

        ui.separator();

        ui.checkbox(&mut doc.show_grid, "Grid");
        ui.checkbox(&mut doc.design.snap_to_grid, "Snap");

        egui::ComboBox::from_id_salt("designer_grid_size")
            .width(56.0)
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

        ui.separator();

        if ui.small_button("-").on_hover_text("Zoom out").clicked() {
            doc.zoom = (doc.zoom - 0.1).clamp(0.5, 1.5);
        }
        if ui
            .small_button(format!("{}%", (doc.zoom * 100.0).round() as i32))
            .on_hover_text("Reset zoom to 100%")
            .clicked()
        {
            doc.zoom = 1.0;
        }
        if ui.small_button("+").on_hover_text("Zoom in").clicked() {
            doc.zoom = (doc.zoom + 0.1).clamp(0.5, 1.5);
        }

        ui.separator();
        ui.toggle_value(&mut state.show_json_preview, "JSON");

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
            .width(155.0)
            .selected_text(current_target_label)
            .show_ui(ui, |ui| {
                for (id, label) in &targets {
                    ui.selectable_value(&mut state.selected_codegen_target, id.clone(), label);
                }
            });

        if ui
            .small_button("Kod Üret")
            .on_hover_text("Generate designer & user stub code from .uidesign.json")
            .clicked()
        {
            action.generate_code = true;
        }
        ui.checkbox(&mut state.auto_generate_on_save, "Otomatik Üret")
            .on_hover_text("Kaydederken Otomatik Üret (Auto-Generate on Save)");

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut is_designer = true;
            ui.selectable_value(&mut is_designer, true, "Designer");
            if ui.selectable_label(false, "Code").clicked() {
                action.switch_to_code = true;
            }
        });
    });

    ui.separator();

    // Keyboard shortcuts when canvas does not have an inspector TextEdit focused.
    if !ui.ctx().wants_keyboard_input() {
        let (delete_key, dup_key, arrow_delta) = ui.input(|i| {
            let del = i.key_pressed(egui::Key::Delete);
            let dup = i.modifiers.command && i.key_pressed(egui::Key::D);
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
            (del, dup, (dx, dy))
        });

        if delete_key {
            let _ = doc.delete_selected();
        }
        if dup_key {
            doc.duplicate_selected();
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
                ui.label(RichText::new("Live .uidesign.json (IR)").strong().small());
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
    let studio_bg = match theme_mode {
        ThemeMode::Dark => Color32::from_rgb(18, 20, 25),
        ThemeMode::Light => Color32::from_rgb(220, 224, 232),
    };

    egui::Frame::NONE.fill(studio_bg).show(ui, |ui| {
        ScrollArea::both()
            .id_salt("formix_designer_canvas_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if render_interactive_canvas(ui, doc, state, theme_mode, palette) {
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

    // 1. Draw window drop shadow, title bar, and interior form surface.
    let shadow_rect = outer_window_rect.translate(Vec2::new(4.0, 6.0));
    painter.rect_filled(
        shadow_rect,
        CornerRadius::same(6),
        Color32::from_black_alpha(70),
    );

    let (title_bg, surface_bg, border_col, grid_col, text_col) = match theme_mode {
        ThemeMode::Dark => (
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

    // Title bar text + decorative window buttons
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

    // 3. Render widget hierarchy recursively.
    let selected_id = doc.selected_id.as_deref();
    for child in &doc.design.root.children {
        paint_widget_recursive(
            &painter,
            child,
            0.0,
            0.0,
            zoom,
            &to_screen,
            selected_id,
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

    // 5. Draw selection outline & 8 resize handles for selected widget (or Window).
    let accent = color32(palette.accent);
    let selected_canvas_rect = doc
        .selected_id
        .as_deref()
        .and_then(|id| doc.find_widget_canvas_rect(id));

    if let Some(sel_rect) = selected_canvas_rect {
        let sel_screen = Rect::from_min_max(
            to_screen(sel_rect.x, sel_rect.y),
            to_screen(sel_rect.right(), sel_rect.bottom()),
        );
        painter.rect_stroke(
            sel_screen,
            CornerRadius::ZERO,
            Stroke::new(1.5_f32, accent),
            StrokeKind::Outside,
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

        // Floating geometry readout badge during drag/resize.
        if !matches!(state.drag_mode, DesignerDragMode::None) {
            let badge_text = format!(
                "X: {:.0}, Y: {:.0}  |  {:.0} × {:.0}",
                sel_rect.x, sel_rect.y, sel_rect.width, sel_rect.height
            );
            let badge_pos = Pos2::new(sel_screen.min.x, sel_screen.max.y + 8.0);
            let galley =
                painter.layout_no_wrap(badge_text, FontId::monospace(11.0), Color32::WHITE);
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

    // 7. Update hover cursor over resize handles or widgets.
    if let Some(hover_pos) = response.hover_pos() {
        if let Some(sel_rect) = selected_canvas_rect {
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

    // 8. Double-click on a widget -> auto-bind primary event (`<id>_Click` etc.) & jump to code!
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

    // 9. Pointer press -> select widget or start resize/move drag.
    if !double_click_generate && (response.drag_started() || response.clicked()) {
        if let Some(pointer) = response.interact_pointer_pos() {
            // Check resize handles of the currently selected widget first.
            let mut started_resize = false;
            if let (Some(sel_id), Some(sel_rect)) = (doc.selected_id.clone(), selected_canvas_rect)
            {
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
                    doc.select(Some(hit_id.clone()));
                    if response.drag_started() && hit_id != doc.design.root.id {
                        if let Some((lx, ly)) = doc.find_widget(&hit_id).map(|w| (w.x, w.y)) {
                            doc.push_undo_snapshot();
                            state.drag_mode = DesignerDragMode::Moving {
                                id: hit_id,
                                start_local_x: lx,
                                start_local_y: ly,
                                drag_origin_canvas: canvas_pt,
                            };
                        }
                    }
                } else {
                    doc.select(Some(doc.design.root.id.clone()));
                }
            }
        }
    }

    // 9. Active drag update.
    if response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let current_canvas = to_canvas(pointer);
            match &state.drag_mode {
                DesignerDragMode::Moving {
                    id,
                    start_local_x,
                    start_local_y,
                    drag_origin_canvas,
                } => {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    let dx = current_canvas.x - drag_origin_canvas.x;
                    let dy = current_canvas.y - drag_origin_canvas.y;
                    state.active_guides =
                        doc.move_widget_from(id, *start_local_x, *start_local_y, dx, dy);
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
                DesignerDragMode::None => {}
            }
        }
    }

    if response.drag_stopped() {
        state.drag_mode = DesignerDragMode::None;
        state.active_guides.clear();
    }

    double_click_generate
}

fn primary_event_for_kind(kind: WidgetKind) -> Option<(&'static str, &'static str)> {
    match kind {
        WidgetKind::Button | WidgetKind::Label | WidgetKind::Panel => Some(("on_click", "Click")),
        WidgetKind::TextBox => Some(("on_text_changed", "TextChanged")),
        WidgetKind::CheckBox => Some(("on_checked_changed", "CheckedChanged")),
        WidgetKind::ComboBox => Some(("on_selection_changed", "SelectionChanged")),
        WidgetKind::Window | WidgetKind::ProgressBar => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_widget_recursive(
    painter: &egui::Painter,
    node: &WidgetNode,
    origin_x: f32,
    origin_y: f32,
    zoom: f32,
    to_screen: &dyn Fn(f32, f32) -> Pos2,
    selected_id: Option<&str>,
    theme_mode: ThemeMode,
    palette: &ThemePalette,
) {
    let gx = origin_x + node.x;
    let gy = origin_y + node.y;
    let rect = Rect::from_min_max(
        to_screen(gx, gy),
        to_screen(gx + node.width, gy + node.height),
    );

    let alpha_scale = if !node.style.visible {
        0.35
    } else if !node.style.enabled {
        0.55
    } else {
        1.0
    };

    let default_fg = match theme_mode {
        ThemeMode::Dark => Color32::from_rgb(228, 232, 240),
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
                        ThemeMode::Dark => Color32::from_rgb(38, 43, 54),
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
                    FontId::proportional((11.0 * zoom).clamp(8.0, 18.0)),
                    muted,
                );
            }
        }
        WidgetKind::Button => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark => Color32::from_rgb(56, 68, 88),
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
                        ThemeMode::Dark => Color32::from_rgb(20, 23, 30),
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
        WidgetKind::CheckBox => {
            let box_sz = (16.0 * zoom).clamp(10.0, 24.0);
            let box_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 2.0 * zoom, rect.center().y - box_sz * 0.5),
                Vec2::splat(box_sz),
            );
            let box_bg = match theme_mode {
                ThemeMode::Dark => Color32::from_rgb(22, 26, 34),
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
                painter.text(
                    box_rect.center(),
                    Align2::CENTER_CENTER,
                    "✓",
                    FontId::proportional(box_sz * 0.85),
                    accent,
                );
            }
            painter.text(
                Pos2::new(box_rect.max.x + 6.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                &node.text,
                font,
                fg,
            );
        }
        WidgetKind::ComboBox => {
            let bg = apply_alpha(
                node.style
                    .background
                    .map(color32)
                    .unwrap_or_else(|| match theme_mode {
                        ThemeMode::Dark => Color32::from_rgb(24, 28, 36),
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
            let display = if !node.text.is_empty() {
                node.text.as_str()
            } else {
                node.items.first().map(String::as_str).unwrap_or("")
            };
            painter.text(
                Pos2::new(rect.min.x + 7.0 * zoom, rect.center().y),
                Align2::LEFT_CENTER,
                display,
                font,
                fg,
            );
            painter.text(
                Pos2::new(rect.max.x - 10.0 * zoom, rect.center().y),
                Align2::CENTER_CENTER,
                "▾",
                FontId::proportional((13.0 * zoom).clamp(9.0, 20.0)),
                muted,
            );
        }
        WidgetKind::ProgressBar => {
            let track_bg = match theme_mode {
                ThemeMode::Dark => Color32::from_rgb(24, 28, 36),
                ThemeMode::Light => Color32::from_rgb(218, 224, 234),
            };
            painter.rect_filled(
                rect,
                CornerRadius::same(4),
                apply_alpha(track_bg, alpha_scale),
            );
            let fill_ratio = node.progress.clamp(0.0, 1.0);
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
        WidgetKind::Window => {}
    }

    // Subtle ID tag on top-left when selected
    if selected_id == Some(node.id.as_str()) {
        painter.text(
            Pos2::new(rect.min.x, rect.min.y - 3.0),
            Align2::LEFT_BOTTOM,
            &node.id,
            FontId::monospace(10.0),
            accent,
        );
    }

    for child in &node.children {
        paint_widget_recursive(
            painter,
            child,
            gx,
            gy,
            zoom,
            to_screen,
            selected_id,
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

fn apply_alpha(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * factor).round() as u8)
}

fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
