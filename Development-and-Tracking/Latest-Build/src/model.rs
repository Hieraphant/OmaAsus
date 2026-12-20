//! Shared for the lifetime of the process, including when neither window is open.
use crate::telemetry::Feed;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    Processor,
    Graphics,
    Cooling,
    Asus,
    Settings,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Dashboard,
        Self::Processor,
        Self::Graphics,
        Self::Cooling,
        Self::Asus,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Processor => "Processor",
            Self::Graphics => "Graphics",
            Self::Cooling => "Cooling",
            Self::Asus => "ASUS",
            Self::Settings => "Settings",
        }
    }
}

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
