pub mod client;
pub mod error;
pub mod position;
pub mod transport;
pub mod uri;

pub use client::{
    normalize_diagnostic_key, CompletionItem, Diagnostic, DiagnosticSeverity, LspEvent, LspManager,
    LspServerConfig, LspStatus,
};
pub use error::LspError;
pub use position::{
    char_index_to_utf8_offset, lsp_to_utf8_offset, utf8_offset_to_char_index, utf8_to_lsp_position,
    LspPosition, LspRange,
};
pub use transport::{encode_message, read_message, write_message};
pub use uri::{file_uri_to_path, path_to_file_uri};
