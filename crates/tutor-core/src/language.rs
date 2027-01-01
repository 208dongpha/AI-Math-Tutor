//! Learner-facing display language shared by localized core projections.

/// Supported display language for reviewed learner-facing content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayLanguage {
    /// Reviewed English content (canonical/default).
    #[default]
    English,
    /// Reviewed Vietnamese content stored as additive catalog metadata.
    Vietnamese,
}

impl DisplayLanguage {
    /// Parses the stable two-letter UI language code.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::English),
            "vi" => Some(Self::Vietnamese),
            _ => None,
        }
    }

    /// Stable two-letter code stored by the UI language preference.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Vietnamese => "vi",
        }
    }
}
