//! HTTP client for the PhonePe (Indus) Appstore developer API.
//!
//! Endpoints, as documented on the developer console's Tools & Resources page. All are
//! relative to [`DEFAULT_BASE_URL`] and authenticated with `Authorization: O-Bearer <key>`:
//!
//! - `GET  /app/details/{package}`
//! - `GET  /app/stats/{package}`
//! - `GET  /app/app-versions/{package}`: all app versions (ids for review cancel)
//! - `GET  /app/versions/{package}`: submitted APKs ("APK Management")
//! - `PUT  /app/metadata/{package}`: localized title and description
//! - `POST /review/cancel/{package}`: body `{"id": "<version id>"}`
//! - `POST /{apk|aab|apks}/upgrade/{package}`: multipart, or a raw binary stream with
//!   `Accept-version: 3.0.0` (APK and APKS only)

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use reqwest::StatusCode;
use reqwest::blocking::{Body, Client as HttpClient, RequestBuilder, Response, multipart::Form};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use serde::Serialize;
use serde_json::{Value, json};

use crate::artifact::ArtifactKind;
use crate::package::PackageName;

/// Production base URL from the official API reference. The older
/// `developer-api.indusappstore.com` host serves the same API.
pub const DEFAULT_BASE_URL: &str = "https://developer-api.phonepeappstore.com/devtools";

