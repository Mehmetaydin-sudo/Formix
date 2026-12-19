use egui::{Align, Color32, Layout, Pos2, RichText, Stroke};
use ide_core::{ThemePalette, UiLanguage};
use std::time::{Duration, Instant};

const DEFAULT_TOAST_DURATION: Duration = Duration::from_millis(3500);
const MAX_VISIBLE_TOASTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub level: ToastLevel,
    pub message: String,
    pub created_at: Instant,
    pub duration: Duration,
}

#[derive(Debug, Default)]
pub struct ToastManager {
    next_id: u64,
    items: Vec<ToastItem>,
}

impl ToastManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, level: ToastLevel, message: impl Into<String>) {
        self.next_id += 1;
        self.items.push(ToastItem {
            id: self.next_id,
            level,
            message: message.into(),
            created_at: Instant::now(),
            duration: DEFAULT_TOAST_DURATION,
        });
        if self.items.len() > MAX_VISIBLE_TOASTS {
            let overflow = self.items.len() - MAX_VISIBLE_TOASTS;
            self.items.drain(0..overflow);
        }
    }

    pub fn info(&mut self, msg: impl Into<String>) {
        self.push(ToastLevel::Info, msg);
    }

    pub fn success(&mut self, msg: impl Into<String>) {
        self.push(ToastLevel::Success, msg);
    }

    pub fn warning(&mut self, msg: impl Into<String>) {
        self.push(ToastLevel::Warning, msg);
    }

    pub fn error(&mut self, msg: impl Into<String>) {
        self.push(ToastLevel::Error, msg);
    }

    pub fn prune_expired(&mut self) {
        let now = Instant::now();
        self.items
            .retain(|item| now.duration_since(item.created_at) < item.duration);
    }

    pub fn render(&mut self, ctx: &egui::Context, lang: UiLanguage, palette: &ThemePalette) {
        self.prune_expired();
        if self.items.is_empty() {
            return;
        }

        let screen = ctx.screen_rect();
        let toast_w = 340.0_f32.min((screen.width() - 32.0).max(200.0));
        let card_bg = Color32::from_rgb(
            palette.panel_background[0],
            palette.panel_background[1],
            palette.panel_background[2],
        );
        let text_col = Color32::from_rgb(
            palette.text_primary[0],
            palette.text_primary[1],
            palette.text_primary[2],
        );

        let mut dismiss_id: Option<u64> = None;
        let snapshot = self.items.clone();

        // Stack toasts upward from the bottom-right corner above the status bar.
        let base_x = (screen.max.x - toast_w - 16.0).max(8.0);
        let mut cursor_y = screen.max.y - 36.0;

        for item in snapshot.iter().rev() {
            let bar_col = match item.level {
                ToastLevel::Info => Color32::from_rgb(
                    palette.info_color[0],
                    palette.info_color[1],
                    palette.info_color[2],
                ),
                ToastLevel::Success => Color32::from_rgb(
                    palette.success_color[0],
                    palette.success_color[1],
                    palette.success_color[2],
                ),
                ToastLevel::Warning => Color32::from_rgb(
                    palette.warning_color[0],
                    palette.warning_color[1],
                    palette.warning_color[2],
                ),
                ToastLevel::Error => Color32::from_rgb(
                    palette.error_color[0],
                    palette.error_color[1],
                    palette.error_color[2],
                ),
            };
            let badge = match item.level {
                ToastLevel::Info => lang.t("Info", "Bilgi"),
                ToastLevel::Success => lang.t("Success", "Başarılı"),
                ToastLevel::Warning => lang.t("Warning", "Uyarı"),
                ToastLevel::Error => lang.t("Error", "Hata"),
            };

            let est_h = 54.0_f32;
            cursor_y -= est_h + 8.0;
            if cursor_y < 40.0 {
                break;
            }

            egui::Area::new(egui::Id::new(("formix_toast", item.id)))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(base_x, cursor_y))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(card_bg)
                        .stroke(Stroke::new(1.2_f32, bar_col))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(9))
                        .show(ui, |ui| {
                            ui.set_width(toast_w - 18.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(badge).small().strong().color(bar_col));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("×").clicked() {
                                        dismiss_id = Some(item.id);
                                    }
                                });
                            });
                            ui.label(RichText::new(&item.message).small().color(text_col));
                        });
                });
        }

        if let Some(id) = dismiss_id {
            self.items.retain(|it| it.id != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_visible_toasts_and_prunes_expired_entries() {
        let mut mgr = ToastManager::new();
        for i in 0..8 {
            mgr.info(format!("msg {i}"));
        }
        assert_eq!(mgr.items.len(), MAX_VISIBLE_TOASTS);
        assert_eq!(mgr.items[0].message, "msg 3");

        // Force first entry to be expired and ensure prune removes it cleanly.
        mgr.items[0].duration = Duration::ZERO;
        mgr.prune_expired();
        assert_eq!(mgr.items.len(), MAX_VISIBLE_TOASTS - 1);
    }
}
