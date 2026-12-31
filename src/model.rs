use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{BvrError, Result};

#[derive(Debug, Clone, Hash, Serialize, Deserialize, Default)]
pub struct Issue {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub design: String,
    #[serde(default)]
    pub acceptance_criteria: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub status: String,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default)]
    pub issue_type: String,
    #[serde(default)]
    pub assignee: String,
    #[serde(default)]
    pub estimated_minutes: Option<i32>,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    /// Due date. beads_rust (`br`) exports this as `due_at`; legacy `bd`
    /// exports used `due_date`. Both spellings load into this field.
    #[serde(default, alias = "due_at")]
    pub due_date: Option<DateTime<Utc>>,
    /// Scheduler deferral (`br defer --until`): the issue is hidden from
    /// ready/actionable work until this instant passes, exactly as `br ready`
    /// withholds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defer_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub closed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub source_repo: String,
    /// Internal workspace prefix used to recover raw IDs from namespaced
    /// workspace issues. Computed during workspace loading and never emitted.
    #[serde(skip)]
    pub workspace_prefix: Option<String>,
    /// Internal repository root a workspace issue was loaded from. Tracker
    /// commands for workspace issues run there, against the local ID.
    #[serde(skip)]
    pub workspace_repo_path: Option<std::path::PathBuf>,
    /// Internal: the ID exactly as the issue's own tracker stored it, before
    /// workspace namespacing. Never emitted.
    #[serde(skip)]
    pub workspace_local_id: Option<String>,
    /// Internal content hash for dedup — computed, not serialized to JSON output.
    #[serde(default, skip_serializing)]
    pub content_hash: Option<String>,
    /// Optional link to external issue tracker (e.g., GitHub issue URL).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_ref: Option<String>,
}

#[derive(Debug, Clone, Hash, Serialize, Deserialize, Default)]
pub struct Dependency {
    #[serde(default)]
    pub issue_id: String,
    #[serde(default)]
    pub depends_on_id: String,
    #[serde(default, rename = "type")]
    pub dep_type: String,
    #[serde(default)]
    pub created_by: String,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Hash, Serialize, Deserialize, Default)]
pub struct Comment {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub issue_id: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
}

impl Dependency {
    #[must_use]
    pub fn is_blocking(&self) -> bool {
        // Mirrors beads_rust::model::DependencyType::is_blocking: the four
        // edge kinds that gate readiness. `parent-child` is listed on the
        // authoritative side for propagation-only purposes and is handled
        // separately in `actionable_ids`; it must NOT be treated as a direct
        // blocker here or blocker-graph edges would double up.
        let t = self.dep_type.trim().to_ascii_lowercase();
        matches!(
            t.as_str(),
            "" | "blocks" | "waits-for" | "conditional-blocks"
        )
    }

    #[must_use]
    pub fn is_parent_child(&self) -> bool {
        let t = self.dep_type.trim().to_ascii_lowercase();
        t == "parent-child"
    }
}

