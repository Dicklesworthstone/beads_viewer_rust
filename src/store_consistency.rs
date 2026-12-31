use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Result;
use crate::loader::{
    BEADS_DB_ENV, DATA_SOURCE_ENV, IssueSource, beads_db_env_file, data_source_mode_label,
    find_jsonl_path, is_bd_workspace, is_sqlite_path, read_beads_metadata, resolve_beads_redirect,
    resolve_metadata_path, select_issue_source, sqlite_wal_path,
};
use crate::model::Issue;
use crate::robot::{compute_data_hash, hex_lower};

const DEFAULT_MAX_DURATION_MS: u64 = 2_000;
const DEFAULT_LOCK_WAIT_MS: u64 = 150;
const DEFAULT_MAX_ISSUES: usize = 50_000;
const DEFAULT_MAX_JSONL_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_MAX_DIAGNOSTICS: usize = 100;
const MAX_JSONL_LINE_BYTES: u64 = 10 * 1024 * 1024;
const PREFERRED_SQLITE_NAMES: &[&str] = &["beads.db", "beads.sqlite", "beads.sqlite3"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoreKind {
    Jsonl,
    Sqlite,
    Dolt,
    Workspace,
    GitHistory,
}

impl StoreKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Jsonl => "jsonl",
            Self::Sqlite => "sqlite",
            Self::Dolt => "dolt",
            Self::Workspace => "workspace",
            Self::GitHistory => "git_history",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionReason {
    JsonlPreferred,
    JsonlNewer,
    SqliteNewer,
    SqliteOnly,
    DoltLive,
    EnvJsonlOverride,
    EnvSqliteOverride,
    ExplicitPath,
    BeadsDbEnvFile,
    WorkspaceConfig,
    GitAsOf,
    SqliteFallbackToJsonl,
}

impl SelectionReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::JsonlPreferred => "jsonl_preferred",
            Self::JsonlNewer => "jsonl_newer",
            Self::SqliteNewer => "sqlite_newer",
            Self::SqliteOnly => "sqlite_only",
            Self::DoltLive => "dolt_live",
            Self::EnvJsonlOverride => "env_jsonl_override",
            Self::EnvSqliteOverride => "env_sqlite_override",
            Self::ExplicitPath => "explicit_path",
            Self::BeadsDbEnvFile => "beads_db_env_file",
            Self::WorkspaceConfig => "workspace_config",
            Self::GitAsOf => "git_as_of",
            Self::SqliteFallbackToJsonl => "sqlite_fallback_to_jsonl",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreSnapshotInfo {
    pub kind: StoreKind,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wal_present: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wal_size_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceProvenance {
    pub selected: StoreSnapshotInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer: Option<StoreSnapshotInfo>,
    pub selection_reason: SelectionReason,
    pub read_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beads_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source_mode: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsistencyStatus {
    VerifiedMatch,
    Divergent,
    JsonlOnly,
    SqliteOnly,
    NotApplicable,
    Unstable,
    Unavailable,
    Incomplete,
}

impl ConsistencyStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedMatch => "verified_match",
            Self::Divergent => "divergent",
            Self::JsonlOnly => "jsonl_only",
            Self::SqliteOnly => "sqlite_only",
            Self::NotApplicable => "not_applicable",
            Self::Unstable => "unstable",
            Self::Unavailable => "unavailable",
            Self::Incomplete => "incomplete",
        }
    }

    #[must_use]
    pub const fn is_healthy(self) -> bool {
        matches!(
            self,
            Self::VerifiedMatch | Self::JsonlOnly | Self::SqliteOnly | Self::NotApplicable
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsistencyCheckLimits {
    pub max_duration: Duration,
    pub lock_wait: Duration,
    pub max_issues: usize,
    pub max_jsonl_bytes: u64,
    pub max_diagnostics: usize,
}

impl Default for ConsistencyCheckLimits {
    fn default() -> Self {
        Self {
            max_duration: Duration::from_millis(DEFAULT_MAX_DURATION_MS),
            lock_wait: Duration::from_millis(DEFAULT_LOCK_WAIT_MS),
            max_issues: DEFAULT_MAX_ISSUES,
            max_jsonl_bytes: DEFAULT_MAX_JSONL_BYTES,
            max_diagnostics: DEFAULT_MAX_DIAGNOSTICS,
        }
    }
}

impl ConsistencyCheckLimits {
    #[must_use]
    pub fn with_overrides(timeout_ms: Option<u64>, max_issues: Option<usize>) -> Self {
        let mut limits = Self::default();
        if let Some(ms) = timeout_ms {
            let clamped = ms.max(1);
            limits.max_duration = Duration::from_millis(clamped);
            limits.lock_wait = Duration::from_millis(clamped.min(DEFAULT_LOCK_WAIT_MS));
        }
        if let Some(max) = max_issues {
            limits.max_issues = max.max(1);
        }
        limits
    }

    #[must_use]
    fn to_bounds(self, truncated: bool) -> ConsistencyBounds {
        ConsistencyBounds {
            max_duration_ms: u64::try_from(self.max_duration.as_millis()).unwrap_or(u64::MAX),
            max_issues: self.max_issues,
            max_jsonl_bytes: self.max_jsonl_bytes,
            max_diagnostics: self.max_diagnostics,
            truncated,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsistencyBounds {
    pub max_duration_ms: u64,
    pub max_issues: usize,
    pub max_jsonl_bytes: u64,
    pub max_diagnostics: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusConflict {
    pub id: String,
    pub jsonl_status: String,
    pub sqlite_status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyConflict {
    pub id: String,
    pub jsonl_dependencies: Vec<String>,
    pub sqlite_dependencies: Vec<String>,
    pub only_in_jsonl: Vec<String>,
    pub only_in_sqlite: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateConflict {
    pub id: String,
    pub field: String,
    pub jsonl_value: String,
    pub sqlite_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreConsistencyReport {
    pub status: ConsistencyStatus,
    pub check_complete: bool,
    pub divergent: bool,
    pub read_only: bool,
    pub provenance: SourceProvenance,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incomplete_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jsonl_issue_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sqlite_issue_count: Option<usize>,
    pub only_in_jsonl_count: usize,
    pub only_in_sqlite_count: usize,
    pub status_conflict_count: usize,
    pub dependency_conflict_count: usize,
    pub other_conflict_count: usize,
    pub only_in_jsonl: Vec<String>,
    pub only_in_sqlite: Vec<String>,
    pub status_conflicts: Vec<StatusConflict>,
    pub dependency_conflicts: Vec<DependencyConflict>,
    pub other_conflicts: Vec<StateConflict>,
    pub bounds: ConsistencyBounds,
    pub diagnostics: Vec<String>,
    pub remediation_hints: Vec<String>,
}

impl StoreConsistencyReport {
    #[must_use]
    pub const fn total_differences(&self) -> usize {
        self.only_in_jsonl_count
            + self.only_in_sqlite_count
            + self.status_conflict_count
            + self.dependency_conflict_count
            + self.other_conflict_count
    }

    #[must_use]
    pub const fn recommended_exit_code(&self) -> u8 {
        if self.status.is_healthy() { 0 } else { 2 }
    }
}

/// Resolved read-only source context carrying concrete filesystem paths for
/// provenance reporting and optional bounded JSONL-vs-SQLite consistency checks.
#[derive(Debug, Clone)]
pub struct ResolvedStoreContext {
    pub provenance: SourceProvenance,
    pub jsonl_path: Option<PathBuf>,
    pub sqlite_path: Option<PathBuf>,
}

impl ResolvedStoreContext {
    #[must_use]
    pub fn with_loaded_issues(mut self, issues: &[Issue]) -> Self {
        let count = issues.len();
        let hash = compute_data_hash(issues);
        self.provenance.selected.issue_count = Some(count);
        self.provenance.selected.data_hash = Some(hash);
        self
    }
}

fn display_path(path: &Path) -> String {
    let normalized = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    normalized.to_string_lossy().replace('\\', "/")
}

fn format_system_time(time: SystemTime) -> String {
    let dt: DateTime<Utc> = time.into();
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn snapshot_info_for_file(kind: StoreKind, path: &Path) -> StoreSnapshotInfo {
    let meta = fs::metadata(path).ok();
    let size_bytes = meta.as_ref().map(fs::Metadata::len);
    let modified_at = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .map(format_system_time);
    let (wal_present, wal_size_bytes) = if kind == StoreKind::Sqlite {
        let wal = sqlite_wal_path(path);
        match fs::metadata(&wal) {
            Ok(wal_meta) if wal_meta.is_file() => (Some(true), Some(wal_meta.len())),
            _ => (Some(false), None),
        }
    } else {
        (None, None)
    };

    StoreSnapshotInfo {
        kind,
        path: display_path(path),
        size_bytes,
        modified_at,
        wal_present,
        wal_size_bytes,
        issue_count: None,
        data_hash: None,
    }
}

fn sqlite_shm_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push("-shm");
    PathBuf::from(name)
}

fn sqlite_journal_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push("-journal");
    PathBuf::from(name)
}

fn is_beads_directory_name(path: &Path) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name == ".beads" || name == "_beads")
}

/// Discover a sibling SQLite database in `beads_dir` without modifying anything.
/// Checks `metadata.json` first, then standard `beads.db` / `beads.sqlite` / `beads.sqlite3`.
#[must_use]
pub fn discover_sibling_sqlite(beads_dir: &Path) -> Option<PathBuf> {
    if let Some(metadata) = read_beads_metadata(beads_dir)
        && let Some(declared) = resolve_metadata_path(beads_dir, &metadata.database)
        && is_sqlite_path(&declared)
    {
        return Some(declared);
    }

    for candidate in PREFERRED_SQLITE_NAMES {
        let path = beads_dir.join(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// Discover a sibling JSONL export in `beads_dir` without modifying anything.
#[must_use]
pub fn discover_sibling_jsonl(beads_dir: &Path) -> Option<PathBuf> {
    if let Some(metadata) = read_beads_metadata(beads_dir)
        && let Some(declared) = resolve_metadata_path(beads_dir, &metadata.jsonl_export)
    {
        return Some(declared);
    }
    find_jsonl_path(beads_dir).ok()
}

/// Resolve read-only provenance for a `.beads` directory.
pub fn resolve_store_context_for_beads_dir(beads_dir: &Path) -> Result<ResolvedStoreContext> {
    let resolved_dir = resolve_beads_redirect(beads_dir)?;
    let mode_label = data_source_mode_label()?;
    let source = select_issue_source(&resolved_dir)?;

    if is_bd_workspace(&resolved_dir) {
        let (selected, selection_reason, jsonl_path) = match &source {
            IssueSource::Dolt(path) => (
                snapshot_info_for_file(StoreKind::Dolt, path),
                SelectionReason::DoltLive,
                None,
            ),
            IssueSource::Jsonl(path) => (
                snapshot_info_for_file(StoreKind::Jsonl, path),
                SelectionReason::EnvJsonlOverride,
                Some(path.clone()),
            ),
            IssueSource::Sqlite(path) => (
                snapshot_info_for_file(StoreKind::Sqlite, path),
                SelectionReason::EnvSqliteOverride,
                None,
            ),
        };
        return Ok(ResolvedStoreContext {
            provenance: SourceProvenance {
                selected,
                peer: None,
                selection_reason,
                read_only: true,
                beads_dir: Some(display_path(&resolved_dir)),
                data_source_mode: Some(mode_label),
            },
            jsonl_path,
            sqlite_path: None,
        });
    }

    let metadata = read_beads_metadata(&resolved_dir).unwrap_or_default();
    let declared_db = resolve_metadata_path(&resolved_dir, &metadata.database);

    match source {
        IssueSource::Jsonl(jsonl_path) => {
            let sqlite_path = discover_sibling_sqlite(&resolved_dir);
            let selection_reason = if mode_label == "jsonl" {
                SelectionReason::EnvJsonlOverride
            } else if declared_db.is_some() {
                SelectionReason::JsonlNewer
            } else {
                SelectionReason::JsonlPreferred
            };
            let selected = snapshot_info_for_file(StoreKind::Jsonl, &jsonl_path);
            let peer = sqlite_path
                .as_deref()
                .map(|path| snapshot_info_for_file(StoreKind::Sqlite, path));
            Ok(ResolvedStoreContext {
                provenance: SourceProvenance {
                    selected,
                    peer,
                    selection_reason,
                    read_only: true,
                    beads_dir: Some(display_path(&resolved_dir)),
                    data_source_mode: Some(mode_label),
                },
                jsonl_path: Some(jsonl_path),
                sqlite_path,
            })
        }
        IssueSource::Sqlite(sqlite_path) => {
            let jsonl_path = discover_sibling_jsonl(&resolved_dir);
            let selection_reason = if mode_label == "sqlite" {
                SelectionReason::EnvSqliteOverride
            } else if jsonl_path.is_some() {
                SelectionReason::SqliteNewer
            } else {
                SelectionReason::SqliteOnly
            };
            let selected = snapshot_info_for_file(StoreKind::Sqlite, &sqlite_path);
            let peer = jsonl_path
                .as_deref()
                .map(|path| snapshot_info_for_file(StoreKind::Jsonl, path));
            Ok(ResolvedStoreContext {
                provenance: SourceProvenance {
                    selected,
                    peer,
                    selection_reason,
                    read_only: true,
                    beads_dir: Some(display_path(&resolved_dir)),
                    data_source_mode: Some(mode_label),
                },
                jsonl_path,
                sqlite_path: Some(sqlite_path),
            })
        }
        IssueSource::Dolt(path) => Ok(ResolvedStoreContext {
            provenance: SourceProvenance {
                selected: snapshot_info_for_file(StoreKind::Dolt, &path),
                peer: None,
                selection_reason: SelectionReason::DoltLive,
                read_only: true,
                beads_dir: Some(display_path(&resolved_dir)),
                data_source_mode: Some(mode_label),
            },
            jsonl_path: None,
            sqlite_path: None,
        }),
    }
}

/// Resolve read-only provenance for an explicit `--beads-file` / `--db` path
/// or `BEADS_DB` file override.
pub fn resolve_store_context_for_explicit_path(
    path: &Path,
    from_beads_db_env: bool,
) -> Result<ResolvedStoreContext> {
    if path.is_dir() {
        return resolve_store_context_for_beads_dir(path);
    }

    let selection_reason = if from_beads_db_env {
        SelectionReason::BeadsDbEnvFile
    } else {
        SelectionReason::ExplicitPath
    };
    let parent_beads_dir = path
        .parent()
        .filter(|parent| is_beads_directory_name(parent) || parent.join("metadata.json").is_file());
    let mode_label = data_source_mode_label().ok();

    if is_sqlite_path(path) {
        let jsonl_path = parent_beads_dir.and_then(discover_sibling_jsonl);
        let selected = snapshot_info_for_file(StoreKind::Sqlite, path);
        let peer = jsonl_path
            .as_deref()
            .map(|p| snapshot_info_for_file(StoreKind::Jsonl, p));
        Ok(ResolvedStoreContext {
            provenance: SourceProvenance {
                selected,
                peer,
                selection_reason,
                read_only: true,
                beads_dir: parent_beads_dir.map(display_path),
                data_source_mode: mode_label,
            },
            jsonl_path,
            sqlite_path: Some(path.to_path_buf()),
        })
    } else {
        let sqlite_path = parent_beads_dir.and_then(discover_sibling_sqlite);
        let selected = snapshot_info_for_file(StoreKind::Jsonl, path);
        let peer = sqlite_path
            .as_deref()
            .map(|p| snapshot_info_for_file(StoreKind::Sqlite, p));
        Ok(ResolvedStoreContext {
            provenance: SourceProvenance {
                selected,
                peer,
                selection_reason,
                read_only: true,
                beads_dir: parent_beads_dir.map(display_path),
                data_source_mode: mode_label,
            },
            jsonl_path: Some(path.to_path_buf()),
            sqlite_path,
        })
    }
}

/// Resolve read-only provenance for repository discovery (`load_issues(repo_path)`).
pub fn resolve_store_context_for_repo(repo_path: Option<&Path>) -> Result<ResolvedStoreContext> {
    if let Some(env_file) = beads_db_env_file() {
        return resolve_store_context_for_explicit_path(&env_file, true);
    }
    let beads_dir = crate::loader::get_beads_dir(repo_path)?;
    resolve_store_context_for_beads_dir(&beads_dir)
}

/// Provenance context for a workspace aggregation config (`.bv/workspace.yaml`).
#[must_use]
pub fn resolve_store_context_for_workspace(config_path: &Path) -> ResolvedStoreContext {
    ResolvedStoreContext {
        provenance: SourceProvenance {
            selected: snapshot_info_for_file(StoreKind::Workspace, config_path),
            peer: None,
            selection_reason: SelectionReason::WorkspaceConfig,
            read_only: true,
            beads_dir: None,
            data_source_mode: data_source_mode_label().ok(),
        },
        jsonl_path: None,
        sqlite_path: None,
    }
}

/// Provenance context for a historical `--as-of <rev>` snapshot.
#[must_use]
pub fn resolve_store_context_for_as_of(revision: &str, target_label: &str) -> ResolvedStoreContext {
    ResolvedStoreContext {
        provenance: SourceProvenance {
            selected: StoreSnapshotInfo {
                kind: StoreKind::GitHistory,
                path: format!("{target_label}@{revision}"),
                size_bytes: None,
                modified_at: None,
                wal_present: None,
                wal_size_bytes: None,
                issue_count: None,
                data_hash: None,
            },
            peer: None,
            selection_reason: SelectionReason::GitAsOf,
            read_only: true,
            beads_dir: None,
            data_source_mode: None,
        },
        jsonl_path: None,
        sqlite_path: None,
    }
}

// ---------------------------------------------------------------------------
// Bounded read-only snapshots & stability verification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified_nanos: Option<u128>,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    ctime_nanos: i128,
}

impl FileStamp {
    fn capture(path: &Path) -> std::io::Result<Option<Self>> {
        match fs::metadata(path) {
            Ok(meta) => Ok(Some(Self::from_metadata(&meta))),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    fn from_metadata(meta: &fs::Metadata) -> Self {
        let modified_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos());
        #[cfg(unix)]
        let (inode, ctime_nanos) = {
            use std::os::unix::fs::MetadataExt;
            let ctime_nanos =
                i128::from(meta.ctime()) * 1_000_000_000 + i128::from(meta.ctime_nsec());
            (meta.ino(), ctime_nanos)
        };
        Self {
            len: meta.len(),
            modified_nanos,
            #[cfg(unix)]
            inode,
            #[cfg(unix)]
            ctime_nanos,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SqliteSurfaceStamp {
    db: Option<FileStamp>,
    db_header: Option<[u8; 32]>,
    wal: Option<FileStamp>,
    wal_header: Option<[u8; 32]>,
    shm: Option<FileStamp>,
    journal: Option<FileStamp>,
}

impl SqliteSurfaceStamp {
    fn capture(db_path: &Path) -> std::io::Result<Self> {
        let db = FileStamp::capture(db_path)?;
        // First 32 bytes include WAL format markers (bytes 18..20) and the
        // SQLite File Change Counter (bytes 24..28), catching same-size,
        // same-tick commits in O(1) read-only I/O.
        let db_header = if db.as_ref().is_some_and(|s| s.len >= 32) {
            read_fixed_prefix::<32>(db_path).ok().flatten()
        } else {
            None
        };
        let wal_path = sqlite_wal_path(db_path);
        let wal = FileStamp::capture(&wal_path)?;
        let wal_header = if wal.as_ref().is_some_and(|s| s.len >= 32) {
            read_fixed_prefix::<32>(&wal_path).ok().flatten()
        } else {
            None
        };
        let shm = FileStamp::capture(&sqlite_shm_path(db_path))?;
        let journal = FileStamp::capture(&sqlite_journal_path(db_path))?;
        Ok(Self {
            db,
            db_header,
            wal,
            wal_header,
            shm,
            journal,
        })
    }

    fn has_hot_journal(&self) -> bool {
        self.journal.as_ref().is_some_and(|j| j.len > 0)
    }
}

fn read_fixed_prefix<const N: usize>(path: &Path) -> std::io::Result<Option<[u8; N]>> {
    let mut file = File::open(path)?;
    let mut buf = [0_u8; N];
    let mut total = 0usize;
    while total < N {
        let n = file.read(&mut buf[total..])?;
        if n == 0 {
            return Ok(None);
        }
        total += n;
    }
    Ok(Some(buf))
}

fn sqlite_header_indicates_wal(db_path: &Path) -> bool {
    read_fixed_prefix::<20>(db_path)
        .ok()
        .flatten()
        .is_some_and(|hdr| hdr[18] == 2 && hdr[19] == 2)
}

fn encode_sqlite_uri_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let normalized = raw.replace('\\', "/");
    let mut out = String::with_capacity(normalized.len() + 32);
    out.push_str("file:");
    for byte in normalized.as_bytes() {
        match *byte {
            b'%' => out.push_str("%25"),
            b'?' => out.push_str("%3F"),
            b'#' => out.push_str("%23"),
            b' ' => out.push_str("%20"),
            _ => out.push(char::from(*byte)),
        }
    }
    out.push_str("?mode=ro&immutable=1");
    out
}

/// Compact normalized per-issue representation used for bounded comparison.
/// Omits free-text descriptions/notes/comments to keep memory tightly bounded.
#[derive(Debug, Clone, PartialEq, Eq)]
struct IssueSummary {
    id: String,
    status: String,
    priority: i32,
    title: String,
    assignee: String,
    labels: Vec<String>,
    dependencies: Vec<String>,
    updated_at_rfc3339: String,
}

impl IssueSummary {
    fn from_issue(issue: &Issue) -> Self {
        let mut labels: Vec<String> = issue
            .labels
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        labels.sort();
        labels.dedup();

        let mut dependencies: Vec<String> = issue
            .dependencies
            .iter()
            .filter_map(|dep| normalize_dep_edge(&dep.dep_type, &dep.depends_on_id))
            .collect();
        dependencies.sort();
        dependencies.dedup();

        Self {
            id: issue.id.clone(),
            status: issue.normalized_status(),
            priority: issue.priority,
            title: issue.title.trim().to_string(),
            assignee: issue.assignee.trim().to_string(),
            labels,
            dependencies,
            updated_at_rfc3339: issue
                .updated_at
                .map(|dt| dt.to_rfc3339_opts(SecondsFormat::Secs, true))
                .unwrap_or_default(),
        }
    }
}

fn normalize_dep_edge(dep_type: &str, depends_on_id: &str) -> Option<String> {
    let target = depends_on_id.trim();
    if target.is_empty() {
        return None;
    }
    let kind = dep_type.trim().to_ascii_lowercase();
    let effective_kind = if kind.is_empty() { "blocks" } else { &kind };
    Some(format!("{effective_kind}:{target}"))
}

fn compute_summary_data_hash(summaries: &BTreeMap<String, IssueSummary>) -> String {
    let mut hasher = Sha256::new();
    for summary in summaries.values() {
        hasher.update(summary.id.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(summary.status.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(summary.priority.to_string().as_bytes());
        hasher.update(b"\x1f");
        hasher.update(summary.updated_at_rfc3339.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    hex_lower(&digest[..8])
}

#[derive(Debug)]
enum BoundedReadError {
    Incomplete {
        status: ConsistencyStatus,
        reason: &'static str,
        detail: String,
    },
}

struct JsonlBoundedSnapshot {
    summaries: BTreeMap<String, IssueSummary>,
    bytes_sha256: [u8; 32],
    stamp_before: FileStamp,
}

fn hash_file_bounded(
    path: &Path,
    started: Instant,
    limits: ConsistencyCheckLimits,
) -> std::result::Result<[u8; 32], BoundedReadError> {
    let file = File::open(path).map_err(|err| BoundedReadError::Incomplete {
        status: ConsistencyStatus::Unavailable,
        reason: "jsonl_unreadable",
        detail: format!("could not re-open {}: {err}", path.display()),
    })?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 16 * 1024];
    let mut total_bytes: u64 = 0;

    loop {
        if started.elapsed() >= limits.max_duration {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Incomplete,
                reason: "time_budget_exceeded",
                detail: format!(
                    "consistency check exceeded {}ms budget while verifying JSONL stability",
                    limits.max_duration.as_millis()
                ),
            });
        }
        let read = reader
            .read(&mut buf)
            .map_err(|err| BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unavailable,
                reason: "jsonl_unreadable",
                detail: format!("could not read {}: {err}", path.display()),
            })?;
        if read == 0 {
            break;
        }
        total_bytes = total_bytes.saturating_add(read as u64);
        if total_bytes > limits.max_jsonl_bytes {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Incomplete,
                reason: "jsonl_byte_limit_exceeded",
                detail: format!(
                    "JSONL file {} exceeded {} byte consistency-check limit",
                    path.display(),
                    limits.max_jsonl_bytes
                ),
            });
        }
        hasher.update(&buf[..read]);
    }
    Ok(hasher.finalize().into())
}

fn read_jsonl_summaries_bounded(
    path: &Path,
    started: Instant,
    limits: ConsistencyCheckLimits,
) -> std::result::Result<JsonlBoundedSnapshot, BoundedReadError> {
    let stamp_before = FileStamp::capture(path)
        .map_err(|err| BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: "jsonl_unreadable",
            detail: format!("could not stat {}: {err}", path.display()),
        })?
        .ok_or_else(|| BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: "jsonl_missing",
            detail: format!(
                "JSONL file disappeared before comparison: {}",
                path.display()
            ),
        })?;

    if stamp_before.len > limits.max_jsonl_bytes {
        return Err(BoundedReadError::Incomplete {
            status: ConsistencyStatus::Incomplete,
            reason: "jsonl_byte_limit_exceeded",
            detail: format!(
                "JSONL file {} ({} bytes) exceeds {} byte consistency-check limit",
                path.display(),
                stamp_before.len,
                limits.max_jsonl_bytes
            ),
        });
    }

    let file = File::open(path).map_err(|err| BoundedReadError::Incomplete {
        status: ConsistencyStatus::Unavailable,
        reason: "jsonl_unreadable",
        detail: format!("could not open {}: {err}", path.display()),
    })?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut summaries = BTreeMap::<String, IssueSummary>::new();
    let mut raw_line = Vec::<u8>::new();
    let mut line_no = 0usize;
    let mut total_bytes: u64 = 0;

    loop {
        if started.elapsed() >= limits.max_duration {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Incomplete,
                reason: "time_budget_exceeded",
                detail: format!(
                    "consistency check exceeded {}ms budget while reading JSONL",
                    limits.max_duration.as_millis()
                ),
            });
        }

        raw_line.clear();
        let read = (&mut reader)
            .take(MAX_JSONL_LINE_BYTES + 1)
            .read_until(b'\n', &mut raw_line)
            .map_err(|err| BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unavailable,
                reason: "jsonl_unreadable",
                detail: format!("could not read JSONL line {}: {err}", line_no + 1),
            })?;
        if read == 0 {
            break;
        }
        line_no += 1;
        total_bytes = total_bytes.saturating_add(read as u64);
        if total_bytes > limits.max_jsonl_bytes {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Incomplete,
                reason: "jsonl_byte_limit_exceeded",
                detail: format!(
                    "JSONL stream exceeded {} byte consistency-check limit",
                    limits.max_jsonl_bytes
                ),
            });
        }
        hasher.update(&raw_line);

        if read as u64 > MAX_JSONL_LINE_BYTES {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unstable,
                reason: "jsonl_line_limit_exceeded",
                detail: format!(
                    "JSONL line {line_no} exceeded {MAX_JSONL_LINE_BYTES} bytes during consistency check"
                ),
            });
        }

        let Ok(text) = std::str::from_utf8(&raw_line) else {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unstable,
                reason: "jsonl_parse_error",
                detail: format!("JSONL line {line_no} is not valid UTF-8 (possible partial write)"),
            });
        };
        let trimmed = if line_no == 1 {
            text.trim_start_matches('\u{feff}').trim()
        } else {
            text.trim()
        };
        if trimmed.is_empty() {
            continue;
        }

        let Ok(mut issue) = serde_json::from_str::<Issue>(trimmed) else {
            // A truncated trailing line is a classic symptom of reading during an in-flight write.
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unstable,
                reason: "jsonl_parse_error",
                detail: format!(
                    "JSONL line {line_no} could not be parsed as an issue (possible partial write or corruption)"
                ),
            });
        };
        issue.status = issue.normalized_status();
        issue.repair_timestamps();
        if issue.validate().is_err() {
            continue;
        }
        let summary = IssueSummary::from_issue(&issue);
        let is_new = !summaries.contains_key(&summary.id);
        if is_new && summaries.len() >= limits.max_issues {
            return Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Incomplete,
                reason: "issue_limit_exceeded",
                detail: format!(
                    "JSONL issue count exceeded bounded limit of {} issues",
                    limits.max_issues
                ),
            });
        }
        summaries.insert(summary.id.clone(), summary);
    }

    Ok(JsonlBoundedSnapshot {
        summaries,
        bytes_sha256: hasher.finalize().into(),
        stamp_before,
    })
}

