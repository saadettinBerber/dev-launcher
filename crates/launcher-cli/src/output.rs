use std::io::Write;

use launcher_catalog::redact_url_credentials;
use serde::Serialize;

use crate::error::{CliError, ExitStatusCode};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
pub(crate) struct SuccessEnvelope<T: Serialize> {
    pub schema_version: u32,
    pub ok: bool,
    pub command: &'static str,
    pub data: T,
}

#[derive(Debug, Serialize)]
pub(crate) struct ErrorEnvelope {
    pub schema_version: u32,
    pub ok: bool,
    pub error: ErrorBody,
}

#[derive(Debug, Serialize)]
pub(crate) struct ErrorBody {
    pub code: &'static str,
    pub exit_code: u8,
    pub message: String,
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

pub(crate) fn write_json_success<T: Serialize>(
    stdout: &mut dyn Write,
    command: &'static str,
    data: &T,
) -> Result<(), std::io::Error> {
    let envelope = SuccessEnvelope {
        schema_version: SCHEMA_VERSION,
        ok: true,
        command,
        data,
    };
    let text = serde_json::to_string_pretty(&envelope)
        .map_err(|err| std::io::Error::other(err.to_string()))?;
    writeln!(stdout, "{text}")?;
    stdout.flush()
}

pub(crate) fn write_json_error(
    stdout: &mut dyn Write,
    code: &'static str,
    exit_code: ExitStatusCode,
    message: &str,
    hint: Option<String>,
    details: Option<serde_json::Value>,
) {
    let envelope = ErrorEnvelope {
        schema_version: SCHEMA_VERSION,
        ok: false,
        error: ErrorBody {
            code,
            exit_code: exit_code.as_u8(),
            message: redact_url_credentials(message),
            hint,
            details,
        },
    };
    if let Ok(text) = serde_json::to_string_pretty(&envelope) {
        let _ = writeln!(stdout, "{text}");
        let _ = stdout.flush();
    }
}

pub(crate) fn emit_error(
    json: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    err: &CliError,
) -> ExitStatusCode {
    let class = err.classify();
    let message = redact_url_credentials(&err.to_string());
    if json {
        write_json_error(
            stdout,
            class.code,
            class.exit_code,
            &message,
            class.hint,
            class.details,
        );
    } else {
        let _ = writeln!(stderr, "error [{}]: {message}", class.code);
        if let Some(hint) = class.hint {
            let _ = writeln!(stderr, "hint: {hint}");
        }
        let _ = stderr.flush();
    }
    class.exit_code
}

pub(crate) fn log_to_stderr(stderr: &mut dyn Write, tool_id: &str, line: &str) {
    let safe = redact_url_credentials(line);
    let _ = writeln!(stderr, "[{tool_id}] {safe}");
    let _ = stderr.flush();
}
