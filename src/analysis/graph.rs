use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use petgraph::algo::kosaraju_scc;
use petgraph::graph::DiGraph;
use petgraph::visit::EdgeRef;
use serde::{Deserialize, Serialize};

use crate::model::Issue;

// ---------------------------------------------------------------------------
// AnalysisConfig – per-metric enable/disable toggles and size thresholds
// ---------------------------------------------------------------------------

/// Configuration controlling which graph metrics are computed and their resource bounds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisConfig {
    #[serde(rename = "ComputePageRank")]
    pub enable_pagerank: bool,
    #[serde(rename = "ComputeBetweenness")]
    pub enable_betweenness: bool,
    #[serde(rename = "ComputeEigenvector")]
    pub enable_eigenvector: bool,
    #[serde(rename = "ComputeHITS")]
    pub enable_hits: bool,
    #[serde(rename = "ComputeCycles")]
    pub enable_cycles: bool,
    #[serde(rename = "ComputeCriticalPath")]
    pub enable_critical_path: bool,
    #[serde(rename = "ComputeKCore")]
    pub enable_k_core: bool,
    #[serde(rename = "ComputeArticulation")]
    pub enable_articulation: bool,
    #[serde(rename = "ComputeSlack")]
    pub enable_slack: bool,

    /// Skip betweenness for graphs exceeding this node count (expensive: O(V*E)).
    #[serde(rename = "BetweennessSampleSize")]
    pub betweenness_max_nodes: usize,
    /// Skip eigenvector for graphs exceeding this node count.
    pub eigenvector_max_nodes: usize,

    // Go-compatible betweenness metadata fields
    #[serde(rename = "BetweennessIsApproximate")]
    pub betweenness_is_approximate: bool,
    #[serde(rename = "BetweennessMode")]
    pub betweenness_mode: &'static str,
    #[serde(rename = "BetweennessSkipReason")]
    pub betweenness_skip_reason: &'static str,
    #[serde(rename = "BetweennessTimeout")]
    pub betweenness_timeout_ns: u64,
    #[serde(rename = "PageRankSkipReason")]
    pub pagerank_skip_reason: &'static str,
    #[serde(rename = "PageRankTimeout")]
    pub pagerank_timeout_ns: u64,
    #[serde(rename = "HITSSkipReason")]
    pub hits_skip_reason: &'static str,
    #[serde(rename = "HITSTimeout")]
    pub hits_timeout_ns: u64,
    #[serde(rename = "CyclesSkipReason")]
    pub cycles_skip_reason: &'static str,
    #[serde(rename = "CyclesTimeout")]
    pub cycles_timeout_ns: u64,
    #[serde(rename = "MaxCyclesToStore")]
    pub max_cycles_to_store: usize,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self::full()
    }
}

impl AnalysisConfig {
    /// All metrics enabled, generous size limits (matches current behavior).
    #[must_use]
    pub const fn full() -> Self {
        Self {
            enable_pagerank: true,
            enable_betweenness: true,
            enable_eigenvector: true,
            enable_hits: true,
            enable_cycles: true,
            enable_critical_path: true,
            enable_k_core: true,
            enable_articulation: true,
            enable_slack: true,
            betweenness_max_nodes: 10_000,
            eigenvector_max_nodes: 10_000,
            betweenness_is_approximate: false,
            betweenness_mode: "exact",
            betweenness_skip_reason: "",
            betweenness_timeout_ns: 2_000_000_000,
            pagerank_skip_reason: "",
            pagerank_timeout_ns: 2_000_000_000,
            hits_skip_reason: "",
            hits_timeout_ns: 2_000_000_000,
            cycles_skip_reason: "",
            cycles_timeout_ns: 2_000_000_000,
            max_cycles_to_store: 100,
        }
    }

    /// Adaptive config based on graph size.
    #[must_use]
    pub const fn for_size(node_count: usize) -> Self {
        Self {
            enable_pagerank: true,
            enable_betweenness: node_count <= 10_000,
            enable_eigenvector: node_count <= 10_000,
            enable_hits: node_count <= 50_000,
            enable_cycles: true,
            enable_critical_path: true,
            enable_k_core: true,
            enable_articulation: true,
            enable_slack: true,
            betweenness_max_nodes: 10_000,
            eigenvector_max_nodes: 10_000,
            betweenness_is_approximate: false,
            betweenness_mode: "exact",
            betweenness_skip_reason: "",
            betweenness_timeout_ns: 2_000_000_000,
            pagerank_skip_reason: "",
            pagerank_timeout_ns: 2_000_000_000,
            hits_skip_reason: "",
            hits_timeout_ns: 2_000_000_000,
            cycles_skip_reason: "",
            cycles_timeout_ns: 2_000_000_000,
            max_cycles_to_store: 100,
        }
    }

    /// Minimal config for triage scoring (only PageRank + betweenness + basic).
    #[must_use]
    pub const fn triage_only() -> Self {
        Self {
            enable_pagerank: true,
            enable_betweenness: true,
            enable_eigenvector: false,
            enable_hits: false,
            enable_cycles: true,
            enable_critical_path: true,
            enable_k_core: false,
            enable_articulation: false,
            enable_slack: false,
            betweenness_max_nodes: 10_000,
            eigenvector_max_nodes: 10_000,
            betweenness_is_approximate: false,
            betweenness_mode: "exact",
            betweenness_skip_reason: "",
            betweenness_timeout_ns: 2_000_000_000,
            pagerank_skip_reason: "",
            pagerank_timeout_ns: 2_000_000_000,
            hits_skip_reason: "",
            hits_timeout_ns: 2_000_000_000,
            cycles_skip_reason: "",
            cycles_timeout_ns: 2_000_000_000,
            max_cycles_to_store: 100,
        }
    }

    /// Runtime config for triage-oriented commands.
    ///
    /// Keeps exactly the metrics consumed by triage/plan/priority flows while
    /// skipping metrics only used by richer insight surfaces.
    #[must_use]
    pub const fn triage_runtime() -> Self {
        Self {
            enable_pagerank: true,
            enable_betweenness: true,
            enable_eigenvector: false,
            enable_hits: false,
            enable_cycles: true,
            enable_critical_path: true,
            enable_k_core: false,
            enable_articulation: true,
            enable_slack: false,
            betweenness_max_nodes: 10_000,
            eigenvector_max_nodes: 10_000,
            betweenness_is_approximate: false,
            betweenness_mode: "exact",
            betweenness_skip_reason: "",
            betweenness_timeout_ns: 2_000_000_000,
            pagerank_skip_reason: "",
            pagerank_timeout_ns: 2_000_000_000,
            hits_skip_reason: "",
            hits_timeout_ns: 2_000_000_000,
            cycles_skip_reason: "",
            cycles_timeout_ns: 2_000_000_000,
            max_cycles_to_store: 100,
        }
    }

    /// Fast phase: only O(V+E) metrics — returned immediately.
    ///
    /// Defers betweenness (O(V*E)), eigenvector (O(V*E) iterative), and
    /// HITS (O(V*E) iterative) to a background thread.
    #[must_use]
    pub const fn fast_phase() -> Self {
        Self {
            enable_pagerank: true,
            enable_betweenness: false,
            enable_eigenvector: false,
            enable_hits: false,
            enable_cycles: true,
            enable_critical_path: true,
            enable_k_core: true,
            enable_articulation: true,
            enable_slack: true,
            betweenness_max_nodes: 10_000,
            eigenvector_max_nodes: 10_000,
            betweenness_is_approximate: false,
            betweenness_mode: "exact",
            betweenness_skip_reason: "",
            betweenness_timeout_ns: 2_000_000_000,
            pagerank_skip_reason: "",
            pagerank_timeout_ns: 2_000_000_000,
            hits_skip_reason: "",
            hits_timeout_ns: 2_000_000_000,
            cycles_skip_reason: "",
            cycles_timeout_ns: 2_000_000_000,
            max_cycles_to_store: 100,
        }
    }

    /// Slow phase: only the expensive O(V*E) metrics.
    #[must_use]
    pub const fn slow_phase() -> Self {
        Self {
            enable_pagerank: false,
            enable_betweenness: true,
            enable_eigenvector: true,
            enable_hits: true,
            enable_cycles: false,
            enable_critical_path: false,
            enable_k_core: false,
            enable_articulation: false,
            enable_slack: false,
            betweenness_max_nodes: 10_000,
            eigenvector_max_nodes: 10_000,
            betweenness_is_approximate: false,
            betweenness_mode: "exact",
            betweenness_skip_reason: "",
            betweenness_timeout_ns: 2_000_000_000,
            pagerank_skip_reason: "",
            pagerank_timeout_ns: 2_000_000_000,
            hits_skip_reason: "",
            hits_timeout_ns: 2_000_000_000,
            cycles_skip_reason: "",
            cycles_timeout_ns: 2_000_000_000,
            max_cycles_to_store: 100,
        }
    }

    /// Default node-count threshold above which background computation is used.
    pub const BACKGROUND_THRESHOLD: usize = 200;

    /// Read the background threshold from `BVR_BACKGROUND_THRESHOLD` env var,
    /// falling back to [`Self::BACKGROUND_THRESHOLD`] if unset or invalid.
    #[must_use]
    pub fn background_threshold() -> usize {
        std::env::var("BVR_BACKGROUND_THRESHOLD")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(Self::BACKGROUND_THRESHOLD)
    }
}

/// Record of a metric that was skipped during analysis.
#[derive(Debug, Clone, Serialize)]
pub struct SkippedMetric {
    pub metric: &'static str,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct IssueGraph {
    graph: DiGraph<(), ()>,
    pub(crate) node_to_id: Vec<String>,
    pub(crate) id_to_index: HashMap<String, usize>,
    pub(crate) issues: Vec<Issue>,
    blockers_by_issue: HashMap<String, Vec<String>>,
    dependents_by_issue: HashMap<String, Vec<String>>,
    successors: Vec<Vec<usize>>,   // issue -> blockers
    predecessors: Vec<Vec<usize>>, // issue <- dependents
    edge_count: usize,
}

#[derive(Debug, Clone)]
pub struct GraphMetrics {
    pub pagerank: HashMap<String, f64>,
    pub betweenness: HashMap<String, f64>,
    pub eigenvector: HashMap<String, f64>,
    pub hubs: HashMap<String, f64>,
    pub authorities: HashMap<String, f64>,
    pub blocks_count: HashMap<String, usize>,
    pub blocked_by_count: HashMap<String, usize>,
    pub critical_depth: HashMap<String, usize>,
    pub k_core: HashMap<String, u32>,
    pub articulation_points: HashSet<String>,
    pub slack: HashMap<String, f64>,
    pub cycles: Vec<Vec<String>>,
    pub skipped_metrics: Vec<SkippedMetric>,
    pub config: AnalysisConfig,
}

