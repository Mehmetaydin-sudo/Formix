use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DapStatus {
    Idle,
    Starting(String),
    Running,
    Paused {
        file: Option<PathBuf>,
        line: u32,
        thread_id: i64,
    },
    Unavailable(String),
    Terminated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackFrameInfo {
    pub id: i64,
    pub name: String,
    pub file: Option<PathBuf>,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableInfo {
    pub name: String,
    pub value: String,
    pub var_type: Option<String>,
}

#[derive(Debug, Clone)]
pub enum DapEvent {
    StatusChanged(DapStatus),
    Output {
        category: String,
        text: String,
    },
    StackTrace(Vec<StackFrameInfo>),
    Locals(Vec<VariableInfo>),
    EvaluateResult {
        expression: String,
        result: String,
        var_type: Option<String>,
    },
    Terminated,
}

pub fn build_initialize_request(seq: i64, adapter_id: &str) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "initialize",
        "arguments": {
            "clientID": "formix",
            "clientName": "Formix IDE",
            "adapterID": adapter_id,
            "linesStartAt1": true,
            "columnsStartAt1": true,
            "pathFormat": "path",
            "supportsVariableType": true
        }
    })
}

pub fn build_launch_request(seq: i64, program: &Path, cwd: &Path) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "launch",
        "arguments": {
            "program": program.to_string_lossy(),
            "cwd": cwd.to_string_lossy(),
            "stopOnEntry": false
        }
    })
}

pub fn build_set_breakpoints_request(seq: i64, file: &Path, lines: &[u32]) -> Value {
    let bps: Vec<Value> = lines.iter().map(|&line| json!({ "line": line })).collect();
    json!({
        "seq": seq,
        "type": "request",
        "command": "setBreakpoints",
        "arguments": {
            "source": {
                "path": file.to_string_lossy()
            },
            "breakpoints": bps
        }
    })
}

pub fn build_set_conditional_breakpoints_request(
    seq: i64,
    file: &Path,
    breakpoints: &[(u32, Option<String>)],
) -> Value {
    let bps: Vec<Value> = breakpoints
        .iter()
        .map(
            |(line, cond)| match cond.as_deref().filter(|c| !c.trim().is_empty()) {
                Some(c) => json!({ "line": line, "condition": c }),
                None => json!({ "line": line }),
            },
        )
        .collect();
    json!({
        "seq": seq,
        "type": "request",
        "command": "setBreakpoints",
        "arguments": {
            "source": {
                "path": file.to_string_lossy()
            },
            "breakpoints": bps
        }
    })
}

pub fn build_evaluate_request(seq: i64, expression: &str, frame_id: Option<i64>) -> Value {
    let mut args = json!({
        "expression": expression,
        "context": "watch"
    });
    if let Some(fid) = frame_id {
        args["frameId"] = json!(fid);
    }
    json!({
        "seq": seq,
        "type": "request",
        "command": "evaluate",
        "arguments": args
    })
}

pub fn build_configuration_done_request(seq: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "configurationDone",
        "arguments": {}
    })
}

pub fn build_continue_request(seq: i64, thread_id: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "continue",
        "arguments": { "threadId": thread_id }
    })
}

pub fn build_next_request(seq: i64, thread_id: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "next",
        "arguments": { "threadId": thread_id }
    })
}

pub fn build_step_in_request(seq: i64, thread_id: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "stepIn",
        "arguments": { "threadId": thread_id }
    })
}

pub fn build_step_out_request(seq: i64, thread_id: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "stepOut",
        "arguments": { "threadId": thread_id }
    })
}

pub fn build_stack_trace_request(seq: i64, thread_id: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "stackTrace",
        "arguments": {
            "threadId": thread_id,
            "startFrame": 0,
            "levels": 30
        }
    })
}

pub fn build_scopes_request(seq: i64, frame_id: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "scopes",
        "arguments": { "frameId": frame_id }
    })
}

pub fn build_variables_request(seq: i64, variables_reference: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "variables",
        "arguments": { "variablesReference": variables_reference }
    })
}

pub fn build_disconnect_request(seq: i64) -> Value {
    json!({
        "seq": seq,
        "type": "request",
        "command": "disconnect",
        "arguments": { "terminateDebuggee": true }
    })
}

pub fn parse_stack_trace_response(msg: &Value) -> Vec<StackFrameInfo> {
    let Some(frames) = msg
        .get("body")
        .and_then(|b| b.get("stackFrames"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    frames
        .iter()
        .filter_map(|f| {
            let id = f.get("id")?.as_i64()?;
            let name = f
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("<frame>")
                .to_string();
            let file = f
                .get("source")
                .and_then(|s| s.get("path"))
                .and_then(Value::as_str)
                .map(PathBuf::from);
            let line = f.get("line").and_then(Value::as_u64).unwrap_or(1) as u32;
            let column = f.get("column").and_then(Value::as_u64).unwrap_or(1) as u32;
            Some(StackFrameInfo {
                id,
                name,
                file,
                line,
                column,
            })
        })
        .collect()
}

pub fn parse_first_locals_scope_ref(msg: &Value) -> Option<i64> {
    let scopes = msg
        .get("body")
        .and_then(|b| b.get("scopes"))
        .and_then(Value::as_array)?;

    // Prefer a scope named "Locals" / "Local", otherwise take the first non-zero scope.
    let preferred = scopes.iter().find(|s| {
        s.get("name")
            .and_then(Value::as_str)
            .is_some_and(|n| n.to_ascii_lowercase().contains("local"))
    });
    preferred
        .or_else(|| scopes.first())
        .and_then(|s| s.get("variablesReference"))
        .and_then(Value::as_i64)
        .filter(|&r| r > 0)
}

pub fn parse_variables_response(msg: &Value) -> Vec<VariableInfo> {
    let Some(vars) = msg
        .get("body")
        .and_then(|b| b.get("variables"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    vars.iter()
        .filter_map(|v| {
            let name = v.get("name")?.as_str()?.to_string();
            let value = v
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let var_type = v
                .get("type")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            Some(VariableInfo {
                name,
                value,
                var_type,
            })
        })
        .collect()
}

/// Returns a clear, actionable installation hint when a DAP adapter is missing from `PATH`.
pub fn missing_adapter_install_hint(command: &str) -> String {
    let lower = command.to_ascii_lowercase();
    if lower.contains("lldb") {
        format!(
            "'{command}' PATH içinde bulunamadı. Kurulum: Windows → 'winget install LLVM.LLVM' | Arch → 'sudo pacman -S lldb'"
        )
    } else if lower.contains("netcoredbg") {
        format!(
            "'{command}' PATH içinde bulunamadı. Kurulum: Samsung netcoredbg GitHub Releases | Arch AUR → 'yay -S netcoredbg'"
        )
    } else {
        format!("Debug adaptörü '{command}' PATH içinde bulunamadı. Kurup PATH'e ekleyin.")
    }
}
