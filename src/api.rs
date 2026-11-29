//! HTTP client for the Indus Appstore developer API.
//!
//! Endpoints (all relative to [`DEFAULT_BASE_URL`], authenticated with
//! `Authorization: O-Bearer <api key>`):
//!
//! - `GET  /app/details/{package}`
//! - `GET  /app/versions/{package}`
//! - `GET  /app/stats/{package}`
//! - `POST /{apk|aab|apks}/upgrade/{package}` (multipart)

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use reqwest::StatusCode;
use reqwest::blocking::{Client as HttpClient, Response, multipart::Form};
use reqwest::header::AUTHORIZATION;
use serde_json::{Value, json};

use crate::artifact::ArtifactKind;
use crate::package::PackageName;

/// Production base URL, as used by PhonePe's official GitHub Action.
pub const DEFAULT_BASE_URL: &str = "https://developer-api.indusappstore.com/devtools";

/// How long to wait for a TCP/TLS connection before giving up.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Overall limit for read-only requests. Uploads have no overall limit, since
/// large bundles over slow CI links can take many minutes.
const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// Longest error body echoed back to the user.
const MAX_ERROR_BODY_CHARS: usize = 2000;

/// An Indus developer API key. `Debug` never prints the secret.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Wraps a key, trimming surrounding whitespace. Returns `None` if nothing is left.
    pub fn new(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| Self(trimmed.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// A failed API call. Kept separate from other errors so `main` can map it to an exit code.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("request to {url} failed")]
    Transport {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("{url} returned {status}{}", body_suffix(body))]
    Status {
        url: String,
        status: StatusCode,
        body: String,
    },
}

fn body_suffix(body: &str) -> String {
    if body.is_empty() {
        String::new()
    } else {
        format!(": {body}")
    }
}

impl ApiError {
    /// True when the server rejected the credentials.
    pub fn is_auth(&self) -> bool {
        matches!(
            self,
            Self::Status { status, .. }
                if *status == StatusCode::UNAUTHORIZED || *status == StatusCode::FORBIDDEN
        )
    }
}

/// Keystore details Indus needs to sign APKs generated from an AAB or APKS upload.
#[derive(Clone)]
pub struct Signing {
    pub keystore: PathBuf,
    pub keystore_password: String,
    pub key_alias: String,
    pub key_password: String,
}

impl fmt::Debug for Signing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signing")
            .field("keystore", &self.keystore)
            .field("key_alias", &self.key_alias)
            .finish_non_exhaustive()
    }
}

/// One build upload.
#[derive(Debug, Clone)]
pub struct Upload {
    pub package: PackageName,
    pub kind: ArtifactKind,
    pub file: PathBuf,
    pub release_notes: Option<String>,
    pub signing: Option<Signing>,
}

/// Which kind of read-only app resource to fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppResource {
    Details,
    Versions,
    Stats,
}

impl AppResource {
    fn path(self) -> &'static str {
        match self {
            Self::Details => "app/details",
            Self::Versions => "app/versions",
            Self::Stats => "app/stats",
        }
    }
}

/// Authenticated client for the developer API.
#[derive(Debug, Clone)]
pub struct Client {
    http: HttpClient,
    base_url: String,
    api_key: ApiKey,
}

impl Client {
    pub fn new(base_url: &str, api_key: ApiKey) -> anyhow::Result<Self> {
        let http = HttpClient::builder()
            .user_agent(concat!("indus-cli/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(None)
            .build()
            .context("building HTTP client")?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            api_key,
        })
    }

    /// Builds the full URL for an endpoint path.
    pub fn url(&self, path: &str, package: &PackageName) -> String {
        format!("{}/{path}/{package}", self.base_url)
    }

    /// Fetches app details, versions or stats as raw JSON.
    pub fn app(&self, resource: AppResource, package: &PackageName) -> Result<Value, ApiError> {
        let url = self.url(resource.path(), package);
        let response = self
            .http
            .get(&url)
            .header(AUTHORIZATION, self.auth_header())
            .timeout(READ_TIMEOUT)
            .send()
            .map_err(|source| ApiError::Transport {
                url: url.clone(),
                source,
            })?;
        parse_response(url, response)
    }

    /// The URL an upload will be sent to.
    pub fn upload_url(&self, upload: &Upload) -> String {
        self.url(&format!("{}/upgrade", upload.kind), &upload.package)
    }

    /// Uploads a new build. Field names and order match PhonePe's official GitHub Action.
    pub fn upload(&self, upload: &Upload) -> anyhow::Result<Value> {
        let mut form = Form::new()
            .file("file", &upload.file)
            .with_context(|| format!("reading {}", upload.file.display()))?;
        if let Some(notes) = &upload.release_notes {
            form = form.text("releaseNotes", notes.clone());
        }
        if let Some(signing) = &upload.signing {
            form = form
                .file("file", &signing.keystore)
                .with_context(|| format!("reading keystore {}", signing.keystore.display()))?
                .text("keystorePassword", signing.keystore_password.clone())
                .text("keystoreAlias", signing.key_alias.clone())
                .text("keyPassword", signing.key_password.clone());
        }

        let url = self.upload_url(upload);
        let response = self
            .http
            .post(&url)
            .header(AUTHORIZATION, self.auth_header())
            .multipart(form)
            .send()
            .map_err(|source| ApiError::Transport {
                url: url.clone(),
                source,
            })?;
        Ok(parse_response(url, response)?)
    }

    fn auth_header(&self) -> String {
        format!("O-Bearer {}", self.api_key.expose())
    }
}

/// Turns a response into JSON. Non-JSON success bodies become a JSON string so
/// every command can still be rendered in every output format.
fn parse_response(url: String, response: Response) -> Result<Value, ApiError> {
    let status = response.status();
    let body = response.text().map_err(|source| ApiError::Transport {
        url: url.clone(),
        source,
    })?;
    if !status.is_success() {
        return Err(ApiError::Status {
            url,
            status,
            body: truncate(body.trim(), MAX_ERROR_BODY_CHARS),
        });
    }
    if body.trim().is_empty() {
        return Ok(json!({ "status": status.as_u16() }));
    }
    Ok(serde_json::from_str(&body).unwrap_or(Value::String(body)))
}

fn truncate(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}…", &s[..idx]),
        None => s.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_trims_and_rejects_blank() {
        assert_eq!(ApiKey::new("  abc \n").map(|k| k.0), Some("abc".to_owned()));
        assert!(ApiKey::new(" \t").is_none());
    }

    #[test]
    fn api_key_debug_is_redacted() {
        let key = ApiKey::new("super-secret").expect("non-empty key");
        assert!(!format!("{key:?}").contains("super-secret"));
    }

    #[test]
    fn truncate_respects_char_boundaries() {
        assert_eq!(truncate("héllo", 2), "hé…");
        assert_eq!(truncate("hi", 5), "hi");
    }
}