fn is_sqlite_busy_or_locked(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
    )
}

fn sqlite_columns(conn: &rusqlite::Connection, table: &str) -> rusqlite::Result<HashSet<String>> {
    let mut stmt = conn.prepare_with_flags(
        &format!("PRAGMA main.table_info({table})"),
        rusqlite::PrepFlags::SQLITE_PREPARE_NO_VTAB,
    )?;
    stmt.query_map([], |row| {
        row.get::<_, String>(1)
            .map(|name| name.to_ascii_lowercase())
    })?
    .collect()
}

fn parse_sqlite_timestamp(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(parsed) = DateTime::parse_from_rfc3339(trimmed) {
        return parsed
            .with_timezone(&Utc)
            .to_rfc3339_opts(SecondsFormat::Secs, true);
    }
    for fmt in ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f"] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(trimmed, fmt) {
            return naive.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true);
        }
    }
    if let Ok(parsed) = DateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S%.f%:z") {
        return parsed
            .with_timezone(&Utc)
            .to_rfc3339_opts(SecondsFormat::Secs, true);
    }
    String::new()
}

fn open_sqlite_strictly_readonly(
    db_path: &Path,
    stamp_before: &SqliteSurfaceStamp,
) -> std::result::Result<rusqlite::Connection, BoundedReadError> {
    use rusqlite::{Connection, OpenFlags};

    let wal_header_mode = sqlite_header_indicates_wal(db_path);
    let has_wal_or_shm = stamp_before.wal.is_some() || stamp_before.shm.is_some();

    // If the database header marks WAL mode but neither `-wal` nor `-shm` exists
    // (for example, a cleanly checkpointed copy or a chmod 0555 directory),
    // opening with `?mode=ro&immutable=1` guarantees SQLite will not create a
    // `-shm` sidecar file. If a writer starts concurrently, `-wal`/`-shm` will
    // appear and the post-read stability check will classify the run as unstable.
    if wal_header_mode && !has_wal_or_shm {
        let uri = encode_sqlite_uri_path(db_path);
        return Connection::open_with_flags(
            uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|err| BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: if is_sqlite_busy_or_locked(&err) {
                "sqlite_locked_or_busy"
            } else {
                "sqlite_open_failed"
            },
            detail: format!("could not open {} read-only: {err}", db_path.display()),
        });
    }

    match Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) {
        Ok(conn) => Ok(conn),
        Err(err) => {
            if is_sqlite_busy_or_locked(&err) {
                return Err(BoundedReadError::Incomplete {
                    status: ConsistencyStatus::Unavailable,
                    reason: "sqlite_locked_or_busy",
                    detail: format!(
                        "SQLite store {} is locked or busy by another writer: {err}",
                        db_path.display()
                    ),
                });
            }
            if stamp_before.wal.as_ref().is_some_and(|w| w.len > 0) {
                return Err(BoundedReadError::Incomplete {
                    status: ConsistencyStatus::Unavailable,
                    reason: "sqlite_unreadable_wal_in_readonly_dir",
                    detail: format!(
                        "SQLite store {} has uncheckpointed WAL frames and cannot be opened read-only without creating -shm: {err}",
                        db_path.display()
                    ),
                });
            }
            Err(BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unavailable,
                reason: "sqlite_open_failed",
                detail: format!("could not open {} read-only: {err}", db_path.display()),
            })
        }
    }
}