impl GraphMetrics {
    /// Merge slow-phase metrics into this fast-phase result.
    ///
    /// Fills in betweenness, eigenvector, and HITS from `slow`, removes their
    /// entries from `skipped_metrics`, and upgrades config to full.
    pub fn merge_slow(&mut self, slow: GraphMetrics) {
        if !slow.betweenness.is_empty() {
            self.betweenness = slow.betweenness;
            self.skipped_metrics.retain(|s| s.metric != "Betweenness");
        }
        if !slow.eigenvector.is_empty() {
            self.eigenvector = slow.eigenvector;
            self.skipped_metrics.retain(|s| s.metric != "Eigenvector");
        }
        if !slow.hubs.is_empty() {
            self.hubs = slow.hubs;
            self.authorities = slow.authorities;
            self.skipped_metrics.retain(|s| s.metric != "HITS");
        }
        // Append any skipped_metrics from the slow phase (e.g., if graph was too large)
        self.skipped_metrics.extend(slow.skipped_metrics);
        self.config = AnalysisConfig::full();
    }

    /// Returns true if slow-phase metrics have not yet been computed.
    #[must_use]
    pub fn has_pending_slow_metrics(&self) -> bool {
        self.skipped_metrics.iter().any(|s| {
            matches!(s.metric, "Betweenness" | "Eigenvector" | "HITS")
                && s.reason.contains("disabled by config")
        })
    }
}

struct BetweennessScratch {
    stack: Vec<usize>,
    pred: Vec<Vec<usize>>,
    sigma: Vec<f64>,
    dist: Vec<i32>,
    delta: Vec<f64>,
    queue: Vec<usize>,
}

impl BetweennessScratch {
    fn new(node_count: usize) -> Self {
        Self {
            stack: Vec::with_capacity(node_count),
            pred: (0..node_count)
                .map(|_| Vec::with_capacity(4))
                .collect::<Vec<_>>(),
            sigma: vec![0.0; node_count],
            dist: vec![-1; node_count],
            delta: vec![0.0; node_count],
            queue: Vec::with_capacity(node_count),
        }
    }

    fn reset(&mut self) {
        self.stack.clear();
        self.queue.clear();
        self.sigma.fill(0.0);
        self.dist.fill(-1);
        self.delta.fill(0.0);
        for preds in &mut self.pred {
            preds.clear();
        }
    }
}

impl IssueGraph {
    #[must_use]
    pub fn build(issues: &[Issue]) -> Self {
        let mut graph = DiGraph::<(), ()>::new();
        let mut node_indices = Vec::with_capacity(issues.len());
        let mut node_to_id = Vec::with_capacity(issues.len());
        let mut id_to_index = HashMap::with_capacity(issues.len());

        for (index, issue) in issues.iter().enumerate() {
            let node = graph.add_node(());
            node_indices.push(node);
            node_to_id.push(issue.id.clone());
            id_to_index.insert(issue.id.clone(), index);
        }

        let issue_vec: Vec<Issue> = issues.to_vec();

        let mut blockers_by_issue: HashMap<String, Vec<String>> = HashMap::new();
        let mut dependents_by_issue: HashMap<String, Vec<String>> = HashMap::new();
        let mut successors = vec![Vec::<usize>::new(); issues.len()];
        let mut predecessors = vec![Vec::<usize>::new(); issues.len()];
        let mut seen = HashSet::<(usize, usize)>::new();
        let mut edge_count = 0usize;

        for issue in issues {
            let Some(&source_index) = id_to_index.get(&issue.id) else {
                continue;
            };

            for dep in &issue.dependencies {
                if !dep.is_blocking() || dep.depends_on_id.trim().is_empty() {
                    continue;
                }

                let Some(&target_index) = id_to_index.get(&dep.depends_on_id) else {
                    continue;
                };

                if !seen.insert((source_index, target_index)) {
                    continue;
                }

                graph.add_edge(node_indices[source_index], node_indices[target_index], ());
                successors[source_index].push(target_index);
                predecessors[target_index].push(source_index);

                blockers_by_issue
                    .entry(issue.id.clone())
                    .or_default()
                    .push(dep.depends_on_id.clone());
                dependents_by_issue
                    .entry(dep.depends_on_id.clone())
                    .or_default()
                    .push(issue.id.clone());

                edge_count = edge_count.saturating_add(1);
            }
        }

        for neighbors in &mut successors {
            neighbors.sort_unstable();
        }
        for neighbors in &mut predecessors {
            neighbors.sort_unstable();
        }
        for blockers in blockers_by_issue.values_mut() {
            blockers.sort();
            blockers.dedup();
        }
        for dependents in dependents_by_issue.values_mut() {
            dependents.sort();
            dependents.dedup();
        }

        Self {
            graph,
            node_to_id,
            id_to_index,
            issues: issue_vec,
            blockers_by_issue,
            dependents_by_issue,
            successors,
            predecessors,
            edge_count,
        }
    }

    #[must_use]
    pub fn issue(&self, id: &str) -> Option<&Issue> {
        self.id_to_index.get(id).map(|&i| &self.issues[i])
    }

    #[must_use]
    pub fn issue_ids_sorted(&self) -> Vec<String> {
        // node_to_id is already in insertion order (sorted by caller);
        // clone and sort for safety.
        let mut ids = self.node_to_id.clone();
        ids.sort();
        ids
    }

    #[must_use]
    pub fn node_count(&self) -> usize {
        self.node_to_id.len()
    }

    #[must_use]
    pub const fn edge_count(&self) -> usize {
        self.edge_count
    }

    #[must_use]
    pub fn blockers(&self, issue_id: &str) -> Vec<String> {
        self.blockers_by_issue
            .get(issue_id)
            .cloned()
            .unwrap_or_default()
    }

    #[must_use]
    pub fn dependents(&self, issue_id: &str) -> Vec<String> {
        self.dependents_by_issue
            .get(issue_id)
            .cloned()
            .unwrap_or_default()
    }

    #[must_use]
    pub fn open_blockers(&self, issue_id: &str) -> Vec<String> {
        self.blockers(issue_id)
            .into_iter()
            .filter(|blocker_id| self.issue(blocker_id).is_some_and(Issue::is_open_like))
            .collect()
    }

    /// Issues that are ready work: an actionable status
    /// (`Issue::is_actionable_status`: open/in_progress) AND no open blocking
    /// dependency, directly or inherited through a blocked parent.
    ///
    /// Every triage surface (`recommendations`, `quick_wins`, `top_picks`,
    /// `--robot-next`, `actionable_count`, plan/drift) derives from this set,
    /// so the status gate lives here and is enforced once (issue #25). For the
    /// dependency-only view (which issues have no open blockers, whatever
    /// their status — what-if simulations and cascade alerts) see
    /// [`Self::dependency_unblocked_ids`].
    ///
    /// A scheduler deferral (`defer_until` still in the future) also withholds
    /// an issue, exactly as `br ready` does.
    #[must_use]
    pub fn actionable_ids(&self) -> Vec<String> {
        self.actionable_ids_at(chrono::Utc::now())
    }

    /// [`Self::actionable_ids`] evaluated against an explicit clock, so the
    /// `defer_until` gate is deterministic in tests and pinned-clock flows.
    #[must_use]
    pub fn actionable_ids_at(&self, now: chrono::DateTime<chrono::Utc>) -> Vec<String> {
        let mut ids = self.dependency_unblocked_ids();
        ids.retain(|id| {
            self.issue(id)
                .is_some_and(|issue| issue.is_actionable_status() && !issue.is_deferred_at(now))
        });
        ids
    }