/// Parse an RFC 3339 timestamp string into `DateTime<Utc>`.
///
/// Accepts both `"2025-01-10T10:00:00Z"` and `"2025-01-10T10:00:00+00:00"`.
pub fn parse_timestamp(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

/// Shorthand to create `Some(DateTime<Utc>)` from an RFC 3339 string.
/// Panics if the string is invalid — intended for test fixtures.
pub fn ts(s: &str) -> Option<DateTime<Utc>> {
    Some(
        DateTime::parse_from_rfc3339(s)
            .unwrap_or_else(|e| panic!("invalid timestamp {s:?}: {e}"))
            .with_timezone(&Utc),
    )
}

/// Create a timestamp N days before now. Useful for test fixtures that need
/// staleness-relative dates instead of hard-coded absolute timestamps.
pub fn days_ago(n: i64) -> Option<DateTime<Utc>> {
    Some(Utc::now() - chrono::Duration::days(n))
}

impl Issue {
    #[must_use]
    pub fn normalized_status(&self) -> String {
        self.status.trim().to_ascii_lowercase()
    }

    /// Returns true for any terminal status (closed or tombstone).
    #[must_use]
    pub fn is_closed_like(&self) -> bool {
        matches!(self.normalized_status().as_str(), "closed" | "tombstone")
    }

    /// Returns true only for the "closed" status (not tombstone).
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.normalized_status() == "closed"
    }

    /// Returns true only for the "tombstone" status (permanently removed).
    #[must_use]
    pub fn is_tombstone(&self) -> bool {
        self.normalized_status() == "tombstone"
    }

    /// Returns true when the issue is already being worked on.
    #[must_use]
    pub fn is_in_progress(&self) -> bool {
        self.normalized_status() == "in_progress"
    }

    /// Returns true for any non-terminal status. This is a "not closed"
    /// predicate, NOT a readiness predicate: blocked/deferred/draft/pinned/
    /// hooked/review and custom statuses are open-like (they still block
    /// their dependents and count toward open totals) but are not actionable.
    /// Use [`Self::is_actionable_status`] for readiness.
    #[must_use]
    pub fn is_open_like(&self) -> bool {
        !self.is_closed_like()
    }

    /// Returns true when the status alone makes this issue ready work.
    ///
    /// This is the single status gate behind `actionable_ids()` and therefore
    /// behind every triage surface (`recommendations`, `quick_wins`,
    /// `top_picks`, `--robot-next`, `actionable_count`). It mirrors the
    /// status rule `br ready` applies: only `open` is ready work, and every
    /// parked status — `blocked`, `deferred`, `draft`, `pinned`, `hooked`,
    /// `review`, and any custom status — is excluded (issue #25).
    ///
    /// The one deliberate difference from `br ready` is `in_progress`:
    /// `br ready` hides it because it is already claimed, while bvr keeps it
    /// actionable because it is live work (health counts and the "Continue
    /// work" recommendations rely on that). The claimable pick surfaces
    /// (`top_picks` / `--robot-next` / `quick_wins`) additionally require
    /// [`Self::is_claimable_status`].
    #[must_use]
    pub fn is_actionable_status(&self) -> bool {
        matches!(self.normalized_status().as_str(), "open" | "in_progress")
    }

    /// Returns true when the status alone allows an agent to claim this
    /// issue: exactly `open` (the `br ready` status rule). `in_progress` is
    /// actionable but already claimed, so it is not claimable.
    #[must_use]
    pub fn is_claimable_status(&self) -> bool {
        self.normalized_status() == "open"
    }

    /// Returns true while a scheduler deferral (`defer_until`) is still in
    /// the future at `now`. A deferred issue is withheld from ready work —
    /// and therefore from every triage pick — until the instant passes.
    #[must_use]
    pub fn is_deferred_at(&self, now: DateTime<Utc>) -> bool {
        self.defer_until.is_some_and(|until| until > now)
    }

    /// The ID the issue's own tracker knows it by: workspace loading prefixes
    /// IDs (`api-bd-12`), but `br` in that repository only knows `bd-12`.
    #[must_use]
    pub fn local_id(&self) -> &str {
        // A native ID that already carried the workspace prefix (`api-12` in
        // repo `api`) is kept as-is by namespacing; stripping the prefix
        // again would name an issue br does not know.
        if let Some(local) = self
            .workspace_local_id
            .as_deref()
            .filter(|id| !id.is_empty())
        {
            return local;
        }
        self.workspace_prefix
            .as_deref()
            .map(str::trim)
            .filter(|prefix| !prefix.is_empty())
            .and_then(|prefix| {
                let id = self.id.as_str();
                id.get(..prefix.len())
                    .filter(|head| head.eq_ignore_ascii_case(prefix))
                    .map(|_| &id[prefix.len()..])
            })
            .filter(|local| !local.is_empty())
            .unwrap_or(&self.id)
    }

    /// A runnable `br` command line for this issue. `args` uses `{id}` as
    /// the placeholder for the (shell-quoted) local ID; `env` is an optional
    /// environment prefix such as `CI=1`. Workspace issues `cd` into their
    /// repository first so `br` resolves the right tracker.
    #[must_use]
    pub fn tracker_command(&self, env: &str, args: &str) -> String {
        let command = args.replace("{id}", &shell_quote(self.local_id()));
        let command = if env.trim().is_empty() {
            format!("br {command}")
        } else {
            format!("{} br {command}", env.trim())
        };
        match &self.workspace_repo_path {
            Some(repo) => format!("cd {} && {command}", shell_quote(&repo.to_string_lossy())),
            None => command,
        }
    }

    /// `br update <id> --claim`, workspace-aware. `--claim` sets the assignee as
    /// well as the status, so br refuses a second agent's claim of the same issue.
    #[must_use]
    pub fn claim_command(&self) -> String {
        self.tracker_command("", "update {id} --claim")
    }

    /// `br show <id>`, workspace-aware.
    #[must_use]
    pub fn show_command(&self) -> String {
        self.tracker_command("", "show {id}")
    }

    /// Returns true when the issue carries any of `labels`, compared
    /// case-insensitively after trimming. An empty `labels` set never matches.
    #[must_use]
    pub fn has_any_label(&self, labels: &[String]) -> bool {
        if labels.is_empty() {
            return false;
        }
        self.labels.iter().any(|have| {
            let have = have.trim();
            labels
                .iter()
                .any(|want| have.eq_ignore_ascii_case(want.trim()))
        })
    }

    #[must_use]
    pub fn priority_normalized(&self) -> f64 {
        let p = self.priority.clamp(0, 4);
        // Priority 0 => 1.0, Priority 4 => 0.2
        (5_i32.saturating_sub(p)) as f64 / 5.0
    }

    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(BvrError::InvalidIssue(
                "issue id cannot be empty".to_string(),
            ));
        }
        if self.title.trim().is_empty() {
            return Err(BvrError::InvalidIssue(format!(
                "issue {} title cannot be empty",
                self.id
            )));
        }
        if self.issue_type.trim().is_empty() {
            return Err(BvrError::InvalidIssue(format!(
                "issue {} issue_type cannot be empty",
                self.id
            )));
        }

        // Trackers can define custom statuses. Keep them in loaded snapshots;
        // is_actionable_status/is_claimable_status decide readiness separately.
        if self.status.trim().is_empty() {
            return Err(BvrError::InvalidIssue(format!(
                "issue {} status cannot be empty",
                self.id
            )));
        }

        if let (Some(created_at), Some(updated_at)) = (self.created_at, self.updated_at)
            && updated_at < created_at
        {
            return Err(BvrError::InvalidIssue(format!(
                "issue {} updated_at cannot be earlier than created_at",
                self.id
            )));
        }

        if let (Some(created_at), Some(closed_at)) = (self.created_at, self.closed_at)
            && closed_at < created_at
        {
            return Err(BvrError::InvalidIssue(format!(
                "issue {} closed_at cannot be earlier than created_at",
                self.id
            )));
        }

        Ok(())
    }

    /// Raise an `updated_at` that precedes `created_at` to `created_at`, the
    /// repair `br` applies to every row it imports (a writer with a skewed
    /// clock leaves such rows in exports). The JSONL loaders call this before
    /// [`Self::validate`], so the row loads as `br` sees it instead of being
    /// dropped, which would also drop the blocking edges to it (#42). Rows
    /// read from `br`'s SQLite database were repaired when `br` imported them
    /// and are validated as stored, as before.
    /// `closed_at` is left alone: `br` refuses a close before creation too.
    pub fn repair_timestamps(&mut self) {
        if let (Some(created_at), Some(updated_at)) = (self.created_at, self.updated_at)
            && updated_at < created_at
        {
            self.updated_at = Some(created_at);
        }
    }
}

