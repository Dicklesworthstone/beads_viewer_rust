use std::fs;
use std::path::Path;

use assert_cmd::Command;
use serde_json::Value;

fn run_bvr_json(beads_file: &Path, flags: &[&str]) -> Value {
    let bvr_bin = std::env::var("CARGO_BIN_EXE_bvr").expect("CARGO_BIN_EXE_bvr env var");
    let mut command = Command::new(bvr_bin);
    command.arg("--beads-file").arg(beads_file);
    command.args(flags);
    let output = command.assert().success().get_output().stdout.clone();
    serde_json::from_slice(&output).expect("valid JSON output")
}

fn write_three_task_snapshot(path: &Path, b_status: &str, c_status: &str) {
    let content = format!(
        concat!(
            "{{\"id\":\"B\",\"title\":\"B\",\"issue_type\":\"task\",\"priority\":1,\"status\":\"{b}\"}}\n",
            "{{\"id\":\"C\",\"title\":\"C\",\"issue_type\":\"task\",\"priority\":1,\"status\":\"{c}\"}}\n",
            "{{\"id\":\"X\",\"title\":\"X\",\"issue_type\":\"task\",\"priority\":1,\"status\":\"open\",",
            "\"dependencies\":[",
            "{{\"issue_id\":\"X\",\"depends_on_id\":\"B\",\"type\":\"blocks\"}},",
            "{{\"issue_id\":\"X\",\"depends_on_id\":\"C\",\"type\":\"blocks\"}}",
            "]}}\n"
        ),
        b = b_status,
        c = c_status
    );
    fs::write(path, content).expect("write snapshot JSONL");
}

fn plan_item_unblocks(plan_json: &Value, item_id: &str) -> Vec<String> {
    plan_json["plan"]["tracks"]
        .as_array()
        .expect("tracks array")
        .iter()
        .flat_map(|track| track["items"].as_array().expect("items array"))
        .find(|item| item["id"].as_str() == Some(item_id))
        .expect("target item present in plan")["unblocks"]
        .as_array()
        .expect("unblocks array")
        .iter()
        .map(|v| v.as_str().expect("string id").to_string())
        .collect()
}

fn plan_item_ids(plan_json: &Value) -> Vec<String> {
    let mut ids: Vec<String> = plan_json["plan"]["tracks"]
        .as_array()
        .expect("tracks array")
        .iter()
        .flat_map(|track| track["items"].as_array().expect("items array"))
        .map(|item| item["id"].as_str().expect("string id").to_string())
        .collect();
    ids.sort();
    ids
}

fn insights_direct_unblocks(insights_json: &Value, issue_id: &str) -> Vec<String> {
    insights_json["top_what_ifs"]
        .as_array()
        .expect("top_what_ifs array")
        .iter()
        .find(|entry| entry["issue_id"].as_str() == Some(issue_id))
        .map(|entry| {
            entry["direct_unblocks"]
                .as_array()
                .expect("direct_unblocks array")
                .iter()
                .map(|v| v.as_str().expect("string id").to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn robot_plan_unblocks_agrees_with_insights_and_actual_post_close_plan_gh41() {
    let temp = tempfile::tempdir().expect("tempdir");

    for (c_status, expected_b_unblocks) in [
        ("open", Vec::<String>::new()),
        ("closed", vec!["X".to_string()]),
    ] {
        let before_file = temp.path().join(format!("before_c_{c_status}.jsonl"));
        let after_file = temp.path().join(format!("after_c_{c_status}.jsonl"));
        write_three_task_snapshot(&before_file, "open", c_status);
        write_three_task_snapshot(&after_file, "closed", c_status);

        let plan_before = run_bvr_json(&before_file, &["--robot-plan", "--format", "json"]);
        let insights_before = run_bvr_json(&before_file, &["--robot-insights", "--format", "json"]);
        let plan_after = run_bvr_json(&after_file, &["--robot-plan", "--format", "json"]);

        let b_plan_unblocks = plan_item_unblocks(&plan_before, "B");
        let b_insights_unblocks = insights_direct_unblocks(&insights_before, "B");

        let before_ids = plan_item_ids(&plan_before);
        let after_ids = plan_item_ids(&plan_after);
        let new_ids_after_closing_b: Vec<String> = after_ids
            .into_iter()
            .filter(|id| !before_ids.contains(id))
            .collect();

        assert_eq!(
            b_plan_unblocks, expected_b_unblocks,
            "with C {c_status}, --robot-plan B.unblocks must match single-step readiness"
        );
        assert_eq!(
            b_plan_unblocks, b_insights_unblocks,
            "with C {c_status}, --robot-plan B.unblocks must match --robot-insights direct_unblocks"
        );
        assert_eq!(
            b_plan_unblocks, new_ids_after_closing_b,
            "with C {c_status}, --robot-plan B.unblocks must match actual new IDs in plan after closing B"
        );
    }
}
