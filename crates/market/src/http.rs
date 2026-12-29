//! One server, asked carefully: encrypted, with limits, and left alone once it asks to wait.

use std::{
    io::Read,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use serde::de::DeserializeOwned;
use ureq::{
    Agent, Proxy,
    http::{Response, StatusCode, header::RETRY_AFTER},
    tls::{RootCerts, TlsConfig},
};

use crate::{Error, Result};

/// Says nothing about the application or its user.
const USER_AGENT: &str = "Mozilla/5.0 (compatible)";
/// Several times the prices of 50 years.
const MAX_SIZE: u64 = 8 << 20;
/// How long to leave a server alone if it does not say.
const PAUSE: Duration = Duration::from_secs(60);
const MAX_PAUSE: Duration = Duration::from_secs(3600);

/// Until then, nothing is asked.
type Pause = Arc<Mutex<Option<Instant>>>;

#[derive(Debug)]
pub(crate) struct Server {
    address: String,
    agent: Agent,
    /// Starts when it asks to wait.
    pause: Pause,
    /// The one of the requests that matter more, for [`Server::for_extras`].
    first: Option<Pause>,
}

impl Server {
    pub(crate) fn new(address: &str, timeout: Duration) -> Self {
        let encrypted = address.starts_with("https://");
        let roots = if cfg!(target_os = "android") {
            RootCerts::WebPki
        } else {
            RootCerts::PlatformVerifier
        };
        let config = Agent::config_builder()
            .https_only(encrypted)
            .tls_config(TlsConfig::builder().root_certs(roots).build())
            // The proxy of the system is for the real servers.
            .proxy(encrypted.then(Proxy::try_from_env).flatten())
            // Neither service redirects: following one could send the request to another host.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .user_agent(USER_AGENT)
            .build();
        Self {
            address: address.to_owned(),
            agent: config.into(),
            pause: Pause::default(),
            first: None,
        }
    }

    /// The same server for what the user can do without. These requests wait when the others do. If
    /// they are the ones asked to wait, the others go on.
    pub(crate) fn for_extras(&self) -> Self {
        Self {
            address: self.address.clone(),
            agent: self.agent.clone(),
            pause: Pause::default(),
            first: Some(Arc::clone(&self.pause)),
        }
    }

    /// Reads a JSON answer. `path` is encoded where it holds a value.
    pub(crate) fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T> {
        let mut pauses = [Some(&self.pause), self.first.as_ref()]
            .into_iter()
            .flatten();
        if pauses.any(|pause| lock(pause).is_some_and(|until| Instant::now() < until)) {
            return Err(Error::Throttled);
        }
        let request = self.agent.get(format!("{}{path}", self.address));
        let request = request.query_pairs(query.iter().copied());
        let mut response = request.call().map_err(|error| from_ureq(&error))?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND => return Err(Error::NotFound),
            StatusCode::TOO_MANY_REQUESTS => {
                *lock(&self.pause) = Instant::now().checked_add(pause(&response));
                return Err(Error::Throttled);
            }
            status if status.is_server_error() => return Err(Error::Unavailable),
            _ => return Err(Error::Unexpected),
        }
        let mut content = Vec::new();
        // The limit counts what a compressed answer becomes.
        let mut body = response.body_mut().as_reader().take(MAX_SIZE + 1);
        let size = body.read_to_end(&mut content);
        let size = size.map_err(|error| from_ureq(&ureq::Error::from(error)))?;
        if size as u64 > MAX_SIZE {
            return Err(Error::Unexpected);
        }
        serde_json::from_slice(&content).map_err(|_| Error::Unexpected)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pause<T>(response: &Response<T>) -> Duration {
    let header = response.headers().get(RETRY_AFTER);
    let seconds = header.and_then(|value| value.to_str().ok()?.parse().ok());
    seconds.map_or(PAUSE, |seconds| Duration::from_secs(seconds).min(MAX_PAUSE))
}

fn from_ureq(error: &ureq::Error) -> Error {
    match error {
        ureq::Error::Io(_)
        | ureq::Error::Timeout(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::Tls(_)
        | ureq::Error::Rustls(_)
        | ureq::Error::ConnectProxyFailed(_) => Error::Offline,
        _ => Error::Unexpected,
    }
}

/// Encodes a value that becomes one part of a path.
pub(crate) fn encode(value: &str) -> String {
    let encode = |byte: u8| match byte {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
            char::from(byte).to_string()
        }
        _ => format!("%{byte:02X}"),
    };
    value.bytes().map(encode).collect()
}
