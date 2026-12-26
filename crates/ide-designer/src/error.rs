use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesignerError {
    #[error("failed to serialize or deserialize UI design schema: {0}")]
    Json(#[from] serde_json::Error),

    #[error("widget id not found: '{0}'")]
    WidgetNotFound(String),

    #[error("root Window widget cannot be deleted")]
    CannotDeleteRoot,

    #[error("invalid widget id '{0}': must start with a letter or '_' and contain only ASCII alphanumeric or '_'")]
    InvalidWidgetId(String),

    #[error("widget id '{0}' is already in use")]
    DuplicateWidgetId(String),

    #[error("invalid design tokens input: {0}")]
    InvalidTokens(String),
}