/// Quote a value for POSIX shells only when it holds characters outside the
/// conservative safe set, so ordinary bead IDs stay unquoted and readable.
#[must_use]
pub fn shell_quote(value: &str) -> String {
    let safe = !value.is_empty()
        && value.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, '-' | '_' | '.' | '/' | ':' | '+' | '@' | '=')
        });
    if safe {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

/// Claim command for `id`, looked up in `issues` (workspace-aware); falls
/// back to the plain form when the ID is unknown.
#[must_use]
pub fn claim_command_for(issues: &[Issue], id: &str) -> String {
    issues.iter().find(|issue| issue.id == id).map_or_else(
        || format!("br update {} --claim", shell_quote(id)),
        Issue::claim_command,
    )
}

/// Show command for `id`, looked up in `issues` (workspace-aware).
#[must_use]
pub fn show_command_for(issues: &[Issue], id: &str) -> String {
    issues.iter().find(|issue| issue.id == id).map_or_else(
        || format!("br show {}", shell_quote(id)),
        Issue::show_command,
    )
}

const fn default_priority() -> i32 {
    3
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Sprint {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub start_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub end_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub bead_ids: Vec<String>,
}

impl Sprint {
    #[must_use]
    pub fn is_active_at(&self, now: DateTime<Utc>) -> bool {
        let Some(start_date) = self.start_date else {
            return false;
        };
        let Some(end_date) = self.end_date else {
            return false;
        };

        now >= start_date && now <= end_date
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurndownPoint {
    pub date: DateTime<Utc>,
    pub remaining: i32,
    pub completed: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- Dependency tests --

    #[test]
    fn dependency_is_blocking_for_empty_type() {
        let dep = Dependency {
            dep_type: String::new(),
            ..Default::default()
        };
        assert!(dep.is_blocking());
    }

    #[test]
    fn dependency_is_blocking_for_blocks_type() {
        let dep = Dependency {
            dep_type: "blocks".to_string(),
            ..Default::default()
        };
        assert!(dep.is_blocking());
        // case insensitive + trim
        let dep2 = Dependency {
            dep_type: "  Blocks  ".to_string(),
            ..Default::default()
        };
        assert!(dep2.is_blocking());
    }

    #[test]
    fn dependency_is_blocking_for_waits_for_and_conditional_blocks() {
        // Regression for bvr #14: waits-for and conditional-blocks were silently
        // ignored, letting dependent issues surface as actionable/top-picks while
        // `br ready` (the authoritative view) correctly excluded them.
        for t in ["waits-for", "conditional-blocks"] {
            let dep = Dependency {
                dep_type: t.to_string(),
                ..Default::default()
            };
            assert!(dep.is_blocking(), "{t} should be blocking");
        }
        // Case-insensitive + trim applies uniformly
        let dep = Dependency {
            dep_type: "  Waits-For  ".to_string(),
            ..Default::default()
        };
        assert!(dep.is_blocking());
        let dep = Dependency {
            dep_type: "Conditional-Blocks".to_string(),
            ..Default::default()
        };
        assert!(dep.is_blocking());
    }

    #[test]
    fn dependency_not_blocking_for_other_types() {
        // `parent-child` is excluded deliberately: it's a propagation edge in
        // beads_rust's blocked-cache rebuild (src/storage/sqlite.rs:3109-3115),
        // not a direct blocker. `actionable_ids` handles parent-child
        // transitively via epic-blocked propagation.
        for t in [
            "parent-child",
            "related",
            "mentions",
            "discovered-from",
            "unknown",
        ] {
            let dep = Dependency {
                dep_type: t.to_string(),
                ..Default::default()
            };
            assert!(!dep.is_blocking(), "{t} should not be blocking");
        }
    }

    #[test]
    fn dependency_is_parent_child() {
        let dep = Dependency {
            dep_type: "parent-child".to_string(),
            ..Default::default()
        };
        assert!(dep.is_parent_child());
        // case insensitive
        let dep2 = Dependency {
            dep_type: " Parent-Child ".to_string(),
            ..Default::default()
        };
        assert!(dep2.is_parent_child());
        // Not parent-child
        let dep3 = Dependency {
            dep_type: "blocks".to_string(),
            ..Default::default()
        };
        assert!(!dep3.is_parent_child());
    }

    // -- Issue status tests --

    #[test]
    fn normalized_status_lowercases_and_trims() {
        let issue = Issue {
            status: "  OPEN  ".to_string(),
            ..Default::default()
        };
        assert_eq!(issue.normalized_status(), "open");
    }

    #[test]
    fn is_closed_like_detects_closed_and_tombstone() {
        for status in ["closed", "Closed", "CLOSED", "tombstone", "Tombstone"] {
            let issue = Issue {
                status: status.to_string(),
                ..Default::default()
            };
            assert!(issue.is_closed_like(), "{status} should be closed-like");
            assert!(!issue.is_open_like(), "{status} should not be open-like");
        }
    }

    #[test]
    fn is_closed_vs_tombstone_distinction() {
        let closed = Issue {
            status: "closed".to_string(),
            ..Default::default()
        };
        assert!(closed.is_closed());
        assert!(!closed.is_tombstone());
        assert!(closed.is_closed_like());

        let tombstone = Issue {
            status: "tombstone".to_string(),
            ..Default::default()
        };
        assert!(!tombstone.is_closed());
        assert!(tombstone.is_tombstone());
        assert!(tombstone.is_closed_like());

        let open = Issue {
            status: "open".to_string(),
            ..Default::default()
        };
        assert!(!open.is_closed());
        assert!(!open.is_tombstone());
        assert!(!open.is_closed_like());
    }

    #[test]
    fn actionable_and_claimable_status_mirror_br_ready() {
        // Issue #25: only open/in_progress are actionable; only open is claimable.
        for status in ["open", "OPEN", " open "] {
            let issue = Issue {
                status: status.to_string(),
                ..Default::default()
            };
            assert!(issue.is_actionable_status(), "{status:?} is actionable");
            assert!(issue.is_claimable_status(), "{status:?} is claimable");
        }
        let in_progress = Issue {
            status: "in_progress".to_string(),
            ..Default::default()
        };
        assert!(in_progress.is_actionable_status());
        assert!(!in_progress.is_claimable_status());

        for status in [
            "blocked",
            "deferred",
            "draft",
            "pinned",
            "hooked",
            "review",
            "custom-parked",
            "closed",
            "tombstone",
            "",
        ] {
            let issue = Issue {
                status: status.to_string(),
                ..Default::default()
            };
            assert!(!issue.is_actionable_status(), "{status:?} is parked");
            assert!(!issue.is_claimable_status(), "{status:?} is not claimable");
        }
    }

    #[test]
    fn is_open_like_for_all_open_statuses() {
        for status in [
            "open",
            "in_progress",
            "blocked",
            "deferred",
            "pinned",
            "hooked",
            "review",
        ] {
            let issue = Issue {
                status: status.to_string(),
                ..Default::default()
            };
            assert!(issue.is_open_like(), "{status} should be open-like");
            assert!(
                !issue.is_closed_like(),
                "{status} should not be closed-like"
            );
        }
    }

    #[test]
    fn tracker_commands_use_local_id_and_repo_for_workspace_issues() {
        let plain = Issue {
            id: "bd-12".to_string(),
            ..Default::default()
        };
        assert_eq!(plain.local_id(), "bd-12");
        assert_eq!(plain.claim_command(), "br update bd-12 --claim");
        assert_eq!(plain.show_command(), "br show bd-12");

        let workspace = Issue {
            id: "api-bd-12".to_string(),
            workspace_prefix: Some("api-".to_string()),
            workspace_repo_path: Some(std::path::PathBuf::from("/work/my api")),
            ..Default::default()
        };
        assert_eq!(workspace.local_id(), "bd-12");
        assert_eq!(
            workspace.claim_command(),
            "cd '/work/my api' && br update bd-12 --claim"
        );
        assert_eq!(
            workspace.tracker_command("CI=1", "show {id} --json"),
            "cd '/work/my api' && CI=1 br show bd-12 --json"
        );

        // A prefix that does not match leaves the ID intact.
        let mismatched = Issue {
            id: "bd-3".to_string(),
            workspace_prefix: Some("web-".to_string()),
            ..Default::default()
        };
        assert_eq!(mismatched.local_id(), "bd-3");
    }

    #[test]
    fn shell_quote_only_quotes_unsafe_values() {
        assert_eq!(shell_quote("bd-1.2"), "bd-1.2");
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(shell_quote("x;rm -rf /"), "'x;rm -rf /'");
        assert_eq!(shell_quote(""), "''");
    }

    #[test]
    fn content_hash_and_external_ref_defaults() {
        let issue = Issue::default();
        assert!(issue.workspace_prefix.is_none());
        assert!(issue.content_hash.is_none());
        assert!(issue.external_ref.is_none());

        let issue_with_ref = Issue {
            external_ref: Some("https://github.com/org/repo/issues/42".to_string()),
            ..Default::default()
        };
        assert_eq!(
            issue_with_ref.external_ref.as_deref(),
            Some("https://github.com/org/repo/issues/42")
        );
    }

    #[test]
    fn workspace_prefix_is_never_serialized_or_deserialized() {
        let issue = Issue {
            id: "api-1".to_string(),
            workspace_prefix: Some("api-".to_string()),
            ..Default::default()
        };
        let json = serde_json::to_value(&issue).unwrap();
        assert!(
            json.get("workspace_prefix").is_none(),
            "internal workspace_prefix must not be serialized"
        );

        let parsed: Issue = serde_json::from_str(
            r#"{"id":"api-1","title":"T","status":"open","issue_type":"task","workspace_prefix":"evil-"}"#,
        )
        .unwrap();
        assert!(
            parsed.workspace_prefix.is_none(),
            "internal workspace_prefix must not be accepted from external JSON"
        );
    }

    // -- Priority normalization --

    #[test]
    fn priority_normalized_maps_p0_to_highest_and_p4_to_lowest() {
        let p0 = Issue {
            priority: 0,
            ..Default::default()
        };
        assert!((p0.priority_normalized() - 1.0).abs() < f64::EPSILON);

        let p4 = Issue {
            priority: 4,
            ..Default::default()
        };
        assert!((p4.priority_normalized() - 0.2).abs() < f64::EPSILON);
    }

    #[test]
    fn priority_normalized_distinguishes_p0_from_p1() {
        let p0 = Issue {
            priority: 0,
            ..Default::default()
        };
        let p1 = Issue {
            priority: 1,
            ..Default::default()
        };

        assert!(p0.priority_normalized() > p1.priority_normalized());
        assert!((p1.priority_normalized() - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn priority_normalized_clamps_out_of_range() {
        let too_low = Issue {
            priority: -10,
            ..Default::default()
        };
        // clamp(0, 4) => 0 => (5-0)/5 = 1.0
        assert!((too_low.priority_normalized() - 1.0).abs() < f64::EPSILON);

        let too_high = Issue {
            priority: 100,
            ..Default::default()
        };
        // clamp(0, 4) => 4 => (5-4)/5 = 0.2
        assert!((too_high.priority_normalized() - 0.2).abs() < f64::EPSILON);
    }

    #[test]
    fn priority_normalized_default_treats_zero_as_p0() {
        // Issue::default() has priority=0 (Rust default), which is also the valid P0 value.
        let issue = Issue::default();
        assert_eq!(issue.priority, 0);
        assert!((issue.priority_normalized() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn priority_normalized_serde_default_is_3() {
        let json = r#"{"id":"X","title":"T"}"#;
        let issue: Issue = serde_json::from_str(json).unwrap();
        assert_eq!(issue.priority, 3);
        // (5-3)/5 = 0.4
        assert!((issue.priority_normalized() - 0.4).abs() < f64::EPSILON);
    }

    // -- Validation --

    #[test]
    fn validate_rejects_empty_id() {
        let issue = Issue {
            id: "  ".to_string(),
            title: "T".to_string(),
            issue_type: "task".to_string(),
            status: "open".to_string(),
            ..Default::default()
        };
        let err = issue.validate().unwrap_err();
        assert!(err.to_string().contains("id cannot be empty"));
    }

    #[test]
    fn validate_rejects_empty_title() {
        let issue = Issue {
            id: "X-1".to_string(),
            title: String::new(),
            issue_type: "task".to_string(),
            status: "open".to_string(),
            ..Default::default()
        };
        let err = issue.validate().unwrap_err();
        assert!(err.to_string().contains("title cannot be empty"));
    }

    #[test]
    fn validate_rejects_empty_type() {
        let issue = Issue {
            id: "X-1".to_string(),
            title: "Test".to_string(),
            issue_type: String::new(),
            status: "open".to_string(),
            ..Default::default()
        };
        let err = issue.validate().unwrap_err();
        assert!(err.to_string().contains("issue_type cannot be empty"));
    }

    #[test]
    fn validate_rejects_empty_status() {
        for status in ["", " ", "\t\r\n", "\u{00a0}"] {
            let issue = Issue {
                id: "X-1".to_string(),
                title: "Test".to_string(),
                issue_type: "task".to_string(),
                status: status.to_string(),
                ..Default::default()
            };
            let err = issue.validate().unwrap_err();
            assert!(err.to_string().contains("status cannot be empty"));
        }
    }

    #[test]
    fn validate_accepts_custom_statuses_without_making_them_actionable() {
        for status in ["reference", "draft", "qa:ready", "  TEAM_REVIEW  "] {
            let issue = Issue {
                id: "X-1".to_string(),
                title: "Test".to_string(),
                issue_type: "vocabulary".to_string(),
                status: status.to_string(),
                ..Default::default()
            };
            assert!(
                issue.validate().is_ok(),
                "{status:?} is a valid custom status"
            );
            assert!(issue.is_open_like(), "{status:?} remains nonterminal");
            assert!(
                !issue.is_actionable_status(),
                "{status:?} is not ready work"
            );
            assert!(!issue.is_claimable_status(), "{status:?} cannot be claimed");
        }
    }

    #[test]
    fn validate_accepts_all_known_statuses() {
        for status in [
            "open",
            "in_progress",
            "blocked",
            "deferred",
            "pinned",
            "hooked",
            "review",
            "closed",
            "tombstone",
        ] {
            let issue = Issue {
                id: "X-1".to_string(),
                title: "Test".to_string(),
                issue_type: "task".to_string(),
                status: status.to_string(),
                ..Default::default()
            };
            assert!(issue.validate().is_ok(), "status {status} should be valid");
        }
    }

    #[test]
    fn validate_rejects_updated_at_before_created_at() {
        let issue = Issue {
            id: "X-1".to_string(),
            title: "Test".to_string(),
            issue_type: "task".to_string(),
            status: "open".to_string(),
            created_at: ts("2025-01-02T00:00:00Z"),
            updated_at: ts("2025-01-01T00:00:00Z"),
            ..Default::default()
        };

        let err = issue.validate().unwrap_err();
        assert!(
            err.to_string()
                .contains("updated_at cannot be earlier than created_at")
        );
    }

    #[test]
    fn validate_accepts_equal_created_and_updated_timestamps() {
        let issue = Issue {
            id: "X-1".to_string(),
            title: "Test".to_string(),
            issue_type: "task".to_string(),
            status: "open".to_string(),
            created_at: ts("2025-01-01T00:00:00Z"),
            updated_at: ts("2025-01-01T00:00:00Z"),
            ..Default::default()
        };

        assert!(issue.validate().is_ok());
    }

    #[test]
    fn validate_rejects_closed_at_before_created_at() {
        let issue = Issue {
            id: "X-1".to_string(),
            title: "Test".to_string(),
            issue_type: "task".to_string(),
            status: "closed".to_string(),
            created_at: ts("2025-01-02T00:00:00Z"),
            closed_at: ts("2025-01-01T00:00:00Z"),
            ..Default::default()
        };

        let err = issue.validate().unwrap_err();
        assert!(
            err.to_string()
                .contains("closed_at cannot be earlier than created_at")
        );
    }

    #[test]
    fn validate_accepts_equal_created_and_closed_timestamps() {
        let issue = Issue {
            id: "X-1".to_string(),
            title: "Test".to_string(),
            issue_type: "task".to_string(),
            status: "closed".to_string(),
            created_at: ts("2025-01-01T00:00:00Z"),
            closed_at: ts("2025-01-01T00:00:00Z"),
            ..Default::default()
        };

        assert!(issue.validate().is_ok());
    }

    #[test]
    fn repair_timestamps_raises_updated_at_to_created_at_like_br() {
        let issue = Issue {
            id: "B".to_string(),
            title: "Blocker".to_string(),
            issue_type: "task".to_string(),
            status: "open".to_string(),
            created_at: ts("2026-03-12T13:00:00Z"),
            updated_at: ts("2026-03-12T11:41:23Z"),
            ..Default::default()
        };

        let mut repaired = issue.clone();
        repaired.repair_timestamps();
        assert_eq!(repaired.updated_at, ts("2026-03-12T13:00:00Z"));
        assert!(repaired.validate().is_ok());

        // An updated_at at or after creation is kept as it is.
        for later in ["2026-03-12T13:00:00Z", "2026-03-12T14:00:00Z"] {
            let mut kept = Issue {
                updated_at: ts(later),
                ..issue.clone()
            };
            kept.repair_timestamps();
            assert_eq!(kept.updated_at, ts(later));
        }

        // A close before creation is not repaired: br refuses it as well.
        let mut closed_early = Issue {
            status: "closed".to_string(),
            updated_at: ts("2026-03-12T13:30:00Z"),
            closed_at: ts("2026-03-12T12:00:00Z"),
            ..issue
        };
        closed_early.repair_timestamps();
        assert_eq!(closed_early.closed_at, ts("2026-03-12T12:00:00Z"));
        assert!(closed_early.validate().is_err());
    }

    // -- Sprint tests --

    #[test]
    fn sprint_is_active_at_within_range() {
        let sprint = Sprint {
            id: "s1".to_string(),
            name: "Sprint 1".to_string(),
            start_date: Some("2026-01-01T00:00:00Z".parse().unwrap()),
            end_date: Some("2026-01-14T00:00:00Z".parse().unwrap()),
            bead_ids: Vec::new(),
        };
        let mid: DateTime<Utc> = "2026-01-07T12:00:00Z".parse().unwrap();
        assert!(sprint.is_active_at(mid));
    }

    #[test]
    fn sprint_not_active_outside_range() {
        let sprint = Sprint {
            id: "s1".to_string(),
            name: "Sprint 1".to_string(),
            start_date: Some("2026-01-01T00:00:00Z".parse().unwrap()),
            end_date: Some("2026-01-14T00:00:00Z".parse().unwrap()),
            bead_ids: Vec::new(),
        };
        let before: DateTime<Utc> = "2025-12-31T00:00:00Z".parse().unwrap();
        let after: DateTime<Utc> = "2026-01-15T00:00:00Z".parse().unwrap();
        assert!(!sprint.is_active_at(before));
        assert!(!sprint.is_active_at(after));
    }

    #[test]
    fn sprint_not_active_without_dates() {
        let sprint = Sprint {
            start_date: None,
            end_date: None,
            ..Default::default()
        };
        let now: DateTime<Utc> = "2026-01-07T00:00:00Z".parse().unwrap();
        assert!(!sprint.is_active_at(now));
    }

    #[test]
    fn sprint_active_at_boundary() {
        let sprint = Sprint {
            start_date: Some("2026-01-01T00:00:00Z".parse().unwrap()),
            end_date: Some("2026-01-14T00:00:00Z".parse().unwrap()),
            ..Default::default()
        };
        let at_start: DateTime<Utc> = "2026-01-01T00:00:00Z".parse().unwrap();
        let at_end: DateTime<Utc> = "2026-01-14T00:00:00Z".parse().unwrap();
        assert!(sprint.is_active_at(at_start), "active at start boundary");
        assert!(sprint.is_active_at(at_end), "active at end boundary");
    }

    // -- Serde round-trip --

    #[test]
    fn issue_deserializes_with_defaults() {
        let json = r#"{"id":"X-1","title":"Test"}"#;
        let issue: Issue = serde_json::from_str(json).unwrap();
        assert_eq!(issue.id, "X-1");
        assert_eq!(issue.priority, 3); // default
        assert_eq!(issue.status, "");
        assert!(issue.labels.is_empty());
        assert!(issue.dependencies.is_empty());
    }

    #[test]
    fn dependency_deserializes_type_field() {
        let json = r#"{"issue_id":"A","depends_on_id":"B","type":"blocks"}"#;
        let dep: Dependency = serde_json::from_str(json).unwrap();
        assert_eq!(dep.dep_type, "blocks");
        assert!(dep.is_blocking());
    }
}
