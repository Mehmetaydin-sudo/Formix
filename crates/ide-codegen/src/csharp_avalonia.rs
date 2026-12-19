use crate::error::CodegenError;
use crate::util::{
    collect_descendants, escape_string_literal, sanitize_ident, to_pascal_ident,
    AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Code generator targeting **C# / Avalonia UI** (`FormName.designer.cs` + `FormName.cs`).
#[derive(Debug, Default)]
pub struct CSharpAvaloniaGenerator;

impl CodeGenerator for CSharpAvaloniaGenerator {
    fn target_id(&self) -> &str {
        "csharp_avalonia"
    }

    fn display_name(&self) -> &str {
        "C# (Avalonia UI)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let class_name = to_pascal_ident(form_name, "MainForm");
        let designer_content = render_designer_cs(doc, &class_name);
        let user_stub_content = render_user_stub_cs(doc, &class_name);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(format!("{class_name}.designer.cs")),
                content: designer_content,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("{class_name}.cs")),
                content: user_stub_content,
            },
        })
    }
}

fn avalonia_control_type(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Window => "Window",
        WidgetKind::Panel => "Canvas",
        WidgetKind::StackPanel => "StackPanel",
        WidgetKind::Grid => "Grid",
        WidgetKind::Button => "Button",
        WidgetKind::Label => "TextBlock",
        WidgetKind::TextBox => "TextBox",
        WidgetKind::CheckBox => "CheckBox",
        WidgetKind::ComboBox => "ComboBox",
        WidgetKind::Slider => "Slider",
        WidgetKind::ProgressBar => "ProgressBar",
        WidgetKind::ListBox => "ListBox",
    }
}

fn avalonia_event_binding(
    kind: WidgetKind,
    event_name: &str,
) -> Option<(&'static str, &'static str)> {
    match (kind, event_name) {
        (WidgetKind::Button, "on_click") => Some(("Click", "RoutedEventArgs")),
        (
            WidgetKind::Panel | WidgetKind::StackPanel | WidgetKind::Grid | WidgetKind::Label,
            "on_click",
        ) => Some(("PointerPressed", "Avalonia.Input.PointerPressedEventArgs")),
        (WidgetKind::TextBox, "on_text_changed") => Some(("TextChanged", "TextChangedEventArgs")),
        (WidgetKind::TextBox, "on_submit") => Some(("KeyDown", "Avalonia.Input.KeyEventArgs")),
        (WidgetKind::CheckBox, "on_checked_changed") => {
            Some(("IsCheckedChanged", "RoutedEventArgs"))
        }
        (WidgetKind::ComboBox | WidgetKind::ListBox, "on_selection_changed") => {
            Some(("SelectionChanged", "SelectionChangedEventArgs"))
        }
        (WidgetKind::Slider, "on_value_changed") => Some((
            "ValueChanged",
            "Avalonia.Controls.Primitives.RangeBaseValueChangedEventArgs",
        )),
        (WidgetKind::Window, "on_load") => Some(("Opened", "EventArgs")),
        (WidgetKind::Window, "on_close") => Some(("Closed", "EventArgs")),
        _ => None,
    }
}

fn render_designer_cs(doc: &UiDocument, class_name: &str) -> String {
    let mut out = String::new();
    let mut descendants = Vec::new();
    collect_descendants(&doc.root, &mut descendants);

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(out, "using System;");
    let _ = writeln!(out, "using Avalonia;");
    let _ = writeln!(out, "using Avalonia.Controls;");
    let _ = writeln!(out, "using Avalonia.Interactivity;");
    let _ = writeln!(out, "using Avalonia.Media;");
    let _ = writeln!(out);
    let _ = writeln!(out, "namespace FormixApp;");
    let _ = writeln!(out);
    let _ = writeln!(out, "public partial class {class_name} : Window");
    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "    private Canvas _rootCanvas = null!;");

    for widget in &descendants {
        let field = sanitize_ident(&widget.id, "control");
        let ty = avalonia_control_type(widget.kind);
        let _ = writeln!(out, "    private {ty} {field} = null!;");
    }

    let _ = writeln!(out);
    let _ = writeln!(out, "    private void InitializeComponent()");
    let _ = writeln!(out, "    {{");
    let _ = writeln!(
        out,
        "        Title = \"{}\";",
        escape_string_literal(&doc.root.text)
    );
    let _ = writeln!(out, "        Width = {:.0};", doc.root.width);
    let _ = writeln!(out, "        Height = {:.0};", doc.root.height);

    for (ev_name, handler_raw) in &doc.root.events {
        if let Some((av_event, _)) = avalonia_event_binding(WidgetKind::Window, ev_name) {
            let handler = sanitize_ident(handler_raw, "OnWindowEvent");
            let _ = writeln!(out, "        this.{av_event} += {handler};");
        }
    }

    let _ = writeln!(out);
    let _ = writeln!(out, "        _rootCanvas = new Canvas();");
    let _ = writeln!(out);

    for child in &doc.root.children {
        emit_widget_init_cs(&mut out, child, "_rootCanvas", WidgetKind::Window);
    }

    let _ = writeln!(out, "        Content = _rootCanvas;");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");

    out
}

