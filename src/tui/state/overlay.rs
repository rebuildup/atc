/// Active overlay/modal context.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    /// Normal dashboard.
    None,
    /// Command Palette (`Ctrl+P` / `:`).
    Palette {
        /// Fuzzy filter text.
        query: String,
        /// Selected item index.
        index: usize,
    },
    /// Variant picker for one problem (`v` / rail badge click,
    /// design doc §0.6): lists every runtime — existing variants
    /// plus not-yet-created languages marked `created: false` —
    /// with each variant's last test verdict; Enter persists an
    /// existing choice to `.atc/selections.json` or fetches a
    /// missing one through the join core.
    VariantPicker {
        /// `contest/task` key of the problem being picked for.
        problem: String,
        /// Highlighted row index into `rows`.
        index: usize,
        /// Available variants snapshot at open time.
        rows: Vec<VariantRow>,
        /// The variant resolved when the picker opened (`current`
        /// marker); `None` when ambiguous.
        current: Option<crate::workspace::runtime::Runtime>,
    },
    /// Settings overlay (`,`).
    Settings {
        /// Selected section index.
        section: usize,
        /// Selected item index within the section.
        item: usize,
    },
    /// Join contest/problem modal (`J`): free-text target plus an
    /// optional fetch language (`Tab` cycles default → rust →
    /// python → pypy). A single-problem join with an explicit
    /// language records the variant selection like CLI
    /// `join --language` (design doc §0.1/§0.6).
    Join {
        /// Contest/problem id or URL input buffer.
        input: String,
        /// Explicit fetch runtime; `None` = workspace default.
        language: Option<crate::workspace::runtime::Runtime>,
    },
    /// Waiting for official submit form details.
    SubmitPreparing {
        /// Correlates the result with its opening action.
        request: u64,
        /// Target displayed while verification runs.
        target: String,
    },
    /// Submit confirmation with a pinned problem, source and official language.
    SubmitConfirm(std::sync::Arc<crate::commands::submit::SubmitPlan>),
    /// Submission stopped or needs an official-page check.
    SubmitFeedback {
        /// Explanation and next step.
        message: String,
        /// Official page that the user may open.
        browser_url: Option<String>,
    },
    /// Doctor diagnostics modal (`d` / palette).
    Doctor,
    /// Preview and confirm changes to one contest's generated Rust files.
    RustUpdate {
        request: u64,
        contest: String,
        result: Option<Result<crate::rust_env::update::Report, String>>,
        scroll: u16,
    },
    /// Keybindings help overlay (`?`).
    Help,
    /// Contests overlay (`c` / header chip / palette): workspace
    /// switcher + active/upcoming list + direct join.
    Contests {
        /// Selected section (0 workspace, 1 remote, 2 join).
        section: usize,
        /// Selected row within the section.
        item: usize,
        /// Direct-join input buffer.
        input: String,
    },
    /// Profile overlay (`u` / account chip / palette): rating
    /// history, recent submissions, offline rate calculator.
    Profile {
        /// Active tab (0 overview, 1 submissions, 2 calculator).
        tab: usize,
        /// Selected row within the scrollable tabs.
        item: usize,
        /// Calculator performance input buffer (tab 2).
        input: String,
    },
}

/// One row of the variant picker: a runtime plus its last
/// local-test verdict label (`—` when never run). `created` is
/// `false` for a runtime whose source does not exist yet —
/// selecting it fetches the variant through the shared join core
/// instead of recording a selection directly (design doc §0.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantRow {
    /// The variant runtime (`rust` / `python` / `pypy`).
    pub runtime: crate::workspace::runtime::Runtime,
    /// Whether the variant's source already exists on disk.
    pub created: bool,
    /// Verdict badge text (`PASS`, `STALE`, …, `—`).
    pub badge: String,
}
