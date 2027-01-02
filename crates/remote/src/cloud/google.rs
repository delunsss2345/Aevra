// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Google My Drive, with a desktop loopback OAuth authorization code and PKCE.
//! Read-only. Uploaded binary files only; Google Workspace documents and shortcuts are
//! listed but are not downloaded or followed. No background sync or refresh token.

use super::{MAX_ITEMS, MAX_JSON, MAX_PAGES, MAX_THUMB, encoded, failure, form, parse, response};
use crate::dav::{Body, Request, Transport};
use crate::error::{RemoteError, RemoteResult};
use crate::hub::{PREVIEW_MAX, TransferSink};
use arke_core::{Entry, EntryKind};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use parking_lot::Mutex;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const API: &str = "https://www.googleapis.com/drive/v3/";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.readonly";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const FOLDER: &str = "application/vnd.google-apps.folder";
const FIELDS: &str = "id,name,mimeType,size,modifiedTime,capabilities(canDownload)";

#[cfg(not(target_family = "wasm"))]
fn random_token() -> RemoteResult<String> {
    let mut bytes = [0u8; 32];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes)
        .map_err(|_| RemoteError::LoginFailed)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
#[cfg(target_family = "wasm")]
fn random_token() -> RemoteResult<String> {
    Err(RemoteError::Unsupported)
}

pub struct GoogleAuth {
    listener: TcpListener,
    client_id: String,
    secret: String,
    verifier: String,
    state: String,
    redirect: String,
}
impl GoogleAuth {
    /// Uses the developer's registered Desktop app client ID. The optional desktop client
    /// secret is only used for the token exchange and never persisted.
    pub fn begin(client_id: &str, secret: &str) -> RemoteResult<Self> {
        if !client_id.ends_with(".apps.googleusercontent.com")
            || client_id.len() > 256
            || !client_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            || secret.len() > 512
        {
            return Err(RemoteError::Server(
                "Enter your Google Desktop OAuth client ID.".into(),
            ));
        }
        let verifier = random_token()?;
        let state = random_token()?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let redirect = format!("http://127.0.0.1:{}", listener.local_addr()?.port());
        Ok(Self {
            listener,
            client_id: client_id.into(),
            secret: secret.into(),
            verifier,
            state,
            redirect,
        })
    }
    pub fn authorization_url(&self) -> String {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        let query = form(&[
            ("client_id", &self.client_id),
            ("redirect_uri", &self.redirect),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &self.state),
            ("access_type", "online"),
        ]);
        format!(
            "https://accounts.google.com/o/oauth2/v2/auth?{}",
            String::from_utf8_lossy(&query)
        )
    }
    /// The listener accepts only loopback callbacks and verifies a fresh PKCE state before
    /// exchanging anything. A malformed or unrelated callback is ignored.
    pub fn complete(
        self,
        transport: Arc<dyn Transport>,
        cancelled: impl Fn() -> bool,
    ) -> RemoteResult<GoogleDrive> {
        let deadline = Instant::now() + Duration::from_secs(180);
        while Instant::now() < deadline {
            if cancelled() {
                return Err(RemoteError::Cancelled);
            }
            match self.listener.accept() {
                Ok((mut socket, peer)) if peer.ip().is_loopback() => {
                    let _ = socket.set_read_timeout(Some(Duration::from_millis(400)));
                    let _ = socket.set_write_timeout(Some(Duration::from_millis(400)));
                    let callback = read_callback(&mut socket, &self.state);
                    let message = if callback.is_some() {
                        "Authorization received. You can close this tab and return to Aevra."
                    } else {
                        "Invalid authorization callback."
                    };
                    let _ = write!(
                        socket,
                        "HTTP/1.1 {}\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                        if callback.is_some() {
                            "200 OK"
                        } else {
                            "400 Bad Request"
                        },
                        message.len(),
                        message
                    );
                    if let Some(result) = callback {
                        let code = result?;
                        if cancelled() {
                            return Err(RemoteError::Cancelled);
                        }
                        let mut fields = vec![
                            ("client_id", self.client_id.as_str()),
                            ("code", code.as_str()),
                            ("code_verifier", self.verifier.as_str()),
                            ("redirect_uri", self.redirect.as_str()),
                            ("grant_type", "authorization_code"),
                        ];
                        if !self.secret.is_empty() {
                            fields.push(("client_secret", &self.secret));
                        }
                        let body = form(&fields);
                        let (status, bytes) = response(
                            &*transport,
                            "POST",
                            TOKEN.into(),
                            vec![("Content-Type", "application/x-www-form-urlencoded".into())],
                            Body::Bytes(&body),
                            MAX_JSON,
                        )?;
                        if status != 200 {
                            return Err(token_failure(status, &bytes));
                        }
                        let token: Token = parse(&bytes)?;
                        if !token.scope.split_whitespace().any(|s| s == SCOPE) {
                            return Err(RemoteError::Denied);
                        }
                        if cancelled() {
                            return Err(RemoteError::Cancelled);
                        }
                        return GoogleDrive::connect(
                            transport,
                            token.access_token,
                            token.expires_in,
                        );
                    }
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(75))
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(RemoteError::Timeout)
    }
}
/// OAuth failures are distinct from Drive API errors. Do not surface raw provider bodies:
/// they may contain credentials or untrusted text.
fn token_failure(status: u16, bytes: &[u8]) -> RemoteError {
    #[derive(Deserialize)]
    struct OAuthError {
        error: String,
        #[serde(default)]
        error_description: String,
    }
    let body = serde_json::from_slice::<OAuthError>(bytes).ok();
    let message = match body.as_ref().map(|b| b.error.as_str()) {
        Some("invalid_request")
            if body
                .as_ref()
                .is_some_and(|b| b.error_description == "client_secret is missing.") =>
        {
            "Google requires the Desktop OAuth client secret. Configure the credential and reconnect."
        }
        Some("invalid_client") => {
            "Google rejected the Desktop OAuth credential. Check or replace it and reconnect."
        }
        Some("invalid_grant") => {
            "Google rejected or expired the authorization code. Connect again."
        }
        Some("access_denied") => "Google denied access to the requested read-only scope.",
        _ => {
            return RemoteError::Server(format!(
                "Google OAuth token exchange failed (HTTP {status})."
            ));
        }
    };
    RemoteError::Server(message.into())
}

