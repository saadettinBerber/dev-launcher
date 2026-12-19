use semver::Version;
use serde::Deserialize;

use crate::config::{CHECKSUMS_ASSET_NAME, PlatformTarget, SelfUpdateConfig};
use crate::http::{HttpClient, HttpResponse};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseFallbackReason {
    NotFoundOrPrivate,
    NoMatchingAsset(String),
    UnsupportedPlatform,
    HttpUnavailable(String),
    InvalidReleaseMetadata(String),
    ExplicitSourceBranch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAssetInfo {
    pub tag: String,
    pub version: Version,
    pub asset_name: String,
    pub asset_url: String,
    pub checksums_url: String,
    pub release_notes_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseCheckResult {
    UpdateAvailable(ReleaseAssetInfo),
    UpToDate { version: Version },
    Fallback(ReleaseFallbackReason),
}

pub struct ReleaseCheckRequest<'a> {
    pub config: &'a SelfUpdateConfig,
    pub current_version: &'a Version,
    pub user_agent: &'a str,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseDto {
    tag_name: String,
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAssetDto>,
}

#[derive(Debug, Deserialize)]
struct GithubAssetDto {
    name: String,
    browser_download_url: String,
}

pub fn parse_release_tag(tag: &str) -> Option<Version> {
    let trimmed = tag.trim();
    let without_v = trimmed.strip_prefix('v').unwrap_or(trimmed);
    Version::parse(without_v).ok()
}

pub fn check_github_release(
    request: &ReleaseCheckRequest<'_>,
    http: &dyn HttpClient,
) -> ReleaseCheckResult {
    let Some(target) = request.config.target else {
        return ReleaseCheckResult::Fallback(ReleaseFallbackReason::UnsupportedPlatform);
    };
    let url = request.config.latest_release_api_url();
    let response = match http.get_text(&url, request.user_agent) {
        Ok(resp) => resp,
        Err(err) => {
            return ReleaseCheckResult::Fallback(ReleaseFallbackReason::HttpUnavailable(
                err.to_string(),
            ));
        }
    };
    classify_release_response(response, target, request.current_version)
}

fn classify_release_response(
    response: HttpResponse,
    target: PlatformTarget,
    current_version: &Version,
) -> ReleaseCheckResult {
    if let Some(reason) = fallback_for_status(&response) {
        return ReleaseCheckResult::Fallback(reason);
    }
    let dto: GithubReleaseDto = match serde_json::from_str(&response.body) {
        Ok(parsed) => parsed,
        Err(err) => {
            return ReleaseCheckResult::Fallback(ReleaseFallbackReason::InvalidReleaseMetadata(
                err.to_string(),
            ));
        }
    };
    evaluate_release_dto(dto, target, current_version)
}

fn fallback_for_status(response: &HttpResponse) -> Option<ReleaseFallbackReason> {
    match response.status {
        200..=299 => None,
        429 => Some(ReleaseFallbackReason::HttpUnavailable(
            "GitHub API hız sınırı aşıldı (HTTP 429)".to_owned(),
        )),
        403 if response.rate_limit_remaining == Some(0) => Some(
            ReleaseFallbackReason::HttpUnavailable("GitHub API hız sınırı doldu".to_owned()),
        ),
        401 | 403 | 404 => Some(ReleaseFallbackReason::NotFoundOrPrivate),
        status => Some(ReleaseFallbackReason::HttpUnavailable(format!(
            "HTTP {status}"
        ))),
    }
}

fn evaluate_release_dto(
    dto: GithubReleaseDto,
    target: PlatformTarget,
    current_version: &Version,
) -> ReleaseCheckResult {
    let Some(latest_version) = parse_release_tag(&dto.tag_name) else {
        return ReleaseCheckResult::Fallback(ReleaseFallbackReason::InvalidReleaseMetadata(
            format!("Geçersiz sürüm etiketi: {}", dto.tag_name),
        ));
    };
    if latest_version <= *current_version {
        return ReleaseCheckResult::UpToDate {
            version: latest_version,
        };
    }
    build_release_asset_info(dto, target, latest_version)
}

fn build_release_asset_info(
    dto: GithubReleaseDto,
    target: PlatformTarget,
    version: Version,
) -> ReleaseCheckResult {
    let expected = target.asset_name();
    let Some(asset_url) = find_asset_url(&dto.assets, &expected) else {
        return ReleaseCheckResult::Fallback(ReleaseFallbackReason::NoMatchingAsset(expected));
    };
    let Some(checksums_url) = find_asset_url(&dto.assets, CHECKSUMS_ASSET_NAME) else {
        return ReleaseCheckResult::Fallback(ReleaseFallbackReason::NoMatchingAsset(
            CHECKSUMS_ASSET_NAME.to_owned(),
        ));
    };
    ReleaseCheckResult::UpdateAvailable(ReleaseAssetInfo {
        tag: dto.tag_name,
        version,
        asset_name: expected,
        asset_url,
        checksums_url,
        release_notes_url: dto.html_url,
    })
}

fn find_asset_url(assets: &[GithubAssetDto], expected_name: &str) -> Option<String> {
    assets
        .iter()
        .find(|asset| asset.name == expected_name)
        .map(|asset| asset.browser_download_url.clone())
}
