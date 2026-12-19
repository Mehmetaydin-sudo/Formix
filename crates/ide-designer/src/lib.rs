pub mod document;
pub mod error;
pub mod schema;

pub use document::{CanvasRect, DesignerDocument, ResizeHandle, SnapGuide, WidgetOutlineEntry};
pub use error::DesignerError;
pub use schema::{
    default_event_handler_name, is_valid_widget_id, snap_to_grid, FormDesign, WidgetKind,
    WidgetNode, WidgetStyle,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn round_trips_uidesign_json_schema_including_nested_children_and_events() {
        let mut form = FormDesign::new_empty("MainForm");
        let mut events = BTreeMap::new();
        events.insert("on_click".to_string(), "OnSubmitClick".to_string());

        let mut panel = WidgetNode::new("pnl_main", WidgetKind::Panel, 16.0, 16.0);
        let mut btn = WidgetNode::new("btn_submit", WidgetKind::Button, 24.0, 48.0);
        btn.text = "Submit".to_string();
        btn.events = events;
        panel.children.push(btn);
        form.root.children.push(panel);

        let json = form.to_json_pretty().expect("serialize");
        let parsed = FormDesign::from_json(&json).expect("deserialize");
        assert_eq!(form, parsed);
        assert_eq!(snap_to_grid(23.0, 8.0), 24.0);
        assert_eq!(
            default_event_handler_name("btn_submit", "on_click"),
            "OnBtnSubmitClick"
        );
    }

    #[test]
    fn adds_nests_in_panel_hit_tests_moves_resizes_and_supports_undo_redo() {
        let mut doc = DesignerDocument::new_empty("LoginForm");

        // Drop a Panel centered at (150, 110)
        let panel_id = doc.add_widget_at(WidgetKind::Panel, 150.0, 110.0);
        assert_eq!(panel_id, "panel_1");
        let panel_rect = doc
            .find_widget_canvas_rect(&panel_id)
            .expect("panel canvas rect");

        // Drop a Button inside the Panel -> should nest as child of panel_1
        let btn_id = doc.add_widget_at(
            WidgetKind::Button,
            panel_rect.center_x(),
            panel_rect.center_y(),
        );
        assert_eq!(btn_id, "btn_1");
        assert_eq!(doc.find_widget(&panel_id).expect("panel").children.len(), 1);

        // Hit-test over the button should return btn_1 (topmost child), not panel_1 or root.
        let btn_rect = doc
            .find_widget_canvas_rect(&btn_id)
            .expect("btn canvas rect");
        assert_eq!(
            doc.hit_test(btn_rect.center_x(), btn_rect.center_y()),
            Some(btn_id.clone())
        );

        // Resize btn_1 SouthEast with snap-to-grid
        let local_start = {
            let b = doc.find_widget(&btn_id).expect("btn");
            CanvasRect {
                x: b.x,
                y: b.y,
                width: b.width,
                height: b.height,
            }
        };
        doc.push_undo_snapshot();
        doc.resize_widget_from(&btn_id, local_start, ResizeHandle::SouthEast, 25.0, 15.0);
        let resized = doc.find_widget(&btn_id).expect("btn");
        assert!(resized.width > local_start.width);
        assert!(resized.height > local_start.height);

        // Duplicate & Delete + Undo/Redo
        let dup_id = doc.duplicate_selected().expect("duplicate");
        assert_eq!(dup_id, "btn_2");
        assert!(doc.rename_widget_id(&dup_id, "btn_cancel").is_ok());
        assert!(doc.rename_widget_id("btn_cancel", "btn_1").is_err()); // duplicate
        assert!(doc.rename_widget_id("btn_cancel", "123invalid").is_err());

        doc.delete_widget("btn_cancel").expect("delete");
        assert!(doc.find_widget("btn_cancel").is_none());

        assert!(doc.undo());
        assert!(doc.find_widget("btn_cancel").is_some());
        assert!(doc.redo());
        assert!(doc.find_widget("btn_cancel").is_none());
    }

    #[test]
    fn computes_smart_alignment_guides_when_dragging_near_sibling() {
        let mut doc = DesignerDocument::new_empty("AlignTest");
        doc.design.snap_to_grid = false;
        let b1 = doc.add_widget_at(WidgetKind::Button, 100.0, 80.0);
        let b2 = doc.add_widget_at(WidgetKind::Button, 300.0, 200.0);

        let b1_x = doc.find_widget(&b1).expect("b1").x;
        let b2_start = {
            let w = doc.find_widget(&b2).expect("b2");
            (w.x, w.y)
        };

        // Drag b2 so its X is within 2px of b1's X -> should snap exactly to b1_x and emit Vertical guide.
        let guides =
            doc.move_widget_from(&b2, b2_start.0, b2_start.1, (b1_x - b2_start.0) + 2.0, 0.0);
        let b2_after = doc.find_widget(&b2).expect("b2");
        assert!((b2_after.x - b1_x).abs() < 0.01);
        assert!(guides
            .iter()
            .any(|g| matches!(g, SnapGuide::Vertical(gx) if (*gx - b1_x).abs() < 0.01)));
    }
}
