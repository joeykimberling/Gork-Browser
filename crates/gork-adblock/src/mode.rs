/// Three-level Shield mode. Default is Standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum ShieldMode {
    Off,
    #[default]
    Standard,
    Aggressive,
}

impl ShieldMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "off" | "0" => Self::Off,
            "aggressive" | "2" => Self::Aggressive,
            _ => Self::Standard,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Standard => "Standard",
            Self::Aggressive => "Aggressive",
        }
    }

    pub fn as_ffi(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Standard => 1,
            Self::Aggressive => 2,
        }
    }

    pub fn from_ffi(value: i32) -> Self {
        match value {
            0 => Self::Off,
            2 => Self::Aggressive,
            _ => Self::Standard,
        }
    }

    pub fn enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}
