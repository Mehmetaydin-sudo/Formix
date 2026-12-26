pub mod code_sync;
pub mod components;
pub mod diff;
pub mod document;
pub mod error;
pub mod export;
pub mod html_import;
pub mod nav_graph;
pub mod prompt_gen;
pub mod schema;
pub mod templates;
pub mod tokens_import;

pub use code_sync::{sync_code_to_design, CodeSyncReport};
pub use components::{ComponentLibrary, CustomComponent, COMPONENTS_FILE_NAME};
pub use diff::{diff_form_designs, FormDiffEntry, FormDiffKind, FormDiffReport};
pub use document::{
    compute_layout_rects, resolve_grid_tracks, AlignOp, CanvasRect, DesignerDocument, ResizeHandle,
    SnapGuide, WidgetOutlineEntry,
};
pub use error::DesignerError;
pub use export::{export_design_to_markdown, export_design_to_svg};
pub use html_import::{
    import_html_to_form, import_qt_ui_to_form, import_ui_auto, import_xaml_to_form,
};
pub use nav_graph::{build_navigation_graph, FormGraphEdge, FormGraphNode, NavigationGraph};
pub use prompt_gen::{
    build_refine_user_prompt, generate_form_from_prompt, parse_ai_form_json,
    refine_form_from_prompt, AI_FORM_REFINE_SYSTEM_PROMPT, AI_FORM_SYSTEM_PROMPT,
    AI_FORM_VISION_SYSTEM_PROMPT,
};
pub use schema::{
    default_event_handler_name, is_valid_widget_id, snap_to_grid, wcag_contrast_ratio, AnchorFlags,
    ChartKind, DesignAuditIssue, DesignAuditSeverity, DesignTokens, DockMode, FormDesign,
    GridProps, LayoutProps, ModelField, ModelFieldType, Orientation, ResponsiveRules,
    StackPanelProps, ToolboxCategory, UiNode, ValidationRule, WidgetKind, WidgetNode, WidgetStyle,
    BUILTIN_ICON_NAMES,
};
pub use templates::{build_form_template, FormTemplateKind};
pub use tokens_import::{
    import_tokens_auto, import_tokens_from_css, import_tokens_from_json, parse_css_color,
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
    fn loads_legacy_phase1_schema_with_defaults_and_round_trips_stackpanel_grid_widgets() {
        // Minimal Phase 1 JSON missing `layout_props`, `selected_index`, `min_value`, `max_value`, `value`.
        let legacy_json = r#"{
            "schema_version": 1,
            "name": "LegacyForm",
            "root": {
                "id": "main_window",
                "type": "Window",
                "x": 0.0,
                "y": 0.0,
                "width": 600.0,
                "height": 400.0,
                "text": "Legacy",
                "events": {},
                "children": [
                    {
                        "id": "btn_old",
                        "type": "Button",
                        "x": 16.0,
                        "y": 16.0,
                        "width": 100.0,
                        "height": 32.0,
                        "text": "Old"
                    }
                ]
            }
        }"#;

        let legacy = FormDesign::from_json(legacy_json).expect("legacy json should parse");
        assert_eq!(legacy.name, "LegacyForm");
        assert_eq!(legacy.root.children.len(), 1);
        assert_eq!(legacy.root.children[0].layout_props.dock, DockMode::None);

        // Phase 6 flexible containers + new controls round-trip.
        let mut form = FormDesign::new_empty("ResponsiveForm");
        let mut stack = WidgetNode::new("stack_1", WidgetKind::StackPanel, 16.0, 16.0);
        stack.layout_props.stack_panel.orientation = Orientation::Vertical;
        stack.layout_props.stack_panel.spacing = 12.0;
        stack
            .children
            .push(WidgetNode::new("sld_1", WidgetKind::Slider, 0.0, 0.0));
        stack
            .children
            .push(WidgetNode::new("lst_1", WidgetKind::ListBox, 0.0, 0.0));

        let mut grid = WidgetNode::new("grid_1", WidgetKind::Grid, 300.0, 16.0);
        grid.layout_props.grid.rows = vec!["Auto".into(), "*".into()];
        grid.layout_props.grid.columns = vec!["*".into(), "2*".into()];
        let mut cmb = WidgetNode::new("cmb_1", WidgetKind::ComboBox, 0.0, 0.0);
        cmb.selected_index = 1;
        cmb.layout_props.grid_row = 1;
        cmb.layout_props.grid_col = 1;
        grid.children.push(cmb);

        form.root.children.push(stack);
        form.root.children.push(grid);

        let serialized = form.to_json_pretty().expect("serialize v2");
        let round_tripped = FormDesign::from_json(&serialized).expect("deserialize v2");
        assert_eq!(form, round_tripped);

        // Verify StackPanel layout solver places children without overlapping!
        let rects = compute_layout_rects(&round_tripped.root);
        let sld_rect = rects["sld_1"];
        let lst_rect = rects["lst_1"];
        assert!(lst_rect.y >= sld_rect.bottom());
    }

    #[test]
    fn supports_multi_select_copy_paste_group_move_and_alignment() {
        let mut doc = DesignerDocument::new_empty("MultiTest");
        doc.design.snap_to_grid = false;
        let b1 = doc.add_widget_at(WidgetKind::Button, 100.0, 80.0);
        let b2 = doc.add_widget_at(WidgetKind::Button, 260.0, 150.0);
        let b3 = doc.add_widget_at(WidgetKind::Button, 420.0, 220.0);

        // Multi-select b1, b2, b3 via marquee box covering the whole window
        let count = doc.select_in_rect(CanvasRect {
            x: 0.0,
            y: 0.0,
            width: 640.0,
            height: 420.0,
        });
        assert_eq!(count, 3);
        assert!(doc.is_selected(&b1) && doc.is_selected(&b2) && doc.is_selected(&b3));

        // Align all selected left -> all should share the same X
        assert!(doc.align_selected(AlignOp::Left));
        let x1 = doc.find_widget(&b1).expect("b1").x;
        let x2 = doc.find_widget(&b2).expect("b2").x;
        let x3 = doc.find_widget(&b3).expect("b3").x;
        assert!((x1 - x2).abs() < 0.01 && (x2 - x3).abs() < 0.01);

        // Copy & Paste 3 selected widgets -> 3 new unique IDs with +16px offset
        assert_eq!(doc.copy_selected(), 3);
        let pasted = doc.paste_clipboard();
        assert_eq!(pasted.len(), 3);
        assert_eq!(doc.design.root.children.len(), 6);
        let p0 = doc.find_widget(&pasted[0]).expect("pasted 0");
        assert!((p0.x - (x1 + 16.0)).abs() < 0.01);
    }

    #[test]
    fn adds_nests_in_panel_hit_tests_moves_resizes_and_supports_undo_redo() {
        let mut doc = DesignerDocument::new_empty("LoginForm");

        let panel_id = doc.add_widget_at(WidgetKind::Panel, 150.0, 110.0);
        assert_eq!(panel_id, "panel_1");
        let panel_rect = doc
            .find_widget_canvas_rect(&panel_id)
            .expect("panel canvas rect");

        let btn_id = doc.add_widget_at(
            WidgetKind::Button,
            panel_rect.center_x(),
            panel_rect.center_y(),
        );
        assert_eq!(btn_id, "btn_1");
        assert_eq!(doc.find_widget(&panel_id).expect("panel").children.len(), 1);

        let btn_rect = doc
            .find_widget_canvas_rect(&btn_id)
            .expect("btn canvas rect");
        assert_eq!(
            doc.hit_test(btn_rect.center_x(), btn_rect.center_y()),
            Some(btn_id.clone())
        );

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

        let dup_id = doc.duplicate_selected().expect("duplicate");
        assert_eq!(dup_id, "btn_2");
        assert!(doc.rename_widget_id(&dup_id, "btn_cancel").is_ok());
        assert!(doc.rename_widget_id("btn_cancel", "btn_1").is_err());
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

        let guides =
            doc.move_widget_from(&b2, b2_start.0, b2_start.1, (b1_x - b2_start.0) + 2.0, 0.0);
        let b2_after = doc.find_widget(&b2).expect("b2");
        assert!((b2_after.x - b1_x).abs() < 0.01);
        assert!(guides
            .iter()
            .any(|g| matches!(g, SnapGuide::Vertical(gx) if (*gx - b1_x).abs() < 0.01)));
    }

    #[test]
    fn expanded_toolbox_controls_round_trip_and_nest_inside_new_containers() {
        let items = WidgetKind::toolbox_items();
        assert!(items.len() >= 24);

        let mut form = FormDesign::new_empty("AllToolsForm");
        for (idx, &kind) in items.iter().enumerate() {
            assert!(!kind.display_name().is_empty());
            assert!(!kind.description().is_empty());
            let (w, h) = kind.default_size();
            let (mw, mh) = kind.min_size();
            assert!(w >= mw && h >= mh);
            assert!(ToolboxCategory::ALL.contains(&kind.category()));

            let id = format!("{}_{}", kind.id_prefix(), idx + 1);
            assert!(is_valid_widget_id(&id));
            form.root
                .children
                .push(WidgetNode::new(id, kind, 16.0, 16.0));
        }

        let json = form.to_json_pretty().expect("serialize all tools");
        let parsed = FormDesign::from_json(&json).expect("deserialize all tools");
        assert_eq!(form, parsed);

        // Verify new containers (GroupBox, ScrollViewer, TabControl) nest children with insets.
        let mut doc = DesignerDocument::new_empty("ContainerTest");
        doc.design.snap_to_grid = false;

        let grp_id = doc.add_widget_at(WidgetKind::GroupBox, 160.0, 110.0);
        let grp_rect = doc.find_widget_canvas_rect(&grp_id).expect("grp rect");
        let child_in_grp = doc.add_widget_at(
            WidgetKind::RadioButton,
            grp_rect.center_x(),
            grp_rect.center_y(),
        );
        assert_eq!(doc.find_widget(&grp_id).expect("grp").children.len(), 1);
        let child_rect = doc
            .find_widget_canvas_rect(&child_in_grp)
            .expect("child rect");
        assert!(child_rect.y >= grp_rect.y + 18.0);

        let tab_id = doc.add_widget_at(WidgetKind::TabControl, 460.0, 130.0);
        let tab_rect = doc.find_widget_canvas_rect(&tab_id).expect("tab rect");
        let child_in_tab = doc.add_widget_at(
            WidgetKind::ToggleSwitch,
            tab_rect.center_x(),
            tab_rect.center_y(),
        );
        assert_eq!(doc.find_widget(&tab_id).expect("tab").children.len(), 1);
        let tab_child_rect = doc
            .find_widget_canvas_rect(&child_in_tab)
            .expect("tab child rect");
        assert!(tab_child_rect.y >= tab_rect.y + 26.0);
    }

    #[test]
    fn supports_lock_visibility_z_order_tab_order_and_validation_rules() {
        let mut doc = DesignerDocument::new_empty("LayerTest");
        doc.design.snap_to_grid = false;
        let b1 = doc.add_widget_at(WidgetKind::TextBox, 100.0, 60.0);
        let b2 = doc.add_widget_at(WidgetKind::Button, 100.0, 120.0);

        assert!(doc.toggle_lock(&b1));
        assert!(doc.is_widget_locked(&b1));
        assert!(doc.toggle_visibility(&b2));
        let b2_rect = doc.find_widget_canvas_rect(&b2).expect("b2 rect");
        assert_ne!(
            doc.hit_test(b2_rect.center_x(), b2_rect.center_y()),
            Some(b2.clone())
        );

        assert!(doc.toggle_visibility(&b2));
        let assigned = doc.auto_assign_tab_order();
        assert_eq!(assigned, 2);
        assert_eq!(doc.find_widget(&b1).and_then(|w| w.tab_index), Some(1));
        assert_eq!(doc.find_widget(&b2).and_then(|w| w.tab_index), Some(2));

        doc.select(Some(b2.clone()));
        assert!(doc.move_selected_backward());
        assert_eq!(doc.design.root.children[0].id, b2);
        assert!(doc.move_selected_forward());
        assert_eq!(doc.design.root.children[1].id, b2);

        let rule = ValidationRule {
            required: true,
            min_length: Some(5),
            max_length: Some(20),
            pattern: "@".to_string(),
            error_message: String::new(),
        };
        assert!(rule.validate_text("", "Email").is_err());
        assert!(rule.validate_text("abc", "Email").is_err());
        assert!(rule.validate_text("noatsign", "Email").is_err());
        assert!(rule.validate_text("hi@formix.dev", "Email").is_ok());
    }

    #[test]
    fn supports_v15_widgets_i18n_routing_audit_and_linked_component_sync() {
        let mut form = FormDesign::new_empty("AnalyticsForm");
        assert_eq!(WidgetKind::toolbox_items().len(), 32);

        let mut card = WidgetNode::new("card_kpi", WidgetKind::Card, 16.0, 16.0);
        let grid = WidgetNode::new("tbl_orders", WidgetKind::DataGrid, 16.0, 40.0);
        let chart = WidgetNode::new("cht_rev", WidgetKind::Chart, 16.0, 220.0);
        let ico = WidgetNode::new("ico_star", WidgetKind::Icon, 340.0, 220.0);
        let mut btn = WidgetNode::new("btn_settings", WidgetKind::Button, 340.0, 260.0);
        btn.navigate_to = "SettingsForm".to_string();
        card.children.push(grid);
        form.root.children.extend([card, chart, ico, btn]);

        form.default_locale = "en".to_string();
        let mut tr = BTreeMap::new();
        tr.insert("btn_settings".to_string(), "Ayarlar".to_string());
        form.i18n_strings.insert("tr".to_string(), tr);
        assert_eq!(form.resolve_text(&form.root.children[3], "tr"), "Ayarlar");
        assert_eq!(form.available_locales(), vec!["en", "tr"]);
        assert!(form.audit_design().is_empty());

        // Duplicate ID triggers audit error E002
        form.root
            .children
            .push(WidgetNode::new("ico_star", WidgetKind::Icon, 10.0, 10.0));
        assert!(form
            .audit_design()
            .iter()
            .any(|i| i.code == "E002" && i.severity == DesignAuditSeverity::Error));

        // Linked component sync updates instances while keeping position & ID
        let mut lib = ComponentLibrary::default();
        let mut doc = DesignerDocument::new_empty("SyncForm");
        let inst_id = lib
            .instantiate_into(&mut doc, 0, 40.0, 60.0)
            .expect("instance");
        lib.components[0].root.width = 480.0;
        let synced = lib.sync_instances_in_doc(&mut doc);
        assert_eq!(synced, 1);
        let updated = doc.find_widget(&inst_id).expect("synced instance");
        assert!((updated.x - 40.0).abs() < 0.01);
        assert!((updated.width - 480.0).abs() < 0.01);
    }
}
