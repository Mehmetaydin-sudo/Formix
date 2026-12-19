use crate::error::DapError;
use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const MAX_DAP_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// Encodes a DAP JSON message with the mandatory `Content-Length: <N>\r\n\r\n` header.
pub fn encode_dap_message(message: &Value) -> Result<Vec<u8>, DapError> {
    let body = serde_json::to_vec(message)?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    let mut framed = Vec::with_capacity(header.len() + body.len());
    framed.extend_from_slice(header.as_bytes());
    framed.extend_from_slice(&body);
    Ok(framed)
}

/// Writes a framed DAP message to an async writer and flushes immediately.
pub async fn write_dap_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &Value,
) -> Result<(), DapError> {
    let bytes = encode_dap_message(message)?;
    writer.write_all(&bytes).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads a single `Content-Length`-framed DAP JSON message from an async buffered reader.
pub async fn read_dap_message<R: AsyncBufRead + Unpin>(
    reader: &mut R,
) -> Result<Option<Value>, DapError> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    let mut saw_header = false;

    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            if !saw_header {
                return Ok(None);
            }
            return Err(DapError::InvalidHeader(
                "unexpected EOF while reading DAP headers".to_string(),
            ));
        }

        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            if saw_header {
                break;
            }
            continue;
        }

        saw_header = true;
        if let Some((name, val)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("Content-Length") {
                let parsed = val.trim().parse::<usize>().map_err(|_| {
                    DapError::InvalidHeader(format!("invalid Content-Length: '{val}'"))
                })?;
                content_length = Some(parsed);
            }
        }
    }

    let len = content_length
        .ok_or_else(|| DapError::InvalidHeader("missing Content-Length header".to_string()))?;
    if len > MAX_DAP_MESSAGE_BYTES {
        return Err(DapError::InvalidHeader(format!(
            "Content-Length {len} exceeds maximum allowed payload ({MAX_DAP_MESSAGE_BYTES} bytes)"
        )));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let text = String::from_utf8(buf)?;
    let value: Value = serde_json::from_str(&text)?;
    Ok(Some(value))
}
