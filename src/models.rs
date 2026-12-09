use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimSpec {
    pub key: String,
    pub name: String,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub robot_platform: String,
    pub bench_version: String,
    pub core_count: usize,
    pub ext_count: usize,
    pub hidden_count: usize,
    pub dim_labels: Vec<DimSpec>,
    pub gate_labels: Vec<String>,
    pub description: String,
    pub sort_order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateStatus {
    pub pass: bool,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Submission {
    pub id: String,
    pub track_id: String,
    pub name: String,
    pub version: String,
    pub sub_track: String,
    pub robot: String,
    pub author: String,
    pub parent_id: Option<String>,
    pub git_commit: String,
    pub notes: String,
    pub submit_mode: String,
    pub tier: String,
    pub total_score: f64,
    pub public_score: f64,
    pub hidden_score: f64,
    pub capability_score: f64,
    pub safety_score: f64,
    pub elo_rating: f64,
    pub elo_matches: usize,
    pub elo_wins: usize,
    pub pass_count: usize,
    pub total_scenarios: usize,
    pub infer_ms: f64,
    pub peak_power_w: f64,
    pub peak_regen_w: f64,
    pub peak_torque_nm: f64,
    pub flip_rate_pct: f64,
    pub dims: BTreeMap<String, f64>,
    pub gates: BTreeMap<String, GateStatus>,
    pub metrics: BTreeMap<String, String>,
    pub video_url: String,
    pub compare_video_url: String,
    pub package_sha256: String,
    pub package_path: String,
    pub is_latest: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioResult {
    pub submission_id: String,
    pub track_id: String,
    pub scenario_id: String,
    pub suite_code: String,
    pub suite_name: String,
    pub title: String,
    pub status: String, // PASS / WARN / FAIL
    pub score: f64,
    pub metrics: serde_json::Value,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaVote {
    pub id: u64,
    pub track_id: String,
    pub model_a_id: String,
    pub model_b_id: String,
    pub winner: String, // A / B / TIE / BOTH_BAD
    pub voter: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealWorldTest {
    pub id: u64,
    pub submission_id: String,
    pub tester: String,
    pub venue: String,
    pub harness_mode: String,
    pub outcome: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobLog {
    pub time: String,
    pub msg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalJob {
    pub id: String,
    pub track_id: String,
    pub name: String,
    pub version: String,
    pub sub_track: String,
    pub author: String,
    pub parent_id: Option<String>,
    pub notes: String,
    pub filename: String,
    pub file_size: u64,
    pub sha256: String,
    pub status: String,
    pub progress: u8,
    pub stage_label: String,
    pub logs: Vec<JobLog>,
    pub submission_id: Option<String>,
    pub error_msg: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordItem {
    pub id: u64,
    pub track_id: String,
    pub submission_id: String,
    pub author: String,
    pub headline: String,
    pub delta_text: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryItem {
    pub id: String,
    pub title: String,
    pub group: String,
    pub desc: String,
    pub thumb_url: String,
    pub glb_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BenchStore {
    pub tracks: Vec<Track>,
    pub submissions: Vec<Submission>,
    pub scenario_results: Vec<ScenarioResult>,
    pub arena_votes: Vec<ArenaVote>,
    pub real_world_tests: Vec<RealWorldTest>,
    pub eval_jobs: Vec<EvalJob>,
    pub records_feed: Vec<RecordItem>,
    pub webhook_url: String,
    pub next_id: u64,
}

impl BenchStore {
    pub fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}
