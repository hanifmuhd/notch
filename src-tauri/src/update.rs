//! Updates from the latest GitHub release, with Windows' own curl like the prayer download.

use crate::source::Runner;
use std::path::Path;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/hanifmuhd/notch/releases/latest";
const SETUP: &str = "https://github.com/hanifmuhd/notch/releases/latest/download/Notch-setup.exe"; // 1.6.x and older fetch ClaudeNotch-setup.exe: attach both
/// The installer's minisign signature, attached to every release since 1.12.15 (docs/MAINTAINING.md).
const SIGNATURE: &str = "https://github.com/hanifmuhd/notch/releases/latest/download/Notch-setup.exe.minisig";
/// The owner's update-signing public key. Its secret half never enters the repo; without it no
/// one can make an installer this check accepts, even with access to the GitHub account.
const PUBLIC_KEY: &str = "RWSjVznI8WgfmTkawol8oVbGVIGkWI8Okoz0fZUkJ65LLXlVZhhJ+isR";

/// Ok only when `sig` is the owner's signature of exactly these bytes.
pub fn signed(file: &[u8], sig: &str) -> Result<(), String> {
    let key = minisign_verify::PublicKey::from_base64(PUBLIC_KEY).map_err(|e| e.to_string())?;
    let sig = minisign_verify::Signature::decode(sig).map_err(|_| "the update has no valid signature".to_string())?;
    key.verify(file, &sig, false).map_err(|_| "the update's signature does not match".to_string())
}

/// The latest release's version ("1.3.1" from tag "v1.3.1") when it is newer than `current`.
pub fn newer(body: &str, current: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let latest = json["tag_name"].as_str()?.trim_start_matches('v');
    let parts = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    (parts(latest)? > parts(current)?).then(|| latest.to_string())
}

/// Err only when GitHub cannot be reached, so "no update" is never said by mistake.
pub fn check(runner: &dyn Runner) -> Result<Option<String>, String> {
    let body = runner
        .run(crate::source::CURL, &["-s", "-f", "-m", "20", "-A", "ClaudeNotch", LATEST], Duration::from_secs(25))
        .map_err(|e| format!("could not reach GitHub: {e:?}"))?;
    Ok(newer(&body, env!("CARGO_PKG_VERSION")))
}

/// Downloads the newest installer into `dir`, checks the owner's signature, and only then runs it
/// in update mode: it closes the notch, installs over it and starts it again (/R), keeping
/// settings and the events folder (/UPDATE). An unsigned or changed installer is deleted unrun.
pub fn install(runner: &dyn Runner, dir: &Path) -> Result<(), String> {
    let setup = dir.join("Notch-setup.exe");
    let out = setup.to_string_lossy();
    runner
        .run(crate::source::CURL, &["-s", "-f", "-L", "-m", "300", "-A", "ClaudeNotch", "-o", &out, SETUP], Duration::from_secs(310))
        .map_err(|e| format!("download failed: {e:?}"))?;
    let sig = runner
        .run(crate::source::CURL, &["-s", "-f", "-L", "-m", "30", "-A", "ClaudeNotch", SIGNATURE], Duration::from_secs(35))
        .unwrap_or_default(); // missing: the check below refuses
    let checked = std::fs::read(&setup).map_err(|e| e.to_string()).and_then(|bytes| signed(&bytes, &sig));
    if let Err(e) = checked {
        let _ = std::fs::remove_file(&setup);
        return Err(format!("Notch did not install the update: {e}."));
    }
    std::process::Command::new(&setup).args(["/S", "/UPDATE", "/R"]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small file signed with the owner's key (cargo tauri signer sign), and its signature.
    const TEST_FILE: &[u8] = b"Notch signed update test\n";
    const TEST_SIG: &str = "untrusted comment: signature from tauri secret key\nRUSjVznI8WgfmTtgK9aCYkGRONeKPoHtgt+vwDgdHJWPTeko0n/VihdtGdEu1DsfbvLMx0Jo2t8EoJU059HgIiE5ICE3FgZwHAM=\ntrusted comment: timestamp:1796346744\tfile:sigtest.txt\nNrnBTiC9xt79gvW5M5aHf+oRUqpQoqUqZ9Dq4pDuk6CWo8EP2JxgLJNhjBjSd/j3DErQBYis7uEus6+LLsBBAA==\n";

    /// After each release: cargo test latest_release_is_signed -- --ignored
    #[test]
    #[ignore]
    fn latest_release_is_signed() {
        let r = crate::source::SystemRunner;
        let dir = std::env::temp_dir().join("notch-release-check");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Notch-setup.exe");
        r.run(crate::source::CURL, &["-s", "-f", "-L", "-o", &exe.to_string_lossy(), SETUP], Duration::from_secs(300)).unwrap();
        let sig = r.run(crate::source::CURL, &["-s", "-f", "-L", SIGNATURE], Duration::from_secs(30)).unwrap();
        assert_eq!(signed(&std::fs::read(&exe).unwrap(), &sig), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn signed_file_passes_and_a_changed_one_fails() {
        assert!(signed(TEST_FILE, TEST_SIG).is_ok());
        assert!(signed(b"Notch signed update test!\n", TEST_SIG).is_err()); // one byte changed
        assert!(signed(TEST_FILE, "not a signature").is_err());
        assert!(signed(TEST_FILE, "").is_err()); // a release without its signature file
    }

    #[test]
    fn newer_compares_numbers_not_text() {
        let tag = |t: &str| format!(r#"{{"tag_name":"{t}","assets":[]}}"#);
        assert_eq!(newer(&tag("v1.3.1"), "1.3.0"), Some("1.3.1".into()));
        assert_eq!(newer(&tag("v1.10.0"), "1.9.2"), Some("1.10.0".into()));
        assert_eq!(newer(&tag("v1.3.0"), "1.3.0"), None);
        assert_eq!(newer(&tag("v1.2.9"), "1.3.0"), None);
        assert_eq!(newer(&tag("nightly"), "1.3.0"), None);
        assert_eq!(newer("Not Found", "1.3.0"), None);
    }
}
