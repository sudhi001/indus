//! `indus upload`

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use base64::Engine as _;
use serde_json::json;
use tempfile::NamedTempFile;

use crate::api::{Signing, Upload, UploadBody};
use crate::artifact::ArtifactKind;
use crate::cli::{GlobalArgs, SigningArgs, UploadArgs};

pub fn run(args: UploadArgs, global: &GlobalArgs) -> anyhow::Result<()> {
    let UploadArgs {
        file,
        kind,
        package,
        release_notes,
        release_notes_file,
        signing,
        stream,
        dry_run,
    } = args;

    let metadata = fs::metadata(&file).with_context(|| format!("reading {}", file.display()))?;
    if !metadata.is_file() {
        bail!("{} is not a file", file.display());
    }
    let kind = resolve_kind(kind, &file)?;

    let release_notes = match release_notes_file {
        Some(path) => Some(
            fs::read_to_string(&path)
                .with_context(|| format!("reading release notes from {}", path.display()))?,
        ),
        None => release_notes,
    }
    .map(|notes| notes.trim().to_owned())
    .filter(|notes| !notes.is_empty());

    // Keeps a decoded --keystore-base64 on disk until the upload finishes; deleted on drop.
    let mut decoded_keystore: Option<NamedTempFile> = None;
    let signing = resolve_signing(signing, kind, &mut decoded_keystore)?;

    let body = if stream {
        if kind == ArtifactKind::Aab {
            bail!("--stream works for APK and APKS only; AAB uploads need the keystore form");
        }
        if signing.is_some() {
            bail!("--stream uploads cannot include a keystore; unset the INDUS_KEYSTORE* options");
        }
        UploadBody::Stream
    } else {
        if kind == ArtifactKind::Aab && signing.is_none() {
            bail!(
                "AAB uploads need the signing keystore: pass --keystore (or --keystore-base64) \
                 with --keystore-password, --key-alias and --key-password, or the matching \
                 INDUS_KEYSTORE_* / INDUS_KEY_* variables"
            );
        }
        UploadBody::Multipart {
            release_notes,
            signing,
        }
    };

    let (client, creds) = super::connect(global)?;
    let upload = Upload {
        package: super::require_package(package.package, &creds)?,
        kind,
        file,
        body,
    };

    if dry_run {
        let (transport, release_notes, keystore) = match &upload.body {
            UploadBody::Stream => ("stream", None, None),
            UploadBody::Multipart {
                release_notes,
                signing,
            } => (
                "multipart",
                release_notes.clone(),
                signing.as_ref().map(|s| {
                    json!({
                        "file": s.keystore.display().to_string(),
                        "key_alias": s.key_alias,
                    })
                }),
            ),
        };
        let plan = json!({
            "dry_run": true,
            "package": upload.package.to_string(),
            "type": kind.as_str(),
            "transport": transport,
            "file": upload.file.display().to_string(),
            "size_bytes": metadata.len(),
            "endpoint": client.upload_url(&upload),
            "release_notes": release_notes,
            "keystore": keystore,
        });
        super::print(&plan, global);
        return Ok(());
    }

    eprintln!(
        "Uploading {} ({}, {:.1} MB) for {}…",
        upload.file.display(),
        kind,
        megabytes(metadata.len()),
        upload.package
    );
    let response = client.upload(&upload)?;
    eprintln!("Upload accepted.");
    super::print(&response, global);
    Ok(())
}

#[expect(clippy::cast_precision_loss, reason = "display-only approximation")]
fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / 1_048_576.0
}

/// Explicit `--type` wins; otherwise use the extension. Disagreement is an error,
/// since uploading to the wrong endpoint fails late and confusingly.
fn resolve_kind(
    flag: Option<ArtifactKind>,
    file: &std::path::Path,
) -> anyhow::Result<ArtifactKind> {
    let detected = ArtifactKind::from_path(file);
    match (flag, detected) {
        (Some(flag), Some(detected)) if flag != detected => bail!(
            "--type {flag} does not match the .{detected} extension of {}",
            file.display()
        ),
        (Some(kind), _) | (None, Some(kind)) => Ok(kind),
        (None, None) => bail!(
            "cannot tell the build type of {}; pass --type apk|aab|apks",
            file.display()
        ),
    }
}

