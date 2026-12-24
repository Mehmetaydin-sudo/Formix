pub mod client;
pub mod error;
pub mod protocol;
pub mod transport;

pub use client::{run_dap_over_streams, DapClient, DapCommand, DapLaunchConfig};
pub use error::DapError;
pub use protocol::{
    build_configuration_done_request, build_continue_request, build_disconnect_request,
    build_evaluate_request, build_initialize_request, build_launch_request, build_next_request,
    build_scopes_request, build_set_breakpoints_request, build_set_conditional_breakpoints_request,
    build_stack_trace_request, build_step_in_request, build_step_out_request,
    build_variables_request, missing_adapter_install_hint, DapEvent, DapStatus, StackFrameInfo,
    VariableInfo,
};
pub use transport::{encode_dap_message, read_dap_message, write_dap_message};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::io::BufReader;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn frames_and_parses_dap_messages_cleanly() {
        let bp_req = build_set_breakpoints_request(3, &PathBuf::from("src/main.cpp"), &[12, 25]);
        let bytes = encode_dap_message(&bp_req).expect("encode");
        let header_str = String::from_utf8_lossy(&bytes);
        assert!(header_str.starts_with("Content-Length: "));

        let mut reader = BufReader::new(bytes.as_slice());
        let decoded = read_dap_message(&mut reader)
            .await
            .expect("read")
            .expect("some");
        assert_eq!(decoded["command"], "setBreakpoints");
        assert_eq!(decoded["arguments"]["breakpoints"][0]["line"], 12);
        assert_eq!(decoded["arguments"]["breakpoints"][1]["line"], 25);

        let huge = b"Content-Length: 999999999999\r\n\r\n";
        let mut bad_reader = BufReader::new(huge.as_slice());
        assert!(read_dap_message(&mut bad_reader).await.is_err());
    }

    #[tokio::test]
    async fn completes_full_dap_handshake_stopped_stacktrace_locals_over_mock_adapter() {
        let (client_read, mut mock_write) = tokio::io::duplex(8192);
        let (mut mock_read, client_write) = tokio::io::duplex(8192);

        let mut initial_bps = HashMap::new();
        initial_bps.insert(PathBuf::from("main.cpp"), vec![7]);

        let cfg = DapLaunchConfig {
            adapter_id: "mock-dap".to_string(),
            adapter_command: "mock-dap".to_string(),
            adapter_args: vec![],
            program: PathBuf::from("demo.exe"),
            cwd: PathBuf::from("."),
            initial_breakpoints: initial_bps,
        };

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (ev_tx, ev_rx) = crossbeam_channel::unbounded();

        // Spawn mock DAP adapter on duplex streams.
        let mock_task = tokio::spawn(async move {
            let mut r = BufReader::new(&mut mock_read);
            while let Ok(Some(req)) = read_dap_message(&mut r).await {
                let seq = req["seq"].as_i64().unwrap_or(1);
                let cmd = req["command"].as_str().unwrap_or("");
                match cmd {
                    "initialize" => {
                        let resp = json!({
                            "seq": 1, "type": "response", "request_seq": seq,
                            "success": true, "command": "initialize", "body": {}
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("init resp");
                    }
                    "launch" => {
                        let resp = json!({
                            "seq": 2, "type": "response", "request_seq": seq,
                            "success": true, "command": "launch"
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("launch resp");
                        let init_ev = json!({ "seq": 3, "type": "event", "event": "initialized" });
                        write_dap_message(&mut mock_write, &init_ev)
                            .await
                            .expect("initialized ev");
                    }
                    "setBreakpoints" => {
                        let resp = json!({
                            "seq": 4, "type": "response", "request_seq": seq,
                            "success": true, "command": "setBreakpoints",
                            "body": { "breakpoints": [{ "verified": true, "line": 7 }] }
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("bp resp");
                    }
                    "configurationDone" => {
                        let resp = json!({
                            "seq": 5, "type": "response", "request_seq": seq,
                            "success": true, "command": "configurationDone"
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("cfg done");
                        let stopped = json!({
                            "seq": 6, "type": "event", "event": "stopped",
                            "body": { "reason": "breakpoint", "threadId": 1 }
                        });
                        write_dap_message(&mut mock_write, &stopped)
                            .await
                            .expect("stopped ev");
                    }
                    "stackTrace" => {
                        let resp = json!({
                            "seq": 7, "type": "response", "request_seq": seq,
                            "success": true, "command": "stackTrace",
                            "body": {
                                "stackFrames": [{
                                    "id": 100, "name": "main",
                                    "source": { "path": "main.cpp" },
                                    "line": 7, "column": 1
                                }]
                            }
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("stack resp");
                    }
                    "scopes" => {
                        let resp = json!({
                            "seq": 8, "type": "response", "request_seq": seq,
                            "success": true, "command": "scopes",
                            "body": {
                                "scopes": [{ "name": "Locals", "variablesReference": 500 }]
                            }
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("scopes resp");
                    }
                    "variables" => {
                        let resp = json!({
                            "seq": 9, "type": "response", "request_seq": seq,
                            "success": true, "command": "variables",
                            "body": {
                                "variables": [
                                    { "name": "count", "value": "42", "type": "int" }
                                ]
                            }
                        });
                        write_dap_message(&mut mock_write, &resp)
                            .await
                            .expect("vars resp");
                    }
                    "disconnect" => {
                        break;
                    }
                    _ => {}
                }
            }
        });

        let client_task = tokio::spawn(async move {
            run_dap_over_streams(
                cfg,
                BufReader::new(client_read),
                client_write,
                cmd_rx,
                ev_tx,
                Arc::new(|| {}),
            )
            .await;
        });

        let mut saw_paused_line_7 = false;
        let mut saw_stack_main = false;
        let mut saw_local_count = false;

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline
            && !(saw_paused_line_7 && saw_stack_main && saw_local_count)
        {
            while let Ok(ev) = ev_rx.try_recv() {
                match ev {
                    DapEvent::StatusChanged(DapStatus::Paused { line: 7, .. }) => {
                        saw_paused_line_7 = true;
                    }
                    DapEvent::StackTrace(frames)
                        if frames.first().is_some_and(|f| f.name == "main") =>
                    {
                        saw_stack_main = true;
                    }
                    DapEvent::Locals(vars)
                        if vars
                            .first()
                            .is_some_and(|v| v.name == "count" && v.value == "42") =>
                    {
                        saw_local_count = true;
                    }
                    _ => {}
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }

        let _ = cmd_tx.send(DapCommand::Disconnect);
        let _ = client_task.await;
        let _ = mock_task.await;

        assert!(saw_paused_line_7, "expected Paused at line 7");
        assert!(saw_stack_main, "expected StackTrace containing main");
        assert!(saw_local_count, "expected Locals containing count = 42");
    }
}
