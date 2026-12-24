use serde::{Deserialize, Serialize};

/// Top-level entry category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Sector,
    Policy,
    Model,
}

impl Category {
    pub const ALL: [Self; 3] = [Self::Sector, Self::Policy, Self::Model];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sector => "sector",
            Self::Policy => "policy",
            Self::Model => "model",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sector => "Sector",
            Self::Policy => "Policy",
            Self::Model => "Model",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "sector" => Some(Self::Sector),
            "policy" => Some(Self::Policy),
            "model" => Some(Self::Model),
            _ => None,
        }
    }
}

/// Tracked application sectors for `Category::Sector` entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sector {
    Healthcare,
    Education,
    Software,
    Robotics,
    Finance,
    Agriculture,
    Science,
    Defence,
}

impl Sector {
    pub const ALL: [Self; 8] = [
        Self::Healthcare,
        Self::Education,
        Self::Software,
        Self::Robotics,
        Self::Finance,
        Self::Agriculture,
        Self::Science,
        Self::Defence,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Healthcare => "healthcare",
            Self::Education => "education",
            Self::Software => "software",
            Self::Robotics => "robotics",
            Self::Finance => "finance",
            Self::Agriculture => "agriculture",
            Self::Science => "science",
            Self::Defence => "defence",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Healthcare => "Healthcare",
            Self::Education => "Education",
            Self::Software => "Software",
            Self::Robotics => "Robotics",
            Self::Finance => "Finance",
            Self::Agriculture => "Agriculture",
            Self::Science => "Science",
            Self::Defence => "Defence",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "healthcare" => Some(Self::Healthcare),
            "education" => Some(Self::Education),
            "software" => Some(Self::Software),
            "robotics" => Some(Self::Robotics),
            "finance" => Some(Self::Finance),
            "agriculture" => Some(Self::Agriculture),
            "science" => Some(Self::Science),
            "defence" => Some(Self::Defence),
            _ => None,
        }
    }
}

/// Lifecycle status for government AI laws, decisions, strategies, and guidelines.
///
/// For policy entries, `entry_date` represents the date of the current milestone
/// matching this status (proposal, adoption, passage, effective date, or repeal).
/// The policy year is always derived from `entry_date`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyStatus {
    Proposed,
    Adopted,
    Passed,
    InForce,
    Repealed,
}

impl PolicyStatus {
    pub const ALL: [Self; 5] = [
        Self::Proposed,
        Self::Adopted,
        Self::Passed,
        Self::InForce,
        Self::Repealed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Adopted => "adopted",
            Self::Passed => "passed",
            Self::InForce => "in_force",
            Self::Repealed => "repealed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Proposed => "Proposed",
            Self::Adopted => "Adopted",
            Self::Passed => "Passed",
            Self::InForce => "In force",
            Self::Repealed => "Repealed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "proposed" => Some(Self::Proposed),
            "adopted" => Some(Self::Adopted),
            "passed" => Some(Self::Passed),
            "in_force" => Some(Self::InForce),
            "repealed" => Some(Self::Repealed),
            _ => None,
        }
    }
}

/// Validate that a source URL uses `http://` or `https://` and has a host.
pub fn is_valid_source_url(url: &str) -> bool {
    let trimmed = url.trim();
    let rest = if let Some(after) = trimmed.strip_prefix("https://") {
        after
    } else if let Some(after) = trimmed.strip_prefix("http://") {
        after
    } else {
        return false;
    };

    !rest.is_empty() && !rest.starts_with('/') && !rest.contains(char::is_whitespace)
}

/// Validate an ISO calendar date string (`YYYY-MM-DD`).
pub fn is_valid_iso_date(date: &str) -> bool {
    date.len() == 10 && chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
}
