//! The workspace's editable solution template (`.atc/template.<ext>`).
//!
//! The runtime selects the file: `template.rs` for Rust, `template.py`
//! for CPython/PyPy (design doc §0.2). Each is UTF-8 text copied
//! verbatim into `src/<label>.<ext>` on join; existing files are
//! never overwritten.

use std::borrow::Cow;
use std::fs;
use std::io::{ErrorKind, Write};

use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;
use crate::workspace::runtime::Runtime;

pub(crate) const DEFAULT: &str = "use std::io::{self, Read};\n\nfn main() {\n    let mut input = String::new();\n    io::stdin().read_to_string(&mut input).unwrap();\n    // TODO: read the problem input and solve it.\n}\n";

pub(crate) const DEFAULT_PY: &str = "import sys\n\n\ndef main() -> None:\n    # TODO: read the problem input and solve it.\n    data = sys.stdin.read()\n\n\nif __name__ == \"__main__\":\n    main()\n";

/// `.atc/` template file name for `runtime`.
#[must_use]
pub(crate) fn file_name(runtime: Runtime) -> &'static str {
    match runtime.family() {
        crate::workspace::runtime::Family::Rust => "template.rs",
        crate::workspace::runtime::Family::Python => "template.py",
    }
}

/// Built-in template content for `runtime` (used when the file is
/// absent or not a regular file).
#[must_use]
pub(crate) fn default_source(runtime: Runtime) -> &'static str {
    match runtime.family() {
        crate::workspace::runtime::Family::Rust => DEFAULT,
        crate::workspace::runtime::Family::Python => DEFAULT_PY,
    }
}

pub(super) fn initialize(root: &WorkspaceRoot, runtime: Runtime) -> Result<()> {
    let path = root.atc_dir.join(file_name(runtime));
    root.check_state_path(&path)?;
    let mut staged = tempfile::NamedTempFile::new_in(&root.atc_dir).map_err(|e| io(&path, e))?;
    staged
        .write_all(default_source(runtime).as_bytes())
        .map_err(|e| io(&path, e))?;
    match staged.persist_noclobber(&path).map_err(|e| e.error) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => check_regular_file(
            &path,
            &fs::symlink_metadata(&path).map_err(|e| io(&path, e))?,
        ),
        Err(e) => Err(io(&path, e)),
    }
}

/// Takes one UTF-8 snapshot before join starts writing the contest.
pub(crate) fn load(root: &WorkspaceRoot, runtime: Runtime) -> Result<Cow<'static, str>> {
    let path = root.atc_dir.join(file_name(runtime));
    super::boundary::reject_linked_components(&root.root, &path)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) => check_regular_file(&path, &meta)?,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Cow::Borrowed(default_source(runtime)));
        }
        Err(e) => return Err(io(&path, e)),
    }
    fs::read_to_string(&path)
        .map(Cow::Owned)
        .map_err(|e| io(&path, e))
}

fn check_regular_file(path: &std::path::Path, meta: &fs::Metadata) -> Result<()> {
    if !meta.is_file() {
        return Err(AppError::usage(format!(
            "solution template `{}` must be a regular file",
            path.display()
        )));
    }
    Ok(())
}
