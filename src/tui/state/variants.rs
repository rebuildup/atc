//! Per-variant resolution and source-mtime tracking for the
//! dashboard (design doc §0.1/§0.6). Split from `sync.rs`/`mod.rs`
//! for the 500-line cap; every method runs once per tick.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::state::WorkspaceRoot;
use crate::tui::state::AppState;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::{Family, Runtime};
use crate::workspace::variant::VariantRequest;

impl AppState {
    /// Re-resolves every problem's selected variant (design doc
    /// §0.1) when the workspace rescanned or `selections.json` /
    /// `config.json` changed — both feed `variant::resolve`.
    /// Unresolvable (ambiguous/source-less) problems are simply
    /// absent from the map; the rail then shows no badge.
    pub(super) fn sync_variants(&mut self, project: &WorkspaceRoot) {
        let sig = (
            fs::metadata(project.selections_file())
                .and_then(|m| m.modified())
                .ok(),
            fs::metadata(project.config_file())
                .and_then(|m| m.modified())
                .ok(),
        );
        if !self.variants_dirty && self.variants_sig == Some(sig) {
            return;
        }
        self.variants_sig = Some(sig);
        self.variants_dirty = false;
        let mut variants = BTreeMap::new();
        for problem in &self.problems {
            if let Ok(runtime) =
                crate::workspace::variant::resolve(project, problem, VariantRequest::default())
            {
                variants.insert(problem.key(), runtime);
            }
        }
        self.variants = variants;
    }
}

/// The `(runtime, source path)` pairs a problem's saves can target:
/// one per source *file* — `src/<label>.rs` is the Rust variant,
/// `src/<label>.py` the Python-family variant resolved under the
/// §0.1 family hint (selections.json `python`/`pypy` pick, else the
/// root default). `CPython` and `PyPy` share the `.py` file, so they
/// produce a single entry keyed by the currently resolved runtime.
pub(super) fn variant_sources(
    project: &WorkspaceRoot,
    problem: &ProblemRef,
) -> Vec<(Runtime, PathBuf)> {
    let src = problem.package.join("src");
    let mut out = Vec::with_capacity(2);
    if src.join(format!("{}.rs", problem.label)).is_file() {
        out.push((Runtime::Rust, problem.source_path_for(Runtime::Rust)));
    }
    if src.join(format!("{}.py", problem.label)).is_file() {
        // The family hint keeps a recorded `rust` selection from
        // hiding the Python variant: `.py` saves always map to the
        // Python family (design doc §0.6).
        let runtime = crate::workspace::variant::resolve(
            project,
            problem,
            VariantRequest {
                explicit: None,
                family: Some(Family::Python),
            },
        )
        .unwrap_or(Runtime::Python);
        out.push((runtime, problem.source_path_for(runtime)));
    }
    out
}

/// Stat helper shared by the mtime collectors: `None` when the file
/// is missing or unreadable.
pub(super) fn file_mtime(path: &std::path::Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}
