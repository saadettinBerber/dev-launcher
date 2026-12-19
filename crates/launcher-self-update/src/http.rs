use std::fs::File;
use std::io;
use std::path::Path;
use std::time::Duration;

use thiserror::Error;
use ureq::Agent;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const API_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub rate_limit_remaining: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub struct DownloadRequest<'a> {
    pub url: &'a str,
    pub user_agent: &'a str,
    pub dest: &'a Path,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HttpError {
    #[error("HTTP {status}: {message}")]
    Status {
        status: u16,
        rate_limited: bool,
        message: String,
    },

    #[error("Ağ hatası: {0}")]
    Transport(String),

    #[error("Dosya yazma hatası: {0}")]
    Io(String),
}

pub trait HttpClient: Send + Sync {
    fn get_text(&self, url: &str, user_agent: &str) -> Result<HttpResponse, HttpError>;
    fn download_to_file(&self, request: &DownloadRequest<'_>) -> Result<u64, HttpError>;
}

pub struct UreqHttpClient {
    api_agent: Agent,
    download_agent: Agent,
}

impl Default for UreqHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqHttpClient {
    pub fn new() -> Self {
        Self {
            api_agent: build_agent(API_TIMEOUT),
            download_agent: build_agent(DOWNLOAD_TIMEOUT),
        }
    }
}

fn build_agent(global_timeout: Duration) -> Agent {
    let config = Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(global_timeout))
        .http_status_as_error(false)
        .build();
    Agent::new_with_config(config)
}

fn parse_rate_limit_remaining(response: &ureq::http::Response<ureq::Body>) -> Option<u32> {
    response
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().parse::<u32>().ok())
}

impl HttpClient for UreqHttpClient {
    fn get_text(&self, url: &str, user_agent: &str) -> Result<HttpResponse, HttpError> {
        let mut response = self
            .api_agent
            .get(url)
            .header("User-Agent", user_agent)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|err| HttpError::Transport(err.to_string()))?;
        let status = response.status().as_u16();
        let rate_limit_remaining = parse_rate_limit_remaining(&response);
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|err| HttpError::Transport(err.to_string()))?;
        Ok(HttpResponse {
            status,
            body,
            rate_limit_remaining,
        })
    }

    fn download_to_file(&self, request: &DownloadRequest<'_>) -> Result<u64, HttpError> {
        let response = self
            .download_agent
            .get(request.url)
            .header("User-Agent", request.user_agent)
            .call()
            .map_err(|err| HttpError::Transport(err.to_string()))?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            let rate_limited = status == 429 || parse_rate_limit_remaining(&response) == Some(0);
            return Err(HttpError::Status {
                status,
                rate_limited,
                message: format!("İndirme başarısız: {}", request.url),
            });
        }
        stream_body_to_file(response, request.dest)
    }
}

fn stream_body_to_file(
    response: ureq::http::Response<ureq::Body>,
    dest: &Path,
) -> Result<u64, HttpError> {
    let mut reader = response.into_body().into_reader();
    let mut file = File::create(dest).map_err(|err| HttpError::Io(err.to_string()))?;
    io::copy(&mut reader, &mut file).map_err(|err| HttpError::Io(err.to_string()))
}
