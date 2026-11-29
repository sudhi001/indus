//! Android package names (application IDs).

use std::fmt;
use std::str::FromStr;

/// A syntactically valid Android application ID such as `com.example.app`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackageName(String);

impl fmt::Display for PackageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Returned when a string is not a valid Android application ID.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "invalid package name {0:?}: expected dot-separated segments like com.example.app, \
     each starting with a letter and containing only letters, digits or underscores"
)]
pub struct ParsePackageNameError(String);

impl FromStr for PackageName {
    type Err = ParsePackageNameError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let valid_segment = |seg: &str| {
            let mut chars = seg.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        let segments: Vec<&str> = s.split('.').collect();
        if segments.len() >= 2 && segments.iter().all(|seg| valid_segment(seg)) {
            Ok(Self(s.to_owned()))
        } else {
            Err(ParsePackageNameError(s.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_typical_application_ids() {
        for id in ["com.example.app", "in.phonepe.my_app2", "a.b"] {
            assert!(id.parse::<PackageName>().is_ok(), "should accept {id:?}");
        }
    }

    #[test]
    fn rejects_malformed_ids() {
        for id in [
            "",
            "app",
            "com..app",
            "com.1app",
            ".com.app",
            "com.app.",
            "com.my-app",
        ] {
            assert!(id.parse::<PackageName>().is_err(), "should reject {id:?}");
        }
    }
}
