use crate::error::LspError;
use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const MAX_LSP_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// Encodes a JSON-RPC 2.0 message with the mandatory `Content-Length` stdio framing header.
pub fn encode_message(message: &Value) -> Result<Vec<u8>, LspError> {
    let body = serde_json::to_vec(message)?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    let mut framed = Vec::with_capacity(header.len() + body.len());
    framed.extend_from_slice(header.as_bytes());
    framed.extend_from_slice(&body);
    Ok(framed)
}

/// Writes a framed JSON-RPC 2.0 message to an async writer and flushes immediately.
pub async fn write_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &Value,
) -> Result<(), LspError> {
    let bytes = encode_message(message)?;
    writer.write_all(&bytes).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads a single framed JSON-RPC 2.0 message from an async buffered reader.
/// Returns `Ok(None)` cleanly on EOF before any header bytes arrive.
pub async fn read_message<R: AsyncBufRead + Unpin>(
    reader: &mut R,
) -> Result<Option<Value>, LspError> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    let mut saw_any_header = false;

    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            if !saw_any_header {
                return Ok(None);
            }
            return Err(LspError::InvalidHeader(
                "unexpected EOF while reading LSP headers".to_string(),
            ));
        }

        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            if saw_any_header {
                break;
            }
            continue;
        }

        saw_any_header = true;
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("Content-Length") {
                let parsed = value.trim().parse::<usize>().map_err(|_| {
                    LspError::InvalidHeader(format!("invalid Content-Length value: '{value}'"))
                })?;
                content_length = Some(parsed);
            }
        }
    }

    let len = content_length
        .ok_or_else(|| LspError::InvalidHeader("missing Content-Length header".to_string()))?;
    if len > MAX_LSP_MESSAGE_BYTES {
        return Err(LspError::InvalidHeader(format!(
            "Content-Length {len} exceeds maximum allowed payload ({MAX_LSP_MESSAGE_BYTES} bytes)"
        )));
    }

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    let json_text = String::from_utf8(body)?;
    let value: Value = serde_json::from_str(&json_text)?;
    Ok(Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::io::BufReader;

    #[tokio::test]
    async fn encodes_and_decodes_back_to_back_jsonrpc_messages() {
        let msg1 = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "note": "Türkçe karakter testi: ğüşiöç" }
        });
        let msg2 = json!({
            "jsonrpc": "2.0",
            "method": "initialized",
            "params": {}
        });

        let mut wire = encode_message(&msg1).expect("encode msg1");
        // Include an extra Content-Type header before msg2 to verify header tolerance.
        let body2 = serde_json::to_vec(&msg2).expect("serialize msg2");
        wire.extend_from_slice(
            format!(
                "Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
                body2.len()
            )
            .as_bytes(),
        );
        wire.extend_from_slice(&body2);

        let mut reader = BufReader::new(wire.as_slice());
        let decoded1 = read_message(&mut reader)
            .await
            .expect("read msg1")
            .expect("some msg1");
        let decoded2 = read_message(&mut reader)
            .await
            .expect("read msg2")
            .expect("some msg2");
        let eof = read_message(&mut reader).await.expect("eof");

        assert_eq!(decoded1, msg1);
        assert_eq!(decoded2, msg2);
        assert!(eof.is_none());

        // Oversized Content-Length must be rejected cleanly instead of triggering OOM.
        let huge = b"Content-Length: 999999999999\r\n\r\n";
        let mut bad_reader = BufReader::new(huge.as_slice());
        assert!(read_message(&mut bad_reader).await.is_err());
    }
}
