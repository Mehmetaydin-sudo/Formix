use crate::error::CodegenError;
use crate::util::{
    collect_descendants, escape_string_literal, sanitize_ident, to_pascal_ident,
    AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{WidgetKind, WidgetNode};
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
        WidgetKind::Button => "Button",
        WidgetKind::Label => "TextBlock",
        WidgetKind::TextBox => "TextBox",
        WidgetKind::CheckBox => "CheckBox",
        WidgetKind::ComboBox => "ComboBox",
        WidgetKind::ProgressBar => "ProgressBar",
    }
}

fn avalonia_event_binding(
    kind: WidgetKind,
    event_name: &str,
) -> Option<(&'static str, &'static str)> {
    match (kind, event_name) {
        (WidgetKind::Button, "on_click") => Some(("Click", "RoutedEventArgs")),
        (WidgetKind::Panel | WidgetKind::Label, "on_click") => {
            Some(("PointerPressed", "Avalonia.Input.PointerPressedEventArgs"))
        }
        (WidgetKind::TextBox, "on_text_changed") => Some(("TextChanged", "TextChangedEventArgs")),
        (WidgetKind::TextBox, "on_submit") => Some(("KeyDown", "Avalonia.Input.KeyEventArgs")),
        (WidgetKind::CheckBox, "on_checked_changed") => {
            Some(("IsCheckedChanged", "RoutedEventArgs"))
        }
        (WidgetKind::ComboBox, "on_selection_changed") => {
            Some(("SelectionChanged", "SelectionChangedEventArgs"))
        }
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

    // Root window events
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
        emit_widget_init_cs(&mut out, child, "_rootCanvas");
    }

    let _ = writeln!(out, "        Content = _rootCanvas;");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");

    out
}

fn emit_widget_init_cs(out: &mut String, widget: &WidgetNode, parent_canvas: &str) {
    let field = sanitize_ident(&widget.id, "control");
    let ty = avalonia_control_type(widget.kind);

    let _ = writeln!(out, "        {field} = new {ty}");
    let _ = writeln!(out, "        {{");
    let _ = writeln!(out, "            Width = {:.0},", widget.width);
    let _ = writeln!(out, "            Height = {:.0},", widget.height);
    let _ = writeln!(out, "            IsEnabled = {},", widget.style.enabled);
    let _ = writeln!(out, "            IsVisible = {},", widget.style.visible);

    match widget.kind {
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
        WidgetKind::ProgressBar => {
            let _ = writeln!(out, "            Minimum = 0,");
            let _ = writeln!(out, "            Maximum = 100,");
            let _ = writeln!(
                out,
                "            Value = {:.1},",
                (widget.progress.clamp(0.0, 1.0)) * 100.0
            );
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
        if !matches!(widget.kind, WidgetKind::Panel | WidgetKind::Window) {
            let _ = writeln!(
                out,
                "            Foreground = new SolidColorBrush(Color.FromRgb({r}, {g}, {b})),"
            );
        }
    }

    let _ = writeln!(out, "        }};");

    if widget.kind == WidgetKind::ComboBox && !widget.items.is_empty() {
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
    }

    let _ = writeln!(out, "        Canvas.SetLeft({field}, {:.0});", widget.x);
    let _ = writeln!(out, "        Canvas.SetTop({field}, {:.0});", widget.y);

    for (ev_name, handler_raw) in &widget.events {
        if let Some((av_event, _)) = avalonia_event_binding(widget.kind, ev_name) {
            let handler = sanitize_ident(handler_raw, "OnEvent");
            let _ = writeln!(out, "        {field}.{av_event} += {handler};");
        }
    }

    for nested in &widget.children {
        emit_widget_init_cs(out, nested, &field);
    }

    let _ = writeln!(out, "        {parent_canvas}.Children.Add({field});");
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
