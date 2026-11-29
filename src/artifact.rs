//! Build artifact kinds the Indus Appstore accepts.

use std::fmt;
use std::path::Path;

/// The format of an uploaded build. Each kind has its own upload endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum ArtifactKind {
    /// A single installable APK.
    Apk,
    /// An Android App Bundle; Indus needs the signing keystore to generate APKs from it.
    Aab,
    /// A set of split APKs produced by bundletool.
    Apks,
}

impl ArtifactKind {
    /// Infers the kind from the file extension, case-insensitively.
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "apk" => Some(Self::Apk),
            "aab" => Some(Self::Aab),
            "apks" => Some(Self::Apks),
            _ => None,
        }
    }

    /// The path segment the API uses for this kind, e.g. `aab` in `/aab/upgrade/{package}`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Apk => "apk",
            Self::Aab => "aab",
            Self::Apks => "apks",
        }
    }

    /// Whether the upload endpoint accepts a signing keystore alongside the file.
    pub fn accepts_keystore(self) -> bool {
        matches!(self, Self::Aab | Self::Apks)
    }
}

impl fmt::Display for ArtifactKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kind_from_extension() {
        let cases = [
            ("app-release.apk", Some(ArtifactKind::Apk)),
            ("build/APP.AAB", Some(ArtifactKind::Aab)),
            ("out/app.apks", Some(ArtifactKind::Apks)),
            ("app.zip", None),
            ("app", None),
        ];
        for (path, want) in cases {
            assert_eq!(
                ArtifactKind::from_path(Path::new(path)),
                want,
                "path {path:?}"
            );
        }
    }
}
