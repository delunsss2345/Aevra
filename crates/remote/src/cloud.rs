// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Experimental read-only OneDrive access over the existing HTTP transport.
//! OAuth device authorization is explicit; tokens never enter paths or logs.
//! No connection or worker is started until the user connects.

use crate::dav::{Body, Request, Transport};
use crate::error::{RemoteError, RemoteResult};
use crate::hub::TransferSink;

mod google;
use arke_core::{Entry, EntryKind};
pub use google::{GoogleAuth, GoogleDrive};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{self, Write};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const AUTH: &str = "https://login.microsoftonline.com/common/oauth2/v2.0";
const GRAPH: &str = "https://graph.microsoft.com/v1.0/";
const MAX_JSON: usize = 2 * 1024 * 1024;
const MAX_ITEMS: usize = 20_000;
const MAX_PAGES: usize = 100;
const MAX_THUMB: usize = 2 * 1024 * 1024;

fn encoded(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}
fn form(fields: &[(&str, &str)]) -> Vec<u8> {
    fields
        .iter()
        .map(|(k, v)| format!("{}={}", encoded(k), encoded(v)))
        .collect::<Vec<_>>()
        .join("&")
        .into_bytes()
}
fn failure(status: u16) -> RemoteError {
    match status {
        401 => RemoteError::NeedsLogin,
        403 => RemoteError::Denied,
        404 => RemoteError::NotFound,
        429 => {
            RemoteError::Server("OneDrive is rate limiting requests. Try again in a moment.".into())
        }
        _ => RemoteError::Server(format!("Cloud request failed (HTTP {status}).")),
    }
}
struct Bounded {
    bytes: Vec<u8>,
    max: usize,
}
impl Write for Bounded {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.max.saturating_sub(self.bytes.len()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Cloud response exceeded its limit",
            ));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn response(
    transport: &dyn Transport,
    method: &'static str,
    url: String,
    headers: Vec<(&'static str, String)>,
    body: Body<'_>,
    max: usize,
) -> RemoteResult<(u16, Vec<u8>)> {
    let mut out = Bounded {
        bytes: Vec::new(),
        max,
    };
    let status = transport.send(
        Request {
            method,
            url,
            headers,
            body,
            elsewhere: Vec::new(),
        },
        &mut out,
        &mut |_| true,
    )?;
    Ok((status, out.bytes))
}
fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> RemoteResult<T> {
    serde_json::from_slice(bytes).map_err(|_| RemoteError::Server("Invalid cloud response".into()))
}
fn post_form(
    transport: &dyn Transport,
    endpoint: &str,
    fields: &[(&str, &str)],
) -> RemoteResult<(u16, Vec<u8>)> {
    let body = form(fields);
    response(
        transport,
        "POST",
        format!("{AUTH}/{endpoint}"),
        vec![("Content-Type", "application/x-www-form-urlencoded".into())],
        Body::Bytes(&body),
        MAX_JSON,
    )
}

/// Public client ID registered by the app owner, never a third-party client credential.
fn valid_client_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
#[derive(Deserialize)]
struct DeviceResponse {
    device_code: String,
    user_code: String,
    expires_in: u64,
    interval: Option<u64>,
}
/// User-facing device code; the device token stays inside this value and is not displayed.
pub struct DeviceCode {
    client_id: String,
    device_code: String,
    pub user_code: String,
    expires: Instant,
    interval: Duration,
}
impl DeviceCode {
    pub fn begin(transport: &dyn Transport, client_id: &str) -> RemoteResult<Self> {
        if !valid_client_id(client_id) {
            return Err(RemoteError::Server(
                "Enter Aevra's Microsoft application (client) ID.".into(),
            ));
        }
        let (status, bytes) = post_form(
            transport,
            "devicecode",
            &[
                ("client_id", client_id),
                ("scope", "https://graph.microsoft.com/Files.Read"),
            ],
        )?;
        if status != 200 {
            return Err(failure(status));
        }
        let code: DeviceResponse = parse(&bytes)?;
        if code.device_code.is_empty() || code.user_code.is_empty() || code.expires_in == 0 {
            return Err(RemoteError::LoginFailed);
        }
        Ok(Self {
            client_id: client_id.into(),
            device_code: code.device_code,
            user_code: code.user_code,
            expires: Instant::now() + Duration::from_secs(code.expires_in.min(900)),
            interval: Duration::from_secs(code.interval.unwrap_or(5).clamp(1, 60)),
        })
    }
    /// Poll only while the connection dialog remains open. No refresh task or background daemon.
    pub fn complete(
        self,
        transport: Arc<dyn Transport>,
        cancelled: impl Fn() -> bool,
    ) -> RemoteResult<OneDrive> {
        let mut interval = self.interval;
        loop {
            let until = Instant::now() + interval;
            while Instant::now() < until {
                if cancelled() {
                    return Err(RemoteError::Cancelled);
                }
                if Instant::now() >= self.expires {
                    return Err(RemoteError::LoginFailed);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if cancelled() {
                return Err(RemoteError::Cancelled);
            }
            if Instant::now() >= self.expires {
                return Err(RemoteError::LoginFailed);
            }
            let (status, bytes) = post_form(
                &*transport,
                "token",
                &[
                    ("client_id", &self.client_id),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("device_code", &self.device_code),
                ],
            )?;
            if status == 200 {
                let token: TokenResponse = parse(&bytes)?;
                if cancelled() {
                    return Err(RemoteError::Cancelled);
                }
                return OneDrive::connect(transport, token.access_token, token.expires_in);
            }
            let error: OAuthError = parse(&bytes)?;
            match error.error.as_str() {
                "authorization_pending" => {}
                "slow_down" => {
                    interval = (interval + Duration::from_secs(5)).min(Duration::from_secs(60))
                }
                _ => return Err(RemoteError::LoginFailed),
            }
        }
    }
}
#[derive(Deserialize)]
struct OAuthError {
    error: String,
}
#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}
#[derive(Deserialize)]
struct Drive {
    id: String,
}
#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    folder: Option<serde_json::Value>,
    #[serde(rename = "lastModifiedDateTime")]
    modified: Option<String>,
    #[serde(rename = "@microsoft.graph.downloadUrl")]
    download: Option<String>,
}
impl Item {
    fn entry(&self) -> Entry {
        let modified = self
            .modified
            .as_deref()
            .and_then(|s| s.parse::<jiff::Timestamp>().ok())
            .map(SystemTime::from);
        Entry::new(
            self.name.as_str(),
            if self.folder.is_some() {
                EntryKind::Dir
            } else {
                EntryKind::File
            },
            self.size,
            modified,
            0,
        )
    }
}
#[derive(Deserialize)]
struct Page {
    value: Vec<Item>,
    #[serde(rename = "@odata.nextLink")]
    next: Option<String>,
}
#[derive(Deserialize)]
struct Thumbnail {
    url: String,
}
#[derive(Deserialize)]
struct ThumbSet {
    medium: Option<Thumbnail>,
    large: Option<Thumbnail>,
}
#[derive(Deserialize)]
struct Thumbs {
    value: Vec<ThumbSet>,
}

/// Session token is held in memory only and scoped to one drive ID. On expiry reconnect.
pub struct OneDrive {
    transport: Arc<dyn Transport>,
    token: String,
    expires: Instant,
    host: String,
}
impl OneDrive {
    fn connect(transport: Arc<dyn Transport>, token: String, expires: u64) -> RemoteResult<Self> {
        if token.is_empty() || token.contains(['\r', '\n']) {
            return Err(RemoteError::LoginFailed);
        }
        let mut this = Self {
            transport,
            token,
            expires: Instant::now() + Duration::from_secs(expires.min(86_400)),
            host: String::new(),
        };
        let drive: Drive = this.json(format!("{GRAPH}me/drive?$select=id"))?;
        if drive.id.is_empty() {
            return Err(RemoteError::LoginFailed);
        }
        this.host = format!(
            "drive-{}",
            arke_core::format::hex(&Sha256::digest(drive.id.as_bytes())[..16])
        );
        Ok(this)
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    fn json<T: serde::de::DeserializeOwned>(&self, url: String) -> RemoteResult<T> {
        if Instant::now() >= self.expires {
            return Err(RemoteError::NeedsLogin);
        }
        // Graph may supply a nextLink, but an access token is sent only to this exact origin.
        if !url.starts_with(GRAPH) || url.contains(['\r', '\n', '\\']) {
            return Err(RemoteError::Denied);
        }
        let (status, bytes) = response(
            &*self.transport,
            "GET",
            url,
            vec![("Authorization", format!("Bearer {}", self.token))],
            Body::Empty,
            MAX_JSON,
        )?;
        if status != 200 {
            return Err(failure(status));
        }
        parse(&bytes)
    }
    fn root(path: &str) -> String {
        if path == "/" {
            format!("{GRAPH}me/drive/root")
        } else {
            let path = path
                .trim_matches('/')
                .split('/')
                .map(encoded)
                .collect::<Vec<_>>()
                .join("/");
            format!("{GRAPH}me/drive/root:/{path}:")
        }
    }
    fn item(&self, path: &str) -> RemoteResult<Item> {
        self.json(format!(
            "{}?$select=id,name,size,folder,lastModifiedDateTime,@microsoft.graph.downloadUrl",
            Self::root(path).trim_end_matches(':')
        ))
    }
    pub fn list(&self, path: &str) -> RemoteResult<Vec<Entry>> {
        let mut next = Some(format!(
            "{}/children?$top=200&$select=id,name,size,folder,lastModifiedDateTime",
            Self::root(path)
        ));
        let mut entries = Vec::new();
        for _ in 0..MAX_PAGES {
            let Some(url) = next.take() else {
                return Ok(entries);
            };
            let page: Page = self.json(url)?;
            if page.value.len() > MAX_ITEMS.saturating_sub(entries.len()) {
                return Err(RemoteError::TooLarge);
            }
            entries.extend(
                page.value
                    .iter()
                    .filter(|item| crate::hub::plain_name(&item.name))
                    .map(Item::entry),
            );
            next = page.next;
        }
        if next.is_some() {
            Err(RemoteError::TooLarge)
        } else {
            Ok(entries)
        }
    }
    pub fn stat(&self, path: &str) -> RemoteResult<Entry> {
        Ok(self.item(path)?.entry())
    }
    /// Only accept HTTPS signed URLs for Microsoft's documented OneDrive/SharePoint hosts. No
    /// bearer header is ever forwarded to a signed URL; the token remains scoped to Graph.
    fn safe_download(url: &str) -> bool {
        if url.contains(['\r', '\n', '\\', '#'])
            || url
                .strip_prefix("https://")
                .and_then(|s| s.split(['/', '?']).next())
                .is_none_or(|authority| authority.contains('@'))
        {
            return false;
        }
        let Some(url) = crate::redirect::split_url(url) else {
            return false;
        };
        url.secure
            && url.port == 443
            && (url.host.ends_with(".1drv.com")
                || url.host.ends_with(".sharepoint.com")
                || url.host.ends_with(".sharepoint-df.com"))
    }
    fn download_url(&self, path: &str) -> RemoteResult<(String, u64)> {
        let item = self.item(path)?;
        let url = item.download.ok_or(RemoteError::NotFound)?;
        if !Self::safe_download(&url) {
            return Err(RemoteError::Denied);
        }
        Ok((url, item.size))
    }
    pub fn download(
        &self,
        path: &str,
        out: &mut dyn Write,
        sink: &dyn TransferSink,
    ) -> RemoteResult<()> {
        let (url, size) = self.download_url(path)?;
        if size > crate::hub::PREVIEW_MAX {
            return Err(RemoteError::TooLarge);
        }
        let mut written = 0;
        let status = self.transport.send(
            Request {
                method: "GET",
                url,
                headers: Vec::new(),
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
        if len == 0 {
            return Ok(Vec::new());
        }
        let (url, size) = self.download_url(path)?;
        let limit = len.min(size).min(MAX_JSON as u64);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let (status, bytes) = response(
            &*self.transport,
            "GET",
            url,
            vec![("Range", format!("bytes=0-{}", limit - 1))],
            Body::Empty,
            limit as usize,
        )?;
        if !matches!(status, 200 | 206) {
            return Err(failure(status));
        }
        Ok(bytes)
    }
    pub fn thumbnail(&self, path: &str) -> RemoteResult<Option<Vec<u8>>> {
        let item = self.item(path)?;
        let thumbs: Thumbs = self.json(format!(
            "{GRAPH}me/drive/items/{}/thumbnails",
            encoded(&item.id)
        ))?;
        let Some(url) = thumbs
            .value
            .into_iter()
            .find_map(|t| t.large.or(t.medium))
            .map(|t| t.url)
        else {
            return Ok(None);
        };
        if !Self::safe_download(&url) {
            return Err(RemoteError::Denied);
        }
        let (status, bytes) = response(
            &*self.transport,
            "GET",
            url,
            Vec::new(),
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
    use std::collections::VecDeque;
    use std::sync::Mutex;
    struct Mock {
        replies: Mutex<VecDeque<(u16, Vec<u8>)>>,
        seen: Mutex<Vec<(String, Vec<(&'static str, String)>)>>,
    }
    impl Mock {
        fn new(replies: &[&str]) -> Arc<Self> {
            Arc::new(Self {
                replies: Mutex::new(
                    replies
                        .iter()
                        .map(|s| (200, s.as_bytes().to_vec()))
                        .collect(),
                ),
                seen: Mutex::default(),
            })
        }
    }
    impl Transport for Mock {
        fn send(
            &self,
            req: Request<'_>,
            out: &mut dyn Write,
            progress: crate::dav::Progress<'_>,
        ) -> RemoteResult<u16> {
            self.seen.lock().unwrap().push((req.url, req.headers));
            let (status, bytes) = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected request");
            out.write_all(&bytes)?;
            if !progress(bytes.len() as u64) {
                return Err(RemoteError::Cancelled);
            }
            Ok(status)
        }
    }
    #[test]
    fn cloud_lists_pages_and_downloads_thumbnail_without_bearer() {
        let transport = Mock::new(&[
            r#"{"id":"test-drive"}"#,
            r#"{"value":[{"id":"1","name":"A B.jpg","size":3}],"@odata.nextLink":"https://graph.microsoft.com/v1.0/me/drive/root/children?$skiptoken=test"}"#,
            r#"{"value":[{"id":"2","name":"folder","folder":{}},{"id":"3","name":"../unsafe"}]}"#,
            r#"{"id":"1","name":"A B.jpg","size":3,"@microsoft.graph.downloadUrl":"https://files.1drv.com/temporary"}"#,
            r#"{"value":[{"large":{"url":"https://files.1drv.com/thumb"}}]}"#,
            "abc",
        ]);
        let drive = OneDrive::connect(transport.clone(), "mock-token".into(), 3600).unwrap();
        let entries = drive.list("/").unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(&*entries[0].name, "A B.jpg");
        assert!(entries[1].is_dir_like());
        assert_eq!(drive.thumbnail("/A B.jpg").unwrap().unwrap(), b"abc");
        let seen = transport.seen.lock().unwrap();
        assert!(seen[3].0.contains("A%20B%2Ejpg"));
        assert!(
            seen[..5]
                .iter()
                .all(|(_, h)| h.iter().any(|(k, _)| *k == "Authorization"))
        );
        assert!(seen[5].1.is_empty());
    }
    #[test]
    fn cloud_rejects_untrusted_next_link_and_download_origin() {
        let transport = Mock::new(&[
            r#"{"id":"test-drive"}"#,
            r#"{"value":[],"@odata.nextLink":"https://evil.example/v1.0/"}"#,
        ]);
        let drive = OneDrive::connect(transport.clone(), "mock-token".into(), 3600).unwrap();
        assert!(matches!(drive.list("/"), Err(RemoteError::Denied)));
        assert_eq!(transport.seen.lock().unwrap().len(), 2);
        assert!(!OneDrive::safe_download("https://1drv.com.evil.example/"));
        assert!(!OneDrive::safe_download("http://files.1drv.com/"));
        assert!(!OneDrive::safe_download("https://someone@files.1drv.com/"));
        assert!(OneDrive::safe_download("https://files.1drv.com/example"));
    }
}

/// Cloud sessions share the remote file and thumbnail pipeline. Tokens stay in memory.
pub enum CloudDrive {
    OneDrive(OneDrive),
    Google(GoogleDrive),
}
impl CloudDrive {
    pub fn list(&self, path: &str) -> RemoteResult<Vec<Entry>> {
        match self {
            Self::OneDrive(d) => d.list(path),
            Self::Google(d) => d.list(path),
        }
    }
    pub fn stat(&self, path: &str) -> RemoteResult<Entry> {
        match self {
            Self::OneDrive(d) => d.stat(path),
            Self::Google(d) => d.stat(path),
        }
    }
    pub fn thumbnail(&self, path: &str) -> RemoteResult<Option<Vec<u8>>> {
        match self {
            Self::OneDrive(d) => d.thumbnail(path),
            Self::Google(d) => d.thumbnail(path),
        }
    }
    pub fn read_head(&self, path: &str, len: u64) -> RemoteResult<Vec<u8>> {
        match self {
            Self::OneDrive(d) => d.read_head(path, len),
            Self::Google(d) => d.read_head(path, len),
        }
    }
    pub fn download(
        &self,
        path: &str,
        out: &mut dyn Write,
        sink: &dyn TransferSink,
    ) -> RemoteResult<()> {
        match self {
            Self::OneDrive(d) => d.download(path, out, sink),
            Self::Google(d) => d.download(path, out, sink),
        }
    }
}
