use std::process::ExitCode;

use launcher_catalog::CatalogError;
use launcher_installer::InstallError;
use launcher_platform::PlatformError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitStatusCode(u8);

impl ExitStatusCode {
    pub const OK: Self = Self(0);
    pub const RUNTIME: Self = Self(1);
    pub const USAGE_OR_VALIDATION: Self = Self(2);
    pub const MISSING_PREREQ: Self = Self(3);
    pub const NOT_FOUND: Self = Self(4);

    pub const fn as_u8(self) -> u8 {
        self.0
    }
}

impl From<ExitStatusCode> for ExitCode {
    fn from(value: ExitStatusCode) -> Self {
        Self::from(value.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErrorClassification {
    pub code: &'static str,
    pub exit_code: ExitStatusCode,
    pub hint: Option<String>,
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum CliError {
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("{message}")]
    InvalidArgument {
        message: String,
        hint: Option<String>,
    },
    #[error("tool '{0}' is not installed")]
    ToolNotInstalled(String),
    #[error("cannot reset custom tool '{0}'; use 'tool remove' instead")]
    CannotResetCustomTool(String),
    #[error("{summary}")]
    PartialUpdateFailure {
        summary: String,
        all_missing_prereq: bool,
        details: serde_json::Value,
    },
}

impl CliError {
    pub fn classify(&self) -> ErrorClassification {
        match self {
            Self::Platform(err) => classify_platform(err),
            Self::Catalog(err) => classify_catalog(err),
            Self::Install(err) => classify_install(err),
            Self::InvalidArgument { hint, .. } => ErrorClassification {
                code: "invalid_arguments",
                exit_code: ExitStatusCode::USAGE_OR_VALIDATION,
                hint: hint.clone(),
                details: None,
            },
            Self::ToolNotInstalled(id) => ErrorClassification {
                code: "tool_not_installed",
                exit_code: ExitStatusCode::RUNTIME,
                hint: Some(format!("Run 'dev-launcher-cli install {id}' first.")),
                details: None,
            },
            Self::CannotResetCustomTool(_) => ErrorClassification {
                code: "cannot_reset_custom_tool",
                exit_code: ExitStatusCode::USAGE_OR_VALIDATION,
                hint: Some("Custom tools have no bundled default; use 'tool remove'.".to_owned()),
                details: None,
            },
            Self::PartialUpdateFailure {
                all_missing_prereq,
                details,
                ..
            } => ErrorClassification {
                code: "partial_update_failed",
                exit_code: if *all_missing_prereq {
                    ExitStatusCode::MISSING_PREREQ
                } else {
                    ExitStatusCode::RUNTIME
                },
                hint: Some(
                    "Check the failed items in details and run 'doctor' if needed.".to_owned(),
                ),
                details: Some(details.clone()),
            },
        }
    }
}

fn classify_platform(err: &PlatformError) -> ErrorClassification {
    let code = match err {
        PlatformError::MissingHomeDir
        | PlatformError::MissingConfigDir
        | PlatformError::MissingDataDir => "platform_paths_error",
        PlatformError::LinkTargetOccupied(_) => "link_target_occupied",
        PlatformError::TargetNotFound(_) | PlatformError::TargetNotDirectory(_) => {
            "link_target_invalid"
        }
        PlatformError::Io { .. } => "io_error",
    };
    ErrorClassification {
        code,
        exit_code: ExitStatusCode::RUNTIME,
        hint: None,
        details: None,
    }
}

fn classify_catalog(err: &CatalogError) -> ErrorClassification {
    match err {
        CatalogError::ParseCatalog(_) => simple("parse_catalog_failed", ExitStatusCode::RUNTIME),
        CatalogError::ParseState { .. } => simple("parse_state_failed", ExitStatusCode::RUNTIME),
        CatalogError::SerializeState(_) => {
            simple("serialize_state_failed", ExitStatusCode::RUNTIME)
        }
        CatalogError::UnsupportedSchemaVersion { .. } => simple(
            "unsupported_schema_version",
            ExitStatusCode::USAGE_OR_VALIDATION,
        ),
        CatalogError::DuplicateToolId(_) => {
            simple("duplicate_tool_id", ExitStatusCode::USAGE_OR_VALIDATION)
        }
        CatalogError::ToolNotFound(_) => simple("tool_not_found", ExitStatusCode::NOT_FOUND),
        CatalogError::CannotDeleteBundledTool(_) => ErrorClassification {
            code: "cannot_delete_bundled_tool",
            exit_code: ExitStatusCode::USAGE_OR_VALIDATION,
            hint: Some("Use 'tool reset <id>' to restore a bundled tool to defaults.".to_owned()),
            details: None,
        },
        CatalogError::OverrideIdMismatch { .. } => {
            simple("override_id_mismatch", ExitStatusCode::USAGE_OR_VALIDATION)
        }
        CatalogError::InvalidField { .. } => {
            simple("invalid_field", ExitStatusCode::USAGE_OR_VALIDATION)
        }
        CatalogError::InvalidIcon { .. } => {
            simple("invalid_icon", ExitStatusCode::USAGE_OR_VALIDATION)
        }
        CatalogError::RemoteLookupFailed { .. } => {
            simple("remote_lookup_failed", ExitStatusCode::RUNTIME)
        }
        CatalogError::Io { .. } => simple("io_error", ExitStatusCode::RUNTIME),
    }
}

fn classify_install(err: &InstallError) -> ErrorClassification {
    match err {
        InstallError::Platform(inner) => classify_platform(inner),
        InstallError::Catalog(inner) => classify_catalog(inner),
        InstallError::MissingPrerequisite { name, .. } => ErrorClassification {
            code: "missing_prerequisite",
            exit_code: ExitStatusCode::MISSING_PREREQ,
            hint: Some(format!(
                "Install '{name}' and ensure it is available on PATH, then run 'dev-launcher-cli doctor'."
            )),
            details: None,
        },
        InstallError::CommandFailed { .. } => simple("command_failed", ExitStatusCode::RUNTIME),
        InstallError::GitFailed { hint, .. } => ErrorClassification {
            code: "git_failed",
            exit_code: ExitStatusCode::RUNTIME,
            hint: hint.clone(),
            details: None,
        },
        InstallError::ExternalUpdateBlocked { tool_id, .. } => ErrorClassification {
            code: "external_update_blocked",
            exit_code: ExitStatusCode::RUNTIME,
            hint: Some(format!(
                "Commit or stash local changes, switch to the configured branch, or run 'dev-launcher-cli install {tool_id}' to manage a separate copy."
            )),
            details: None,
        },
        InstallError::InvalidWorkingDir { .. } => {
            simple("invalid_working_dir", ExitStatusCode::USAGE_OR_VALIDATION)
        }
        InstallError::MissingWorkingDir { .. } => {
            simple("missing_working_dir", ExitStatusCode::RUNTIME)
        }
        InstallError::MissingInstallCommand { .. } => simple(
            "missing_install_command",
            ExitStatusCode::USAGE_OR_VALIDATION,
        ),
        InstallError::UnsafeToolId(_) => {
            simple("unsafe_tool_id", ExitStatusCode::USAGE_OR_VALIDATION)
        }
        InstallError::MissingLinkSource(_) => {
            simple("missing_link_source", ExitStatusCode::RUNTIME)
        }
        InstallError::InvalidCommitSha { .. } => {
            simple("invalid_commit_sha", ExitStatusCode::RUNTIME)
        }
        InstallError::Cancelled { .. } => simple("cancelled", ExitStatusCode::RUNTIME),
        InstallError::Io { .. } => simple("io_error", ExitStatusCode::RUNTIME),
    }
}

fn simple(code: &'static str, exit_code: ExitStatusCode) -> ErrorClassification {
    ErrorClassification {
        code,
        exit_code,
        hint: None,
        details: None,
    }
}