fn emit_widget_init_cs(
    out: &mut String,
    widget: &WidgetNode,
    parent_var: &str,
    parent_kind: WidgetKind,
) {
    let field = sanitize_ident(&widget.id, "control");
    let ty = avalonia_control_type(widget.kind);

    let _ = writeln!(out, "        {field} = new {ty}");
    let _ = writeln!(out, "        {{");

    if !matches!(parent_kind, WidgetKind::Grid) {
        let _ = writeln!(out, "            Width = {:.0},", widget.width);
    }
    if !matches!(parent_kind, WidgetKind::Grid) || widget.kind != WidgetKind::Label {
        let _ = writeln!(out, "            Height = {:.0},", widget.height);
    }
    let _ = writeln!(out, "            IsEnabled = {},", widget.style.enabled);
    let _ = writeln!(out, "            IsVisible = {},", widget.style.visible);

    let m = widget.layout_props.margin;
    if m.iter().any(|&v| v.abs() > f32::EPSILON) {
        let _ = writeln!(
            out,
            "            Margin = new Thickness({:.0}, {:.0}, {:.0}, {:.0}),",
            m[0], m[1], m[2], m[3]
        );
    }

    match widget.kind {
        WidgetKind::StackPanel => {
            let sp = &widget.layout_props.stack_panel;
            let orient = match sp.orientation {
                Orientation::Vertical => "Avalonia.Layout.Orientation.Vertical",
                Orientation::Horizontal => "Avalonia.Layout.Orientation.Horizontal",
            };
            let _ = writeln!(out, "            Orientation = {orient},");
            let _ = writeln!(out, "            Spacing = {:.1},", sp.spacing);
        }
        WidgetKind::Grid => {
            let gp = &widget.layout_props.grid;
            let rows_spec = if gp.rows.is_empty() {
                "*".to_string()
            } else {
                gp.rows.join(", ")
            };
            let cols_spec = if gp.columns.is_empty() {
                "*".to_string()
            } else {
                gp.columns.join(", ")
            };
            let _ = writeln!(
                out,
                "            RowDefinitions = RowDefinitions.Parse(\"{}\"),",
                escape_string_literal(&rows_spec)
            );
            let _ = writeln!(
                out,
                "            ColumnDefinitions = ColumnDefinitions.Parse(\"{}\"),",
                escape_string_literal(&cols_spec)
            );
        }
        WidgetKind::Button => {
            let _ = writeln!(
                out,
                "            Content = \"{}\",",
                escape_string_literal(&widget.text)
            );
            let _ = writeln!(out, "            FontSize = {:.1},", widget.style.font_size);
        }
        WidgetKind::Label => {
            let _ = writeln!(
                out,
                "            Text = \"{}\",",
                escape_string_literal(&widget.text)
            );
            let _ = writeln!(out, "            FontSize = {:.1},", widget.style.font_size);
        }
        WidgetKind::TextBox => {
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "            Text = \"{}\",",
                    escape_string_literal(&widget.text)
                );
            }
            if !widget.placeholder.is_empty() {
                let _ = writeln!(
                    out,
                    "            Watermark = \"{}\",",
                    escape_string_literal(&widget.placeholder)
                );
            }
            let _ = writeln!(out, "            FontSize = {:.1},", widget.style.font_size);
        }
        WidgetKind::CheckBox => {
            let _ = writeln!(
                out,
                "            Content = \"{}\",",
                escape_string_literal(&widget.text)
            );
            let _ = writeln!(out, "            IsChecked = {},", widget.checked);
            let _ = writeln!(out, "            FontSize = {:.1},", widget.style.font_size);
        }
        WidgetKind::ComboBox => {
            let _ = writeln!(out, "            FontSize = {:.1},", widget.style.font_size);
        }
        WidgetKind::Slider => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let val = widget.value.clamp(widget.min_value, max_v);
            let _ = writeln!(out, "            Minimum = {:.1},", widget.min_value);
            let _ = writeln!(out, "            Maximum = {:.1},", max_v);
            let _ = writeln!(out, "            Value = {:.1},", val);
        }
        WidgetKind::ProgressBar => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let val = widget.value.clamp(widget.min_value, max_v);
            let _ = writeln!(out, "            Minimum = {:.1},", widget.min_value);
            let _ = writeln!(out, "            Maximum = {:.1},", max_v);
            let _ = writeln!(out, "            Value = {:.1},", val);
        }
        WidgetKind::ListBox => {
            let _ = writeln!(out, "            FontSize = {:.1},", widget.style.font_size);
        }
        WidgetKind::Panel | WidgetKind::Window => {}
    }

    if let Some([r, g, b]) = widget.style.background {
        let _ = writeln!(
            out,
            "            Background = new SolidColorBrush(Color.FromRgb({r}, {g}, {b})),"
        );
    }
    if let Some([r, g, b]) = widget.style.foreground {
        if !matches!(
            widget.kind,
            WidgetKind::Panel | WidgetKind::StackPanel | WidgetKind::Grid | WidgetKind::Window
        ) {
            let _ = writeln!(
                out,
                "            Foreground = new SolidColorBrush(Color.FromRgb({r}, {g}, {b})),"
            );
        }
    }

    let _ = writeln!(out, "        }};");

    if matches!(widget.kind, WidgetKind::ComboBox | WidgetKind::ListBox) && !widget.items.is_empty()
    {
        let quoted: Vec<String> = widget
            .items
            .iter()
            .map(|s| format!("\"{}\"", escape_string_literal(s)))
            .collect();
        let _ = writeln!(
            out,
            "        {field}.ItemsSource = new[] {{ {} }};",
            quoted.join(", ")
        );
        if widget.kind == WidgetKind::ComboBox && widget.selected_index < widget.items.len() {
            let _ = writeln!(
                out,
                "        {field}.SelectedIndex = {};",
                widget.selected_index
            );
        }
    }

    match parent_kind {
        WidgetKind::Grid => {
            let _ = writeln!(
                out,
                "        Grid.SetRow({field}, {});",
                widget.layout_props.grid_row
            );
            let _ = writeln!(
                out,
                "        Grid.SetColumn({field}, {});",
                widget.layout_props.grid_col
            );
        }
        WidgetKind::StackPanel => {}
        _ => {
            let _ = writeln!(out, "        Canvas.SetLeft({field}, {:.0});", widget.x);
            let _ = writeln!(out, "        Canvas.SetTop({field}, {:.0});", widget.y);
        }
    }

    for (ev_name, handler_raw) in &widget.events {
        if let Some((av_event, _)) = avalonia_event_binding(widget.kind, ev_name) {
            let handler = sanitize_ident(handler_raw, "OnEvent");
            let _ = writeln!(out, "        {field}.{av_event} += {handler};");
        }
    }

    for nested in &widget.children {
        emit_widget_init_cs(out, nested, &field, widget.kind);
    }

    let _ = writeln!(out, "        {parent_var}.Children.Add({field});");
    let _ = writeln!(out);
}

