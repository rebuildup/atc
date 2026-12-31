//! Selector resolution: maps a user-supplied problem selector onto
//! the scope's problem universe (design doc §5.3).

use crate::error::{AppError, Result};
use crate::workspace::runtime::{Family, Runtime};
use crate::workspace::variant::VariantRequest;

use super::super::{ContestProject, ProblemRef};
use super::SelectedProblem;

/// Resolves `selector` against the scope's problem universe.
///
/// Forms, in order:
///
/// 1. `src/<label>.<ext>` / `<contest>/src/<label>.<ext>` — solution
///    source paths (scope-relative or collection-qualified); the
///    extension is a variant *family* hint (§0.2).
/// 2. `contest/label` — package directory + case label.
/// 3. `contest/task` — the compound official identity
///    ([`ProblemRef::key`]); also resolves renamed standalone
///    packages whose directory name differs from the contest id.
/// 4. Official task id (`abc350_a`) — exact `problem.json` match.
/// 5. Contest package name — every problem of that contest.
/// 6. Bare label — unique match within the universe; several contests
///    offering the same label is an ambiguity error, never a guess.
///
/// Any problem selector may carry an `@<runtime>` suffix
/// (`contest/task@pypy`, `abc350_a@rust`, `a@python`,
/// `src/a.py@pypy`): it is the explicit variant request of design
/// doc §0.1 rule 1 and is carried on the result for persistence.
pub(super) fn resolve(
    contests: &[(ContestProject, Vec<ProblemRef>)],
    selector: &str,
) -> Result<Vec<SelectedProblem>> {
    // Windows path spellings (`src\a.rs`, `<contest>\src\a.rs`)
    // normalize to the `/` forms before matching; no other selector
    // form can contain a backslash.
    let normalized = selector.replace('\\', "/");
    let selector = normalized.as_str();
    if selector.is_empty() {
        return Err(AppError::usage("empty problem selector"));
    }
    if contests.iter().all(|(_, p)| p.is_empty()) {
        return Err(AppError::usage(
            "no joined problems; run `atc join <contest-or-task>` first",
        ));
    }

    let (selector, explicit) = split_runtime_suffix(selector)?;
    let request = VariantRequest {
        explicit,
        family: None,
    };

    if let Some(problems) = resolve_source_selector(contests, selector)? {
        // Source-path selectors already carry the extension family
        // hint; merge the explicit `@<runtime>` request on top.
        return Ok(problems
            .into_iter()
            .map(|mut item| {
                if item.request.explicit.is_none() {
                    item.request.explicit = explicit;
                }
                item
            })
            .collect());
    }
    if selector.contains('/') {
        return resolve_slash_selector(contests, selector).map(|p| with_request(p, request));
    }

    // Official task id: globally unique, matched verbatim.
    let task_matches: Vec<ProblemRef> = contests
        .iter()
        .flat_map(|(_, problems)| problems.iter().cloned())
        .filter(|p| p.info.task == selector)
        .collect();
    match task_matches.len() {
        1 => return Ok(with_request(task_matches, request)),
        n if n > 1 => {
            return Err(ambiguous(selector, &task_matches));
        }
        _ => {}
    }

    // Contest package name → all of its problems. Package names are
    // unique directory entries on case-sensitive volumes, but may
    // differ only by case across packages on case-insensitive
    // spelling — collect every case-fold match and refuse
    // ambiguity rather than silently picking the first.
    let contest_matches: Vec<&Vec<ProblemRef>> = contests
        .iter()
        .filter(|(c, _)| c.name.eq_ignore_ascii_case(selector))
        .map(|(_, problems)| problems)
        .collect();
    match contest_matches.as_slice() {
        [] => {}
        [problems] => return Ok(with_request((*problems).clone(), request)),
        _ => {
            let all: Vec<ProblemRef> = contest_matches
                .iter()
                .flat_map(|problems| problems.iter().cloned())
                .collect();
            return Err(ambiguous(selector, &all));
        }
    }

    // Bare label.
    let label_matches: Vec<ProblemRef> = contests
        .iter()
        .flat_map(|(_, problems)| problems.iter().cloned())
        .filter(|p| p.label == selector)
        .collect();
    match label_matches.as_slice() {
        [] => Err(AppError::usage(format!(
            "unknown problem `{selector}`; joined: {}",
            joined_list(contests)
        ))),
        [only] => Ok(with_request(vec![only.clone()], request)),
        _ => Err(ambiguous(selector, &label_matches)),
    }
}

