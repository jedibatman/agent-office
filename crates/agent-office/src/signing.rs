//! The code requirements the project's signed binaries must satisfy.
//!
//! Each is the text `codesign --verify --strict -R="<text>"` takes: the
//! signing identifier plus the SHA-1 of the committed certificate
//! (`macos/signing/agent-office-codesign.cer`). The files hold the text with
//! no trailing newline, so the constants are usable as they are. A
//! downloaded update is checked against these before it replaces anything.

/// For the `agent-office` binary.
pub const AGENT_OFFICE_REQ: &str = include_str!("../../../macos/signing/agent-office.req");

/// For the notifier app.
pub const NOTIFIER_REQ: &str = include_str!("../../../macos/signing/notifier.req");

#[cfg(test)]
mod tests {
    use super::*;
    use sha1::{Digest, Sha1};

    #[test]
    fn signing_requirements_pin_committed_certificate() {
        let der = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../macos/signing/agent-office-codesign.cer"),
        )
        .unwrap();
        let sha1: String = Sha1::digest(&der)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let pin = format!("certificate leaf = H\"{sha1}\"");
        for (req, identifier) in [
            (AGENT_OFFICE_REQ, "local.agent-office"),
            (NOTIFIER_REQ, "local.agent-office.notifier"),
        ] {
            assert_eq!(
                req,
                format!("identifier \"{identifier}\" and {pin}"),
                "the requirement names its identifier and the certificate"
            );
            // Usable as `codesign -R=` text as it is.
            assert_eq!(req, req.trim());
        }
    }
}
