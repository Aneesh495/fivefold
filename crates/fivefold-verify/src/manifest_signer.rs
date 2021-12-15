use std::path::Path;
use serde::{Deserialize, Serialize};

use crate::bundle_verifier::sha256_file;

/// Single artifact entry in a signed release / acceptance checksum manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedArtifactEntry {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub category: String,
}

/// Complete checksum manifest verifying redistributable binaries, bundles, and evidence JSONs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseChecksumManifest {
    pub schema_version: String,
    pub git_commit: String,
    pub tag_version: String,
    pub entries: Vec<SignedArtifactEntry>,
}

/// Verification result produced by checking all entries on disk against a `ReleaseChecksumManifest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestVerificationResult {
    pub entries_checked: usize,
    pub missing_files: Vec<String>,
    pub hash_mismatches: Vec<String>,
    pub all_verified: bool,
}

/// Scans `root_dir` for the given relative asset paths, computes SHA-256 digests and sizes,
/// and builds a deterministic `ReleaseChecksumManifest` sorted by `relative_path`.
pub fn build_release_manifest(
    root_dir: &Path,
    relative_files: &[(&str, &str)],
    git_commit: &str,
    tag_version: &str,
) -> std::io::Result<ReleaseChecksumManifest> {
    let mut entries = Vec::with_capacity(relative_files.len());
    for &(rel, category) in relative_files {
        let full = root_dir.join(rel);
        let (digest, size_bytes) = sha256_file(&full).map_err(std::io::Error::other)?;
        entries.push(SignedArtifactEntry {
            relative_path: rel.to_string(),
            size_bytes,
            sha256: digest,
            category: category.to_string(),
        });
    }
    entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(ReleaseChecksumManifest {
        schema_version: "1.0.0".to_string(),
        git_commit: git_commit.to_string(),
        tag_version: tag_version.to_string(),
        entries,
    })
}

/// Formats `manifest` in standard GNU `sha256sum` compatible text lines (`<hash>  <path>`).
pub fn format_sha256sums_txt(manifest: &ReleaseChecksumManifest) -> String {
    let mut out = String::new();
    for e in &manifest.entries {
        out.push_str(&format!("{}  {}\n", e.sha256, e.relative_path));
    }
    out
}

/// Independently verifies every artifact recorded in `manifest` under `root_dir`.
pub fn verify_release_manifest(
    root_dir: &Path,
    manifest: &ReleaseChecksumManifest,
) -> ManifestVerificationResult {
    let mut missing = Vec::new();
    let mut mismatches = Vec::new();

    for e in &manifest.entries {
        let full = root_dir.join(&e.relative_path);
        if !full.exists() {
            missing.push(e.relative_path.clone());
            continue;
        }
        match sha256_file(&full) {
            Ok((actual, _)) => {
                if actual != e.sha256 {
                    mismatches.push(format!(
                        "{}: expected {} != actual {actual}",
                        e.relative_path, e.sha256
                    ));
                }
            }
            Err(err) => mismatches.push(format!("{}: read error: {err}", e.relative_path)),
        }
    }

    let all_verified = missing.is_empty() && mismatches.is_empty() && !manifest.entries.is_empty();
    ManifestVerificationResult {
        entries_checked: manifest.entries.len(),
        missing_files: missing,
        hash_mismatches: mismatches,
        all_verified,
    }
}
