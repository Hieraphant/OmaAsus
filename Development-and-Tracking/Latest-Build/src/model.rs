//! Shared for the lifetime of the process, including when neither window is open.
use std::time::Duration;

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

pub const SAMPLE_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub number: u64,
    pub cpu_tctl_c: u16,
    pub rx_edge_c: u16,
    pub cpu_fan_rpm: u16,
    pub gpu_fan_rpm: u16,
}

impl Sample {
    pub fn simulated(number: u64) -> Self {
        // Different periods make it easy to spot a duplicated or frozen field.
        let wave = |period: u64| {
            let phase = number % period;
            phase.min(period - phase) as u16
        };
        Self {
            number,
            cpu_tctl_c: 44 + wave(24),
            rx_edge_c: 39 + wave(32),
            cpu_fan_rpm: 2600 + 100 * wave(20),
            gpu_fan_rpm: 3100 + 100 * wave(26),
        }
    }
}

#[derive(Debug, Default)]
pub struct Session {
    pub profile: Profile,
    pub sample: Sample,
}

impl Default for Sample {
    fn default() -> Self {
        Self::simulated(1)
    }
}

impl Session {
    pub fn tick(&mut self) {
        self.sample = Sample::simulated(self.sample.number.wrapping_add(1));
    }
}
