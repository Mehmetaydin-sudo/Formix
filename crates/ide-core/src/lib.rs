pub mod doctor;
pub mod error;
pub mod events;
pub mod profile;
pub mod recovery;
pub mod settings;
pub mod state;
pub mod updater;
pub mod workspace_config;

pub use doctor::{parse_first_version_line, run_toolchain_doctor, ToolCategory, ToolchainCheck};
pub use error::CoreError;
pub use events::{AppEvent, Notification, NotificationLevel};
pub use profile::{
    normalize_extension, CommandSpec, LanguageProfile, ProfileLoadWarning, ProfileRegistry,
};
pub use recovery::{RecoveryManager, RecoverySnapshot};
pub use settings::{
    AiProvider, AppSettings, IdeSettings, SyntaxPalette, ThemeMode, ThemePalette, UiLanguage,
};
pub use state::{AppState, LayoutState, MAX_RECENT_WORKSPACES};
pub use updater::{
    extract_sha256_for_asset, is_newer_version, parse_latest_release_for_asset,
    platform_asset_name, ReleaseInfo, CURRENT_VERSION, RELEASES_API_URL,
};
pub use workspace_config::{WorkspaceConfig, WORKSPACE_CONFIG_FILE};
