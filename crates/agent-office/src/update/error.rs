//! Why an install stopped: one code each, with a fixed HTTP status and CLI
//! exit code (add-self-update D10), and the outcomes `last_install` records
//! that aren't errors.
//!
//! Store errors inside an install keep their own code and status
//! ([`UpdateError::Core`]); `run_open` and `invalid_data` are those.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use ao_core::updates::LastError;

/// The `last_install` outcomes that aren't error codes. An install that
/// stopped on an error records [`UpdateError::code`] instead.
pub mod outcome {
    /// The new build started as the version installed.
    pub const INSTALLED: &str = "installed";
    /// The service restarted, but not as the version installed.
    pub const NOT_APPLIED: &str = "not_applied";
    /// The new files couldn't be put in place.
    pub const SWAP_FAILED: &str = "swap_failed";
    /// The install task was aborted.
    pub const CANCELLED: &str = "cancelled";
}

/// Why an install was refused or stopped.
#[derive(Debug)]
pub enum UpdateError {
    /// A store error, with its own code and status (`run_open` among them).
    Core(ao_core::Error),
    /// Another install holds the update lock.
    UpdateRunning,
    /// The channel names nothing newer than the installed version, or not
    /// the version asked for.
    NothingToInstall(String),
    /// The install's check: the manifest or its signature couldn't be
    /// fetched.
    FetchFailed(String),
    /// The install's check: no trusted key verifies the manifest.
    BadSignature(String),
    /// The install's check: the signed bytes aren't a valid manifest.
    BadResponse(String),
    /// The archive couldn't be downloaded within its limits.
    DownloadFailed(String),
    /// The archive doesn't match the manifest's `sha256`.
    ChecksumMismatch,
    /// The archive holds something other than the release folder's files
    /// and folders.
    BadArchive(&'static str),
    /// The binary or the notifier doesn't meet its pinned code requirement.
    SignatureMismatch(&'static str),
    /// The new binary reports another version.
    WrongVersion,
    /// The new binary's `service check` failed on a copy of the database.
    PreflightFailed,
    /// The new files couldn't be put in place; the old build keeps running.
    /// Its code is the `swap_failed` outcome.
    SwapFailed(String),
    /// The CLI's own: no `/ping` answered with the new version in time.
    RestartTimeout(String),
    /// The CLI's own: `--mode auto` wasn't confirmed in the dialog.
    NotConfirmed(String),
}

impl UpdateError {
    /// The fixed lowercase code: part of the wire format and of
    /// `last_install`, never changed.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Core(e) => e.code(),
            Self::UpdateRunning => "update_running",
            Self::NothingToInstall(_) => "nothing_to_install",
            Self::FetchFailed(_) => "fetch_failed",
            Self::BadSignature(_) => "bad_signature",
            Self::BadResponse(_) => "bad_response",
            Self::DownloadFailed(_) => "download_failed",
            Self::ChecksumMismatch => "checksum_mismatch",
            Self::BadArchive(_) => "bad_archive",
            Self::SignatureMismatch(_) => "signature_mismatch",
            Self::WrongVersion => "wrong_version",
            Self::PreflightFailed => "preflight_failed",
            Self::SwapFailed(_) => outcome::SWAP_FAILED,
            Self::RestartTimeout(_) => "restart_timeout",
            Self::NotConfirmed(_) => "not_confirmed",
        }
    }