fn render_user_stub_cs(doc: &UiDocument, class_name: &str) -> String {
    let mut out = String::new();
    let mut handlers: BTreeSet<(String, &'static str)> = BTreeSet::new();

    collect_event_handlers_cs(&doc.root, &mut handlers);

    let _ = writeln!(out, "using System;");
    let _ = writeln!(out, "using Avalonia.Controls;");
    let _ = writeln!(out, "using Avalonia.Interactivity;");
    let _ = writeln!(out);
    let _ = writeln!(out, "namespace FormixApp;");
    let _ = writeln!(out);
    let _ = writeln!(out, "public partial class {class_name} : Window");
    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "    public {class_name}()");
    let _ = writeln!(out, "    {{");
    let _ = writeln!(out, "        InitializeComponent();");
    let _ = writeln!(out, "    }}");

    for (handler_name, args_type) in handlers {
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "    private void {handler_name}(object? sender, {args_type} e)"
        );
        let _ = writeln!(out, "    {{");
        let _ = writeln!(out, "        // TODO: Add event logic");
        let _ = writeln!(out, "    }}");
    }

    let _ = writeln!(out, "}}");
    out
}

fn collect_event_handlers_cs(node: &WidgetNode, out: &mut BTreeSet<(String, &'static str)>) {
    for (ev_name, handler_raw) in &node.events {
        if let Some((_, args_type)) = avalonia_event_binding(node.kind, ev_name) {
            let handler = sanitize_ident(handler_raw, "OnEvent");
            out.insert((handler, args_type));
        }
    }
    for child in &node.children {
        collect_event_handlers_cs(child, out);
    }
}