/// `Accept-version` value that selects the streaming (V3) upload endpoints.
const STREAM_UPLOAD_VERSION: &str = "3.0.0";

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
    ///
    /// The developer console's copy button copies the whole header line, so a leading
    /// `Authorization:` and an `O-Bearer` (or `Bearer`) scheme are removed, ignoring case.
    pub fn new(raw: &str) -> Option<Self> {
        let mut key = raw.trim();
        key = strip_prefix_ignore_case(key, "authorization:").map_or(key, str::trim_start);
        for scheme in ["o-bearer", "bearer"] {
            if let Some(rest) = strip_prefix_ignore_case(key, scheme) {
                if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                    key = rest.trim_start();
                    break;
                }
            }
        }
        (!key.is_empty()).then(|| Self(key.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Returns the rest of `s` if it starts with the ASCII `prefix`, ignoring case.
fn strip_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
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
    #[error("{url} returned {status}{}{}", body_suffix(body), status_hint(*status, body))]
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

/// True when a 403 body says the app is not live yet. The key itself was accepted.
fn says_not_published(body: &str) -> bool {
    body.to_ascii_lowercase().contains("not yet published")
}

/// Advice for the status codes the API reference documents.
fn status_hint(status: StatusCode, body: &str) -> &'static str {
    match status.as_u16() {
        401 => " (the API key was rejected; check it with `indus auth status`)",
        403 if says_not_published(body) => {
            " (the key is valid; the API only works once the app is live on the store)"
        }
        403 => " (the key has no access to this package; check the package name and account)",
        404 => " (no app with this package name on your account)",
        409 => {
            " (a version is already in review; see `indus apps versions` and `indus review cancel`)"
        }
        433 => " (the file does not match the required format for this build type)",
        _ => "",
    }
}

impl ApiError {
    /// True when the server rejected the credentials. A 403 for an unpublished app is
    /// not one: the key was accepted.
    pub fn is_auth(&self) -> bool {
        match self {
            Self::Status { status, body, .. } => {
                *status == StatusCode::UNAUTHORIZED
                    || (*status == StatusCode::FORBIDDEN && !says_not_published(body))
            }
            Self::Transport { .. } => false,
        }
    }

    /// True when the key was accepted but the app is not live on the store yet.
    pub fn is_app_not_published(&self) -> bool {
        matches!(
            self,
            Self::Status { status, body, .. }
                if *status == StatusCode::FORBIDDEN && says_not_published(body)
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

/// How an upload is sent.
#[derive(Debug, Clone)]
pub enum UploadBody {
    /// `multipart/form-data` with optional release notes and signing keystore.
    Multipart {
        release_notes: Option<String>,
        signing: Option<Signing>,
    },
    /// The file itself as a raw stream (the documented V3 endpoints; APK and APKS only).
    Stream,
}

/// One build upload.
#[derive(Debug, Clone)]
pub struct Upload {
    pub package: PackageName,
    pub kind: ArtifactKind,
    pub file: PathBuf,
    pub body: UploadBody,
}

/// Which read-only app resource to fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppResource {
    Details,
    Stats,
    /// Every version of the app, with the ids `review cancel` needs.
    Versions,
    /// Submitted APKs with SDK levels, review state and rollout percentage.
    Apks,
}

impl AppResource {
    fn path(self) -> &'static str {
        match self {
            Self::Details => "app/details",
            Self::Stats => "app/stats",
            Self::Versions => "app/app-versions",
            Self::Apks => "app/versions",
        }
    }
}

/// A store-listing text in one language, as the metadata endpoint expects it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalizedText {
    pub language: String,
    pub value: String,
    pub country: String,
}

/// Body of `PUT /app/metadata/{package}`. Empty lists are left out of the request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Metadata {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub title: Vec<LocalizedText>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub description: Vec<LocalizedText>,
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

    /// Fetches an app resource as raw JSON.
    pub fn app(&self, resource: AppResource, package: &PackageName) -> Result<Value, ApiError> {
        let url = self.url(resource.path(), package);
        let request = self.http.get(&url).timeout(READ_TIMEOUT);
        self.send(url, request)
    }

    /// Replaces the localized title and/or description of an app's store listing.
    pub fn update_metadata(
        &self,
        package: &PackageName,
        metadata: &Metadata,
    ) -> Result<Value, ApiError> {
        let url = self.url("app/metadata", package);
        let request = self.http.put(&url).timeout(READ_TIMEOUT).json(metadata);
        self.send(url, request)
    }

    /// Cancels the in-progress review of one version (`id` from [`AppResource::Versions`]).
    pub fn cancel_review(&self, package: &PackageName, id: &str) -> Result<Value, ApiError> {
        let url = self.url("review/cancel", package);
        let request = self
            .http
            .post(&url)
            .timeout(READ_TIMEOUT)
            .json(&json!({ "id": id }));
        self.send(url, request)
    }

    /// The URL an upload will be sent to.
    pub fn upload_url(&self, upload: &Upload) -> String {
        self.url(&format!("{}/upgrade", upload.kind), &upload.package)
    }

    /// Uploads a new build. Multipart field names and order match the API reference.
    pub fn upload(&self, upload: &Upload) -> anyhow::Result<Value> {
        let url = self.upload_url(upload);
        let request = match &upload.body {
            UploadBody::Multipart {
                release_notes,
                signing,
            } => {
                let mut form = Form::new()
                    .file("file", &upload.file)
                    .with_context(|| format!("reading {}", upload.file.display()))?;
                if let Some(signing) = signing {
                    form = form
                        .file("file", &signing.keystore)
                        .with_context(|| {
                            format!("reading keystore {}", signing.keystore.display())
                        })?
                        .text("keyPassword", signing.key_password.clone())
                        .text("keystoreAlias", signing.key_alias.clone())
                        .text("keystorePassword", signing.keystore_password.clone());
                }
                // Not in the API reference, but sent by PhonePe's own GitHub Action.
                if let Some(notes) = release_notes {
                    form = form.text("releaseNotes", notes.clone());
                }
                self.http.post(&url).multipart(form)
            }
            UploadBody::Stream => {
                let file = std::fs::File::open(&upload.file)
                    .with_context(|| format!("reading {}", upload.file.display()))?;
                self.http
                    .post(&url)
                    .header("Accept-version", STREAM_UPLOAD_VERSION)
                    .header(CONTENT_TYPE, "application/octet-stream")
                    .body(Body::from(file))
            }
        };
        Ok(self.send(url, request)?)
    }

    fn send(&self, url: String, request: RequestBuilder) -> Result<Value, ApiError> {
        let response = request
            .header(AUTHORIZATION, self.auth_header())
            .send()
            .map_err(|source| ApiError::Transport {
                url: url.clone(),
                source,
            })?;
        parse_response(url, response)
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
    fn api_key_strips_copied_header() {
        let key = |raw: &str| ApiKey::new(raw).map(|k| k.0);
        let abc = Some("abc".to_owned());
        assert_eq!(key("Authorization: O-Bearer abc\n"), abc);
        assert_eq!(key("authorization:o-bearer   abc"), abc);
        assert_eq!(key("O-Bearer abc"), abc);
        assert_eq!(key("Bearer abc"), abc);
        assert_eq!(key("Authorization: abc"), abc);
        assert!(ApiKey::new("Authorization: O-Bearer ").is_none());
        // A key that merely starts with the scheme's letters is left alone.
        assert_eq!(key("bearerabc"), Some("bearerabc".to_owned()));
    }

    #[test]
    fn api_key_debug_is_redacted() {
        let key = ApiKey::new("super-secret").expect("non-empty key");
        assert!(!format!("{key:?}").contains("super-secret"));
    }

    #[test]
    fn metadata_omits_empty_fields() {
        let metadata = Metadata {
            title: vec![LocalizedText {
                language: "en".to_owned(),
                value: "My App".to_owned(),
                country: "IN".to_owned(),
            }],
            description: Vec::new(),
        };
        assert_eq!(
            serde_json::to_value(&metadata).expect("serializes"),
            json!({ "title": [{ "language": "en", "value": "My App", "country": "IN" }] })
        );
    }

    #[test]
    fn documented_status_codes_get_hints() {
        let err = ApiError::Status {
            url: "u".to_owned(),
            status: StatusCode::CONFLICT,
            body: String::new(),
        };
        assert!(err.to_string().contains("indus review cancel"), "{err}");
    }

    #[test]
    fn truncate_respects_char_boundaries() {
        assert_eq!(truncate("héllo", 2), "hé…");
        assert_eq!(truncate("hi", 5), "hi");
    }
}
