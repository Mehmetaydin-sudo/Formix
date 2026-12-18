use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub level: NotificationLevel,
    pub message: String,
}

impl Notification {
    pub fn info(message: impl Into<String>) -> Self {
        Self {
            level: NotificationLevel::Info,
            message: message.into(),
        }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            level: NotificationLevel::Warning,
            message: message.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            level: NotificationLevel::Error,
            message: message.into(),
        }
    }
}

/// Decoupled events sent from background tasks to the UI layer.
#[derive(Debug, Clone)]
pub enum AppEvent {
    FileOpened {
        path: PathBuf,
        content: String,
    },
    FileSaved {
        path: PathBuf,
    },
    FileOperationFailed {
        path: PathBuf,
        reason: String,
    },
    WorkspaceTreeInvalidated,
    Notification(Notification),
}
