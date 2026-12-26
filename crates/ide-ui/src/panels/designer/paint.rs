//! Visual painter for all 32 Formix designer widget kinds on the interactive canvas.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_widget_recursive(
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

    let compact_hidden = doc.design.root.width <= 600.0 && node.responsive.hide_on_compact;
    let alpha_scale = if !node.style.visible || compact_hidden {
        0.30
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
                    .unwrap_or_else(|| Color32::from_rgba_unmultiplied(59, 130, 246, 36)),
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
            paint_vector_icon(painter, rect, icon_lbl, fg, accent, zoom);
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

/// Renders a crisp geometric vector icon on the canvas for Formix's curated built-in icons.
fn paint_vector_icon(
    painter: &egui::Painter,
    rect: Rect,
    icon_name: &str,
    fg: Color32,
    accent: Color32,
    zoom: f32,
) {
    let c = rect.center();
    let r = (rect.width().min(rect.height()) * 0.30).clamp(4.0, 22.0 * zoom);
    let sw = (1.6 * zoom).clamp(1.0, 2.8);
    let st = Stroke::new(sw, fg);
    let st_acc = Stroke::new(sw, accent);
    let name = icon_name.trim().to_ascii_lowercase();

    match name.as_str() {
        "search" => {
            let lens = Pos2::new(c.x - r * 0.18, c.y - r * 0.18);
            painter.circle_stroke(lens, r * 0.56, st);
            painter.line_segment(
                [
                    Pos2::new(lens.x + r * 0.4, lens.y + r * 0.4),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.85),
                ],
                st,
            );
        }
        "home" => {
            painter.line_segment(
                [Pos2::new(c.x - r, c.y - r * 0.1), Pos2::new(c.x, c.y - r)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - r), Pos2::new(c.x + r, c.y - r * 0.1)],
                st,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - r * 0.65, c.y - r * 0.1),
                Pos2::new(c.x + r * 0.65, c.y + r * 0.85),
            );
            painter.rect_stroke(body, CornerRadius::same(1), st, StrokeKind::Middle);
        }
        "user" | "users" => {
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.38), r * 0.36, st);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.72, c.y + r * 0.8),
                    Pos2::new(c.x - r * 0.42, c.y + r * 0.25),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.42, c.y + r * 0.25),
                    Pos2::new(c.x + r * 0.42, c.y + r * 0.25),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.42, c.y + r * 0.25),
                    Pos2::new(c.x + r * 0.72, c.y + r * 0.8),
                ],
                st,
            );
        }
        "settings" | "gear" => {
            painter.circle_stroke(c, r * 0.45, st);
            for k in 0..6 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_3;
                let (s, cs) = ang.sin_cos();
                painter.line_segment(
                    [
                        Pos2::new(c.x + cs * r * 0.55, c.y + s * r * 0.55),
                        Pos2::new(c.x + cs * r * 0.92, c.y + s * r * 0.92),
                    ],
                    st,
                );
            }
        }
        "check" | "ok" => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y + r * 0.05),
                    Pos2::new(c.x - r * 0.15, c.y + r * 0.65),
                ],
                st_acc,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.15, c.y + r * 0.65),
                    Pos2::new(c.x + r * 0.82, c.y - r * 0.62),
                ],
                st_acc,
            );
        }
        "plus" | "add" => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y),
                    Pos2::new(c.x + r * 0.75, c.y),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.75),
                    Pos2::new(c.x, c.y + r * 0.75),
                ],
                st,
            );
        }
        "close" | "x" => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y - r * 0.65),
                    Pos2::new(c.x + r * 0.65, c.y + r * 0.65),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.65, c.y - r * 0.65),
                    Pos2::new(c.x - r * 0.65, c.y + r * 0.65),
                ],
                st,
            );
        }
        "trending-up" | "chart" => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.85, c.y + r * 0.55),
                    Pos2::new(c.x - r * 0.2, c.y - r * 0.05),
                ],
                st_acc,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.2, c.y - r * 0.05),
                    Pos2::new(c.x + r * 0.2, c.y + r * 0.25),
                ],
                st_acc,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.2, c.y + r * 0.25),
                    Pos2::new(c.x + r * 0.85, c.y - r * 0.55),
                ],
                st_acc,
            );
        }
        "mail" => {
            let env = Rect::from_center_size(c, Vec2::new(r * 1.7, r * 1.2));
            painter.rect_stroke(env, CornerRadius::same(2), st, StrokeKind::Middle);
            painter.line_segment([env.left_top(), c], st);
            painter.line_segment([env.right_top(), c], st);
        }
        "bell" => {
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.1), r * 0.55, st);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y + r * 0.55),
                    Pos2::new(c.x + r * 0.75, c.y + r * 0.55),
                ],
                st,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.82), (r * 0.16).max(1.5), fg);
        }
        "lock" => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - r * 0.62, c.y - r * 0.05),
                Pos2::new(c.x + r * 0.62, c.y + r * 0.82),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, StrokeKind::Middle);
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.35), r * 0.38, st);
        }
        "play" => {
            let pts = vec![
                Pos2::new(c.x - r * 0.55, c.y - r * 0.72),
                Pos2::new(c.x + r * 0.78, c.y),
                Pos2::new(c.x - r * 0.55, c.y + r * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fg, Stroke::NONE));
        }
        "pause" => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.35, c.y - r * 0.68),
                    Pos2::new(c.x - r * 0.35, c.y + r * 0.68),
                ],
                Stroke::new(sw * 1.4, fg),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.35, c.y - r * 0.68),
                    Pos2::new(c.x + r * 0.35, c.y + r * 0.68),
                ],
                Stroke::new(sw * 1.4, fg),
            );
        }
        "download" | "upload" => {
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.7),
                    Pos2::new(c.x, c.y + r * 0.45),
                ],
                st,
            );
            let tip_y = if name == "download" {
                c.y + r * 0.45
            } else {
                c.y - r * 0.7
            };
            let wing_y = if name == "download" {
                c.y + r * 0.05
            } else {
                c.y - r * 0.3
            };
            painter.line_segment(
                [Pos2::new(c.x, tip_y), Pos2::new(c.x - r * 0.45, wing_y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, tip_y), Pos2::new(c.x + r * 0.45, wing_y)],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y + r * 0.8),
                    Pos2::new(c.x + r * 0.75, c.y + r * 0.8),
                ],
                st,
            );
        }
        "folder" | "file" => {
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.55, r * 1.25));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, StrokeKind::Middle);
            if name == "folder" {
                painter.line_segment(
                    [
                        Pos2::new(box_r.min.x, box_r.min.y + r * 0.32),
                        Pos2::new(box_r.max.x, box_r.min.y + r * 0.32),
                    ],
                    st,
                );
            } else {
                painter.line_segment(
                    [
                        Pos2::new(c.x - r * 0.4, c.y - r * 0.1),
                        Pos2::new(c.x + r * 0.4, c.y - r * 0.1),
                    ],
                    st,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x - r * 0.4, c.y + r * 0.25),
                        Pos2::new(c.x + r * 0.25, c.y + r * 0.25),
                    ],
                    st,
                );
            }
        }
        "calendar" => {
            let cal = Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.45));
            painter.rect_stroke(cal, CornerRadius::same(2), st, StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(cal.min.x, cal.min.y + r * 0.45),
                    Pos2::new(cal.max.x, cal.min.y + r * 0.45),
                ],
                st,
            );
        }
        "clock" => {
            painter.circle_stroke(c, r * 0.82, st);
            painter.line_segment([c, Pos2::new(c.x, c.y - r * 0.48)], st);
            painter.line_segment([c, Pos2::new(c.x + r * 0.42, c.y + r * 0.1)], st);
        }
        "star" | "heart" | "info" | "trash" | "edit" => {
            let glyph = match name.as_str() {
                "star" => "★",
                "heart" => "♥",
                "info" => "i",
                "trash" => "🗑",
                _ => "✎",
            };
            painter.text(
                c,
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional((r * 1.65).clamp(10.0, 26.0)),
                if name == "star" || name == "info" {
                    accent
                } else {
                    fg
                },
            );
        }
        _ => {
            let badge: String = icon_name.chars().take(3).collect();
            painter.text(
                c,
                Align2::CENTER_CENTER,
                badge.to_ascii_uppercase(),
                FontId::monospace((9.5 * zoom).clamp(7.0, 15.0)),
                fg,
            );
        }
    }
}

fn apply_alpha(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * factor).round() as u8)
}

pub(super) fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