fn read_sqlite_summaries_bounded(
    db_path: &Path,
    started: Instant,
    limits: ConsistencyCheckLimits,
) -> std::result::Result<(BTreeMap<String, IssueSummary>, SqliteSurfaceStamp), BoundedReadError> {
    use rusqlite::{OptionalExtension, PrepFlags, config::DbConfig};

    let stamp_before =
        SqliteSurfaceStamp::capture(db_path).map_err(|err| BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: "sqlite_stat_failed",
            detail: format!("could not stat {}: {err}", db_path.display()),
        })?;

    if stamp_before.db.is_none() {
        return Err(BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: "sqlite_missing",
            detail: format!(
                "SQLite store disappeared before comparison: {}",
                db_path.display()
            ),
        });
    }

    if stamp_before.has_hot_journal() {
        return Err(BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unstable,
            reason: "sqlite_hot_journal_present",
            detail: format!(
                "active rollback journal detected alongside {}; writer transaction may be in flight",
                db_path.display()
            ),
        });
    }

    let mut conn = open_sqlite_strictly_readonly(db_path, &stamp_before)?;
    let remaining = limits.max_duration.saturating_sub(started.elapsed());
    if remaining.is_zero() {
        return Err(BoundedReadError::Incomplete {
            status: ConsistencyStatus::Incomplete,
            reason: "time_budget_exceeded",
            detail: format!(
                "consistency check exceeded {}ms budget before reading SQLite",
                limits.max_duration.as_millis()
            ),
        });
    }

    let lock_wait = limits.lock_wait.min(remaining);
    let map_sql_err = |context: &str, err: rusqlite::Error| -> BoundedReadError {
        if is_sqlite_busy_or_locked(&err) {
            BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unavailable,
                reason: "sqlite_locked_or_busy",
                detail: format!(
                    "SQLite store {} is locked or busy ({context}): {err}",
                    db_path.display()
                ),
            }
        } else {
            BoundedReadError::Incomplete {
                status: ConsistencyStatus::Unavailable,
                reason: "sqlite_query_failed",
                detail: format!(
                    "SQLite read error on {} ({context}): {err}",
                    db_path.display()
                ),
            }
        }
    };

    conn.busy_timeout(lock_wait)
        .map_err(|e| map_sql_err("busy_timeout", e))?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)
        .map_err(|e| map_sql_err("trusted_schema", e))?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)
        .map_err(|e| map_sql_err("enable_view", e))?;
    conn.pragma_update(None, "query_only", "ON")
        .map_err(|e| map_sql_err("query_only", e))?;

    let tx = conn
        .transaction()
        .map_err(|e| map_sql_err("read transaction", e))?;

    let mut source_tables = HashSet::new();
    {
        let mut stmt = tx
            .prepare_with_flags(
                "SELECT type, rootpage FROM main.sqlite_schema \
                 WHERE name = ?1 COLLATE NOCASE AND type IN ('table', 'view')",
                PrepFlags::SQLITE_PREPARE_NO_VTAB,
            )
            .map_err(|e| map_sql_err("schema", e))?;
        for table in ["issues", "labels", "dependencies"] {
            let object = stmt
                .query_row([table], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .optional()
                .map_err(|e| map_sql_err(table, e))?;
            if let Some((kind, rootpage)) = object {
                if kind != "table" || rootpage <= 0 {
                    return Err(BoundedReadError::Incomplete {
                        status: ConsistencyStatus::Unavailable,
                        reason: "sqlite_invalid_schema",
                        detail: format!(
                            "SQLite table {table} in {} must be a stored table",
                            db_path.display()
                        ),
                    });
                }
                source_tables.insert(table);
            }
        }
    }

    if !source_tables.contains("issues") {
        return Err(BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: "sqlite_invalid_schema",
            detail: format!("SQLite store {} has no issues table", db_path.display()),
        });
    }

    let issue_cols = sqlite_columns(&tx, "issues").map_err(|e| map_sql_err("issues", e))?;
    if !issue_cols.contains("id") || !issue_cols.contains("title") {
        return Err(BoundedReadError::Incomplete {
            status: ConsistencyStatus::Unavailable,
            reason: "sqlite_invalid_schema",
            detail: format!(
                "SQLite issues table in {} is missing required id/title columns",
                db_path.display()
            ),
        });
    }

    let col = |name: &str, fallback: &str| -> String {
        if issue_cols.contains(name) {
            format!("i.{name}")
        } else {
            fallback.to_string()
        }
    };
    let where_clause = if issue_cols.contains("ephemeral") {
        "WHERE COALESCE(i.ephemeral, 0) = 0"
    } else {
        ""
    };
    let query = format!(
        "SELECT i.id, i.title, {status}, {priority}, {assignee}, {updated}, {deleted} \
         FROM main.issues i {where_clause} ORDER BY i.id",
        status = col("status", "'open'"),
        priority = col("priority", "2"),
        assignee = col("assignee", "NULL"),
        updated = col("updated_at", "NULL"),
        deleted = col("deleted_at", "NULL"),
    );

    let mut summaries = BTreeMap::<String, IssueSummary>::new();
    {
        let mut stmt = tx
            .prepare_with_flags(&query, PrepFlags::SQLITE_PREPARE_NO_VTAB)
            .map_err(|e| map_sql_err("issues query", e))?;
        let rows = stmt
            .query_map([], |row| {
                let id = row.get::<_, Option<String>>(0)?.unwrap_or_default();
                let title = row.get::<_, Option<String>>(1)?.unwrap_or_default();
                let status = row.get::<_, Option<String>>(2)?.unwrap_or_default();
                let priority = row.get::<_, Option<i32>>(3)?.unwrap_or(2);
                let assignee = row.get::<_, Option<String>>(4)?.unwrap_or_default();
                let updated_raw = row.get::<_, Option<String>>(5)?.unwrap_or_default();
                let deleted_raw = row.get::<_, Option<String>>(6)?.unwrap_or_default();
                Ok((
                    id,
                    title,
                    status,
                    priority,
                    assignee,
                    updated_raw,
                    deleted_raw,
                ))
            })
            .map_err(|e| map_sql_err("issues scan", e))?;

        for row in rows {
            if started.elapsed() >= limits.max_duration {
                return Err(BoundedReadError::Incomplete {
                    status: ConsistencyStatus::Incomplete,
                    reason: "time_budget_exceeded",
                    detail: format!(
                        "consistency check exceeded {}ms budget while scanning SQLite issues",
                        limits.max_duration.as_millis()
                    ),
                });
            }
            let (id, title, mut status, priority, assignee, updated_raw, deleted_raw) =
                row.map_err(|e| map_sql_err("issues row", e))?;
            if !deleted_raw.trim().is_empty() && !status.eq_ignore_ascii_case("tombstone") {
                status = "tombstone".to_string();
            }
            let normalized_status = Issue {
                status,
                ..Issue::default()
            }
            .normalized_status();
            if id.trim().is_empty() {
                continue;
            }
            if summaries.len() >= limits.max_issues {
                return Err(BoundedReadError::Incomplete {
                    status: ConsistencyStatus::Incomplete,
                    reason: "issue_limit_exceeded",
                    detail: format!(
                        "SQLite issue count exceeded bounded limit of {} issues",
                        limits.max_issues
                    ),
                });
            }
            summaries.insert(
                id.clone(),
                IssueSummary {
                    id,
                    status: normalized_status,
                    priority,
                    title: title.trim().to_string(),
                    assignee: assignee.trim().to_string(),
                    labels: Vec::new(),
                    dependencies: Vec::new(),
                    updated_at_rfc3339: parse_sqlite_timestamp(&updated_raw),
                },
            );
        }
    }

    if source_tables.contains("labels") {
        let label_cols = sqlite_columns(&tx, "labels").map_err(|e| map_sql_err("labels", e))?;
        if label_cols.contains("issue_id") && label_cols.contains("label") {
            let mut stmt = tx
                .prepare_with_flags(
                    "SELECT issue_id, label FROM main.labels ORDER BY issue_id, label",
                    PrepFlags::SQLITE_PREPARE_NO_VTAB,
                )
                .map_err(|e| map_sql_err("labels query", e))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| map_sql_err("labels scan", e))?;
            for row in rows {
                if started.elapsed() >= limits.max_duration {
                    return Err(BoundedReadError::Incomplete {
                        status: ConsistencyStatus::Incomplete,
                        reason: "time_budget_exceeded",
                        detail: format!(
                            "consistency check exceeded {}ms budget while scanning SQLite labels",
                            limits.max_duration.as_millis()
                        ),
                    });
                }
                let (issue_id, label) = row.map_err(|e| map_sql_err("labels row", e))?;
                let trimmed = label.trim();
                if !trimmed.is_empty()
                    && let Some(summary) = summaries.get_mut(&issue_id)
                {
                    summary.labels.push(trimmed.to_string());
                }
            }
            for summary in summaries.values_mut() {
                summary.labels.sort();
                summary.labels.dedup();
            }
        }
    }

    if source_tables.contains("dependencies") {
        let dep_cols =
            sqlite_columns(&tx, "dependencies").map_err(|e| map_sql_err("dependencies", e))?;
        if dep_cols.contains("issue_id") && dep_cols.contains("depends_on_id") {
            let type_col = if dep_cols.contains("type") {
                "type"
            } else if dep_cols.contains("dependency_type") {
                "dependency_type"
            } else {
                "''"
            };
            let mut stmt = tx
                .prepare_with_flags(
                    &format!(
                        "SELECT issue_id, depends_on_id, {type_col} \
                         FROM main.dependencies ORDER BY issue_id, depends_on_id"
                    ),
                    PrepFlags::SQLITE_PREPARE_NO_VTAB,
                )
                .map_err(|e| map_sql_err("dependencies query", e))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    ))
                })
                .map_err(|e| map_sql_err("dependencies scan", e))?;
            for row in rows {
                if started.elapsed() >= limits.max_duration {
                    return Err(BoundedReadError::Incomplete {
                        status: ConsistencyStatus::Incomplete,
                        reason: "time_budget_exceeded",
                        detail: format!(
                            "consistency check exceeded {}ms budget while scanning SQLite dependencies",
                            limits.max_duration.as_millis()
                        ),
                    });
                }
                let (issue_id, depends_on_id, dep_type) =
                    row.map_err(|e| map_sql_err("dependencies row", e))?;
                if let Some(edge) = normalize_dep_edge(&dep_type, &depends_on_id)
                    && let Some(summary) = summaries.get_mut(&issue_id)
                {
                    summary.dependencies.push(edge);
                }
            }
            for summary in summaries.values_mut() {
                summary.dependencies.sort();
                summary.dependencies.dedup();
            }
        }
    }

    drop(tx);
    drop(conn);

    Ok((summaries, stamp_before))
}

