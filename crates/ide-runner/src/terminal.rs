use crate::ansi::AnsiCleaner;
use crate::error::RunnerError;
use crossbeam_channel::{unbounded, Receiver, Sender};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use tracing::{info, warn};

/// Detected platform shell configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellConfig {
    pub program: String,
    pub args: Vec<String>,
    pub display_name: String,
}

/// Automatically selects the native default shell for the current operating system.
pub fn detect_default_shell() -> ShellConfig {
    #[cfg(target_os = "windows")]
    {
        if std::env::var_os("FORMIX_PREFER_CMD").is_none() {
            ShellConfig {
                program: "powershell.exe".to_string(),
                args: vec!["-NoLogo".to_string()],
                display_name: "PowerShell".to_string(),
            }
        } else {
            let comspec = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
            ShellConfig {
                program: comspec,
                args: Vec::new(),
                display_name: "cmd.exe".to_string(),
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let shell_path = std::env::var("SHELL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "/bin/sh".to_string());

        let display_name = Path::new(&shell_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("shell")
            .to_string();

        ShellConfig {
            program: shell_path,
            args: Vec::new(),
            display_name,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TerminalEvent {
    Output(String),
    Exited(String),
}

/// Bounded line-based scrollback buffer for the embedded terminal panel.
#[derive(Debug, Clone)]
pub struct TerminalBuffer {
    lines: VecDeque<String>,
    max_lines: usize,
}

impl Default for TerminalBuffer {
    fn default() -> Self {
        Self::new(3000)
    }
}

impl TerminalBuffer {
    pub fn new(max_lines: usize) -> Self {
        let mut lines = VecDeque::new();
        lines.push_back(String::new());
        Self {
            lines,
            max_lines: max_lines.max(100),
        }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.lines.push_back(String::new());
    }

    pub fn append_output(&mut self, text: &str) {
        if self.lines.is_empty() {
            self.lines.push_back(String::new());
        }

        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                        self.push_new_line();
                    } else if let Some(last) = self.lines.back_mut() {
                        last.clear();
                    }
                }
                '\n' => {
                    self.push_new_line();
                }
                '\x08' => {
                    if let Some(last) = self.lines.back_mut() {
                        last.pop();
                    }
                }
                c => {
                    if let Some(last) = self.lines.back_mut() {
                        last.push(c);
                    }
                }
            }
        }
    }

    fn push_new_line(&mut self) {
        self.lines.push_back(String::new());
        while self.lines.len() > self.max_lines {
            self.lines.pop_front();
        }
    }

    pub fn lines(&self) -> &VecDeque<String> {
        &self.lines
    }

    pub fn as_text(&self) -> String {
        let mut out = String::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(line);
        }
        out
    }
}

/// Live PTY-backed terminal session communicating asynchronously over a channel.
pub struct TerminalSession {
    shell: ShellConfig,
    cwd: PathBuf,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    rx: Receiver<TerminalEvent>,
    size: PtySize,
}

impl TerminalSession {
    pub fn spawn(
        cwd: &Path,
        cols: u16,
        rows: u16,
        on_event_notify: Option<Box<dyn Fn() + Send>>,
    ) -> Result<Self, RunnerError> {
        let shell = detect_default_shell();
        Self::spawn_with_shell(cwd, shell, cols, rows, on_event_notify)
    }

    pub fn spawn_with_shell(
        cwd: &Path,
        shell: ShellConfig,
        cols: u16,
        rows: u16,
        on_event_notify: Option<Box<dyn Fn() + Send>>,
    ) -> Result<Self, RunnerError> {
        let pty_system = native_pty_system();
        let size = PtySize {
            rows: rows.max(8),
            cols: cols.max(20),
            pixel_width: 0,
            pixel_height: 0,
        };

        let pair = pty_system
            .openpty(size)
            .map_err(|err| RunnerError::PtyOpen(err.to_string()))?;

        let mut cmd = CommandBuilder::new(&shell.program);
        for arg in &shell.args {
            cmd.arg(arg);
        }
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| RunnerError::SpawnShell {
                shell: shell.program.clone(),
                cwd: cwd.to_path_buf(),
                reason: err.to_string(),
            })?;

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| RunnerError::PtyStream(err.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| RunnerError::PtyStream(err.to_string()))?;

        let (tx, rx): (Sender<TerminalEvent>, Receiver<TerminalEvent>) = unbounded();
        let shell_name = shell.display_name.clone();

        info!(
            "Spawned embedded PTY terminal ({}) in {:?}",
            shell_name, cwd
        );

        thread::Builder::new()
            .name("formix-pty-reader".to_string())
            .spawn(move || {
                let mut cleaner = AnsiCleaner::new();
                let mut buf = [0u8; 4096];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => {
                            let _ =
                                tx.send(TerminalEvent::Exited(format!("[{shell_name} exited]")));
                            if let Some(ref notify) = on_event_notify {
                                notify();
                            }
                            break;
                        }
                        Ok(n) => {
                            let chunk = String::from_utf8_lossy(&buf[..n]);
                            let cleaned = cleaner.process(&chunk);
                            if !cleaned.is_empty() {
                                if tx.send(TerminalEvent::Output(cleaned)).is_err() {
                                    break;
                                }
                                if let Some(ref notify) = on_event_notify {
                                    notify();
                                }
                            }
                        }
                        Err(err) => {
                            warn!("PTY reader terminated with error: {}", err);
                            let _ = tx.send(TerminalEvent::Exited(format!(
                                "[{shell_name} closed: {err}]"
                            )));
                            if let Some(ref notify) = on_event_notify {
                                notify();
                            }
                            break;
                        }
                    }
                }
            })
            .map_err(|err| RunnerError::PtyStream(err.to_string()))?;

        Ok(Self {
            shell,
            cwd: cwd.to_path_buf(),
            master: pair.master,
            writer,
            child,
            rx,
            size,
        })
    }

    pub fn shell(&self) -> &ShellConfig {
        &self.shell
    }

    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    pub fn receiver(&self) -> &Receiver<TerminalEvent> {
        &self.rx
    }

    pub fn send_input(&mut self, data: &str) -> Result<(), RunnerError> {
        self.writer.write_all(data.as_bytes())?;
        self.writer.flush()?;
        Ok(())
    }

    pub fn send_line(&mut self, line: &str) -> Result<(), RunnerError> {
        #[cfg(target_os = "windows")]
        let newline = "\r\n";
        #[cfg(not(target_os = "windows"))]
        let newline = "\n";

        self.writer.write_all(line.as_bytes())?;
        self.writer.write_all(newline.as_bytes())?;
        self.writer.flush()?;
        Ok(())
    }

    pub fn send_ctrl_c(&mut self) -> Result<(), RunnerError> {
        self.writer.write_all(&[0x03])?;
        self.writer.flush()?;
        Ok(())
    }

    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<(), RunnerError> {
        let cols = cols.max(20);
        let rows = rows.max(8);
        if self.size.cols == cols && self.size.rows == rows {
            return Ok(());
        }
        let next = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };
        self.master
            .resize(next)
            .map_err(|err| RunnerError::PtyResize(err.to_string()))?;
        self.size = next;
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_non_empty_default_shell() {
        let shell = detect_default_shell();
        assert!(!shell.program.is_empty());
        assert!(!shell.display_name.is_empty());
    }

    #[test]
    fn terminal_buffer_handles_crlf_and_backspace() {
        let mut buf = TerminalBuffer::new(100);
        buf.append_output("abc\x08d\r\nsecond");
        assert_eq!(buf.as_text(), "abd\nsecond");
    }
}