/// Read a single bounded HTTP request. Never reflect the code/state back to the browser or logs.
fn read_callback(socket: &mut TcpStream, state: &str) -> Option<RemoteResult<String>> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 512];
    while buf.len() < 8192 {
        let n = socket.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    parse_callback(std::str::from_utf8(&buf).ok()?, state)
}
fn parse_callback(request: &str, state: &str) -> Option<RemoteResult<String>> {
    let first = request.lines().next()?;
    let mut parts = first.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let query = parts.next()?.strip_prefix("/?")?;
    let mut params = HashMap::new();
    for part in query.split('&') {
        let (k, v) = part.split_once('=')?;
        let decode = |s: &str| {
            percent_encoding::percent_decode_str(&s.replace('+', " "))
                .decode_utf8()
                .ok()
                .map(|s| s.into_owned())
        };
        if params.insert(decode(k)?, decode(v)?).is_some() {
            return None;
        }
    }
    if params.get("state").map(String::as_str) != Some(state) {
        return None;
    }
    if params.contains_key("error") {
        return Some(Err(RemoteError::LoginFailed));
    }
    let code = params.remove("code")?;
    if code.is_empty() || code.len() > 4096 {
        return None;
    }
    Some(Ok(code))
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    expires_in: u64,
    scope: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    name: String,
    mime_type: String,
    size: Option<String>,
    modified_time: Option<String>,
    capabilities: Option<Capabilities>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capabilities {
    can_download: Option<bool>,
}
impl Item {
    fn size(&self) -> u64 {
        self.size.as_ref().and_then(|s| s.parse().ok()).unwrap_or(0)
    }
    fn is_folder(&self) -> bool {
        self.mime_type == FOLDER
    }
    fn binary(&self) -> bool {
        !self.mime_type.starts_with("application/vnd.google-apps.")
            && self.capabilities.as_ref().and_then(|c| c.can_download) == Some(true)
    }
    fn entry(&self, name: &str) -> Entry {
        Entry::new(
            name,
            if self.is_folder() {
                EntryKind::Dir
            } else {
                EntryKind::File
            },
            self.size(),
            self.modified_time
                .as_deref()
                .and_then(|s| s.parse::<jiff::Timestamp>().ok())
                .map(SystemTime::from),
            0,
        )
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    files: Vec<Item>,
    next_page_token: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thumbnail {
    thumbnail_link: Option<String>,
}
/// Google filenames may contain line breaks and control characters. Keep a
/// Windows-safe path component, while retaining the original item ID for lookup.
fn clean_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_end_matches([' ', '.']);
    if clean.is_empty() {
        "Untitled".into()
    } else {
        clean.into()
    }
}

/// Native Workspace documents are not binary downloads. A synthetic extension keeps
/// their Type column meaningful and cannot accidentally select the uploaded Office parser.
fn native_extension(item: &Item) -> Option<&'static str> {
    match item.mime_type.as_str() {
        "application/vnd.google-apps.document" => Some("gdoc"),
        "application/vnd.google-apps.spreadsheet" => Some("gsheet"),
        "application/vnd.google-apps.presentation" => Some("gslides"),
        "application/vnd.google-apps.shortcut" => Some("gshortcut"),
        _ => None,
    }
}
fn split_name(name: &str, folder: bool) -> (&str, &str) {
    if !folder {
        if let Some((stem, ext)) = name.rsplit_once('.') {
            if !stem.is_empty()
                && !ext.is_empty()
                && ext.len() <= 16
                && ext.bytes().all(|c| c.is_ascii_alphanumeric())
            {
                return (stem, ext);
            }
        }
    }
    (name, "")
}
#[derive(Clone)]
struct Alias {
    path: String,
    shown: String,
    item: Item,
}
impl Alias {
    fn entry(&self) -> Entry {
        let entry = self.item.entry(&self.path);
        if self.path == self.shown {
            entry
        } else {
            entry.with_shown(Some(Arc::from(self.shown.as_str())))
        }
    }
}
/// Use a stable, private suffix for a name that needs disambiguation, and a
/// friendly numbered label for duplicate display names. Never use the label
/// to resolve a file: all operations still resolve the exact path to its ID.
fn aliases(items: Vec<Item>) -> Vec<Alias> {
    let mut items: Vec<_> = items
        .into_iter()
        .map(|item| (clean_name(&item.name), item))
        .collect();
    items.sort_by(|(a_name, a), (b_name, b)| a_name.cmp(b_name).then(a.id.cmp(&b.id)));
    let mut counts = HashMap::new();
    for (name, _) in &items {
        *counts.entry(name.clone()).or_insert(0usize) += 1;
    }
    let mut used: HashSet<String> = items.iter().map(|(name, _)| name.clone()).collect();
    let mut seen = HashMap::new();
    items
        .into_iter()
        .map(|(base, item)| {
            let (stem, ext) =
                split_name(&base, item.is_folder() || native_extension(&item).is_some());
            let extension = native_extension(&item).unwrap_or(ext);
            let ending = if extension.is_empty() {
                String::new()
            } else {
                format!(".{extension}")
            };
            let duplicate = counts[&base] > 1;
            let number = seen.entry(base.clone()).or_insert(0usize);
            *number += 1;
            let shown = if duplicate {
                format!(
                    "{stem} ({}){}",
                    *number,
                    if native_extension(&item).is_some() {
                        ""
                    } else {
                        ending.as_str()
                    }
                )
            } else {
                base.clone()
            };
            let changed = base != item.name
                || native_extension(&item).is_some()
                || !crate::hub::plain_name(&base)
                || duplicate;
            let path = if changed {
                let digest = arke_core::format::hex(&Sha256::digest(item.id.as_bytes())[..8]);
                let mut i = 0;
                loop {
                    let path_ending = if ending.is_empty() && !item.is_folder() {
                        ".file"
                    } else {
                        ending.as_str()
                    };
                    let candidate = format!("{stem} [{digest}-{i}]{path_ending}");
                    if used.insert(candidate.clone()) {
                        break candidate;
                    }
                    i += 1;
                }
            } else {
                base
            };
            Alias { path, shown, item }
        })
        .collect()
}
struct Cached {
    parent: String,
    created: Instant,
    entries: Arc<Vec<Alias>>,
}
pub struct GoogleDrive {
    transport: Arc<dyn Transport>,
    token: String,
    expires: Instant,
    root: Item,
    host: String,
    cache: Mutex<Option<Cached>>,
}
impl GoogleDrive {
    fn connect(transport: Arc<dyn Transport>, token: String, expires: u64) -> RemoteResult<Self> {
        if token.is_empty() || token.contains(['\r', '\n']) {
            return Err(RemoteError::LoginFailed);
        }
        let mut drive = Self {
            transport,
            token,
            expires: Instant::now() + Duration::from_secs(expires.min(86_400)),
            root: Item {
                id: "root".into(),
                name: "My Drive".into(),
                mime_type: FOLDER.into(),
                size: None,
                modified_time: None,
                capabilities: None,
            },
            host: String::new(),
            cache: Mutex::new(None),
        };
        drive.root = drive.json(format!("{API}files/root?fields={}", encoded(FIELDS)))?;
        if drive.root.id.is_empty() || !drive.root.is_folder() {
            return Err(RemoteError::LoginFailed);
        }
        drive.host = format!(
            "drive-{}",
            arke_core::format::hex(&Sha256::digest(drive.root.id.as_bytes())[..16])
        );
        Ok(drive)
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    fn headers(&self) -> RemoteResult<Vec<(&'static str, String)>> {
        if Instant::now() >= self.expires {
            return Err(RemoteError::NeedsLogin);
        }
        Ok(vec![("Authorization", format!("Bearer {}", self.token))])
    }
    fn json<T: serde::de::DeserializeOwned>(&self, url: String) -> RemoteResult<T> {
        if !url.starts_with(API) || url.contains(['\r', '\n', '\\']) {
            return Err(RemoteError::Denied);
        }
        let (status, bytes) = response(
            &*self.transport,
            "GET",
            url,
            self.headers()?,
            Body::Empty,
            MAX_JSON,
        )?;
        if status != 200 {
            return Err(failure(status));
        }
        parse(&bytes)
    }
    fn children(&self, parent: &str, refresh: bool) -> RemoteResult<Arc<Vec<Alias>>> {
        if !refresh {
            if let Some(c) = self
                .cache
                .lock()
                .as_ref()
                .filter(|c| c.parent == parent && c.created.elapsed() < Duration::from_secs(20))
            {
                return Ok(c.entries.clone());
            }
        }
        // IDs from Google should be URL-safe tokens; never place untrusted text in a Drive query.
        if !parent
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(RemoteError::Denied);
        }
        let q = encoded(&format!("'{parent}' in parents and trashed=false"));
        let fields = encoded(&format!("nextPageToken,files({FIELDS})"));
        let mut token = None;
        let mut items = Vec::new();
        for _ in 0..MAX_PAGES {
            let page: Page = self.json(format!(
                "{API}files?q={q}&fields={fields}&pageSize=200&spaces=drive{}",
                token
                    .as_deref()
                    .map_or_else(String::new, |t: &str| format!("&pageToken={}", encoded(t)))
            ))?;
            if page.files.len() > MAX_ITEMS.saturating_sub(items.len()) {
                return Err(RemoteError::TooLarge);
            }
            items.extend(page.files);
            token = page.next_page_token;
            if token.is_none() {
                let entries = Arc::new(aliases(items));
                *self.cache.lock() = Some(Cached {
                    parent: parent.into(),
                    created: Instant::now(),
                    entries: Arc::clone(&entries),
                });
                return Ok(entries);
            }
        }
        Err(RemoteError::TooLarge)
    }
    fn resolve(&self, path: &str) -> RemoteResult<Item> {
        let mut item = self.root.clone();
        for part in path.split('/').filter(|s| !s.is_empty()) {
            if !item.is_folder() {
                return Err(RemoteError::NotFound);
            }
            let entries = self.children(&item.id, false)?;
            item = entries
                .iter()
                .find(|entry| entry.path == part)
                .ok_or(RemoteError::NotFound)?
                .item
                .clone();
        }
        Ok(item)
    }
    pub fn list(&self, path: &str) -> RemoteResult<Vec<Entry>> {
        let parent = self.resolve(path)?;
        if !parent.is_folder() {
            return Err(RemoteError::NotFound);
        }
        Ok(self
            .children(&parent.id, true)?
            .iter()
            .map(Alias::entry)
            .collect())
    }
    pub fn stat(&self, path: &str) -> RemoteResult<Entry> {
        let item = self.resolve(path)?;
        // Use the path's disambiguated filename so cached downloads don't overlap.
        Ok(item.entry(
            path.rsplit('/')
                .find(|s| !s.is_empty())
                .unwrap_or(&item.name),
        ))
    }
    fn media_url(&self, path: &str) -> RemoteResult<(String, u64)> {
        let item = self.resolve(path)?;
        // Confirm the current permission and size; cached listings are for names only.
        let fresh: Item = self.json(format!(
            "{API}files/{}?fields={}",
            encoded(&item.id),
            encoded(FIELDS)
        ))?;
        if !fresh.binary() {
            return Err(RemoteError::Denied);
        }
        if fresh.size() > PREVIEW_MAX {
            return Err(RemoteError::TooLarge);
        }
        Ok((
            format!("{API}files/{}?alt=media", encoded(&fresh.id)),
            fresh.size(),
        ))
    }
    pub fn download(
        &self,
        path: &str,
        out: &mut dyn Write,
        sink: &dyn TransferSink,
    ) -> RemoteResult<()> {
        let (url, size) = self.media_url(path)?;
        let mut written = 0;
        let status = self.transport.send(
            Request {
                method: "GET",
                url,
                headers: self.headers()?,
                body: Body::Empty,
                elsewhere: Vec::new(),
            },
            out,
            &mut |got| {
                sink.add_bytes(got.saturating_sub(written));
                written = got;
                got <= size && !sink.cancelled()
            },
        )?;
        if status != 200 {
            return Err(failure(status));
        }
        if written != size {
            return Err(RemoteError::Incomplete);
        }
        Ok(())
    }
    pub fn read_head(&self, path: &str, len: u64) -> RemoteResult<Vec<u8>> {
        let (url, size) = self.media_url(path)?;
        let limit = len.min(size).min(MAX_JSON as u64);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut headers = self.headers()?;
        headers.push(("Range", format!("bytes=0-{}", limit - 1)));
        let (status, bytes) = response(
            &*self.transport,
            "GET",
            url,
            headers,
            Body::Empty,
            limit as usize,
        )?;
        if !matches!(status, 200 | 206) {
            return Err(failure(status));
        }
        Ok(bytes)
    }
    pub fn thumbnail(&self, path: &str) -> RemoteResult<Option<Vec<u8>>> {
        let item = self.resolve(path)?;
        let thumb: Thumbnail = self.json(format!(
            "{API}files/{}?fields=thumbnailLink",
            encoded(&item.id)
        ))?;
        let Some(url) = thumb.thumbnail_link else {
            return Ok(None);
        };
        // Explicit allowlist: no form of credentials sent to user-controlled hosts.
        let Some(parsed) = crate::redirect::split_url(&url) else {
            return Err(RemoteError::Denied);
        };
        if !parsed.secure
            || parsed.port != 443
            || !matches!(
                parsed.host,
                "lh3.googleusercontent.com" | "drive.google.com" | "www.googleapis.com"
            )
            || url.contains(['\r', '\n', '\\', '#'])
            || url
                .strip_prefix("https://")
                .and_then(|s| s.split(['/', '?']).next())
                .is_none_or(|s| s.contains('@'))
        {
            return Err(RemoteError::Denied);
        }
        let (status, bytes) = response(
            &*self.transport,
            "GET",
            url,
            self.headers()?,
            Body::Empty,
            MAX_THUMB,
        )?;
        if status != 200 {
            return Err(failure(status));
        }
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn google_desktop_pkce_exchanges_code_with_local_client_secret() {
        // Local callback and mock HTTPS exchange; no real user or provider credentials.
        struct Mock {
            expected_body: Vec<u8>,
            requests: Mutex<Vec<String>>,
        }
        impl Transport for Mock {
            fn send(
                &self,
                request: Request<'_>,
                out: &mut dyn Write,
                progress: crate::dav::Progress<'_>,
            ) -> RemoteResult<u16> {
                let payload = if request.url == TOKEN {
                    assert_eq!(request.method, "POST");
                    let Body::Bytes(body) = request.body else {
                        panic!("missing token exchange form");
                    };
                    assert_eq!(body, self.expected_body);
                    assert!(
                        String::from_utf8_lossy(body)
                            .contains("client%5Fsecret=mock%2Ddesktop%2Dsecret")
                    );
                    serde_json::json!({
                        "access_token": "mock-access-token",
                        "expires_in": 3600,
                        "scope": SCOPE,
                    })
                } else {
                    assert_eq!(request.method, "GET");
                    assert!(request.url.starts_with(&format!("{API}files/root?")));
                    assert!(request.headers.iter().any(|(k, v)| {
                        *k == "Authorization" && v == "Bearer mock-access-token"
                    }));
                    serde_json::json!({"id": "mock-root", "name": "My Drive", "mimeType": FOLDER})
                };
                self.requests.lock().push(request.url);
                let data = serde_json::to_vec(&payload).unwrap();
                out.write_all(&data)?;
                assert!(progress(data.len() as u64));
                Ok(200)
            }
        }

        let auth =
            GoogleAuth::begin("example.apps.googleusercontent.com", "mock-desktop-secret").unwrap();
        assert!(!auth.authorization_url().contains("mock-desktop-secret"));
        let mock = Arc::new(Mock {
            expected_body: form(&[
                ("client_id", &auth.client_id),
                ("code", "test-code"),
                ("code_verifier", &auth.verifier),
                ("redirect_uri", &auth.redirect),
                ("grant_type", "authorization_code"),
                ("client_secret", "mock-desktop-secret"),
            ]),
            requests: Mutex::default(),
        });
        let mut callback = TcpStream::connect(auth.listener.local_addr().unwrap()).unwrap();
        write!(
            callback,
            "GET /?state={}&code=test-code HTTP/1.1\r\nHost: localhost\r\n\r\n",
            auth.state
        )
        .unwrap();

        let remotes = crate::Remotes::new(crate::RemotesConfig {
            known_hosts: None,
            cache_dir: std::env::temp_dir(),
            secrets: Arc::new(crate::creds::NoSecrets),
            transport: mock.clone(),
            portable: Arc::new(crate::mtp::NoDevices),
        });
        let drive = remotes.connect_google(auth, None, || false).unwrap();
        assert!(drive.host.starts_with("drive-"));
        assert!(remotes.stat(&drive).is_ok());
        assert_eq!(mock.requests.lock().len(), 2);

        // Local disconnect invalidates all later access to this account without a provider
        // request; the saved app credential and other accounts have independent lifetimes.
        remotes.disconnect(&drive);
        assert!(matches!(remotes.stat(&drive), Err(RemoteError::NeedsLogin)));
        assert_eq!(mock.requests.lock().len(), 2);
    }

    #[test]
    fn google_token_error_explains_missing_secret_without_exposing_response() {
        let e = token_failure(
            400,
            br#"{"error":"invalid_request","error_description":"client_secret is missing."}"#,
        );
        assert!(e.to_string().contains("Desktop OAuth client secret"));
        let e = token_failure(
            400,
            br#"{"error":"invalid_request","error_description":"private-token-abc"}"#,
        );
        assert!(
            e.to_string()
                .contains("Google OAuth token exchange failed (HTTP 400)")
        );
        assert!(!e.to_string().contains("private-token-abc"));
    }
    #[test]
    fn google_callback_rejects_wrong_state_and_duplicate_fields() {
        assert!(parse_callback("GET /?state=bad&code=secret HTTP/1.1\r\n\r\n", "good").is_none());
        assert!(
            parse_callback("GET /?state=good&code=x&code=y HTTP/1.1\r\n\r\n", "good").is_none()
        );
        assert_eq!(
            parse_callback("GET /?state=good&code=a%2Bb HTTP/1.1\r\n\r\n", "good")
                .unwrap()
                .unwrap(),
            "a+b"
        );
    }
    #[test]
    fn google_duplicate_names_never_choose_arbitrary_files() {
        let item = |id: &str| Item {
            id: id.into(),
            name: "report.pdf".into(),
            mime_type: "application/pdf".into(),
            size: Some("42".into()),
            modified_time: None,
            capabilities: Some(Capabilities {
                can_download: Some(true),
            }),
        };
        let first = aliases(vec![item("id-two"), item("id-one")]);
        let second = aliases(vec![item("id-one"), item("id-two")]);
        assert_ne!(first[0].path, first[1].path);
        assert_eq!(first[0].path, second[0].path);
        assert!(first.iter().all(|a| a.path.ends_with(".pdf")));
    }
    #[test]
    fn google_multiline_names_and_duplicate_labels_are_safe() {
        let item = |id: &str, name: &str, mime: &str| Item {
            id: id.into(),
            name: name.into(),
            mime_type: mime.into(),
            size: None,
            modified_time: None,
            capabilities: None,
        };
        let items = aliases(vec![
            item(
                "a",
                "Nội dung\r\n1. Chủ đề",
                "application/vnd.google-apps.document",
            ),
            item(
                "b",
                "Nội dung\r\n1. Chủ đề",
                "application/vnd.google-apps.document",
            ),
            item(
                "c",
                "Report\n2027.docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            ),
        ]);
        assert_eq!(items.len(), 3);
        assert_ne!(items[0].path, items[1].path);
        assert!(items[0].path.ends_with(".gdoc"));
        assert!(items[1].path.ends_with(".gdoc"));
        assert_eq!(items[0].entry().shown_name(), "Nội dung  1. Chủ đề (1)");
        assert_eq!(items[1].entry().shown_name(), "Nội dung  1. Chủ đề (2)");
        assert_eq!(items[2].entry().shown_name(), "Report 2027.docx");
        assert!(items[2].path.ends_with(".docx"));
        for item in items {
            assert!(!item.path.chars().any(char::is_control));
            assert!(!item.shown.chars().any(char::is_control));
        }
    }
    #[test]
    fn google_downloads_uploaded_docx_for_read_only_office_parser() {
        use std::collections::VecDeque;
        struct Mock {
            responses: Mutex<VecDeque<Vec<u8>>>,
            urls: Mutex<Vec<String>>,
        }
        impl Transport for Mock {
            fn send(
                &self,
                request: Request<'_>,
                out: &mut dyn Write,
                progress: crate::dav::Progress<'_>,
            ) -> RemoteResult<u16> {
                assert_eq!(request.method, "GET");
                assert!(
                    request
                        .headers
                        .iter()
                        .any(|(k, v)| *k == "Authorization" && v == "Bearer test-token")
                );
                self.urls.lock().push(request.url);
                let response = self
                    .responses
                    .lock()
                    .pop_front()
                    .expect("unexpected request");
                out.write_all(&response)?;
                assert!(progress(response.len() as u64));
                Ok(200)
            }
        }
        let doc =
            arke_core::office::fixtures::docx(r#"<w:p><w:r><w:t>Cloud preview</w:t></w:r></w:p>"#);
        let root = serde_json::json!({"id":"root-id","name":"My Drive","mimeType":FOLDER});
        let item = serde_json::json!({"id":"doc-id","name":"report.docx","mimeType":"application/vnd.openxmlformats-officedocument.wordprocessingml.document","size":doc.len().to_string(),"capabilities":{"canDownload":true}});
        let list = serde_json::json!({"files":[item.clone()]});
        let api = Arc::new(Mock {
            responses: Mutex::new(VecDeque::from([
                serde_json::to_vec(&root).unwrap(),
                serde_json::to_vec(&list).unwrap(),
                serde_json::to_vec(&item).unwrap(),
                doc.clone(),
            ])),
            urls: Mutex::default(),
        });
        let drive = GoogleDrive::connect(api.clone(), "test-token".into(), 3600).unwrap();
        assert_eq!(&*drive.list("/").unwrap()[0].name, "report.docx");
        let mut downloaded = Vec::new();
        drive
            .download("/report.docx", &mut downloaded, &crate::hub::NoProgress)
            .unwrap();
        assert_eq!(downloaded, doc);
        let document = arke_core::office::read_document(io::Cursor::new(downloaded)).unwrap();
        assert!(!document.blocks.is_empty());
        assert!(api.urls.lock().last().unwrap().contains("alt=media"));
    }
}