    /// The HTTP status: 409 for a state conflict, 422 for a release a
    /// guard refused, 500 for a tool that failed. `None` for the CLI's own
    /// `restart_timeout` and `not_confirmed`, which no route answers with.
    pub fn status(&self) -> Option<StatusCode> {
        Some(match self {
            Self::Core(e) => crate::service::agent_api::status_for(e),
            Self::UpdateRunning | Self::NothingToInstall(_) => StatusCode::CONFLICT,
            Self::BadSignature(_)
            | Self::BadResponse(_)
            | Self::ChecksumMismatch
            | Self::BadArchive(_)
            | Self::SignatureMismatch(_)
            | Self::WrongVersion
            | Self::PreflightFailed => StatusCode::UNPROCESSABLE_ENTITY,
            Self::FetchFailed(_) | Self::DownloadFailed(_) | Self::SwapFailed(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            Self::RestartTimeout(_) | Self::NotConfirmed(_) => return None,
        })
    }

    /// The CLI's exit code: 3 for a refusal (4xx, and `not_confirmed`), 1
    /// for a failure (5xx), 4 when the service didn't come back.
    pub fn exit_code(&self) -> u8 {
        match (self, self.status()) {
            (Self::NotConfirmed(_), _) => 3,
            (_, None) => 4,
            (_, Some(status)) if status.is_client_error() => 3,
            (_, Some(_)) => 1,
        }
    }

    /// One line saying what went wrong, holding no URL or local path.
    pub fn detail(&self) -> String {
        match self {
            Self::Core(e) => e.to_string(),
            Self::UpdateRunning => "another install is running".to_owned(),
            Self::NothingToInstall(why)
            | Self::FetchFailed(why)
            | Self::BadSignature(why)
            | Self::BadResponse(why)
            | Self::DownloadFailed(why)
            | Self::SwapFailed(why)
            | Self::RestartTimeout(why)
            | Self::NotConfirmed(why) => why.clone(),
            Self::ChecksumMismatch => "the download didn't match its checksum".to_owned(),
            Self::BadArchive(why) | Self::SignatureMismatch(why) => (*why).to_owned(),
            Self::WrongVersion => "the new binary reported a different version".to_owned(),
            Self::PreflightFailed => {
                "the new binary couldn't open a copy of the database".to_owned()
            }
        }
    }

    /// The install error for a failed check (`fetch_failed`,
    /// `bad_signature` or `bad_response`).
    pub fn from_check(error: LastError) -> Self {
        match error.code.as_str() {
            "bad_signature" => Self::BadSignature(error.detail),
            "bad_response" => Self::BadResponse(error.detail),
            _ => Self::FetchFailed(error.detail),
        }
    }

    /// The `{code, detail}` body routes and the CLI answer with.
    pub fn body(&self) -> serde_json::Value {
        json!({"code": self.code(), "detail": self.detail()})
    }
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Core(e) => e.fmt(f),
            _ => write!(f, "{}: {}", self.code(), self.detail()),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<ao_core::Error> for UpdateError {
    fn from(e: ao_core::Error) -> Self {
        Self::Core(e)
    }
}

impl IntoResponse for UpdateError {
    fn into_response(self) -> Response {
        let status = self.status().unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let code = self.code();
        // The code only: never the detail.
        if status.is_server_error() {
            tracing::error!(code, "update request failed");
        } else {
            tracing::warn!(code, "update request refused");
        }
        (status, Json(self.body())).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_error_codes_map_to_status_and_exit() {
        let s = |s: &str| s.to_owned();
        let rows: Vec<(UpdateError, &str, Option<u16>, u8)> = vec![
            (
                UpdateError::Core(ao_core::Error::RunOpen),
                "run_open",
                Some(409),
                3,
            ),
            (UpdateError::UpdateRunning, "update_running", Some(409), 3),
            (
                UpdateError::NothingToInstall(s("x")),
                "nothing_to_install",
                Some(409),
                3,
            ),
            (
                UpdateError::Core(ao_core::Error::InvalidData { path: s("mode") }),
                "invalid_data",
                Some(422),
                3,
            ),
            (
                UpdateError::BadSignature(s("x")),
                "bad_signature",
                Some(422),
                3,
            ),
            (
                UpdateError::BadResponse(s("x")),
                "bad_response",
                Some(422),
                3,
            ),
            (
                UpdateError::ChecksumMismatch,
                "checksum_mismatch",
                Some(422),
                3,
            ),
            (UpdateError::BadArchive("x"), "bad_archive", Some(422), 3),
            (
                UpdateError::SignatureMismatch("x"),
                "signature_mismatch",
                Some(422),
                3,
            ),
            (UpdateError::WrongVersion, "wrong_version", Some(422), 3),
            (
                UpdateError::PreflightFailed,
                "preflight_failed",
                Some(422),
                3,
            ),
            (
                UpdateError::FetchFailed(s("x")),
                "fetch_failed",
                Some(500),
                1,
            ),
            (
                UpdateError::DownloadFailed(s("x")),
                "download_failed",
                Some(500),
                1,
            ),
            (UpdateError::SwapFailed(s("x")), "swap_failed", Some(500), 1),
            (
                UpdateError::RestartTimeout(s("0.2.0")),
                "restart_timeout",
                None,
                4,
            ),
            (UpdateError::NotConfirmed(s("x")), "not_confirmed", None, 3),
        ];
        let codes: Vec<&str> = rows.iter().map(|row| row.1).collect();
        // No other outcome reuses an error code.
        for o in [outcome::INSTALLED, outcome::NOT_APPLIED, outcome::CANCELLED] {
            assert!(!codes.contains(&o), "{o}");
        }
        for (error, code, status, exit) in rows {
            assert_eq!(error.code(), code);
            assert_eq!(error.status().map(|s| s.as_u16()), status, "{code}");
            assert_eq!(error.exit_code(), exit, "{code}");
            assert_eq!(error.body()["code"], code);
        }
        // A store error keeps its own code and status.
        let io = UpdateError::Core(ao_core::Error::Io(std::io::Error::other("disk")));
        assert_eq!((io.code(), io.exit_code()), ("io", 1));
        // A failed check becomes the install's error with its detail.
        let checked = UpdateError::from_check(LastError {
            code: s("bad_signature"),
            detail: s("no built-in key verifies the manifest"),
        });
        assert_eq!(checked.code(), "bad_signature");
        assert_eq!(checked.detail(), "no built-in key verifies the manifest");
    }
}