/// Run a bounded, strictly read-only JSONL-vs-SQLite consistency check on `context`.
#[must_use]
pub fn check_store_consistency(
    context: &ResolvedStoreContext,
    limits: ConsistencyCheckLimits,
) -> StoreConsistencyReport {
    check_store_consistency_with_hook(context, limits, || {})
}

/// Run a bounded, strictly read-only consistency check with a test hook.
///
/// The hook is invoked right before post-read stability re-verification so
/// tests can deterministically exercise concurrent JSONL/SQLite mutations.
#[must_use]
pub fn check_store_consistency_with_hook<F>(
    context: &ResolvedStoreContext,
    limits: ConsistencyCheckLimits,
    mut before_stability_recheck: F,
) -> StoreConsistencyReport
where
    F: FnMut(),
{
    let started = Instant::now();
    let provenance = context.provenance.clone();

    match (context.jsonl_path.as_deref(), context.sqlite_path.as_deref()) {
        (None, None) => StoreConsistencyReport {
            status: ConsistencyStatus::NotApplicable,
            check_complete: true,
            divergent: false,
            read_only: true,
            provenance,
            incomplete_reason: None,
            jsonl_issue_count: None,
            sqlite_issue_count: None,
            only_in_jsonl_count: 0,
            only_in_sqlite_count: 0,
            status_conflict_count: 0,
            dependency_conflict_count: 0,
            other_conflict_count: 0,
            only_in_jsonl: Vec::new(),
            only_in_sqlite: Vec::new(),
            status_conflicts: Vec::new(),
            dependency_conflicts: Vec::new(),
            other_conflicts: Vec::new(),
            bounds: limits.to_bounds(false),
            diagnostics: vec![format!(
                "JSONL-vs-SQLite comparison is not applicable for {} snapshot ({}).",
                context.provenance.selected.kind.as_str(),
                context.provenance.selection_reason.as_str()
            )],
            remediation_hints: Vec::new(),
        },
        (Some(_), None) => StoreConsistencyReport {
            status: ConsistencyStatus::JsonlOnly,
            check_complete: true,
            divergent: false,
            read_only: true,
            jsonl_issue_count: provenance.selected.issue_count,
            sqlite_issue_count: None,
            provenance,
            incomplete_reason: None,
            only_in_jsonl_count: 0,
            only_in_sqlite_count: 0,
            status_conflict_count: 0,
            dependency_conflict_count: 0,
            other_conflict_count: 0,
            only_in_jsonl: Vec::new(),
            only_in_sqlite: Vec::new(),
            status_conflicts: Vec::new(),
            dependency_conflicts: Vec::new(),
            other_conflicts: Vec::new(),
            bounds: limits.to_bounds(false),
            diagnostics: vec![
                "Workspace has a JSONL issue store with no sibling SQLite database; no cross-store drift to report."
                    .to_string(),
            ],
            remediation_hints: Vec::new(),
        },
        (None, Some(_)) => StoreConsistencyReport {
            status: ConsistencyStatus::SqliteOnly,
            check_complete: true,
            divergent: false,
            read_only: true,
            jsonl_issue_count: None,
            sqlite_issue_count: provenance.selected.issue_count,
            provenance,
            incomplete_reason: None,
            only_in_jsonl_count: 0,
            only_in_sqlite_count: 0,
            status_conflict_count: 0,
            dependency_conflict_count: 0,
            other_conflict_count: 0,
            only_in_jsonl: Vec::new(),
            only_in_sqlite: Vec::new(),
            status_conflicts: Vec::new(),
            dependency_conflicts: Vec::new(),
            other_conflicts: Vec::new(),
            bounds: limits.to_bounds(false),
            diagnostics: vec![
                "Workspace has a SQLite issue store with no sibling JSONL export; run `br sync --flush-only` if you need a JSONL snapshot."
                    .to_string(),
            ],
            remediation_hints: vec![
                "Run `br sync --status` to inspect export state; `bvr` stays read-only and never rewrites either store."
                    .to_string(),
            ],
        },
        (Some(jsonl_path), Some(sqlite_path)) => compare_jsonl_and_sqlite(
            provenance,
            jsonl_path,
            sqlite_path,
            started,
            limits,
            &mut before_stability_recheck,
        ),
    }
}

