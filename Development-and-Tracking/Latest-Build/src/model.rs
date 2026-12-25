//! Shared for the lifetime of the process, including when neither window is open.
use fa617nt_telemetry::Feed;
pub use fa617nt_telemetry::Page;

/// In-memory names only. No OS power mode, settings, or hardware actions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
    PowerSaver,
    #[default]
    Balanced,
    Performance,
}

impl Profile {
    pub const ALL: [Self; 3] = [Self::PowerSaver, Self::Balanced, Self::Performance];

    pub fn label(self) -> &'static str {
        match self {
            Self::PowerSaver => "Power saver",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
    }
}

pub struct Session {
    pub profile: Profile,
    pub hz: u8,
    pub telemetry: Feed,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            profile: Profile::default(),
            hz: 2,
            telemetry: Feed::default(),
        }
    }
}
