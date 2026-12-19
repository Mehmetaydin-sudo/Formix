pub mod error;
pub mod events;
pub mod profile;
pub mod settings;
pub mod state;

pub use error::CoreError;
pub use events::{AppEvent, Notification, NotificationLevel};
pub use profile::{
    normalize_extension, CommandSpec, LanguageProfile, ProfileLoadWarning, ProfileRegistry,
};
pub use settings::{AppSettings, IdeSettings, SyntaxPalette, ThemeMode, ThemePalette};
pub use state::{AppState, LayoutState, MAX_RECENT_WORKSPACES};