fn incomplete_report(
    provenance: SourceProvenance,
    status: ConsistencyStatus,
    reason: &str,
    detail: String,
    limits: ConsistencyCheckLimits,
    counts: (Option<usize>, Option<usize>),
    truncated: bool,
) -> StoreConsistencyReport {
    let (jsonl_issue_count, sqlite_issue_count) = counts;
    let mut hints = vec![
        "Check was incomplete and MUST NOT be treated as a verified match.".to_string(),
        "Wait for any active `br` write/sync transaction to settle and re-run `bvr --robot-consistency`, or inspect substrate health with `br sync --status` and `br doctor`."
            .to_string(),
    ];
    if reason == "issue_limit_exceeded" || reason == "time_budget_exceeded" {
        hints.push(
            "Increase limits with `--consistency-timeout-ms <ms>` or `--consistency-max-issues <n>` for larger stores."
                .to_string(),
        );
    }
    StoreConsistencyReport {
        status,
        check_complete: false,
        divergent: false,
        read_only: true,
        provenance,
        incomplete_reason: Some(reason.to_string()),
        jsonl_issue_count,
        sqlite_issue_count,
        only_in_jsonl_count: 0,
        only_in_sqlite_count: 0,
        status_conflict_count: 0,
        dependency_conflict_count: 0,
        other_conflict_count: 0,
        only_in_jsonl: Vec::new(),
        only_in_sqlite: Vec::new(),
        status_conflicts: Vec::new(),
        dependency_conflicts: Vec::new(),
        other_conflicts: Vec::new(),
        bounds: limits.to_bounds(truncated),
        diagnostics: vec![detail],
        remediation_hints: hints,
    }
}