/// Attaches the selector's variant request to every resolved
/// problem. Source-path selectors additionally carry the extension
/// as a family hint.
fn with_request(problems: Vec<ProblemRef>, request: VariantRequest) -> Vec<SelectedProblem> {
    problems
        .into_iter()
        .map(|problem| SelectedProblem { problem, request })
        .collect()
}

/// Splits a trailing `@<runtime>` off `selector`. `@` cannot appear
/// in any other selector form (labels, task ids, and package names
/// are all safe components), so every `@` introduces the variant
/// suffix; an unparseable runtime is a usage error naming the valid
/// spellings — never a literal-match fallback.
fn split_runtime_suffix(selector: &str) -> Result<(&str, Option<Runtime>)> {
    let Some((head, tail)) = selector.rsplit_once('@') else {
        return Ok((selector, None));
    };
    if head.is_empty() || tail.is_empty() {
        return Err(AppError::usage(format!(
            "malformed problem selector `{selector}`; `@<runtime>` must follow a problem selector (`rust`, `python`, or `pypy`)"
        )));
    }
    let runtime = Runtime::parse(tail).map_err(|_| {
        AppError::usage(format!(
            "unknown runtime `{tail}` in selector `{selector}`; use `@rust`, `@python`, or `@pypy`"
        ))
    })?;
    Ok((head, Some(runtime)))
}

/// Source-path selectors: `src/<label>.<ext>` resolves by label
/// inside the scope's universe (a contest/problem scope is already
/// narrowed to one package; at collection scope several contests may
/// offer the same label — ambiguity rules match the bare-label
/// form), and `<contest>/src/<label>.<ext>` additionally pins the
/// package. `.rs` and `.py` are both accepted; the extension becomes
/// a variant *family* hint (design doc §0.2) rather than changing
/// problem identity. Returns `Ok(None)` for selectors that are not
/// source paths so the other forms can try.
fn resolve_source_selector(
    contests: &[(ContestProject, Vec<ProblemRef>)],
    selector: &str,
) -> Result<Option<Vec<SelectedProblem>>> {
    let trimmed = selector.trim_start_matches("./");
    let ext = trimmed
        .get(trimmed.len().saturating_sub(3)..)
        .filter(|suffix| suffix.eq_ignore_ascii_case(".rs") || suffix.eq_ignore_ascii_case(".py"));
    let Some(ext) = ext else {
        return Ok(None);
    };
    let family = if ext.eq_ignore_ascii_case(".rs") {
        Family::Rust
    } else {
        Family::Python
    };
    let path = &trimmed[..trimmed.len() - 3];
    let parts: Vec<&str> = path.split('/').collect();
    // The `src` path element folds case like the label and the
    // `.rs` suffix — `Src/a.rs` names the same slot as `src/a.rs`.
    let problems = match parts.as_slice() {
        [head, label] if head.eq_ignore_ascii_case("src") => {
            let matches = label_matches(contests, label);
            match matches.as_slice() {
                [] => {
                    return Err(AppError::usage(format!(
                        "unknown problem `{selector}`; joined: {}",
                        joined_list(contests)
                    )));
                }
                [only] => vec![only.clone()],
                _ => return Err(ambiguous(selector, &matches)),
            }
        }
        [contest, middle, label] if middle.eq_ignore_ascii_case("src") => {
            resolve_path_selector(contests, contest, label, selector)?
        }
        _ => return Ok(None),
    };
    Ok(Some(
        problems
            .into_iter()
            .map(|problem| SelectedProblem {
                problem,
                request: VariantRequest {
                    explicit: None,
                    family: Some(family),
                },
            })
            .collect(),
    ))
}

/// Problems whose label matches `label` (case-insensitive — the
/// filesystem spelling of `src/<label>.rs` may differ in case on
/// case-insensitive volumes).
fn label_matches(contests: &[(ContestProject, Vec<ProblemRef>)], label: &str) -> Vec<ProblemRef> {
    contests
        .iter()
        .flat_map(|(_, problems)| problems.iter().cloned())
        .filter(|p| p.label.eq_ignore_ascii_case(label))
        .collect()
}