/// Validates the signing flags: none at all, or a keystore plus all three secrets.
fn resolve_signing(
    args: SigningArgs,
    kind: ArtifactKind,
    decoded_keystore: &mut Option<NamedTempFile>,
) -> anyhow::Result<Option<Signing>> {
    let SigningArgs {
        keystore,
        keystore_base64,
        keystore_password,
        key_alias,
        key_password,
    } = args;

    let keystore: Option<PathBuf> = match (keystore, keystore_base64) {
        (Some(path), _) => Some(path),
        (None, Some(encoded)) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded.split_whitespace().collect::<String>())
                .context("--keystore-base64 is not valid base64")?;
            let mut tmp = tempfile::Builder::new()
                .prefix("indus-keystore-")
                .suffix(".jks")
                .tempfile()
                .context("creating temp keystore file")?;
            tmp.write_all(&bytes)
                .context("writing temp keystore file")?;
            let path = tmp.path().to_path_buf();
            *decoded_keystore = Some(tmp);
            Some(path)
        }
        (None, None) => None,
    };

    let Some(keystore) = keystore else {
        if keystore_password.is_some() || key_alias.is_some() || key_password.is_some() {
            bail!("keystore passwords/alias were given without --keystore or --keystore-base64");
        }
        return Ok(None);
    };
    if !kind.accepts_keystore() {
        bail!("{kind} uploads do not take a keystore; remove the signing options");
    }
    if !keystore.is_file() {
        bail!("keystore {} not found", keystore.display());
    }

    let missing: Vec<&str> = [
        ("--keystore-password", keystore_password.is_none()),
        ("--key-alias", key_alias.is_none()),
        ("--key-password", key_password.is_none()),
    ]
    .into_iter()
    .filter_map(|(flag, absent)| absent.then_some(flag))
    .collect();
    match (keystore_password, key_alias, key_password) {
        (Some(keystore_password), Some(key_alias), Some(key_password)) => Ok(Some(Signing {
            keystore,
            keystore_password,
            key_alias,
            key_password,
        })),
        _ => bail!("a keystore also needs {}", missing.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn kind_comes_from_flag_or_extension() {
        let aab = Path::new("app.aab");
        assert_eq!(
            resolve_kind(None, aab).expect("detected"),
            ArtifactKind::Aab
        );
        assert_eq!(
            resolve_kind(Some(ArtifactKind::Apk), Path::new("build.bin")).expect("flag"),
            ArtifactKind::Apk
        );
        assert!(resolve_kind(Some(ArtifactKind::Apk), aab).is_err());
        assert!(resolve_kind(None, Path::new("build.bin")).is_err());
    }

    fn no_signing() -> SigningArgs {
        SigningArgs {
            keystore: None,
            keystore_base64: None,
            keystore_password: None,
            key_alias: None,
            key_password: None,
        }
    }

    #[test]
    fn signing_is_all_or_nothing() {
        let mut tmp = None;
        assert!(
            resolve_signing(no_signing(), ArtifactKind::Aab, &mut tmp)
                .expect("ok")
                .is_none()
        );

        let partial = SigningArgs {
            key_alias: Some("upload".to_owned()),
            ..no_signing()
        };
        assert!(resolve_signing(partial, ArtifactKind::Aab, &mut tmp).is_err());
    }

    #[test]
    fn base64_keystore_is_decoded_to_a_temp_file() {
        let mut tmp = None;
        let args = SigningArgs {
            keystore_base64: Some("aGVsbG8=".to_owned()),
            keystore_password: Some("a".to_owned()),
            key_alias: Some("b".to_owned()),
            key_password: Some("c".to_owned()),
            ..no_signing()
        };
        let signing = resolve_signing(args, ArtifactKind::Aab, &mut tmp)
            .expect("valid")
            .expect("signing present");
        assert_eq!(
            fs::read(&signing.keystore).expect("temp keystore"),
            b"hello"
        );
        drop(tmp);
        assert!(
            !signing.keystore.exists(),
            "temp keystore should be removed"
        );
    }

    #[test]
    fn apk_rejects_keystore() {
        let mut tmp = None;
        let args = SigningArgs {
            keystore_base64: Some("aGVsbG8=".to_owned()),
            keystore_password: Some("a".to_owned()),
            key_alias: Some("b".to_owned()),
            key_password: Some("c".to_owned()),
            ..no_signing()
        };
        assert!(resolve_signing(args, ArtifactKind::Apk, &mut tmp).is_err());
    }
}