fn compare_jsonl_and_sqlite<F>(
    mut provenance: SourceProvenance,
    jsonl_path: &Path,
    sqlite_path: &Path,
    started: Instant,
    limits: ConsistencyCheckLimits,
    before_stability_recheck: &mut F,
) -> StoreConsistencyReport
where
    F: FnMut(),
{
    let jsonl_snap = match read_jsonl_summaries_bounded(jsonl_path, started, limits) {
        Ok(snap) => snap,
        Err(BoundedReadError::Incomplete {
            status,
            reason,
            detail,
        }) => {
            let truncated = matches!(
                reason,
                "issue_limit_exceeded" | "jsonl_byte_limit_exceeded" | "time_budget_exceeded"
            );
            return incomplete_report(
                provenance,
                status,
                reason,
                detail,
                limits,
                (None, None),
                truncated,
            );
        }
    };

    let (sqlite_summaries, sqlite_stamp_before) =
        match read_sqlite_summaries_bounded(sqlite_path, started, limits) {
            Ok(res) => res,
            Err(BoundedReadError::Incomplete {
                status,
                reason,
                detail,
            }) => {
                let truncated = matches!(reason, "issue_limit_exceeded" | "time_budget_exceeded");
                return incomplete_report(
                    provenance,
                    status,
                    reason,
                    detail,
                    limits,
                    (Some(jsonl_snap.summaries.len()), None),
                    truncated,
                );
            }
        };

    // Test seam: allow deterministic mutation between store reads and post-read stability checks.
    before_stability_recheck();

    // Post-read O(1) stability verification for SQLite (db, 32-byte header/change-counter,
    // -wal, -shm, -journal) first so observed mutations are never masked by re-hash timeouts.
    let sqlite_stamp_after = match SqliteSurfaceStamp::capture(sqlite_path) {
        Ok(stamp) => stamp,
        Err(err) => {
            return incomplete_report(
                provenance,
                ConsistencyStatus::Unavailable,
                "sqlite_stat_failed",
                format!(
                    "could not re-stat {} after consistency check: {err}",
                    sqlite_path.display()
                ),
                limits,
                (
                    Some(jsonl_snap.summaries.len()),
                    Some(sqlite_summaries.len()),
                ),
                false,
            );
        }
    };

    if sqlite_stamp_after.has_hot_journal() {
        return incomplete_report(
            provenance,
            ConsistencyStatus::Unstable,
            "sqlite_hot_journal_present",
            format!(
                "rollback journal appeared alongside {} during consistency check",
                sqlite_path.display()
            ),
            limits,
            (
                Some(jsonl_snap.summaries.len()),
                Some(sqlite_summaries.len()),
            ),
            false,
        );
    }

    let sqlite_changed = sqlite_stamp_after.db != sqlite_stamp_before.db
        || sqlite_stamp_after.db_header != sqlite_stamp_before.db_header
        || sqlite_stamp_after.wal != sqlite_stamp_before.wal
        || sqlite_stamp_after.wal_header != sqlite_stamp_before.wal_header
        || sqlite_stamp_after.shm != sqlite_stamp_before.shm;

    if sqlite_changed {
        return incomplete_report(
            provenance,
            ConsistencyStatus::Unstable,
            "sqlite_changed_during_check",
            format!(
                "SQLite store {} (or its WAL/SHM state) changed while consistency check was running; snapshot pair is unstable",
                sqlite_path.display()
            ),
            limits,
            (
                Some(jsonl_snap.summaries.len()),
                Some(sqlite_summaries.len()),
            ),
            false,
        );
    }

    // Post-read stability verification for JSONL (catches even same-size, same-second rewrites).
    let jsonl_stamp_after = match FileStamp::capture(jsonl_path) {
        Ok(Some(stamp)) => stamp,
        Ok(None) => {
            return incomplete_report(
                provenance,
                ConsistencyStatus::Unstable,
                "jsonl_changed_during_check",
                format!(
                    "JSONL file {} disappeared during consistency check",
                    jsonl_path.display()
                ),
                limits,
                (
                    Some(jsonl_snap.summaries.len()),
                    Some(sqlite_summaries.len()),
                ),
                false,
            );
        }
        Err(err) => {
            return incomplete_report(
                provenance,
                ConsistencyStatus::Unavailable,
                "jsonl_unreadable",
                format!(
                    "could not re-stat {} after consistency check: {err}",
                    jsonl_path.display()
                ),
                limits,
                (
                    Some(jsonl_snap.summaries.len()),
                    Some(sqlite_summaries.len()),
                ),
                false,
            );
        }
    };

    if jsonl_stamp_after != jsonl_snap.stamp_before {
        return incomplete_report(
            provenance,
            ConsistencyStatus::Unstable,
            "jsonl_changed_during_check",
            format!(
                "JSONL store {} changed while consistency check was running; snapshot pair is unstable",
                jsonl_path.display()
            ),
            limits,
            (
                Some(jsonl_snap.summaries.len()),
                Some(sqlite_summaries.len()),
            ),
            false,
        );
    }

    let jsonl_hash_after = match hash_file_bounded(jsonl_path, started, limits) {
        Ok(hash) => hash,
        Err(BoundedReadError::Incomplete {
            status,
            reason,
            detail,
        }) => {
            let truncated = matches!(reason, "jsonl_byte_limit_exceeded" | "time_budget_exceeded");
            return incomplete_report(
                provenance,
                status,
                reason,
                detail,
                limits,
                (
                    Some(jsonl_snap.summaries.len()),
                    Some(sqlite_summaries.len()),
                ),
                truncated,
            );
        }
    };

    if jsonl_hash_after != jsonl_snap.bytes_sha256 {
        return incomplete_report(
            provenance,
            ConsistencyStatus::Unstable,
            "jsonl_changed_during_check",
            format!(
                "JSONL store {} changed while consistency check was running; snapshot pair is unstable",
                jsonl_path.display()
            ),
            limits,
            (
                Some(jsonl_snap.summaries.len()),
                Some(sqlite_summaries.len()),
            ),
            false,
        );
    }

    // Populate peer issue count & data hash deterministically on provenance.
    let jsonl_count = jsonl_snap.summaries.len();
    let sqlite_count = sqlite_summaries.len();
    let jsonl_hash = compute_summary_data_hash(&jsonl_snap.summaries);
    let sqlite_hash = compute_summary_data_hash(&sqlite_summaries);

    if provenance.selected.kind == StoreKind::Jsonl {
        provenance.selected.issue_count.get_or_insert(jsonl_count);
        provenance
            .selected
            .data_hash
            .get_or_insert_with(|| jsonl_hash.clone());
        if let Some(peer) = provenance.peer.as_mut() {
            peer.issue_count = Some(sqlite_count);
            peer.data_hash = Some(sqlite_hash);
        }
    } else if provenance.selected.kind == StoreKind::Sqlite {
        provenance.selected.issue_count.get_or_insert(sqlite_count);
        provenance
            .selected
            .data_hash
            .get_or_insert_with(|| sqlite_hash.clone());
        if let Some(peer) = provenance.peer.as_mut() {
            peer.issue_count = Some(jsonl_count);
            peer.data_hash = Some(jsonl_hash);
        }
    }

    let mut only_in_jsonl = Vec::new();
    let mut only_in_sqlite = Vec::new();
    let mut status_conflicts = Vec::new();
    let mut dependency_conflicts = Vec::new();
    let mut other_conflicts = Vec::new();

    let mut only_in_jsonl_count = 0usize;
    let mut only_in_sqlite_count = 0usize;
    let mut status_conflict_count = 0usize;
    let mut dependency_conflict_count = 0usize;
    let mut other_conflict_count = 0usize;
    let mut truncated = false;

    let all_ids: BTreeSet<&str> = jsonl_snap
        .summaries
        .keys()
        .chain(sqlite_summaries.keys())
        .map(String::as_str)
        .collect();

    for id in all_ids {
        match (jsonl_snap.summaries.get(id), sqlite_summaries.get(id)) {
            (Some(_), None) => {
                only_in_jsonl_count += 1;
                if only_in_jsonl.len() < limits.max_diagnostics {
                    only_in_jsonl.push(id.to_string());
                } else {
                    truncated = true;
                }
            }
            (None, Some(_)) => {
                only_in_sqlite_count += 1;
                if only_in_sqlite.len() < limits.max_diagnostics {
                    only_in_sqlite.push(id.to_string());
                } else {
                    truncated = true;
                }
            }
            (Some(j), Some(s)) => {
                if j.status != s.status {
                    status_conflict_count += 1;
                    if status_conflicts.len() < limits.max_diagnostics {
                        status_conflicts.push(StatusConflict {
                            id: id.to_string(),
                            jsonl_status: j.status.clone(),
                            sqlite_status: s.status.clone(),
                        });
                    } else {
                        truncated = true;
                    }
                }

                if j.dependencies != s.dependencies {
                    dependency_conflict_count += 1;
                    if dependency_conflicts.len() < limits.max_diagnostics {
                        let j_set: BTreeSet<&str> =
                            j.dependencies.iter().map(String::as_str).collect();
                        let s_set: BTreeSet<&str> =
                            s.dependencies.iter().map(String::as_str).collect();
                        dependency_conflicts.push(DependencyConflict {
                            id: id.to_string(),
                            jsonl_dependencies: j.dependencies.clone(),
                            sqlite_dependencies: s.dependencies.clone(),
                            only_in_jsonl: j_set
                                .difference(&s_set)
                                .map(|edge| (*edge).to_string())
                                .collect(),
                            only_in_sqlite: s_set
                                .difference(&j_set)
                                .map(|edge| (*edge).to_string())
                                .collect(),
                        });
                    } else {
                        truncated = true;
                    }
                }

                let mut push_other = |field: &str, jsonl_val: String, sqlite_val: String| {
                    other_conflict_count += 1;
                    if other_conflicts.len() < limits.max_diagnostics {
                        other_conflicts.push(StateConflict {
                            id: id.to_string(),
                            field: field.to_string(),
                            jsonl_value: jsonl_val,
                            sqlite_value: sqlite_val,
                        });
                    } else {
                        truncated = true;
                    }
                };

                if j.priority != s.priority {
                    push_other(
                        "priority",
                        format!("P{}", j.priority),
                        format!("P{}", s.priority),
                    );
                }
                if j.title != s.title {
                    push_other("title", j.title.clone(), s.title.clone());
                }
                if j.assignee != s.assignee {
                    push_other("assignee", j.assignee.clone(), s.assignee.clone());
                }
                if j.labels != s.labels {
                    push_other("labels", j.labels.join(","), s.labels.join(","));
                }
            }
            (None, None) => {}
        }
    }

    let divergent = only_in_jsonl_count > 0
        || only_in_sqlite_count > 0
        || status_conflict_count > 0
        || dependency_conflict_count > 0
        || other_conflict_count > 0;

    let status = if divergent {
        ConsistencyStatus::Divergent
    } else {
        ConsistencyStatus::VerifiedMatch
    };

    let mut diagnostics = Vec::new();
    let mut remediation_hints = Vec::new();

    if divergent {
        diagnostics.push(format!(
            "JSONL ({jsonl_count} issues) and SQLite ({sqlite_count} issues) disagree while reading chosen snapshot {} ({}).",
            provenance.selected.kind.as_str(),
            provenance.selection_reason.as_str()
        ));
        if only_in_jsonl_count > 0 {
            diagnostics.push(format!(
                "{only_in_jsonl_count} issue(s) present only in JSONL (e.g. {}).",
                only_in_jsonl
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if only_in_sqlite_count > 0 {
            diagnostics.push(format!(
                "{only_in_sqlite_count} issue(s) present only in SQLite (e.g. {}).",
                only_in_sqlite
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if status_conflict_count > 0 {
            let sample = status_conflicts
                .iter()
                .take(3)
                .map(|c| {
                    format!(
                        "{}: jsonl={} vs sqlite={}",
                        c.id, c.jsonl_status, c.sqlite_status
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            diagnostics.push(format!(
                "{status_conflict_count} status conflict(s) detected ({sample})."
            ));
        }
        if dependency_conflict_count > 0 {
            let sample = dependency_conflicts
                .iter()
                .take(3)
                .map(|c| c.id.clone())
                .collect::<Vec<_>>()
                .join(", ");
            diagnostics.push(format!(
                "{dependency_conflict_count} dependency conflict(s) detected ({sample})."
            ));
        }
        if other_conflict_count > 0 {
            diagnostics.push(format!(
                "{other_conflict_count} metadata conflict(s) (priority/title/assignee/labels) detected."
            ));
        }
        if truncated {
            diagnostics.push(format!(
                "Diagnostic lists were capped at {} entries per category.",
                limits.max_diagnostics
            ));
        }

        remediation_hints.push(
            "Inspect substrate sync status with `br sync --status` and `br doctor` before mutating either store."
                .to_string(),
        );
        remediation_hints.push(
            "Preview reconciliation safely with `br sync --reconcile --dry-run` (or `br sync --flush-only` / `br sync --import-only` once you verify which store is authoritative)."
                .to_string(),
        );
        remediation_hints.push(format!(
            "bvr is read-only and never rewrites either store; set `{DATA_SOURCE_ENV}=jsonl` or `{DATA_SOURCE_ENV}=sqlite` (or `{BEADS_DB_ENV}=<path>`) to pin a specific snapshot explicitly."
        ));
    } else {
        diagnostics.push(format!(
            "Verified read-only match between JSONL and SQLite ({jsonl_count} issues; chosen snapshot: {}).",
            provenance.selected.kind.as_str()
        ));
    }

    StoreConsistencyReport {
        status,
        check_complete: true,
        divergent,
        read_only: true,
        provenance,
        incomplete_reason: None,
        jsonl_issue_count: Some(jsonl_count),
        sqlite_issue_count: Some(sqlite_count),
        only_in_jsonl_count,
        only_in_sqlite_count,
        status_conflict_count,
        dependency_conflict_count,
        other_conflict_count,
        only_in_jsonl,
        only_in_sqlite,
        status_conflicts,
        dependency_conflicts,
        other_conflicts,
        bounds: limits.to_bounds(truncated),
        diagnostics,
        remediation_hints,
    }
}

// ---------------------------------------------------------------------------
// Surface formatters (Markdown export & TUI header/status summaries)
// ---------------------------------------------------------------------------

#[must_use]
pub fn format_provenance_markdown(
    provenance: &SourceProvenance,
    consistency: Option<&StoreConsistencyReport>,
) -> String {
    let mut out = String::new();
    out.push_str("## Source Provenance\n\n");
    let _ = writeln!(
        out,
        "- Selected Store: `{}` (`{}`)",
        provenance.selected.kind.as_str(),
        provenance.selected.path
    );
    let _ = writeln!(
        out,
        "- Selection Reason: `{}` (read-only: `{}`)",
        provenance.selection_reason.as_str(),
        provenance.read_only
    );
    if let Some(ref hash) = provenance.selected.data_hash {
        let _ = writeln!(out, "- Snapshot Data Hash: `{hash}`");
    }
    if let Some(ref peer) = provenance.peer {
        let _ = writeln!(
            out,
            "- Peer Store Detected: `{}` (`{}`)",
            peer.kind.as_str(),
            peer.path
        );
    }
    out.push('\n');

    if let Some(report) = consistency {
        out.push_str("### Store Consistency\n\n");
        let _ = writeln!(
            out,
            "- Status: `{}` (check complete: `{}`)",
            report.status.as_str(),
            report.check_complete
        );
        if let Some(ref reason) = report.incomplete_reason {
            let _ = writeln!(out, "- Incomplete Reason: `{reason}`");
        }
        if let (Some(j), Some(s)) = (report.jsonl_issue_count, report.sqlite_issue_count) {
            let _ = writeln!(out, "- Issue Counts: JSONL `{j}` vs SQLite `{s}`");
        }
        if report.divergent {
            let _ = writeln!(
                out,
                "- Unmatched IDs: only_in_jsonl=`{}`, only_in_sqlite=`{}`",
                report.only_in_jsonl_count, report.only_in_sqlite_count
            );
            let _ = writeln!(
                out,
                "- Conflicts: status=`{}`, dependencies=`{}`, other=`{}`",
                report.status_conflict_count,
                report.dependency_conflict_count,
                report.other_conflict_count
            );
            if !report.only_in_jsonl.is_empty() {
                let _ = writeln!(
                    out,
                    "- Only in JSONL: `{}`",
                    report.only_in_jsonl.join("`, `")
                );
            }
            if !report.only_in_sqlite.is_empty() {
                let _ = writeln!(
                    out,
                    "- Only in SQLite: `{}`",
                    report.only_in_sqlite.join("`, `")
                );
            }
            for conflict in &report.status_conflicts {
                let _ = writeln!(
                    out,
                    "- Status Conflict `{}`: JSONL `{}` vs SQLite `{}`",
                    conflict.id, conflict.jsonl_status, conflict.sqlite_status
                );
            }
            for conflict in &report.dependency_conflicts {
                let _ = writeln!(
                    out,
                    "- Dependency Conflict `{}`: JSONL `[{}]` vs SQLite `[{}]`",
                    conflict.id,
                    conflict.jsonl_dependencies.join(", "),
                    conflict.sqlite_dependencies.join(", ")
                );
            }
        }
        for diag in &report.diagnostics {
            let _ = writeln!(out, "- Note: {diag}");
        }
        for hint in &report.remediation_hints {
            let _ = writeln!(out, "- Remediation: {hint}");
        }
        out.push('\n');
    }

    out
}

#[must_use]
pub fn format_tui_source_label(provenance: &SourceProvenance) -> String {
    provenance.selected.kind.as_str().to_string()
}

#[must_use]
pub fn format_tui_consistency_badge(report: &StoreConsistencyReport) -> String {
    match report.status {
        ConsistencyStatus::VerifiedMatch => "ok".to_string(),
        ConsistencyStatus::Divergent => format!("DRIFT({})", report.total_differences()),
        ConsistencyStatus::JsonlOnly => "jsonl-only".to_string(),
        ConsistencyStatus::SqliteOnly => "sqlite-only".to_string(),
        ConsistencyStatus::NotApplicable => "n/a".to_string(),
        ConsistencyStatus::Unstable => "UNSTABLE".to_string(),
        ConsistencyStatus::Unavailable => "UNAVAILABLE".to_string(),
        ConsistencyStatus::Incomplete => "INCOMPLETE".to_string(),
    }
}

#[must_use]
pub fn format_tui_consistency_status(report: &StoreConsistencyReport) -> Option<String> {
    match report.status {
        ConsistencyStatus::Divergent => {
            let mut parts = Vec::new();
            if report.only_in_jsonl_count > 0 {
                parts.push(format!("{} only in JSONL", report.only_in_jsonl_count));
            }
            if report.only_in_sqlite_count > 0 {
                parts.push(format!("{} only in SQLite", report.only_in_sqlite_count));
            }
            if report.status_conflict_count > 0 {
                parts.push(format!(
                    "{} status conflict(s)",
                    report.status_conflict_count
                ));
            }
            if report.dependency_conflict_count > 0 {
                parts.push(format!(
                    "{} dep conflict(s)",
                    report.dependency_conflict_count
                ));
            }
            if report.other_conflict_count > 0 {
                parts.push(format!("{} field conflict(s)", report.other_conflict_count));
            }
            Some(format!(
                "Store drift ({}; check_complete=true) — run `br sync --status`",
                parts.join(", ")
            ))
        }
        ConsistencyStatus::Unstable
        | ConsistencyStatus::Unavailable
        | ConsistencyStatus::Incomplete => {
            let reason = report
                .incomplete_reason
                .as_deref()
                .unwrap_or(report.status.as_str());
            Some(format!(
                "Store consistency check {} ({reason}; check_complete=false) — not a verified match",
                report.status.as_str()
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_br_sqlite(
        path: &Path,
        issues: &[(&str, &str, &str, i32)],
        deps: &[(&str, &str, &str)],
    ) {
        let conn = rusqlite::Connection::open(path).expect("open sqlite");
        conn.pragma_update(None, "synchronous", "OFF")
            .expect("disable test fsync");
        conn.execute_batch(
            "CREATE TABLE issues (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'open',
                priority INTEGER NOT NULL DEFAULT 2,
                issue_type TEXT NOT NULL DEFAULT 'task',
                assignee TEXT,
                updated_at TEXT,
                ephemeral INTEGER NOT NULL DEFAULT 0,
                deleted_at TEXT
            );
            CREATE TABLE labels (
                issue_id TEXT NOT NULL,
                label TEXT NOT NULL
            );
            CREATE TABLE dependencies (
                issue_id TEXT NOT NULL,
                depends_on_id TEXT NOT NULL,
                type TEXT NOT NULL DEFAULT 'blocks'
            );",
        )
        .expect("create schema");
        for (id, title, status, priority) in issues {
            conn.execute(
                "INSERT INTO issues (id, title, status, priority) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id, title, status, priority],
            )
            .expect("insert issue");
        }
        for (issue_id, depends_on_id, dep_type) in deps {
            conn.execute(
                "INSERT INTO dependencies (issue_id, depends_on_id, type) VALUES (?1, ?2, ?3)",
                rusqlite::params![issue_id, depends_on_id, dep_type],
            )
            .expect("insert dep");
        }
    }

    #[test]
    fn identical_stores_report_verified_match_deterministically() {
        let dir = tempfile::tempdir().expect("tempdir");
        let beads = dir.path().join(".beads");
        fs::create_dir_all(&beads).expect("create .beads");
        let jsonl = beads.join("issues.jsonl");
        let db = beads.join("beads.db");
        fs::write(
            &jsonl,
            concat!(
                "{\"id\":\"A\",\"title\":\"Alpha\",\"status\":\"open\",\"priority\":1,\"issue_type\":\"task\"}\n",
                "{\"id\":\"B\",\"title\":\"Beta\",\"status\":\"open\",\"priority\":2,\"issue_type\":\"task\",\"dependencies\":[{\"issue_id\":\"B\",\"depends_on_id\":\"A\",\"type\":\"blocks\"}]}\n"
            ),
        )
        .expect("write jsonl");
        create_br_sqlite(
            &db,
            &[("A", "Alpha", "open", 1), ("B", "Beta", "open", 2)],
            &[("B", "A", "blocks")],
        );

        let ctx = resolve_store_context_for_beads_dir(&beads).expect("resolve");
        assert_eq!(ctx.provenance.selected.kind, StoreKind::Jsonl);
        assert_eq!(
            ctx.provenance.selection_reason,
            SelectionReason::JsonlPreferred
        );
        assert!(ctx.provenance.peer.is_some());

        let first = check_store_consistency(&ctx, ConsistencyCheckLimits::default());
        let second = check_store_consistency(&ctx, ConsistencyCheckLimits::default());
        assert_eq!(first, second, "consistency report must be deterministic");
        assert_eq!(first.status, ConsistencyStatus::VerifiedMatch);
        assert!(first.check_complete);
        assert!(!first.divergent);
        assert_eq!(first.jsonl_issue_count, Some(2));
        assert_eq!(first.sqlite_issue_count, Some(2));
    }

    #[test]
    fn equal_count_status_and_dependency_conflicts_are_detected() {
        let dir = tempfile::tempdir().expect("tempdir");
        let beads = dir.path().join(".beads");
        fs::create_dir_all(&beads).expect("create .beads");
        let jsonl = beads.join("issues.jsonl");
        let db = beads.join("beads.db");
        fs::write(
            &jsonl,
            concat!(
                "{\"id\":\"A\",\"title\":\"Alpha\",\"status\":\"open\",\"priority\":1,\"issue_type\":\"task\"}\n",
                "{\"id\":\"B\",\"title\":\"Beta\",\"status\":\"open\",\"priority\":2,\"issue_type\":\"task\",\"dependencies\":[{\"issue_id\":\"B\",\"depends_on_id\":\"A\",\"type\":\"blocks\"}]}\n"
            ),
        )
        .expect("write jsonl");
        create_br_sqlite(
            &db,
            &[("A", "Alpha", "closed", 1), ("B", "Beta", "open", 2)],
            &[],
        );

        let ctx = resolve_store_context_for_beads_dir(&beads).expect("resolve");
        let report = check_store_consistency(&ctx, ConsistencyCheckLimits::default());
        assert_eq!(report.status, ConsistencyStatus::Divergent);
        assert!(report.check_complete);
        assert!(report.divergent);
        assert_eq!(report.jsonl_issue_count, Some(2));
        assert_eq!(report.sqlite_issue_count, Some(2));
        assert_eq!(report.status_conflict_count, 1);
        assert_eq!(report.status_conflicts[0].id, "A");
        assert_eq!(report.status_conflicts[0].jsonl_status, "open");
        assert_eq!(report.status_conflicts[0].sqlite_status, "closed");
        assert_eq!(report.dependency_conflict_count, 1);
        assert_eq!(report.dependency_conflicts[0].id, "B");
        assert_eq!(
            report.dependency_conflicts[0].only_in_jsonl,
            vec!["blocks:A"]
        );
    }

    #[test]
    fn jsonl_mutation_during_check_marks_unstable_not_verified_match() {
        let dir = tempfile::tempdir().expect("tempdir");
        let beads = dir.path().join(".beads");
        fs::create_dir_all(&beads).expect("create .beads");
        let jsonl = beads.join("issues.jsonl");
        let db = beads.join("beads.db");
        fs::write(
            &jsonl,
            "{\"id\":\"A\",\"title\":\"Alpha\",\"status\":\"open\",\"priority\":1,\"issue_type\":\"task\"}\n",
        )
        .expect("write jsonl");
        create_br_sqlite(&db, &[("A", "Alpha", "open", 1)], &[]);

        let ctx = resolve_store_context_for_beads_dir(&beads).expect("resolve");
        let report = check_store_consistency_with_hook(
            &ctx,
            ConsistencyCheckLimits::default(),
            || {
                // Same-size mutation inside the same second!
                fs::write(
                &jsonl,
                "{\"id\":\"A\",\"title\":\"AlphX\",\"status\":\"open\",\"priority\":1,\"issue_type\":\"task\"}\n",
            )
            .expect("mutate jsonl");
            },
        );
        assert_eq!(report.status, ConsistencyStatus::Unstable);
        assert!(!report.check_complete);
        assert_eq!(
            report.incomplete_reason.as_deref(),
            Some("jsonl_changed_during_check")
        );
    }

    #[test]
    fn sqlite_mutation_during_check_marks_unstable_not_verified_match() {
        let dir = tempfile::tempdir().expect("tempdir");
        let beads = dir.path().join(".beads");
        fs::create_dir_all(&beads).expect("create .beads");
        let jsonl = beads.join("issues.jsonl");
        let db = beads.join("beads.db");
        fs::write(
            &jsonl,
            "{\"id\":\"A\",\"title\":\"Alpha\",\"status\":\"open\",\"priority\":1,\"issue_type\":\"task\"}\n",
        )
        .expect("write jsonl");
        create_br_sqlite(&db, &[("A", "Alpha", "open", 1)], &[]);

        let ctx = resolve_store_context_for_beads_dir(&beads).expect("resolve");
        let report = check_store_consistency_with_hook(
            &ctx,
            ConsistencyCheckLimits::default(),
            || {
                let conn = rusqlite::Connection::open(&db).expect("open db");
                conn.pragma_update(None, "synchronous", "OFF")
                    .expect("disable test fsync");
                conn.execute("INSERT INTO issues (id, title, status, priority) VALUES ('B', 'Beta', 'open', 2)", [])
                .expect("mutate db");
            },
        );
        assert_eq!(report.status, ConsistencyStatus::Unstable);
        assert!(!report.check_complete);
        assert_eq!(
            report.incomplete_reason.as_deref(),
            Some("sqlite_changed_during_check")
        );
    }

    #[test]
    fn jsonl_only_workspace_reports_jsonl_only_and_complete() {
        let dir = tempfile::tempdir().expect("tempdir");
        let beads = dir.path().join(".beads");
        fs::create_dir_all(&beads).expect("create .beads");
        fs::write(
            beads.join("issues.jsonl"),
            "{\"id\":\"A\",\"title\":\"Alpha\",\"status\":\"open\",\"priority\":1,\"issue_type\":\"task\"}\n",
        )
        .expect("write jsonl");

        let ctx = resolve_store_context_for_beads_dir(&beads).expect("resolve");
        let report = check_store_consistency(&ctx, ConsistencyCheckLimits::default());
        assert_eq!(report.status, ConsistencyStatus::JsonlOnly);
        assert!(report.check_complete);
        assert!(!report.divergent);
        assert!(report.provenance.peer.is_none());
    }
}