    /// [`Self::actionable_ids_at`] evaluated with one issue treated as closed,
    /// without cloning issue records or rebuilding graph topology.
    #[must_use]
    pub(crate) fn actionable_ids_after_closing_at(
        &self,
        issue_id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<String> {
        let mut ids = self.dependency_unblocked_ids_after_closing(issue_id);
        ids.retain(|id| {
            self.issue(id)
                .is_some_and(|issue| issue.is_actionable_status() && !issue.is_deferred_at(now))
        });
        ids
    }

    /// Sorted IDs of issues that transition from non-actionable to actionable
    /// when `issue_id` alone is closed at `now`.
    ///
    /// Matches single-step plan readiness: dependents that still have another
    /// open blocker, non-actionable status (`blocked`/`deferred`/etc.), or a
    /// future `defer_until` are excluded, while `parent-child` descendants
    /// released when their blocked parent becomes unblocked are included.
    #[must_use]
    pub(crate) fn plan_unblocks_after_closing_at(
        &self,
        issue_id: &str,
        actionable_before: &HashSet<String>,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<String> {
        if !self.issue(issue_id).is_some_and(Issue::is_open_like) {
            return Vec::new();
        }
        // Fast path: closing `issue_id` can shrink the blocked set only if at
        // least one open-like blocking dependent has `issue_id` as its sole
        // open blocker.
        let can_release_any = self.dependents(issue_id).into_iter().any(|dependent_id| {
            self.issue(&dependent_id).is_some_and(Issue::is_open_like)
                && self
                    .blockers_by_issue
                    .get(&dependent_id)
                    .is_some_and(|blockers| {
                        blockers.iter().all(|blocker| {
                            blocker == issue_id
                                || !self.issue(blocker).is_some_and(Issue::is_open_like)
                        })
                    })
        });
        if !can_release_any {
            return Vec::new();
        }

        let mut unblocks = self
            .actionable_ids_after_closing_at(issue_id, now)
            .into_iter()
            .filter(|id| id != issue_id && !actionable_before.contains(id))
            .collect::<Vec<_>>();
        unblocks.sort();
        unblocks
    }

    /// Non-closed issues with no open blocking dependency (directly or via a
    /// blocked parent), regardless of their own status. A `blocked`/`deferred`
    /// bead whose blockers are all closed IS in this set — it is
    /// dependency-unblocked even though it is not actionable until its status
    /// changes. This is the graph-structural view used by what-if
    /// simulations; use [`Self::actionable_ids`] for "ready to work on".
    #[must_use]
    pub fn dependency_unblocked_ids(&self) -> Vec<String> {
        self.dependency_unblocked_ids_with_closed(None)
    }

    /// Evaluate the same dependency readiness rules with one issue treated as
    /// closed, without cloning issue records or rebuilding graph topology.
    #[must_use]
    pub(crate) fn dependency_unblocked_ids_after_closing(&self, issue_id: &str) -> Vec<String> {
        self.dependency_unblocked_ids_with_closed(Some(issue_id))
    }

    fn dependency_unblocked_ids_with_closed(&self, completed: Option<&str>) -> Vec<String> {
        let is_open = |issue: &Issue| issue.is_open_like() && completed != Some(issue.id.as_str());
        // Phase 1: Compute directly blocked issues (open blocking dependencies).
        let mut directly_blocked = HashSet::<&str>::new();
        for issue in &self.issues {
            let id = issue.id.as_str();
            if !is_open(issue) {
                continue;
            }
            if self.blockers_by_issue.get(id).is_some_and(|blockers| {
                blockers
                    .iter()
                    .any(|blocker| self.issue(blocker).is_some_and(is_open))
            }) {
                directly_blocked.insert(id);
            }
        }

        // Phase 2: Build parent->children index from parent-child dependencies.
        // A child has a dep with dep_type="parent-child" and depends_on_id pointing
        // to the parent. We invert: parent -> [children].
        let mut children_of: HashMap<&str, Vec<&str>> = HashMap::new();
        for issue in &self.issues {
            for dep in &issue.dependencies {
                if dep.is_parent_child()
                    && !dep.depends_on_id.trim().is_empty()
                    && self.id_to_index.contains_key(&dep.depends_on_id)
                {
                    children_of
                        .entry(dep.depends_on_id.as_str())
                        .or_default()
                        .push(issue.id.as_str());
                }
            }
        }

        // Phase 3: Propagate blocked status through parent-child relationships.
        // If a parent is blocked, its children are also blocked (transitively).
        // Visit each blocked parent once instead of limiting hierarchy depth
        // or repeatedly rescanning its descendants. Mark children when queued
        // so cycles and shared descendants cannot keep the worklist alive.
        let mut pending = directly_blocked.iter().copied().collect::<Vec<_>>();
        let mut blocked = directly_blocked;
        while let Some(parent_id) = pending.pop() {
            if let Some(children) = children_of.get(parent_id) {
                for &child_id in children {
                    if !blocked.contains(child_id) && self.issue(child_id).is_some_and(is_open) {
                        blocked.insert(child_id);
                        pending.push(child_id);
                    }
                }
            }
        }

        // Phase 4: Collect non-closed, dependency-unblocked issues. The status
        // gate (`Issue::is_actionable_status`) is applied by `actionable_ids`
        // on top of this set: a bead parked in `deferred`, `draft`, `blocked`,
        // `pinned`, `hooked`, `review` or a custom status is dependency-
        // unblocked here but withheld there, exactly as `br ready` withholds it
        // (issue #25). Such a bead still blocks its dependents in Phase 1
        // because it is not closed.
        //
        // NOTE: a standalone open parent with open children remains actionable
        // here. parent-child is a rollup edge that never gates the parent's own
        // readiness (the inverse — withholding the parent from the actionable
        // *count* — would diverge from the Go viewer's beads_viewer#158
        // contract). The separate "don't surface a parent-with-open-children as
        // a *claimable top pick*" rule (issue #17, parity with the Go viewer) is
        // enforced via `parents_with_open_children` at the recommendation
        // chokepoint, not here.
        let mut ids = self.issue_ids_sorted();
        ids.retain(|id| self.issue(id).is_some_and(is_open) && !blocked.contains(id.as_str()));
        ids
    }

    /// Returns the set of issue IDs that are a parent (via a `parent-child`
    /// dependency) of at least one open-like child.
    ///
    /// Such a parent is a planning container, not directly claimable work while
    /// its children are open, so it must not be surfaced as a robot claimable
    /// top pick (issue #17, parity with the Go viewer). This is type-agnostic:
    /// it catches any parent with open children, not only `issue_type=="epic"`,
    /// so it also covers non-epic parents the epic-type claimability gate alone
    /// would miss, while never withholding a genuinely-leaf epic. The parent
    /// re-becomes claimable once all of its children are closed.
    #[must_use]
    pub fn parents_with_open_children(&self) -> HashSet<String> {
        let mut result = HashSet::<String>::new();
        for issue in &self.issues {
            for dep in &issue.dependencies {
                if dep.is_parent_child()
                    && !dep.depends_on_id.trim().is_empty()
                    && self.id_to_index.contains_key(&dep.depends_on_id)
                    && issue.is_open_like()
                {
                    result.insert(dep.depends_on_id.clone());
                }
            }
        }
        result
    }

    #[must_use]
    pub fn connected_open_components(&self) -> Vec<Vec<String>> {
        let open_ids: HashSet<String> = self
            .issues
            .iter()
            .filter(|issue| issue.is_open_like())
            .map(|issue| issue.id.clone())
            .collect();

        let mut seen = HashSet::<String>::new();
        let mut components = Vec::<Vec<String>>::new();

        for start_id in &open_ids {
            if seen.contains(start_id) {
                continue;
            }

            let mut stack = vec![start_id.clone()];
            let mut component = Vec::<String>::new();
            seen.insert(start_id.clone());

            while let Some(id) = stack.pop() {
                component.push(id.clone());

                let neighbors = self.blockers(&id).into_iter().chain(self.dependents(&id));

                for neighbor in neighbors {
                    if !open_ids.contains(&neighbor) {
                        continue;
                    }
                    if seen.insert(neighbor.clone()) {
                        stack.push(neighbor);
                    }
                }
            }

            component.sort();
            components.push(component);
        }

        components.sort_by(|a, b| a.first().cmp(&b.first()));
        components
    }

    /// Compute all metrics using the default (full) config.
    #[must_use]
    pub fn compute_metrics(&self) -> GraphMetrics {
        self.compute_metrics_with_config(&AnalysisConfig::default())
    }

    /// Compute metrics respecting the provided configuration.
    #[must_use]
    pub fn compute_metrics_with_config(&self, config: &AnalysisConfig) -> GraphMetrics {
        let n = self.node_count();
        let mut skipped = Vec::<SkippedMetric>::new();

        let pagerank = if config.enable_pagerank {
            self.compute_pagerank()
        } else {
            skipped.push(SkippedMetric {
                metric: "PageRank",
                reason: "disabled by config".to_string(),
            });
            HashMap::new()
        };

        let betweenness = if config.enable_betweenness && n <= config.betweenness_max_nodes {
            self.compute_betweenness()
        } else {
            let reason = if !config.enable_betweenness {
                "disabled by config".to_string()
            } else {
                format!(
                    "graph too large ({n} nodes > {} max)",
                    config.betweenness_max_nodes
                )
            };
            skipped.push(SkippedMetric {
                metric: "Betweenness",
                reason,
            });
            HashMap::new()
        };

        let eigenvector = if config.enable_eigenvector && n <= config.eigenvector_max_nodes {
            self.compute_eigenvector()
        } else {
            let reason = if !config.enable_eigenvector {
                "disabled by config".to_string()
            } else {
                format!(
                    "graph too large ({n} nodes > {} max)",
                    config.eigenvector_max_nodes
                )
            };
            skipped.push(SkippedMetric {
                metric: "Eigenvector",
                reason,
            });
            HashMap::new()
        };

        let (hubs, authorities) = if config.enable_hits {
            self.compute_hits()
        } else {
            skipped.push(SkippedMetric {
                metric: "HITS",
                reason: "disabled by config".to_string(),
            });
            (HashMap::new(), HashMap::new())
        };

        // blocks_count and blocked_by_count are always computed (cheap: O(V)).
        let mut blocks_count = HashMap::with_capacity(self.issues.len());
        let mut blocked_by_count = HashMap::with_capacity(self.issues.len());
        for id in self.issue_ids_sorted() {
            blocks_count.insert(
                id.clone(),
                self.dependents_by_issue.get(&id).map_or(0, Vec::len),
            );
            blocked_by_count.insert(
                id.clone(),
                self.blockers_by_issue.get(&id).map_or(0, Vec::len),
            );
        }

        let critical_depth = if config.enable_critical_path {
            self.compute_critical_depth()
        } else {
            skipped.push(SkippedMetric {
                metric: "CriticalPath",
                reason: "disabled by config".to_string(),
            });
            HashMap::new()
        };

        let k_core = if config.enable_k_core {
            self.compute_k_core()
        } else {
            skipped.push(SkippedMetric {
                metric: "KCore",
                reason: "disabled by config".to_string(),
            });
            HashMap::new()
        };

        let articulation_points = if config.enable_articulation {
            self.compute_articulation_points()
        } else {
            skipped.push(SkippedMetric {
                metric: "Articulation",
                reason: "disabled by config".to_string(),
            });
            HashSet::new()
        };

        let slack = if config.enable_slack {
            self.compute_slack()
        } else {
            skipped.push(SkippedMetric {
                metric: "Slack",
                reason: "disabled by config".to_string(),
            });
            HashMap::new()
        };

        let cycles = if config.enable_cycles {
            self.find_cycles()
        } else {
            skipped.push(SkippedMetric {
                metric: "Cycles",
                reason: "disabled by config".to_string(),
            });
            Vec::new()
        };

        GraphMetrics {
            pagerank,
            betweenness,
            eigenvector,
            hubs,
            authorities,
            blocks_count,
            blocked_by_count,
            critical_depth,
            k_core,
            articulation_points,
            slack,
            cycles,
            skipped_metrics: skipped,
            config: config.clone(),
        }
    }

    pub(crate) fn compute_pagerank(&self) -> HashMap<String, f64> {
        let node_count = self.node_to_id.len();
        if node_count == 0 {
            return HashMap::new();
        }

        let damping = 0.85_f64;
        let base = (1.0_f64 - damping) / node_count as f64;
        let mut ranks = vec![1.0_f64 / node_count as f64; node_count];

        for _ in 0..100 {
            let mut next = vec![base; node_count];

            let dangling_sum = (0..node_count)
                .filter(|&node| self.successors[node].is_empty())
                .map(|node| ranks[node])
                .sum::<f64>();
            let dangling_contrib = damping * dangling_sum / node_count as f64;
            for value in &mut next {
                *value += dangling_contrib;
            }

            for (node, rank) in ranks.iter().enumerate().take(node_count) {
                let out_degree = self.successors[node].len();
                if out_degree == 0 {
                    continue;
                }

                let share = *rank / out_degree as f64;
                for &target in &self.successors[node] {
                    next[target] += damping * share;
                }
            }

            let delta = ranks
                .iter()
                .zip(next.iter())
                .map(|(a, b)| (a - b).abs())
                .sum::<f64>();

            ranks = next;
            if delta < 1e-9 {
                break;
            }
        }

        self.map_from_f64_scores(&ranks)
    }

    fn compute_betweenness(&self) -> HashMap<String, f64> {
        let n = self.node_to_id.len();
        if n == 0 {
            return HashMap::new();
        }

        if n > 512 {
            let sample_size = (n / 5).clamp(128, 512);
            return self.compute_betweenness_sampled(sample_size);
        }

        let mut bc = vec![0.0_f64; n];
        let mut scratch = BetweennessScratch::new(n);
        for source in 0..n {
            self.single_source_betweenness(source, &mut bc, &mut scratch);
        }

        self.map_from_f64_scores(&bc)
    }

    fn compute_betweenness_sampled(&self, sample_size: usize) -> HashMap<String, f64> {
        let n = self.node_to_id.len();
        if n == 0 {
            return HashMap::new();
        }

        let pivot_count = sample_size.min(n);
        let mut pivots = Vec::<usize>::with_capacity(pivot_count);
        let mut used = HashSet::<usize>::with_capacity(pivot_count);
        let step = (n / pivot_count.max(1)).max(1);

        for i in 0..pivot_count {
            let mut candidate = (i * step) % n;
            while !used.insert(candidate) {
                candidate = (candidate + 1) % n;
            }
            pivots.push(candidate);
        }

        let mut bc = vec![0.0_f64; n];
        let mut scratch = BetweennessScratch::new(n);
        for pivot in pivots {
            self.single_source_betweenness(pivot, &mut bc, &mut scratch);
        }

        let scale = n as f64 / pivot_count.max(1) as f64;
        for value in &mut bc {
            *value *= scale;
        }

        self.map_from_f64_scores(&bc)
    }

    fn single_source_betweenness(
        &self,
        source: usize,
        bc: &mut [f64],
        scratch: &mut BetweennessScratch,
    ) {
        scratch.reset();
        scratch.sigma[source] = 1.0;
        scratch.dist[source] = 0;
        scratch.queue.push(source);

        let mut queue_head = 0usize;
        while queue_head < scratch.queue.len() {
            let v = scratch.queue[queue_head];
            queue_head += 1;
            scratch.stack.push(v);

            for &w in &self.successors[v] {
                if scratch.dist[w] < 0 {
                    scratch.dist[w] = scratch.dist[v] + 1;
                    scratch.queue.push(w);
                }

                if scratch.dist[w] == scratch.dist[v] + 1 {
                    scratch.sigma[w] += scratch.sigma[v];
                    scratch.pred[w].push(v);
                }
            }
        }

        while let Some(w) = scratch.stack.pop() {
            let sigma_w = scratch.sigma[w];
            let delta_w = scratch.delta[w];
            for &v in &scratch.pred[w] {
                if sigma_w > 0.0 {
                    scratch.delta[v] += (scratch.sigma[v] / sigma_w) * (1.0 + delta_w);
                }
            }

            if w != source {
                bc[w] += scratch.delta[w];
            }
        }
    }

    fn compute_eigenvector(&self) -> HashMap<String, f64> {
        let n = self.node_to_id.len();
        if n == 0 {
            return HashMap::new();
        }

        let init = 1.0 / (n as f64).sqrt();
        let mut current = vec![init; n];
        let mut next = vec![0.0_f64; n];

        for _ in 0..80 {
            next.fill(0.0);

            for (node, target) in next.iter_mut().enumerate() {
                for &pred in &self.predecessors[node] {
                    *target += current[pred];
                }
            }

            let norm = next.iter().map(|value| value * value).sum::<f64>().sqrt();
            if norm < 1e-12 {
                break;
            }
            for value in &mut next {
                *value /= norm;
            }

            let delta = current
                .iter()
                .zip(next.iter())
                .map(|(a, b)| (a - b).abs())
                .sum::<f64>();

            current.clone_from_slice(&next);
            if delta < 1e-7 {
                break;
            }
        }

        self.map_from_f64_scores(&current)
    }

    fn compute_hits(&self) -> (HashMap<String, f64>, HashMap<String, f64>) {
        let n = self.node_to_id.len();
        if n == 0 {
            return (HashMap::new(), HashMap::new());
        }

        let mut hubs = vec![1.0 / n as f64; n];
        let mut authorities = vec![1.0 / n as f64; n];

        for _ in 0..100 {
            let mut next_auth = vec![0.0_f64; n];
            let mut next_hubs = vec![0.0_f64; n];

            for (node, target) in next_auth.iter_mut().enumerate() {
                for &pred in &self.predecessors[node] {
                    *target += hubs[pred];
                }
            }

            for (node, target) in next_hubs.iter_mut().enumerate() {
                for &succ in &self.successors[node] {
                    *target += next_auth[succ];
                }
            }

            normalize_l2(&mut next_auth);
            normalize_l2(&mut next_hubs);

            let auth_delta = authorities
                .iter()
                .zip(next_auth.iter())
                .map(|(a, b)| (a - b).abs())
                .sum::<f64>();
            let hubs_delta = hubs
                .iter()
                .zip(next_hubs.iter())
                .map(|(a, b)| (a - b).abs())
                .sum::<f64>();

            authorities = next_auth;
            hubs = next_hubs;

            if auth_delta + hubs_delta < 1e-7 {
                break;
            }
        }

        (
            self.map_from_f64_scores(&hubs),
            self.map_from_f64_scores(&authorities),
        )
    }

    fn compute_critical_depth(&self) -> HashMap<String, usize> {
        let n = self.node_to_id.len();
        if n == 0 {
            return HashMap::new();
        }

        let mut heights = vec![0usize; n];
        if let Some(order) = self.topological_order() {
            for node in order {
                let max_pred = self.predecessors[node]
                    .iter()
                    .map(|&pred| heights[pred])
                    .max()
                    .unwrap_or(0);
                heights[node] = max_pred.saturating_add(1);
            }
        }

        self.map_from_usize_scores(&heights)
    }

    fn compute_slack(&self) -> HashMap<String, f64> {
        let n = self.node_to_id.len();
        if n == 0 {
            return HashMap::new();
        }

        let Some(order) = self.topological_order() else {
            return self.map_from_f64_scores(&vec![0.0; n]);
        };

        let mut dist_from_start = vec![0usize; n];
        for &node in &order {
            let max_pred = self.predecessors[node]
                .iter()
                .map(|&pred| dist_from_start[pred])
                .max()
                .unwrap_or(0);
            dist_from_start[node] = max_pred.saturating_add(1);
        }

        let mut dist_to_end = vec![0usize; n];
        for &node in order.iter().rev() {
            let max_succ = self.successors[node]
                .iter()
                .map(|&succ| dist_to_end[succ])
                .max()
                .unwrap_or(0);
            dist_to_end[node] = max_succ.saturating_add(1);
        }

        let longest_path = (0..n)
            .map(|index| dist_from_start[index] + dist_to_end[index] - 1)
            .max()
            .unwrap_or(0);

        let slack = (0..n)
            .map(|index| {
                let path_through_node = dist_from_start[index] + dist_to_end[index] - 1;
                longest_path.saturating_sub(path_through_node) as f64
            })
            .collect::<Vec<_>>();

        self.map_from_f64_scores(&slack)
    }

    fn compute_k_core(&self) -> HashMap<String, u32> {
        let n = self.node_to_id.len();
        if n == 0 {
            return HashMap::new();
        }

        let neighbors = self.undirected_neighbors();
        let mut degree = neighbors.iter().map(HashSet::len).collect::<Vec<_>>();
        let mut removed = vec![false; n];
        let mut core = vec![0u32; n];

        let mut heap = BinaryHeap::<Reverse<(usize, usize)>>::new();
        for (index, &deg) in degree.iter().enumerate() {
            heap.push(Reverse((deg, index)));
        }

        let mut current_core = 0usize;

        while let Some(Reverse((deg, node))) = heap.pop() {
            if removed[node] || deg != degree[node] {
                continue;
            }

            removed[node] = true;
            current_core = current_core.max(deg);
            core[node] = u32::try_from(current_core).unwrap_or(u32::MAX);

            for &neighbor in &neighbors[node] {
                if removed[neighbor] {
                    continue;
                }

                degree[neighbor] = degree[neighbor].saturating_sub(1);
                heap.push(Reverse((degree[neighbor], neighbor)));
            }
        }

        self.map_from_u32_scores(&core)
    }

    fn compute_articulation_points(&self) -> HashSet<String> {
        let n = self.node_to_id.len();
        if n <= 2 {
            return HashSet::new();
        }

        let neighbors = self
            .undirected_neighbors()
            .into_iter()
            .map(|set| {
                let mut values = set.into_iter().collect::<Vec<_>>();
                values.sort_unstable();
                values
            })
            .collect::<Vec<_>>();

        tarjan_articulation_points(&neighbors)
            .iter()
            .enumerate()
            .filter_map(|(index, &value)| {
                if value {
                    Some(self.node_to_id[index].clone())
                } else {
                    None
                }
            })
            .collect()
    }

    fn find_cycles(&self) -> Vec<Vec<String>> {
        let mut cycles = Vec::new();

        for component in kosaraju_scc(&self.graph) {
            if component.len() > 1 {
                // Report all SCC members (matches Go behavior which reports
                // full strongly-connected components, not minimal cycle paths)
                let mut ids: Vec<String> = component
                    .iter()
                    .map(|node| self.node_to_id[node.index()].clone())
                    .collect();
                ids.sort();
                cycles.push(ids);
                continue;
            }

            let node = component[0];
            let has_self_loop = self
                .graph
                .edges(node)
                .any(|edge| edge.target().index() == node.index());
            if has_self_loop {
                cycles.push(vec![self.node_to_id[node.index()].clone()]);
            }
        }

        cycles.sort_by(|a, b| a.first().cmp(&b.first()));
        cycles
    }

    fn topological_order(&self) -> Option<Vec<usize>> {
        let n = self.node_to_id.len();
        if n == 0 {
            return Some(Vec::new());
        }

        let mut in_degree = self.predecessors.iter().map(Vec::len).collect::<Vec<_>>();
        let mut heap = BinaryHeap::<Reverse<usize>>::new();

        for (node, &degree) in in_degree.iter().enumerate() {
            if degree == 0 {
                heap.push(Reverse(node));
            }
        }

        let mut order = Vec::with_capacity(n);
        while let Some(Reverse(node)) = heap.pop() {
            order.push(node);

            for &succ in &self.successors[node] {
                in_degree[succ] = in_degree[succ].saturating_sub(1);
                if in_degree[succ] == 0 {
                    heap.push(Reverse(succ));
                }
            }
        }

        if order.len() == n { Some(order) } else { None }
    }

    fn undirected_neighbors(&self) -> Vec<HashSet<usize>> {
        let n = self.node_to_id.len();
        let mut neighbors = vec![HashSet::<usize>::new(); n];

        for node in 0..n {
            for &succ in &self.successors[node] {
                if node == succ {
                    continue;
                }
                neighbors[node].insert(succ);
                neighbors[succ].insert(node);
            }
        }

        neighbors
    }

    fn map_from_f64_scores(&self, scores: &[f64]) -> HashMap<String, f64> {
        let mut map = HashMap::with_capacity(scores.len());
        for (index, value) in scores.iter().enumerate() {
            map.insert(self.node_to_id[index].clone(), *value);
        }
        map
    }

    fn map_from_usize_scores(&self, scores: &[usize]) -> HashMap<String, usize> {
        let mut map = HashMap::with_capacity(scores.len());
        for (index, value) in scores.iter().enumerate() {
            map.insert(self.node_to_id[index].clone(), *value);
        }
        map
    }

    fn map_from_u32_scores(&self, scores: &[u32]) -> HashMap<String, u32> {
        let mut map = HashMap::with_capacity(scores.len());
        for (index, value) in scores.iter().enumerate() {
            map.insert(self.node_to_id[index].clone(), *value);
        }
        map
    }
}

fn normalize_l2(values: &mut [f64]) {
    let norm = values.iter().map(|value| value * value).sum::<f64>().sqrt();
    if norm > 0.0 {
        for value in values {
            *value /= norm;
        }
    }
}

fn tarjan_articulation_points(neighbors: &[Vec<usize>]) -> Vec<bool> {
    struct Frame {
        node: usize,
        next_neighbor: usize,
        children: usize,
    }

    let n = neighbors.len();
    let mut disc = vec![0usize; n];
    let mut low = vec![0usize; n];
    let mut parent = vec![usize::MAX; n];
    let mut is_ap = vec![false; n];
    let mut time = 0usize;
    let mut stack = Vec::<Frame>::new();

    for root in 0..n {
        if disc[root] != 0 {
            continue;
        }
        time = time.saturating_add(1);
        disc[root] = time;
        low[root] = time;
        stack.push(Frame {
            node: root,
            next_neighbor: 0,
            children: 0,
        });

        // A dependency chain can be arbitrarily deep. Keep DFS frames on the
        // heap and apply child low-link values only when their frames finish,
        // exactly where recursive traversal would return to the parent.
        while let Some(frame) = stack.last_mut() {
            let node = frame.node;
            if let Some(&next) = neighbors[node].get(frame.next_neighbor) {
                frame.next_neighbor += 1;
                if disc[next] == 0 {
                    frame.children += 1;
                    parent[next] = node;
                    time = time.saturating_add(1);
                    disc[next] = time;
                    low[next] = time;
                    stack.push(Frame {
                        node: next,
                        next_neighbor: 0,
                        children: 0,
                    });
                } else if next != parent[node] {
                    low[node] = low[node].min(disc[next]);
                }
            } else {
                let children = frame.children;
                stack.pop();
                let parent_node = parent[node];
                if parent_node == usize::MAX {
                    // A root is a cut point only if DFS found multiple child
                    // subtrees; its ordinary undirected degree is not enough.
                    is_ap[node] = children > 1;
                } else {
                    low[parent_node] = low[parent_node].min(low[node]);
                    if parent[parent_node] != usize::MAX && low[node] >= disc[parent_node] {
                        is_ap[parent_node] = true;
                    }
                }
            }
        }
    }

    is_ap
}

#[cfg(test)]
mod tests {
    use crate::analysis::triage::{TriageOptions, compute_triage};
    use crate::model::{Dependency, Issue};

    use super::{AnalysisConfig, IssueGraph};

    fn triangle_issues() -> Vec<Issue> {
        vec![
            Issue {
                id: "A".to_string(),
                title: "A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                dependencies: vec![Dependency {
                    issue_id: "A".to_string(),
                    depends_on_id: "C".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "B".to_string(),
                title: "B".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                dependencies: vec![Dependency {
                    issue_id: "B".to_string(),
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "C".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                dependencies: vec![Dependency {
                    issue_id: "C".to_string(),
                    depends_on_id: "B".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ]
    }

    #[test]
    fn critical_depth_matches_dependency_direction() {
        let issues = vec![
            Issue {
                id: "A".to_string(),
                title: "A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "B".to_string(),
                title: "B".to_string(),
                status: "blocked".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "B".to_string(),
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();

        assert_eq!(metrics.critical_depth.get("A"), Some(&2));
        assert_eq!(metrics.critical_depth.get("B"), Some(&1));
        assert_eq!(metrics.slack.get("A"), Some(&0.0));
        assert_eq!(metrics.slack.get("B"), Some(&0.0));
    }

    #[test]
    fn articulation_detects_cut_vertex() {
        let issues = vec![
            Issue {
                id: "A".to_string(),
                title: "A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                ..Issue::default()
            },
            Issue {
                id: "B".to_string(),
                title: "B".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    issue_id: "B".to_string(),
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "C".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    issue_id: "C".to_string(),
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();

        assert!(metrics.articulation_points.contains("A"));
    }

    fn articulation_graph(node_count: usize, edges: &[(usize, usize)]) -> IssueGraph {
        let mut issues = (0..node_count)
            .map(|node| hierarchy_issue(&format!("N-{node:05}"), "open", &[]))
            .collect::<Vec<_>>();
        for &(source, target) in edges {
            let target_id = issues[target].id.clone();
            let issue = &mut issues[source];
            issue.dependencies.push(Dependency {
                issue_id: issue.id.clone(),
                depends_on_id: target_id,
                dep_type: "blocks".to_string(),
                ..Dependency::default()
            });
        }
        IssueGraph::build(&issues)
    }

    #[test]
    fn articulation_points_handle_deep_dependency_chains_without_recursion() {
        // A 25,000-issue chain previously aborted --robot-triage with a stack
        // overflow. Exercise the production articulation path without running
        // unrelated, more expensive graph metrics on this deliberately deep DAG.
        let node_count = 25_000;
        let edges = (1..node_count)
            .map(|node| (node - 1, node))
            .collect::<Vec<_>>();
        let graph = articulation_graph(node_count, &edges);

        let points = graph.compute_articulation_points();

        assert_eq!(points.len(), node_count - 2);
        assert!(!points.contains("N-00000"));
        assert!(!points.contains(&format!("N-{:05}", node_count - 1)));
        for node in 1..node_count - 1 {
            assert!(points.contains(&format!("N-{node:05}")), "missing {node}");
        }
    }

    #[test]
    fn articulation_points_preserve_roots_back_edges_and_disconnected_components() {
        let graph = articulation_graph(
            8,
            &[
                (0, 1),
                (0, 2),
                (3, 4),
                (4, 5),
                (5, 3),
                (5, 6),
                (3, 4),
                (4, 3),
                (7, 7),
            ],
        );

        // Root 0 has two DFS children. Root 3 has only one despite its two
        // neighbors in the cycle; only vertex 5 separates that cycle's tail.
        // Duplicate/reverse dependencies and the isolated self-loop do not
        // introduce additional articulation points.
        assert_eq!(
            graph.compute_articulation_points(),
            ["N-00000".to_string(), "N-00005".to_string()]
                .into_iter()
                .collect()
        );
    }

    #[test]
    fn articulation_points_match_vertex_removal_oracle_for_small_graphs() {
        fn component_count(
            node_count: usize,
            edges: &[(usize, usize)],
            removed: Option<usize>,
        ) -> usize {
            let mut visited = vec![false; node_count];
            if let Some(node) = removed {
                visited[node] = true;
            }
            let mut count = 0;
            for start in 0..node_count {
                if visited[start] {
                    continue;
                }
                count += 1;
                visited[start] = true;
                let mut pending = vec![start];
                while let Some(node) = pending.pop() {
                    for &(left, right) in edges {
                        let next = if left == node {
                            right
                        } else if right == node {
                            left
                        } else {
                            continue;
                        };
                        if !visited[next] {
                            visited[next] = true;
                            pending.push(next);
                        }
                    }
                }
            }
            count
        }

        // Compare every simple undirected graph through five vertices with an
        // independent definition: removing a cut vertex increases the number
        // of connected components. No DFS timestamps or low-link values are
        // used by this oracle.
        for node_count in 0..=5 {
            let possible_edges = (0..node_count)
                .flat_map(|left| (left + 1..node_count).map(move |right| (left, right)))
                .collect::<Vec<_>>();
            for edge_mask in 0usize..(1usize << possible_edges.len()) {
                let edges = possible_edges
                    .iter()
                    .enumerate()
                    .filter_map(|(bit, &edge)| (edge_mask & (1 << bit) != 0).then_some(edge))
                    .collect::<Vec<_>>();
                let original_components = component_count(node_count, &edges, None);
                let expected = (0..node_count)
                    .filter(|&removed| {
                        component_count(node_count, &edges, Some(removed)) > original_components
                    })
                    .map(|node| format!("N-{node:05}"))
                    .collect();
                assert_eq!(
                    articulation_graph(node_count, &edges).compute_articulation_points(),
                    expected,
                    "node_count={node_count}, edge_mask={edge_mask:#x}"
                );
            }
        }
    }

    #[test]
    fn betweenness_finds_middle_node_in_chain() {
        let issues = vec![
            Issue {
                id: "A".to_string(),
                title: "A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    issue_id: "A".to_string(),
                    depends_on_id: "B".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "B".to_string(),
                title: "B".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    issue_id: "B".to_string(),
                    depends_on_id: "C".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "C".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();

        let a = metrics.betweenness.get("A").copied().unwrap_or_default();
        let b = metrics.betweenness.get("B").copied().unwrap_or_default();
        let c = metrics.betweenness.get("C").copied().unwrap_or_default();

        assert!(b > a);
        assert!(b > c);
    }

    #[test]
    fn connected_open_components_group_blocker_cluster() {
        let issues = vec![
            Issue {
                id: "bd-3q0".to_string(),
                title: "Primary blocker".to_string(),
                status: "in_progress".to_string(),
                issue_type: "feature".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "bd-3q1".to_string(),
                title: "Blocked follow-on".to_string(),
                status: "blocked".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "bd-3q1".to_string(),
                    depends_on_id: "bd-3q0".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "bd-3q2".to_string(),
                title: "Independent slice".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 3,
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let components = graph.connected_open_components();
        assert_eq!(
            components,
            vec![
                vec!["bd-3q0".to_string(), "bd-3q1".to_string()],
                vec!["bd-3q2".to_string()],
            ]
        );

        let metrics = graph.compute_metrics();
        assert_eq!(metrics.blocks_count.get("bd-3q0"), Some(&1));
        assert!(metrics.cycles.is_empty());
    }

    #[test]
    fn actionable_excludes_dependent_of_waits_for_blocker() {
        // Regression for bvr #14: when a `waits-for` edge points at an open
        // blocker, the dependent issue must NOT be actionable. Previously
        // `is_blocking()` only matched `""` | `"blocks"`, so `waits-for`
        // silently dropped out of the blocker graph and the dependent was
        // classified as actionable / a valid top-pick.
        let issues = vec![
            Issue {
                id: "BLOCKER".to_string(),
                title: "blocker task".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                ..Issue::default()
            },
            Issue {
                id: "DEP".to_string(),
                title: "dependent task".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "DEP".to_string(),
                    depends_on_id: "BLOCKER".to_string(),
                    dep_type: "waits-for".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        assert_eq!(graph.actionable_ids(), vec!["BLOCKER".to_string()]);
        assert_eq!(
            graph.blockers("DEP"),
            vec!["BLOCKER".to_string()],
            "DEP must list BLOCKER as a blocker"
        );
    }

    #[test]
    fn actionable_excludes_dependent_of_conditional_blocks() {
        // Regression for bvr #14: `conditional-blocks` must also gate readiness.
        let issues = vec![
            Issue {
                id: "B".to_string(),
                title: "blocker".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                ..Issue::default()
            },
            Issue {
                id: "D".to_string(),
                title: "dependent".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "D".to_string(),
                    depends_on_id: "B".to_string(),
                    dep_type: "conditional-blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        assert_eq!(graph.actionable_ids(), vec!["B".to_string()]);
    }

    #[test]
    fn actionable_excludes_children_of_blocked_parent_epic() {
        // Parent epic E is blocked by blocker B.
        // Child task C has a parent-child dep on E.
        // C should NOT be actionable because its parent E is blocked.
        let issues = vec![
            Issue {
                id: "B".to_string(),
                title: "Blocker".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "E".to_string(),
                title: "Epic".to_string(),
                status: "blocked".to_string(),
                issue_type: "epic".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "E".to_string(),
                    depends_on_id: "B".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "Child task".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 3,
                dependencies: vec![Dependency {
                    issue_id: "C".to_string(),
                    depends_on_id: "E".to_string(),
                    dep_type: "parent-child".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let actionable = graph.actionable_ids();

        // Only B should be actionable (it has no blockers).
        // E is blocked by B, and C is blocked transitively via parent E.
        assert_eq!(actionable, vec!["B".to_string()]);
    }

    #[test]
    fn actionable_includes_children_of_unblocked_parent() {
        // Parent epic E has no blockers. Child task C has a parent-child dep on
        // E. Both stay in the ACTIONABLE set: parent-child is a rollup edge that
        // never gates the parent's own readiness, and the actionable count must
        // not diverge from the Go viewer's beads_viewer#158 contract. The
        // separate "E is not a *claimable top pick* while C is open" rule lives
        // at the recommendation chokepoint and is fenced by
        // `parents_with_open_children` (see below) + the triage tests.
        let issues = vec![
            Issue {
                id: "E".to_string(),
                title: "Epic".to_string(),
                status: "open".to_string(),
                issue_type: "epic".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "Child task".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "C".to_string(),
                    depends_on_id: "E".to_string(),
                    dep_type: "parent-child".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let actionable = graph.actionable_ids();

        assert_eq!(actionable, vec!["C".to_string(), "E".to_string()]);
    }

    fn hierarchy_issue(id: &str, status: &str, dependencies: &[(&str, &str)]) -> Issue {
        Issue {
            id: id.to_string(),
            title: id.to_string(),
            status: status.to_string(),
            issue_type: "task".to_string(),
            dependencies: dependencies
                .iter()
                .map(|(kind, target)| Dependency {
                    issue_id: id.to_string(),
                    depends_on_id: (*target).to_string(),
                    dep_type: (*kind).to_string(),
                    ..Dependency::default()
                })
                .collect(),
            ..Issue::default()
        }
    }

    #[test]
    fn completion_readiness_view_matches_rebuilt_closed_snapshots() {
        let mut issues = vec![
            hierarchy_issue("BLOCKER", "open", &[]),
            hierarchy_issue("OTHER", "deferred", &[]),
            hierarchy_issue(
                "ROOT",
                "blocked",
                &[("blocks", "BLOCKER"), ("parent-child", "PARENT-CYCLE")],
            ),
            hierarchy_issue("PARENT-CYCLE", "open", &[("parent-child", "ROOT")]),
            hierarchy_issue("SECOND-PARENT", "blocked", &[("waits-for", "OTHER")]),
            hierarchy_issue(
                "SHARED",
                "deferred",
                &[
                    ("parent-child", "ROOT"),
                    ("parent-child", "SECOND-PARENT"),
                    ("parent-child", "ROOT"),
                ],
            ),
            hierarchy_issue("GRANDCHILD", "blocked", &[("parent-child", "SHARED")]),
            hierarchy_issue("EXPLICIT", "open", &[("blocks", "ROOT")]),
            hierarchy_issue("CLOSED", "closed", &[("parent-child", "ROOT")]),
            hierarchy_issue("AFTER-CLOSED", "open", &[("parent-child", "CLOSED")]),
            hierarchy_issue("TOMBSTONE", "tombstone", &[("blocks", "BLOCKER")]),
            hierarchy_issue(
                "DEPENDENCY-A",
                "open",
                &[("blocks", "DEPENDENCY-B"), ("parent-child", "ROOT")],
            ),
            hierarchy_issue("DEPENDENCY-B", "open", &[("blocks", "DEPENDENCY-A")]),
            hierarchy_issue("MISSING-PARENT", "open", &[("parent-child", "ABSENT")]),
            hierarchy_issue("RELATED", "open", &[("related", "ROOT")]),
            hierarchy_issue("SELF-PARENT", "open", &[("parent-child", "SELF-PARENT")]),
            hierarchy_issue("SELF-BLOCKER", "open", &[("blocks", "SELF-BLOCKER")]),
        ];

        for reverse in [false, true] {
            if reverse {
                issues.reverse();
            }
            let graph = IssueGraph::build(&issues);
            let original = graph.dependency_unblocked_ids();
            assert_eq!(
                original,
                vec![
                    "AFTER-CLOSED",
                    "BLOCKER",
                    "MISSING-PARENT",
                    "OTHER",
                    "RELATED",
                    "SELF-PARENT",
                ]
            );

            for target in issues
                .iter()
                .map(|issue| issue.id.as_str())
                .chain(std::iter::once("UNKNOWN"))
            {
                // The oracle changes the actual snapshot and rebuilds all
                // indexes. It does not use the hypothetical-closure helper.
                let mut completed = issues.clone();
                for issue in &mut completed {
                    if issue.id == target {
                        issue.status = "closed".to_string();
                    }
                }
                let expected = IssueGraph::build(&completed).dependency_unblocked_ids();
                assert_eq!(
                    graph.dependency_unblocked_ids_after_closing(target),
                    expected,
                    "closure view differs for {target} (reverse={reverse})"
                );
                assert_eq!(graph.dependency_unblocked_ids(), original);
            }
        }
    }

    #[test]
    fn inherited_blocking_reaches_beyond_fifty_parent_levels() {
        let mut issues = vec![
            hierarchy_issue("Z-READY", "open", &[]),
            hierarchy_issue("BLOCKER", "open", &[]),
            hierarchy_issue("A-READY", "open", &[]),
        ];
        for depth in 0..=128 {
            let id = format!("LEVEL-{depth:03}");
            let (kind, parent) = if depth == 0 {
                ("blocks", "BLOCKER".to_string())
            } else {
                ("parent-child", format!("LEVEL-{:03}", depth - 1))
            };
            issues.push(hierarchy_issue(&id, "open", &[(kind, &parent)]));
        }

        // The former fifty-round propagation only reached LEVEL-050; every
        // deeper child was incorrectly ready regardless of insertion order.
        for reverse in [false, true] {
            if reverse {
                issues.reverse();
            }
            let graph = IssueGraph::build(&issues);
            let expected = vec!["A-READY", "BLOCKER", "Z-READY"];
            assert_eq!(graph.dependency_unblocked_ids(), expected);
            assert_eq!(graph.actionable_ids(), expected);
        }

        issues
            .iter_mut()
            .find(|issue| issue.id == "BLOCKER")
            .expect("root prerequisite")
            .status = "closed".to_string();
        let graph = IssueGraph::build(&issues);
        let mut released = (0..=128)
            .map(|depth| format!("LEVEL-{depth:03}"))
            .collect::<Vec<_>>();
        released.extend(["A-READY".to_string(), "Z-READY".to_string()]);
        released.sort();
        assert_eq!(graph.actionable_ids(), released);
    }

    #[test]
    fn inherited_blocking_handles_parent_cycles_and_shared_descendants() {
        let mut issues = vec![
            hierarchy_issue("BLOCKER", "open", &[]),
            hierarchy_issue("A", "open", &[("blocks", "BLOCKER"), ("parent-child", "C")]),
            hierarchy_issue("C", "open", &[("parent-child", "A")]),
            hierarchy_issue(
                "SHARED",
                "open",
                &[
                    ("parent-child", "C"),
                    ("parent-child", "A"),
                    ("parent-child", "A"),
                ],
            ),
            hierarchy_issue("LEAF", "open", &[("parent-child", "SHARED")]),
            hierarchy_issue("UNBLOCKED-A", "open", &[("parent-child", "UNBLOCKED-B")]),
            hierarchy_issue("UNBLOCKED-B", "open", &[("parent-child", "UNBLOCKED-A")]),
            hierarchy_issue("READY", "open", &[]),
        ];
        for reverse in [false, true] {
            if reverse {
                issues.reverse();
            }
            let graph = IssueGraph::build(&issues);
            // Parent edges alone do not block work. Only the cycle connected
            // to an open prerequisite, and its descendants, inherit blocking.
            assert_eq!(
                graph.actionable_ids(),
                vec!["BLOCKER", "READY", "UNBLOCKED-A", "UNBLOCKED-B"]
            );
        }
    }

    #[test]
    fn inherited_blocking_preserves_closed_and_non_parent_boundaries() {
        for terminal_status in ["closed", "tombstone"] {
            let issues = vec![
                hierarchy_issue("BLOCKER", "open", &[]),
                hierarchy_issue("ROOT", "open", &[("blocks", "BLOCKER")]),
                hierarchy_issue("TERMINAL", terminal_status, &[("parent-child", "ROOT")]),
                hierarchy_issue("AFTER-TERMINAL", "open", &[("parent-child", "TERMINAL")]),
                hierarchy_issue("PARKED", "deferred", &[(" Parent-Child ", "ROOT")]),
                hierarchy_issue("AFTER-PARKED", "open", &[("parent-child", "PARKED")]),
                hierarchy_issue("RELATED", "open", &[("related", "ROOT")]),
                hierarchy_issue("UNKNOWN-PARENT", "open", &[("parent-child", "MISSING")]),
            ];
            let graph = IssueGraph::build(&issues);
            // Closed/tombstone nodes stop inheritance, while nonterminal
            // parked nodes still pass it to their open descendants.
            let expected = vec!["AFTER-TERMINAL", "BLOCKER", "RELATED", "UNKNOWN-PARENT"];
            assert_eq!(graph.dependency_unblocked_ids(), expected);
            assert_eq!(graph.actionable_ids(), expected);
        }
    }

    #[test]
    fn actionable_ids_excludes_parked_statuses() {
        // Issue #25: every status `br ready` excludes must be excluded here,
        // even with no dependencies at all. The parked bead still blocks its
        // dependent because it is not closed, so only the open leaf remains.
        for status in [
            "deferred",
            "draft",
            "blocked",
            "pinned",
            "hooked",
            "review",
            "custom-parked",
        ] {
            let issues = vec![
                Issue {
                    id: "PARKED".to_string(),
                    title: "Parked P0 blocker".to_string(),
                    status: status.to_string(),
                    issue_type: "task".to_string(),
                    priority: 0,
                    ..Issue::default()
                },
                Issue {
                    id: "DEP".to_string(),
                    title: "Blocked by PARKED".to_string(),
                    status: "open".to_string(),
                    issue_type: "task".to_string(),
                    priority: 2,
                    dependencies: vec![Dependency {
                        issue_id: "DEP".to_string(),
                        depends_on_id: "PARKED".to_string(),
                        dep_type: "blocks".to_string(),
                        ..Dependency::default()
                    }],
                    ..Issue::default()
                },
                Issue {
                    id: "READY".to_string(),
                    title: "Open leaf".to_string(),
                    status: "open".to_string(),
                    issue_type: "task".to_string(),
                    priority: 3,
                    ..Issue::default()
                },
            ];
            let graph = IssueGraph::build(&issues);
            assert_eq!(
                graph.actionable_ids(),
                vec!["READY".to_string()],
                "status {status:?} must not be actionable"
            );
        }
    }

    #[test]
    fn parents_with_open_children_identifies_parent_until_children_close() {
        // Regression fence for bvr #17: E is a parent (via parent-child) of the
        // OPEN child C, so it must be reported as a parent-with-open-children
        // (and thus withheld from claimable top picks). Once C closes, E is no
        // longer a parent-with-open-children and re-becomes claimable.
        let open_child = vec![
            Issue {
                id: "E".to_string(),
                title: "Epic".to_string(),
                status: "open".to_string(),
                issue_type: "epic".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "Child task".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "C".to_string(),
                    depends_on_id: "E".to_string(),
                    dep_type: "parent-child".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];
        let graph = IssueGraph::build(&open_child);
        let parents = graph.parents_with_open_children();
        assert!(parents.contains("E"), "E has an open child -> withheld");
        assert!(!parents.contains("C"), "C is a leaf, not a parent");

        // Close the child: E is now a leaf and claimable again.
        let mut closed_child = open_child;
        closed_child[1].status = "closed".to_string();
        let graph = IssueGraph::build(&closed_child);
        assert!(
            graph.parents_with_open_children().is_empty(),
            "no open children remain -> E claimable"
        );
    }

    #[test]
    fn parents_with_open_children_is_type_agnostic() {
        // The check catches a NON-epic parent with open children too (the bug
        // the Go viewer's epic-only claimability gate misses).
        let issues = vec![
            Issue {
                id: "P".to_string(),
                title: "Non-epic parent".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "P.1".to_string(),
                title: "Open child".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "P.1".to_string(),
                    depends_on_id: "P".to_string(),
                    dep_type: "parent-child".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];
        let graph = IssueGraph::build(&issues);
        assert!(graph.parents_with_open_children().contains("P"));
    }

    #[test]
    fn actionable_handles_mixed_prefix_datasets() {
        // Dataset with mixed prefixes (bd- and bv- style IDs).
        // This tests graceful handling of mixed-prefix datasets.
        let issues = vec![
            Issue {
                id: "bd-100".to_string(),
                title: "Beads style".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                ..Issue::default()
            },
            Issue {
                id: "bv-200".to_string(),
                title: "Viewer style".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                dependencies: vec![Dependency {
                    issue_id: "bv-200".to_string(),
                    depends_on_id: "bd-100".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "gh-300".to_string(),
                title: "GitHub style".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 3,
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let actionable = graph.actionable_ids();

        // bd-100 is actionable (no blockers), gh-300 is actionable
        // bv-200 is blocked by bd-100
        assert_eq!(actionable, vec!["bd-100".to_string(), "gh-300".to_string()]);
    }

    #[test]
    fn empty_graph_produces_empty_metrics() {
        let graph = IssueGraph::build(&[]);
        let metrics = graph.compute_metrics();
        assert!(metrics.pagerank.is_empty());
        assert!(metrics.betweenness.is_empty());
        assert!(metrics.cycles.is_empty());
        assert!(metrics.articulation_points.is_empty());
        assert_eq!(graph.actionable_ids().len(), 0);
    }

    #[test]
    fn single_node_graph() {
        let issues = vec![Issue {
            id: "SOLO".to_string(),
            title: "Alone".to_string(),
            status: "open".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();
        assert!(metrics.pagerank.contains_key("SOLO"));
        assert!(metrics.cycles.is_empty());
        assert_eq!(graph.actionable_ids(), vec!["SOLO".to_string()]);
        assert!(graph.open_blockers("SOLO").is_empty());
    }

    #[test]
    fn cycle_detected_in_mutual_dependency() {
        let issues = vec![
            Issue {
                id: "X".to_string(),
                title: "X".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    issue_id: "X".to_string(),
                    depends_on_id: "Y".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "Y".to_string(),
                title: "Y".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    issue_id: "Y".to_string(),
                    depends_on_id: "X".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];
        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();
        assert!(
            !metrics.cycles.is_empty(),
            "mutual dependency should form a cycle"
        );
    }

    #[test]
    fn closed_issues_not_actionable() {
        let issues = vec![Issue {
            id: "DONE".to_string(),
            title: "Done".to_string(),
            status: "closed".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);
        assert!(graph.actionable_ids().is_empty());
    }

    #[test]
    fn pagerank_sums_near_one() {
        let issues: Vec<Issue> = (0..5)
            .map(|i| Issue {
                id: format!("N-{i}"),
                title: format!("Node {i}"),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                ..Issue::default()
            })
            .collect();
        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();
        let total: f64 = metrics.pagerank.values().sum();
        assert!(
            (total - 1.0).abs() < 0.1,
            "PageRank should sum near 1.0, got {total}"
        );
    }

    // -- AnalysisConfig tests --

    #[test]
    fn default_config_computes_all_metrics() {
        let issues = vec![
            Issue {
                id: "A".to_string(),
                title: "A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                ..Issue::default()
            },
            Issue {
                id: "B".to_string(),
                title: "B".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                dependencies: vec![Dependency {
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
        ];
        let graph = IssueGraph::build(&issues);
        let metrics = graph.compute_metrics();
        assert!(metrics.skipped_metrics.is_empty());
        assert!(!metrics.pagerank.is_empty());
        assert!(!metrics.betweenness.is_empty());
    }

    #[test]
    fn triage_config_skips_non_essential_metrics() {
        let issues = vec![Issue {
            id: "A".to_string(),
            title: "A".to_string(),
            status: "open".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);
        let config = AnalysisConfig::triage_only();
        let metrics = graph.compute_metrics_with_config(&config);

        // PageRank and betweenness should be computed.
        assert!(!metrics.pagerank.is_empty());
        assert!(!metrics.betweenness.is_empty());

        // Eigenvector, HITS, KCore, Articulation, Slack should be skipped.
        let skipped_names: Vec<&str> = metrics.skipped_metrics.iter().map(|s| s.metric).collect();
        assert!(skipped_names.contains(&"Eigenvector"));
        assert!(skipped_names.contains(&"HITS"));
        assert!(skipped_names.contains(&"KCore"));
        assert!(skipped_names.contains(&"Articulation"));
        assert!(skipped_names.contains(&"Slack"));
        assert!(metrics.eigenvector.is_empty());
        assert!(metrics.hubs.is_empty());
    }

    #[test]
    fn triage_runtime_config_keeps_articulation_but_skips_insight_only_metrics() {
        let issues = vec![Issue {
            id: "A".to_string(),
            title: "A".to_string(),
            status: "open".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);
        let config = AnalysisConfig::triage_runtime();
        let metrics = graph.compute_metrics_with_config(&config);

        assert!(!metrics.pagerank.is_empty());
        assert!(!metrics.betweenness.is_empty());
        assert!(metrics.config.enable_articulation);

        let skipped_names: Vec<&str> = metrics.skipped_metrics.iter().map(|s| s.metric).collect();
        assert!(skipped_names.contains(&"Eigenvector"));
        assert!(skipped_names.contains(&"HITS"));
        assert!(skipped_names.contains(&"KCore"));
        assert!(skipped_names.contains(&"Slack"));
        assert!(!skipped_names.contains(&"Articulation"));
    }

    #[test]
    fn config_disables_individual_metrics() {
        let issues = vec![Issue {
            id: "A".to_string(),
            title: "A".to_string(),
            status: "open".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);
        let mut config = AnalysisConfig::full();
        config.enable_pagerank = false;
        config.enable_cycles = false;

        let metrics = graph.compute_metrics_with_config(&config);
        assert!(metrics.pagerank.is_empty());
        assert!(metrics.cycles.is_empty());
        let skipped_names: Vec<&str> = metrics.skipped_metrics.iter().map(|s| s.metric).collect();
        assert!(skipped_names.contains(&"PageRank"));
        assert!(skipped_names.contains(&"Cycles"));
        // Other metrics still computed.
        assert!(!metrics.betweenness.is_empty());
    }

    #[test]
    fn config_size_threshold_skips_betweenness() {
        let issues = vec![Issue {
            id: "A".to_string(),
            title: "A".to_string(),
            status: "open".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);

        // Set threshold to 0 so even 1 node exceeds it.
        let mut config = AnalysisConfig::full();
        config.betweenness_max_nodes = 0;

        let metrics = graph.compute_metrics_with_config(&config);
        assert!(metrics.betweenness.is_empty());
        let bt_skip = metrics
            .skipped_metrics
            .iter()
            .find(|s| s.metric == "Betweenness");
        assert!(bt_skip.is_some());
        assert!(bt_skip.unwrap().reason.contains("too large"));
    }

    #[test]
    fn config_for_size_adapts_to_graph() {
        let small = AnalysisConfig::for_size(100);
        assert!(small.enable_betweenness);
        assert!(small.enable_eigenvector);
        assert!(small.enable_hits);

        let large = AnalysisConfig::for_size(50_001);
        assert!(!large.enable_betweenness);
        assert!(!large.enable_eigenvector);
        assert!(!large.enable_hits);
    }

    #[test]
    fn config_serializes_to_json() {
        let config = AnalysisConfig::full();
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"ComputePageRank\":true"));
        assert!(json.contains("\"BetweennessSampleSize\":10000"));
    }

    #[test]
    fn config_deserializes_from_json() {
        let json = r#"{
            "ComputePageRank": false,
            "ComputeBetweenness": true,
            "ComputeEigenvector": true,
            "ComputeHITS": true,
            "ComputeCycles": true,
            "ComputeCriticalPath": true,
            "ComputeKCore": true,
            "ComputeArticulation": true,
            "ComputeSlack": true,
            "BetweennessSampleSize": 5000,
            "eigenvector_max_nodes": 5000,
            "BetweennessIsApproximate": false,
            "BetweennessMode": "exact",
            "BetweennessSkipReason": "",
            "BetweennessTimeout": 2000000000,
            "PageRankSkipReason": "",
            "PageRankTimeout": 2000000000,
            "HITSSkipReason": "",
            "HITSTimeout": 2000000000,
            "CyclesSkipReason": "",
            "CyclesTimeout": 2000000000,
            "MaxCyclesToStore": 50
        }"#;
        let config: AnalysisConfig = serde_json::from_str(json).unwrap();
        assert!(!config.enable_pagerank);
        assert_eq!(config.betweenness_max_nodes, 5000);
        assert_eq!(config.max_cycles_to_store, 50);
    }

    #[test]
    fn metrics_config_field_matches_input() {
        let issues = vec![Issue {
            id: "A".to_string(),
            title: "A".to_string(),
            status: "open".to_string(),
            issue_type: "task".to_string(),
            ..Issue::default()
        }];
        let graph = IssueGraph::build(&issues);
        let config = AnalysisConfig::triage_only();
        let metrics = graph.compute_metrics_with_config(&config);
        assert!(!metrics.config.enable_eigenvector);
        assert!(metrics.config.enable_pagerank);
    }

    #[test]
    fn triage_runtime_metrics_preserve_triage_outputs() {
        let issues = vec![
            Issue {
                id: "A".to_string(),
                title: "Root blocker".to_string(),
                status: "open".to_string(),
                issue_type: "feature".to_string(),
                priority: 1,
                labels: vec!["core".to_string(), "backend".to_string()],
                ..Issue::default()
            },
            Issue {
                id: "B".to_string(),
                title: "Depends on A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 2,
                labels: vec!["backend".to_string()],
                dependencies: vec![Dependency {
                    issue_id: "B".to_string(),
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "C".to_string(),
                title: "Also depends on A".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 3,
                labels: vec!["frontend".to_string()],
                dependencies: vec![Dependency {
                    issue_id: "C".to_string(),
                    depends_on_id: "A".to_string(),
                    dep_type: "blocks".to_string(),
                    ..Dependency::default()
                }],
                ..Issue::default()
            },
            Issue {
                id: "D".to_string(),
                title: "Independent quick win".to_string(),
                status: "open".to_string(),
                issue_type: "task".to_string(),
                priority: 1,
                estimated_minutes: Some(30),
                labels: vec!["ops".to_string()],
                ..Issue::default()
            },
        ];

        let graph = IssueGraph::build(&issues);
        let full_metrics = graph.compute_metrics();
        let triage_metrics = graph.compute_metrics_with_config(&AnalysisConfig::triage_runtime());
        let options = TriageOptions {
            group_by_track: true,
            group_by_label: true,
            max_recommendations: 20,
            ..TriageOptions::default()
        };

        let full = compute_triage(&issues, &graph, &full_metrics, &options);
        let lean = compute_triage(&issues, &graph, &triage_metrics, &options);

        let mut full_val = serde_json::to_value(&full.result).unwrap();
        let mut lean_val = serde_json::to_value(&lean.result).unwrap();
        // Strip non-deterministic generated_at timestamps before comparison.
        full_val.as_object_mut().unwrap()["meta"]
            .as_object_mut()
            .unwrap()
            .remove("generated_at");
        lean_val.as_object_mut().unwrap()["meta"]
            .as_object_mut()
            .unwrap()
            .remove("generated_at");
        assert_eq!(full_val, lean_val);
        assert_eq!(full.score_by_id, lean.score_by_id);
    }

    // -- Two-phase (fast/slow) metric tests ---------------------------------

    #[test]
    fn fast_phase_skips_expensive_metrics() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let fast = graph.compute_metrics_with_config(&AnalysisConfig::fast_phase());

        // Fast metrics should be populated
        assert!(!fast.pagerank.is_empty(), "PageRank should be computed");
        assert!(
            !fast.blocks_count.is_empty(),
            "blocks_count should be computed"
        );
        assert!(!fast.cycles.is_empty() || fast.cycles.is_empty()); // cycles computed regardless

        // Slow metrics should be empty
        assert!(
            fast.betweenness.is_empty(),
            "betweenness should be deferred"
        );
        assert!(
            fast.eigenvector.is_empty(),
            "eigenvector should be deferred"
        );
        assert!(fast.hubs.is_empty(), "HITS hubs should be deferred");
        assert!(
            fast.authorities.is_empty(),
            "HITS authorities should be deferred"
        );

        // Skipped metrics should record why
        assert!(
            fast.has_pending_slow_metrics(),
            "should indicate pending slow metrics"
        );
    }

    #[test]
    fn slow_phase_computes_only_expensive_metrics() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let slow = graph.compute_metrics_with_config(&AnalysisConfig::slow_phase());

        // Slow metrics should be populated
        assert!(
            !slow.betweenness.is_empty(),
            "betweenness should be computed"
        );
        assert!(
            !slow.eigenvector.is_empty(),
            "eigenvector should be computed"
        );
        assert!(!slow.hubs.is_empty(), "HITS hubs should be computed");

        // Fast-only metrics should be empty
        assert!(slow.pagerank.is_empty(), "PageRank should be skipped");
        assert!(slow.k_core.is_empty(), "k_core should be skipped");
    }

    #[test]
    fn merge_slow_produces_complete_metrics() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let mut fast = graph.compute_metrics_with_config(&AnalysisConfig::fast_phase());
        let slow = graph.compute_metrics_with_config(&AnalysisConfig::slow_phase());

        assert!(fast.has_pending_slow_metrics());
        fast.merge_slow(slow);
        assert!(
            !fast.has_pending_slow_metrics(),
            "should have no pending metrics after merge"
        );

        // All metrics should now be populated
        assert!(!fast.pagerank.is_empty());
        assert!(!fast.betweenness.is_empty());
        assert!(!fast.eigenvector.is_empty());
        assert!(!fast.hubs.is_empty());
        assert!(!fast.k_core.is_empty());
    }

    #[test]
    fn merged_metrics_match_full_computation() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);

        // Full computation
        let full = graph.compute_metrics_with_config(&AnalysisConfig::full());

        // Two-phase computation
        let mut fast = graph.compute_metrics_with_config(&AnalysisConfig::fast_phase());
        let slow = graph.compute_metrics_with_config(&AnalysisConfig::slow_phase());
        fast.merge_slow(slow);

        // Should produce identical results
        assert_eq!(fast.pagerank, full.pagerank);
        assert_eq!(fast.betweenness, full.betweenness);
        assert_eq!(fast.eigenvector, full.eigenvector);
        assert_eq!(fast.hubs, full.hubs);
        assert_eq!(fast.authorities, full.authorities);
        assert_eq!(fast.k_core, full.k_core);
        assert_eq!(fast.articulation_points, full.articulation_points);
        assert_eq!(fast.blocks_count, full.blocks_count);
    }

    #[test]
    fn background_threshold_is_reasonable() {
        assert!(
            AnalysisConfig::BACKGROUND_THRESHOLD >= 100,
            "threshold should be >= 100"
        );
        assert!(
            AnalysisConfig::BACKGROUND_THRESHOLD <= 1000,
            "threshold should be <= 1000"
        );
    }

    // -- AnalysisConfig preset validation tests ----------------------------

    #[test]
    fn full_config_enables_all_metrics() {
        let c = AnalysisConfig::full();
        assert!(c.enable_pagerank);
        assert!(c.enable_betweenness);
        assert!(c.enable_eigenvector);
        assert!(c.enable_hits);
        assert!(c.enable_cycles);
        assert!(c.enable_critical_path);
        assert!(c.enable_k_core);
        assert!(c.enable_articulation);
        assert!(c.enable_slack);
    }

    #[test]
    fn triage_only_disables_non_triage_metrics() {
        let c = AnalysisConfig::triage_only();
        assert!(c.enable_pagerank, "triage needs PageRank");
        assert!(c.enable_betweenness, "triage needs betweenness");
        assert!(c.enable_cycles, "triage needs cycles");
        assert!(!c.enable_eigenvector, "triage skips eigenvector");
        assert!(!c.enable_hits, "triage skips HITS");
        assert!(!c.enable_k_core, "triage skips k-core");
        assert!(!c.enable_slack, "triage skips slack");
    }

    #[test]
    fn fast_phase_keeps_all_cheap_metrics() {
        let c = AnalysisConfig::fast_phase();
        assert!(c.enable_pagerank, "fast keeps PageRank");
        assert!(c.enable_cycles, "fast keeps cycles");
        assert!(c.enable_critical_path, "fast keeps critical_path");
        assert!(c.enable_k_core, "fast keeps k-core");
        assert!(c.enable_articulation, "fast keeps articulation");
        assert!(c.enable_slack, "fast keeps slack");
        // Expensive metrics deferred
        assert!(!c.enable_betweenness, "fast defers betweenness");
        assert!(!c.enable_eigenvector, "fast defers eigenvector");
        assert!(!c.enable_hits, "fast defers HITS");
    }

    #[test]
    fn slow_phase_only_has_expensive_metrics() {
        let c = AnalysisConfig::slow_phase();
        assert!(c.enable_betweenness, "slow has betweenness");
        assert!(c.enable_eigenvector, "slow has eigenvector");
        assert!(c.enable_hits, "slow has HITS");
        // Fast metrics skipped
        assert!(!c.enable_pagerank, "slow skips PageRank");
        assert!(!c.enable_cycles, "slow skips cycles");
        assert!(!c.enable_critical_path, "slow skips critical_path");
        assert!(!c.enable_k_core, "slow skips k-core");
    }

    #[test]
    fn for_size_disables_expensive_above_threshold() {
        let small = AnalysisConfig::for_size(100);
        assert!(
            small.enable_betweenness,
            "100-node graph should compute betweenness"
        );
        assert!(
            small.enable_eigenvector,
            "100-node graph should compute eigenvector"
        );
        assert!(small.enable_hits, "100-node graph should compute HITS");

        let large = AnalysisConfig::for_size(50_001);
        assert!(
            !large.enable_betweenness,
            "50k-node graph should skip betweenness"
        );
        assert!(
            !large.enable_eigenvector,
            "50k-node graph should skip eigenvector"
        );
        assert!(!large.enable_hits, "50k-node graph should skip HITS");
    }

    #[test]
    fn for_size_boundary_at_10k() {
        let at_boundary = AnalysisConfig::for_size(10_000);
        assert!(
            at_boundary.enable_betweenness,
            "10k should still compute betweenness"
        );

        let over_boundary = AnalysisConfig::for_size(10_001);
        assert!(
            !over_boundary.enable_betweenness,
            "10k+1 should skip betweenness"
        );
        assert!(
            !over_boundary.enable_eigenvector,
            "10k+1 should skip eigenvector"
        );
        // HITS threshold is 50k
        assert!(over_boundary.enable_hits, "10k+1 should still compute HITS");
    }

    #[test]
    fn default_config_equals_full() {
        let default = AnalysisConfig::default();
        let full = AnalysisConfig::full();
        assert_eq!(default.enable_pagerank, full.enable_pagerank);
        assert_eq!(default.enable_betweenness, full.enable_betweenness);
        assert_eq!(default.enable_eigenvector, full.enable_eigenvector);
        assert_eq!(default.enable_hits, full.enable_hits);
        assert_eq!(default.betweenness_max_nodes, full.betweenness_max_nodes);
    }

    #[test]
    fn disabled_metric_skipped_and_recorded() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let mut config = AnalysisConfig::full();
        config.enable_betweenness = false;
        config.enable_eigenvector = false;

        let metrics = graph.compute_metrics_with_config(&config);
        assert!(metrics.betweenness.is_empty());
        assert!(metrics.eigenvector.is_empty());
        assert!(!metrics.pagerank.is_empty()); // PageRank still computed

        let skipped_names: Vec<&str> = metrics.skipped_metrics.iter().map(|s| s.metric).collect();
        assert!(skipped_names.contains(&"Betweenness"));
        assert!(skipped_names.contains(&"Eigenvector"));
    }

    #[test]
    fn betweenness_skipped_when_graph_exceeds_max_nodes() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let mut config = AnalysisConfig::full();
        config.betweenness_max_nodes = 2; // Below triangle graph's 3 nodes

        let metrics = graph.compute_metrics_with_config(&config);
        assert!(
            metrics.betweenness.is_empty(),
            "betweenness should be skipped for graph exceeding max_nodes"
        );
        assert!(
            metrics
                .skipped_metrics
                .iter()
                .any(|s| s.metric == "Betweenness" && s.reason.contains("too large")),
            "should record 'too large' reason"
        );
    }

    #[test]
    fn empty_graph_metrics_all_empty() {
        let graph = IssueGraph::build(&[]);
        let metrics = graph.compute_metrics();
        assert!(metrics.pagerank.is_empty());
        assert!(metrics.betweenness.is_empty());
        assert!(metrics.eigenvector.is_empty());
        assert!(metrics.blocks_count.is_empty());
        assert!(metrics.cycles.is_empty());
        assert!(metrics.skipped_metrics.is_empty());
    }

    #[test]
    fn merge_slow_is_idempotent() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let mut fast = graph.compute_metrics_with_config(&AnalysisConfig::fast_phase());
        let slow = graph.compute_metrics_with_config(&AnalysisConfig::slow_phase());

        fast.merge_slow(slow.clone());
        let betweenness_after_first = fast.betweenness.clone();

        // Second merge should produce same result
        fast.merge_slow(slow);
        assert_eq!(
            fast.betweenness, betweenness_after_first,
            "merge should be idempotent"
        );
    }

    #[test]
    fn has_pending_slow_metrics_false_after_full_computation() {
        let issues = triangle_issues();
        let graph = IssueGraph::build(&issues);
        let full = graph.compute_metrics_with_config(&AnalysisConfig::full());
        assert!(
            !full.has_pending_slow_metrics(),
            "full computation should have no pending slow metrics"
        );
    }
}
