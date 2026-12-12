//! Collected results and their printing.

use std::fmt::Write as _;

use ramage_core::validate::{Issue, IssueKind, Severity};

/// One line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// `fr/ui.ftl:12`, `ui/tags.jsonc`...
    pub location: String,
    /// The string key, tag or asset concerned.
    pub subject: String,
    /// `None` for a successful check.
    pub issue: Option<Issue>,
}

/// All the results of a run.
#[derive(Debug, Default)]
pub(crate) struct Report {
    entries: Vec<Entry>,
}

impl Report {
    /// Records a successful check.
    pub(crate) fn ok(&mut self, location: impl Into<String>, subject: impl Into<String>) {
        self.entries.push(Entry {
            location: location.into(),
            subject: subject.into(),
            issue: None,
        });
    }

    /// Records a problem.
    pub(crate) fn issue(
        &mut self,
        location: impl Into<String>,
        subject: impl Into<String>,
        issue: Issue,
    ) {
        self.entries.push(Entry {
            location: location.into(),
            subject: subject.into(),
            issue: Some(issue),
        });
    }

    /// Records an error.
    pub(crate) fn error(
        &mut self,
        kind: IssueKind,
        location: impl Into<String>,
        subject: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.issue(location, subject, Issue::error(kind, message));
    }

    /// Number of entries with this severity.
    pub(crate) fn count(&self, severity: Severity) -> usize {
        self.entries
            .iter()
            .filter(|e| e.issue.as_ref().is_some_and(|i| i.severity == severity))
            .count()
    }

    /// Renders the report: problems always, successful checks when `verbose`.
    pub(crate) fn render(&self, verbose: bool) -> String {
        let shown: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| verbose || e.issue.is_some())
            .collect();
        let location_width = shown.iter().map(|e| e.location.len()).max().unwrap_or(0);
        let subject_width = shown
            .iter()
            .map(|e| e.subject.chars().count())
            .max()
            .unwrap_or(0);
        let mut out = String::new();
        for entry in shown {
            let (label, message) = match &entry.issue {
                None => ("OK", String::new()),
                Some(issue) => {
                    let label = match issue.severity {
                        Severity::Error => "ERROR",
                        Severity::Warning => "WARN",
                    };
                    (label, format!("[{}] {}", issue.kind, issue.message))
                }
            };
            let line = format!(
                "{:location_width$}  {:subject_width$}  {label:5}  {message}",
                entry.location, entry.subject
            );
            let _ = writeln!(out, "{}", line.trim_end());
        }
        let _ = writeln!(
            out,
            "{} checked, {} error(s), {} warning(s)",
            self.entries.len(),
            self.count(Severity::Error),
            self.count(Severity::Warning)
        );
        out
    }
}
