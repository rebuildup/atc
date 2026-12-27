//! `atc extension`: export the bundled MV3 extension into
//! `.atc/browser-extension/` without login or network access.
//!
//! This is the same export `atc login` performs before printing the
//! pairing URL, exposed as a standalone command so users can load,
//! reload, or update the extension on their own schedule. The
//! directory is project-local; there is no global install path.

use serde_json::json;

use crate::browser;
use crate::commands::emit;
use crate::error::Result;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOAD: &str = "load it once at chrome://extensions → Developer mode → Load unpacked";
const RELOAD: &str = "after updating atc, run `atc extension` again and press Reload on the same entry at chrome://extensions";

/// Runs `atc extension`.
///
/// # Errors
///
/// Outside an atc workspace, or on filesystem failures.
pub fn run(json: bool) -> Result<()> {
    let project = crate::workspace::require_root()?;
    let dir = browser::export_extension(&project)?;
    let files: Vec<&str> = browser::extension_files()
        .iter()
        .map(|(name, _)| *name)
        .collect();
    emit(
        json,
        &json!({ "path": dir, "files": files, "version": VERSION, "load": LOAD, "reload": RELOAD }),
        || {
            println!(
                "extension exported to {} (version {VERSION})",
                dir.display()
            );
            println!("{LOAD}");
            println!("{RELOAD}");
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reported_version_matches_bundled_manifest() {
        let manifest = browser::extension_files()
            .iter()
            .find_map(|(name, text)| (*name == "manifest.json").then_some(*text))
            .expect("bundled manifest");
        let manifest: serde_json::Value = serde_json::from_str(manifest).expect("manifest JSON");
        assert_eq!(manifest["version"], VERSION);
    }
}