/// `/`-containing selectors: `<contest-dir>/<label>` (filesystem
/// form) first, then `<contest>/<task>` (official identity key).
/// The path form wins when both could match — it is the documented
/// directory spelling; the key form additionally covers packages
/// whose directory was renamed away from the official contest id.
fn resolve_slash_selector(
    contests: &[(ContestProject, Vec<ProblemRef>)],
    selector: &str,
) -> Result<Vec<ProblemRef>> {
    let (contest, label) = selector.split_once('/').unwrap_or((selector, ""));
    // Package names match case-insensitively, but only a
    // case-*variant* package (no exact-case `contest` directory)
    // must not preempt the official `contest/task` key: before the
    // fold, the path form failed outright and the key form decided.
    // Preserve that priority — an exact-case package still resolves
    // path-first.
    if !contests.iter().any(|(c, _)| c.name == contest) {
        let key_matches: Vec<ProblemRef> = contests
            .iter()
            .flat_map(|(_, problems)| problems.iter().cloned())
            .filter(|p| p.key() == selector)
            .collect();
        if let [only] = key_matches.as_slice() {
            return Ok(vec![only.clone()]);
        }
    }
    match resolve_path_selector(contests, contest, label, selector) {
        Ok(problems) => Ok(problems),
        Err(path_err) => {
            let key_matches: Vec<ProblemRef> = contests
                .iter()
                .flat_map(|(_, problems)| problems.iter().cloned())
                .filter(|p| p.key() == selector)
                .collect();
            match key_matches.as_slice() {
                [] => Err(path_err),
                [only] => Ok(vec![only.clone()]),
                _ => Err(ambiguous(selector, &key_matches)),
            }
        }
    }
}

/// `contest/label` resolution: the contest part names a package
/// inside the scope's universe, matched case-insensitively like
/// the rest of the path. The label likewise folds case — and every
/// case-fold match is collected: `cases/A` and `cases/a` coexisting
/// in one package (possible on case-sensitive volumes) makes the
/// selector ambiguous, never a first-match guess.
fn resolve_path_selector(
    contests: &[(ContestProject, Vec<ProblemRef>)],
    contest: &str,
    label: &str,
    selector: &str,
) -> Result<Vec<ProblemRef>> {
    if contest.is_empty() || label.is_empty() || label.contains('/') {
        return Err(AppError::usage(format!(
            "malformed problem selector `{selector}`; use `<contest>/<label>` or a task id"
        )));
    }
    let packages: Vec<&Vec<ProblemRef>> = contests
        .iter()
        .filter(|(c, _)| c.name.eq_ignore_ascii_case(contest))
        .map(|(_, problems)| problems)
        .collect();
    let [problems] = packages.as_slice() else {
        return if packages.is_empty() {
            Err(AppError::usage(format!(
                "no contest package `{contest}` in this workspace"
            )))
        } else {
            let all: Vec<ProblemRef> = packages
                .iter()
                .flat_map(|problems| problems.iter().cloned())
                .collect();
            Err(ambiguous(selector, &all))
        };
    };
    let matches: Vec<ProblemRef> = problems
        .iter()
        .filter(|p| p.label.eq_ignore_ascii_case(label))
        .cloned()
        .collect();
    match matches.as_slice() {
        [] => Err(AppError::usage(format!(
            "no problem `{label}` in contest `{contest}`"
        ))),
        [only] => Ok(vec![only.clone()]),
        _ => Err(ambiguous(selector, &matches)),
    }
}

/// Ambiguity error listing the candidate `contest/label` forms.
fn ambiguous(selector: &str, candidates: &[ProblemRef]) -> AppError {
    let list = if candidates.is_empty() {
        String::new()
    } else {
        format!(
            ": {}",
            candidates
                .iter()
                .map(ProblemRef::display)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    AppError::usage(format!("ambiguous problem `{selector}`{list}"))
}

/// Joined problems as `contest/label` for error messages.
fn joined_list(contests: &[(ContestProject, Vec<ProblemRef>)]) -> String {
    let joined: Vec<String> = contests
        .iter()
        .flat_map(|(c, problems)| {
            problems
                .iter()
                .map(|p| format!("{}/{label}", c.name, label = p.label))
                .collect::<Vec<_>>()
        })
        .collect();
    if joined.is_empty() {
        "none".to_owned()
    } else {
        joined.join(", ")
    }
}
