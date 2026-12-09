mod elo;
mod evaluator;
mod models;
mod store;

use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use elo::recompute_elo;
use evaluator::{now_hms, now_ymdhm, run_eval_job, sha256_bytes};
use models::{ArenaVote, BenchStore, EvalJob, GalleryItem, JobLog, RealWorldTest, Submission};
use rand::seq::IndexedRandom;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};
use store::{load_gallery_3d, load_or_seed, save_snapshot, AppPaths};
use tokio::sync::RwLock;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    store: Arc<RwLock<BenchStore>>,
    paths: AppPaths,
    gallery_3d: Arc<Vec<GalleryItem>>,
    worker_token: String,
}

#[derive(Deserialize)]
struct LeaderboardQuery {
    #[serde(default = "default_all")]
    track_id: String,
    #[serde(default = "default_all")]
    robot: String,
    #[serde(default = "default_all")]
    sub_track: String,
    #[serde(default = "default_all")]
    tier: String,
    #[serde(default = "default_sort")]
    sort_by: String,
    #[serde(default)]
    search: String,
}

#[derive(Deserialize)]
struct DiffQuery {
    base_id: String,
    cand_id: String,
}

#[derive(Deserialize)]
struct TrackOnlyQuery {
    #[serde(default = "default_loco")]
    track_id: String,
}

#[derive(Deserialize)]
struct ArenaQuery {
    #[serde(default = "default_all")]
    track_id: String,
}

#[derive(Deserialize)]
struct SuitesQuery {
    #[serde(default = "default_gaotai")]
    track_id: String,
    #[serde(default = "default_all")]
    suite: String,
    #[serde(default = "default_all")]
    status: String,
    #[serde(default)]
    search: String,
    #[serde(default)]
    model_id: String,
    #[serde(default = "default_page")]
    page: usize,
    #[serde(default = "default_page_size")]
    page_size: usize,
}

#[derive(Deserialize)]
struct JobsQuery {
    #[serde(default = "default_limit")]
    limit: usize,
}

#[derive(Deserialize)]
struct ArenaVoteIn {
    track_id: String,
    model_a_id: String,
    model_b_id: String,
    winner: String,
    #[serde(default = "default_voter")]
    voter: String,
}

#[derive(Deserialize)]
struct RealWorldTestIn {
    tester: String,
    venue: String,
    harness_mode: String,
    outcome: String,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
struct WebhookIn {
    webhook_url: String,
}

fn default_all() -> String { "all".into() }
fn default_sort() -> String { "total_score".into() }
fn default_loco() -> String { "locomotion".into() }
fn default_gaotai() -> String { "gaotai".into() }
fn default_voter() -> String { "研发成员".into() }
fn default_page() -> usize { 1 }
fn default_page_size() -> usize { 30 }
fn default_limit() -> usize { 25 }

fn api_err(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "detail": msg.into() }))).into_response()
}

async fn get_overview(State(st): State<AppState>) -> Json<Value> {
    let store = st.store.read().await;
    let mut tracks = store.tracks.clone();
    tracks.sort_by_key(|t| t.sort_order);

    let mut subs_by_track: HashMap<&str, Vec<&Submission>> = HashMap::new();
    for s in &store.submissions {
        subs_by_track.entry(s.track_id.as_str()).or_default().push(s);
    }
    for v in subs_by_track.values_mut() {
        v.sort_by(|a, b| b.total_score.total_cmp(&a.total_score));
    }

    let sub_by_id: HashMap<&str, &Submission> = store
        .submissions
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();

    let mut sota_ids: HashSet<String> = HashSet::new();
    let mut track_cards = Vec::new();
    for t in &tracks {
        let list = subs_by_track.get(t.id.as_str());
        let best = list.and_then(|v| v.first()).copied();
        let second = list.and_then(|v| v.get(1)).copied();
        let best_delta = best.and_then(|b| {
            b.parent_id
                .as_deref()
                .and_then(|pid| sub_by_id.get(pid))
                .map(|p| ((b.total_score - p.total_score) * 100.0).round() / 100.0)
        });
        if let Some(b) = best {
            sota_ids.insert(b.id.clone());
        }
        let l3_cnt = list.map(|v| v.iter().filter(|s| s.tier == "L3").count()).unwrap_or(0);
        let l2_cnt = list.map(|v| v.iter().filter(|s| s.tier == "L2").count()).unwrap_or(0);

        let mut card = serde_json::to_value(t).unwrap_or_default();
        if let Some(obj) = card.as_object_mut() {
            obj.insert("model_count".into(), json!(list.map(|v| v.len()).unwrap_or(0)));
            obj.insert("l3_count".into(), json!(l3_cnt));
            obj.insert("l2_count".into(), json!(l2_cnt));
            obj.insert("best_score".into(), json!(best.map(|b| b.total_score).unwrap_or(0.0)));
            obj.insert("best_model_id".into(), json!(best.map(|b| b.id.clone()).unwrap_or_default()));
            obj.insert("best_model_name".into(), json!(best.map(|b| b.name.clone()).unwrap_or_else(|| "—".into())));
            obj.insert("best_author".into(), json!(best.map(|b| b.author.clone()).unwrap_or_else(|| "—".into())));
            obj.insert("best_tier".into(), json!(best.map(|b| b.tier.clone()).unwrap_or_else(|| "FAIL".into())));
            obj.insert("best_video_url".into(), json!(best.map(|b| b.video_url.clone()).unwrap_or_default()));
            obj.insert("best_delta".into(), json!(best_delta));
            obj.insert("best_parent_id".into(), json!(best.and_then(|b| b.parent_id.clone())));
            obj.insert("second_model_id".into(), json!(second.map(|b| b.id.clone()).unwrap_or_default()));
            obj.insert("best_notes".into(), json!(best.map(|b| b.notes.clone()).unwrap_or_default()));
            obj.insert("best_elo".into(), json!(best.map(|b| b.elo_rating).unwrap_or(1500.0)));
        }
        track_cards.push(card);
    }

    // Contributor leaderboard
    #[derive(Default)]
    struct ContribAcc {
        submissions: usize,
        sota_count: usize,
        l3_count: usize,
        best_score: f64,
        score_sum: f64,
        tracks: HashSet<String>,
    }
    let mut cmap: HashMap<String, ContribAcc> = HashMap::new();
    for s in &store.submissions {
        let e = cmap.entry(s.author.clone()).or_default();
        e.submissions += 1;
        e.score_sum += s.total_score;
        if s.total_score > e.best_score {
            e.best_score = s.total_score;
        }
        e.tracks.insert(s.track_id.clone());
        if sota_ids.contains(&s.id) {
            e.sota_count += 1;
        }
        if s.tier == "L3" {
            e.l3_count += 1;
        }
    }
    let mut contributors: Vec<Value> = cmap
        .into_iter()
        .map(|(author, c)| {
            let avg = ((c.score_sum / c.submissions.max(1) as f64) * 100.0).round() / 100.0;
            let pts = (((c.sota_count as f64) * 120.0 + (c.l3_count as f64) * 60.0 + (c.submissions as f64) * 15.0 + avg) * 10.0).round() / 10.0;
            json!({
                "author": author,
                "submissions": c.submissions,
                "sota_count": c.sota_count,
                "l3_count": c.l3_count,
                "best_score": c.best_score,
                "avg_score": avg,
                "track_count": c.tracks.len(),
                "points": pts,
            })
        })
        .collect();
    contributors.sort_by(|a, b| {
        b["points"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&a["points"].as_f64().unwrap_or(0.0))
    });

    let mut records = store.records_feed.clone();
    records.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
    records.truncate(12);

    let active_jobs = store
        .eval_jobs
        .iter()
        .filter(|j| matches!(j.status.as_str(), "queued" | "preflight" | "smoke" | "evaluating" | "rendering"))
        .count();
    let total_scenarios: usize = store.tracks.iter().map(|t| t.core_count + t.ext_count + t.hidden_count).sum();

    // Overall champion spotlight
    let overall_best = store
        .submissions
        .iter()
        .max_by(|a, b| a.total_score.total_cmp(&b.total_score));

    Json(json!({
        "kpis": {
            "track_count": store.tracks.len(),
            "submission_count": store.submissions.len(),
            "l3_count": store.submissions.iter().filter(|s| s.tier == "L3").count(),
            "l2_plus_count": store.submissions.iter().filter(|s| matches!(s.tier.as_str(), "L2" | "L3")).count(),
            "arena_votes": store.arena_votes.len(),
            "real_tests": store.real_world_tests.len(),
            "active_jobs": active_jobs,
            "total_scenarios": total_scenarios,
        },
        "overall_champion": overall_best,
        "tracks": track_cards,
        "contributors": contributors,
        "records": records,
    }))
}

async fn get_leaderboard(
    State(st): State<AppState>,
    Query(q): Query<LeaderboardQuery>,
) -> Json<Value> {
    let store = st.store.read().await;
    let track_map: HashMap<&str, &models::Track> = store.tracks.iter().map(|t| (t.id.as_str(), t)).collect();
    let sub_map: HashMap<&str, &Submission> = store.submissions.iter().map(|s| (s.id.as_str(), s)).collect();

    let mut rt_map: HashMap<&str, Vec<&str>> = HashMap::new();
    for rt in store.real_world_tests.iter().rev() {
        rt_map.entry(rt.submission_id.as_str()).or_default().push(rt.outcome.as_str());
    }

    let search = q.search.trim().to_lowercase();
    let mut filtered: Vec<&Submission> = store
        .submissions
        .iter()
        .filter(|s| {
            if q.track_id != "all" && s.track_id != q.track_id { return false; }
            if q.robot != "all" && s.robot != q.robot { return false; }
            if q.sub_track != "all" && s.sub_track != q.sub_track { return false; }
            if q.tier != "all" && s.tier != q.tier { return false; }
            if !search.is_empty() {
                let hay = format!("{} {} {} {} {}", s.name, s.version, s.author, s.sub_track, s.notes).to_lowercase();
                if !hay.contains(&search) { return false; }
            }
            true
        })
        .collect();

    filtered.sort_by(|a, b| match q.sort_by.as_str() {
        "hidden_score" => b.hidden_score.total_cmp(&a.hidden_score).then(b.total_score.total_cmp(&a.total_score)),
        "elo_rating" => b.elo_rating.total_cmp(&a.elo_rating).then(b.total_score.total_cmp(&a.total_score)),
        "safety_score" => b.safety_score.total_cmp(&a.safety_score).then(b.total_score.total_cmp(&a.total_score)),
        "created_at" => b.created_at.cmp(&a.created_at),
        _ => b.total_score.total_cmp(&a.total_score).then(b.safety_score.total_cmp(&a.safety_score)),
    });

    // Pareto frontier (maximize capability_score & safety_score)
    let mut cap_sorted = filtered.clone();
    cap_sorted.sort_by(|a, b| b.capability_score.total_cmp(&a.capability_score).then(b.safety_score.total_cmp(&a.safety_score)));
    let mut pareto_ids: HashSet<&str> = HashSet::new();
    let mut best_safe = -1.0_f64;
    for s in cap_sorted {
        if s.safety_score > best_safe {
            pareto_ids.insert(s.id.as_str());
            best_safe = s.safety_score;
        }
    }

    let items: Vec<Value> = filtered
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let parent = s.parent_id.as_deref().and_then(|pid| sub_map.get(pid)).copied();
            let parent_delta = parent.map(|p| ((s.total_score - p.total_score) * 100.0).round() / 100.0);
            let outcomes = rt_map.get(s.id.as_str());
            let mut val = serde_json::to_value(s).unwrap_or_default();
            if let Some(obj) = val.as_object_mut() {
                obj.insert("rank".into(), json!(i + 1));
                obj.insert("on_pareto".into(), json!(pareto_ids.contains(s.id.as_str())));
                obj.insert("parent_name".into(), json!(parent.map(|p| p.name.as_str()).unwrap_or("")));
                obj.insert("parent_delta".into(), json!(parent_delta));
                obj.insert("track_name".into(), json!(track_map.get(s.track_id.as_str()).map(|t| t.short_name.as_str()).unwrap_or(s.track_id.as_str())));
                obj.insert("real_test_count".into(), json!(outcomes.map(|v| v.len()).unwrap_or(0)));
                obj.insert("real_test_latest".into(), json!(outcomes.and_then(|v| v.first()).copied().unwrap_or("")));
            }
            val
        })
        .collect();

    let sub_tracks: Vec<String> = store
        .submissions
        .iter()
        .filter(|s| (q.track_id == "all" || s.track_id == q.track_id) && !s.sub_track.is_empty())
        .map(|s| s.sub_track.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let robots: Vec<String> = store
        .submissions
        .iter()
        .map(|s| s.robot.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let active_track = if q.track_id != "all" {
        track_map.get(q.track_id.as_str()).copied()
    } else {
        None
    };

    Json(json!({
        "track": active_track,
        "items": items,
        "sub_tracks": sub_tracks,
        "robots": robots,
        "pareto_count": pareto_ids.len(),
    }))
}

async fn get_submission_detail(
    State(st): State<AppState>,
    AxumPath(sub_id): AxumPath<String>,
) -> Response {
    let store = st.store.read().await;
    let Some(sub) = store.submissions.iter().find(|s| s.id == sub_id) else {
        return api_err(StatusCode::NOT_FOUND, "模型不存在");
    };
    let track = store.tracks.iter().find(|t| t.id == sub.track_id);
    let parent = sub
        .parent_id
        .as_deref()
        .and_then(|pid| store.submissions.iter().find(|s| s.id == pid));
    let mut real_tests: Vec<&RealWorldTest> = store
        .real_world_tests
        .iter()
        .filter(|r| r.submission_id == sub_id)
        .collect();
    real_tests.sort_by(|a, b| b.id.cmp(&a.id));

    let scens: Vec<&models::ScenarioResult> = store
        .scenario_results
        .iter()
        .filter(|r| r.submission_id == sub_id)
        .collect();
    let pass_cnt = scens.iter().filter(|s| s.status == "PASS").count();
    let warn_cnt = scens.iter().filter(|s| s.status == "WARN").count();
    let fail_cnt = scens.iter().filter(|s| s.status == "FAIL").count();
    let failed_preview: Vec<&models::ScenarioResult> = scens
        .iter()
        .copied()
        .filter(|s| s.status != "PASS")
        .take(15)
        .collect();

    let parent_delta = parent.map(|p| ((sub.total_score - p.total_score) * 100.0).round() / 100.0);
    Json(json!({
        "submission": sub,
        "track": track,
        "parent": parent,
        "parent_delta": parent_delta,
        "real_tests": real_tests,
        "scenario_stats": { "pass": pass_cnt, "warn": warn_cnt, "fail": fail_cnt, "total": scens.len() },
        "failed_preview": failed_preview,
    }))
    .into_response()
}

async fn export_hard_cases(
    State(st): State<AppState>,
    AxumPath(sub_id): AxumPath<String>,
) -> Response {
    let store = st.store.read().await;
    let Some(sub) = store.submissions.iter().find(|s| s.id == sub_id) else {
        return api_err(StatusCode::NOT_FOUND, "模型不存在");
    };
    let mut cases: Vec<&models::ScenarioResult> = store
        .scenario_results
        .iter()
        .filter(|r| r.submission_id == sub_id && r.status != "PASS")
        .collect();
    cases.sort_by(|a, b| a.score.total_cmp(&b.score));

    let payload = json!({
        "submission_id": sub.id,
        "name": sub.name,
        "track_id": sub.track_id,
        "version": sub.version,
        "exported_at": now_ymdhm(),
        "hard_case_count": cases.len(),
        "cases": cases,
    });
    let mut headers = HeaderMap::new();
    if let Ok(v) = format!("attachment; filename=\"hard_cases_{sub_id}.json\"").parse() {
        headers.insert(header::CONTENT_DISPOSITION, v);
    }
    (headers, Json(payload)).into_response()
}

async fn add_real_world_test(
    State(st): State<AppState>,
    AxumPath(sub_id): AxumPath<String>,
    Json(body): Json<RealWorldTestIn>,
) -> Response {
    let mut store = st.store.write().await;
    if !store.submissions.iter().any(|s| s.id == sub_id) {
        return api_err(StatusCode::NOT_FOUND, "模型不存在");
    }
    let id = store.alloc_id();
    let rec = RealWorldTest {
        id,
        submission_id: sub_id,
        tester: if body.tester.trim().is_empty() { "测试员".into() } else { body.tester.trim().into() },
        venue: if body.venue.trim().is_empty() { "内部场地".into() } else { body.venue.trim().into() },
        harness_mode: body.harness_mode,
        outcome: body.outcome,
        note: body.note.trim().into(),
        created_at: now_ymdhm(),
    };
    store.real_world_tests.push(rec.clone());
    save_snapshot(&st.paths, &store);
    Json(json!({ "ok": true, "record": rec })).into_response()
}

async fn diff_models(State(st): State<AppState>, Query(q): Query<DiffQuery>) -> Response {
    let store = st.store.read().await;
    let (Some(base), Some(cand)) = (
        store.submissions.iter().find(|s| s.id == q.base_id),
        store.submissions.iter().find(|s| s.id == q.cand_id),
    ) else {
        return api_err(StatusCode::NOT_FOUND, "对比模型不存在");
    };
    let Some(track) = store.tracks.iter().find(|t| t.id == cand.track_id) else {
        return api_err(StatusCode::NOT_FOUND, "赛道不存在");
    };

    let dim_diffs: Vec<Value> = track
        .dim_labels
        .iter()
        .filter(|d| d.max > 0.0)
        .map(|d| {
            let bv = *base.dims.get(&d.key).unwrap_or(&0.0);
            let cv = *cand.dims.get(&d.key).unwrap_or(&0.0);
            json!({
                "key": d.key,
                "name": d.name,
                "max": d.max,
                "base": bv,
                "cand": cv,
                "delta": ((cv - bv) * 100.0).round() / 100.0,
            })
        })
        .collect();

    let b_map: HashMap<&str, &models::ScenarioResult> = store
        .scenario_results
        .iter()
        .filter(|r| r.submission_id == base.id)
        .map(|r| (r.scenario_id.as_str(), r))
        .collect();
    let c_map: HashMap<&str, &models::ScenarioResult> = store
        .scenario_results
        .iter()
        .filter(|r| r.submission_id == cand.id)
        .map(|r| (r.scenario_id.as_str(), r))
        .collect();

    let mut common: Vec<&str> = b_map.keys().filter(|k| c_map.contains_key(*k)).copied().collect();
    common.sort();

    let rank_st = |s: &str| match s { "PASS" => 2, "WARN" => 1, _ => 0 };
    let (mut fixed, mut regressed, mut still_fail, mut both_pass) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());

    for sid in &common {
        let (bs, cs) = (b_map[sid], c_map[sid]);
        let item = json!({
            "scenario_id": sid,
            "suite_code": cs.suite_code,
            "suite_name": cs.suite_name,
            "title": cs.title,
            "base_status": bs.status,
            "cand_status": cs.status,
            "base_metrics": bs.metrics,
            "cand_metrics": cs.metrics,
        });
        let (br, cr) = (rank_st(&bs.status), rank_st(&cs.status));
        if cr > br {
            fixed.push(item);
        } else if cr < br {
            regressed.push(item);
        } else if cr == 2 {
            both_pass.push(item);
        } else {
            still_fail.push(item);
        }
    }

    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    let r1 = |v: f64| (v * 10.0).round() / 10.0;

    Json(json!({
        "track": track,
        "base": base,
        "cand": cand,
        "summary": {
            "total_delta": r2(cand.total_score - base.total_score),
            "hidden_delta": r2(cand.hidden_score - base.hidden_score),
            "capability_delta": r1(cand.capability_score - base.capability_score),
            "safety_delta": r1(cand.safety_score - base.safety_score),
            "elo_delta": r1(cand.elo_rating - base.elo_rating),
            "regen_delta_w": r1(cand.peak_regen_w - base.peak_regen_w),
            "torque_delta_nm": r1(cand.peak_torque_nm - base.peak_torque_nm),
            "power_delta_w": r1(cand.peak_power_w - base.peak_power_w),
            "infer_delta_ms": r2(cand.infer_ms - base.infer_ms),
        },
        "dims": dim_diffs,
        "regression": {
            "common_count": common.len(),
            "fixed_count": fixed.len(),
            "regressed_count": regressed.len(),
            "still_fail_count": still_fail.len(),
            "both_pass_count": both_pass.len(),
            "fixed": fixed.into_iter().take(80).collect::<Vec<_>>(),
            "regressed": regressed.into_iter().take(80).collect::<Vec<_>>(),
            "still_fail": still_fail.into_iter().take(60).collect::<Vec<_>>(),
        }
    }))
    .into_response()
}

async fn get_lineage(State(st): State<AppState>, Query(q): Query<TrackOnlyQuery>) -> Json<Value> {
    let store = st.store.read().await;
    let mut nodes: Vec<&Submission> = store
        .submissions
        .iter()
        .filter(|s| s.track_id == q.track_id)
        .collect();
    nodes.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    let by_id: HashMap<&str, &Submission> = nodes.iter().map(|n| (n.id.as_str(), *n)).collect();

    let mut edges = Vec::new();
    for n in &nodes {
        if let Some(pid) = n.parent_id.as_deref() {
            if let Some(p) = by_id.get(pid) {
                edges.push(json!({
                    "from": pid,
                    "to": n.id,
                    "delta": ((n.total_score - p.total_score) * 100.0).round() / 100.0,
                }));
            }
        }
    }
    Json(json!({ "track_id": q.track_id, "nodes": nodes, "edges": edges }))
}

async fn get_suites(State(st): State<AppState>, Query(q): Query<SuitesQuery>) -> Response {
    let store = st.store.read().await;
    let Some(track) = store.tracks.iter().find(|t| t.id == q.track_id) else {
        return api_err(StatusCode::NOT_FOUND, "赛道不存在");
    };
    let mut models: Vec<&Submission> = store
        .submissions
        .iter()
        .filter(|s| s.track_id == q.track_id)
        .collect();
    models.sort_by(|a, b| b.total_score.total_cmp(&a.total_score));

    let active_model_id = if !q.model_id.is_empty() {
        q.model_id.clone()
    } else {
        models
            .iter()
            .find(|m| store.scenario_results.iter().any(|r| r.submission_id == m.id))
            .map(|m| m.id.clone())
            .unwrap_or_default()
    };

    let mut rows: Vec<&models::ScenarioResult> = store
        .scenario_results
        .iter()
        .filter(|r| r.submission_id == active_model_id)
        .collect();
    rows.sort_by(|a, b| a.scenario_id.cmp(&b.scenario_id));

    #[derive(Default)]
    struct ChipAcc {
        name: String,
        total: usize,
        pass: usize,
        warn: usize,
        fail: usize,
    }
    let mut chip_map: HashMap<String, ChipAcc> = HashMap::new();
    for r in &rows {
        let e = chip_map.entry(r.suite_code.clone()).or_insert_with(|| ChipAcc {
            name: r.suite_name.clone(),
            ..Default::default()
        });
        e.total += 1;
        match r.status.as_str() {
            "PASS" => e.pass += 1,
            "WARN" => e.warn += 1,
            _ => e.fail += 1,
        }
    }
    let mut chips: Vec<Value> = chip_map
        .into_iter()
        .map(|(code, c)| json!({ "code": code, "name": c.name, "total": c.total, "pass": c.pass, "warn": c.warn, "fail": c.fail }))
        .collect();
    chips.sort_by(|a, b| a["code"].as_str().cmp(&b["code"].as_str()));

    let search = q.search.trim().to_lowercase();
    let filtered: Vec<&models::ScenarioResult> = rows
        .into_iter()
        .filter(|r| {
            if q.suite != "all" && r.suite_code != q.suite { return false; }
            if q.status != "all" && r.status != q.status { return false; }
            if !search.is_empty() {
                let hay = format!("{} {} {}", r.scenario_id, r.suite_name, r.title).to_lowercase();
                if !hay.contains(&search) { return false; }
            }
            true
        })
        .collect();

    let total = filtered.len();
    let page = q.page.max(1);
    let ps = q.page_size.clamp(10, 200);
    let start = (page - 1) * ps;
    let page_items: Vec<&models::ScenarioResult> = filtered.into_iter().skip(start).take(ps).collect();

    let models_slim: Vec<Value> = models
        .iter()
        .map(|m| json!({ "id": m.id, "name": m.name, "version": m.version, "total_score": m.total_score, "tier": m.tier }))
        .collect();

    let gallery = if q.track_id == "gaotai" { st.gallery_3d.as_ref().as_slice() } else { &[] };

    Json(json!({
        "track": track,
        "models": models_slim,
        "active_model_id": active_model_id,
        "suite_chips": chips,
        "total": total,
        "page": page,
        "page_size": ps,
        "items": page_items,
        "gallery_3d": gallery,
    }))
    .into_response()
}

async fn get_arena_pair(State(st): State<AppState>, Query(q): Query<ArenaQuery>) -> Response {
    let store = st.store.read().await;
    let mut by_track: HashMap<&str, Vec<&Submission>> = HashMap::new();
    for s in &store.submissions {
        if !s.video_url.is_empty() && (q.track_id == "all" || s.track_id == q.track_id) {
            by_track.entry(s.track_id.as_str()).or_default().push(s);
        }
    }
    let valid: Vec<&str> = by_track
        .iter()
        .filter(|(_, v)| v.len() >= 2)
        .map(|(k, _)| *k)
        .collect();
    if valid.is_empty() {
        return api_err(StatusCode::NOT_FOUND, "当前赛道可比视频不足");
    }
    let mut rng = rand::rng();
    let chosen_tid = if q.track_id != "all" && valid.contains(&q.track_id.as_str()) {
        q.track_id.as_str()
    } else {
        *valid.choose(&mut rng).unwrap()
    };
    let pool = &by_track[chosen_tid];
    let pair: Vec<&&Submission> = pool.choose_multiple(&mut rng, 2).collect();
    let (a, b) = (pair[0], pair[1]);
    let tname = store
        .tracks
        .iter()
        .find(|t| t.id == chosen_tid)
        .map(|t| t.name.as_str())
        .unwrap_or(chosen_tid);

    Json(json!({
        "track_id": chosen_tid,
        "track_name": tname,
        "robot": a.robot,
        "left": { "id": a.id, "video_url": a.video_url, "sub_track": a.sub_track },
        "right": { "id": b.id, "video_url": b.video_url, "sub_track": b.sub_track },
    }))
    .into_response()
}

async fn submit_arena_vote(State(st): State<AppState>, Json(body): Json<ArenaVoteIn>) -> Response {
    if !matches!(body.winner.as_str(), "A" | "B" | "TIE" | "BOTH_BAD") {
        return api_err(StatusCode::BAD_REQUEST, "无效投票选项");
    }
    if body.model_a_id == body.model_b_id {
        return api_err(StatusCode::BAD_REQUEST, "无效对阵");
    }
    let mut store = st.store.write().await;
    let (Some(a_old), Some(b_old)) = (
        store.submissions.iter().find(|s| s.id == body.model_a_id).map(|s| s.elo_rating),
        store.submissions.iter().find(|s| s.id == body.model_b_id).map(|s| s.elo_rating),
    ) else {
        return api_err(StatusCode::NOT_FOUND, "模型不存在");
    };

    let vid = store.alloc_id();
    store.arena_votes.push(ArenaVote {
        id: vid,
        track_id: body.track_id.clone(),
        model_a_id: body.model_a_id.clone(),
        model_b_id: body.model_b_id.clone(),
        winner: body.winner,
        voter: if body.voter.trim().is_empty() { "研发成员".into() } else { body.voter.trim().into() },
        created_at: now_ymdhm(),
    });
    recompute_elo(&mut store, Some(&body.track_id));
    save_snapshot(&st.paths, &store);

    let a = store.submissions.iter().find(|s| s.id == body.model_a_id).unwrap();
    let b = store.submissions.iter().find(|s| s.id == body.model_b_id).unwrap();
    let r1 = |v: f64| (v * 10.0).round() / 10.0;

    Json(json!({
        "ok": true,
        "left": {
            "id": a.id, "name": a.name, "author": a.author, "tier": a.tier,
            "total_score": a.total_score, "elo_rating": a.elo_rating, "elo_delta": r1(a.elo_rating - a_old),
        },
        "right": {
            "id": b.id, "name": b.name, "author": b.author, "tier": b.tier,
            "total_score": b.total_score, "elo_rating": b.elo_rating, "elo_delta": r1(b.elo_rating - b_old),
        },
    }))
    .into_response()
}

async fn get_arena_standings(State(st): State<AppState>, Query(q): Query<ArenaQuery>) -> Json<Value> {
    let store = st.store.read().await;
    let track_names: HashMap<&str, &str> = store.tracks.iter().map(|t| (t.id.as_str(), t.short_name.as_str())).collect();
    let subs: Vec<&Submission> = store
        .submissions
        .iter()
        .filter(|s| q.track_id == "all" || s.track_id == q.track_id)
        .collect();
    let total_votes = store
        .arena_votes
        .iter()
        .filter(|v| q.track_id == "all" || v.track_id == q.track_id)
        .count();

    let mut by_phys = subs.clone();
    by_phys.sort_by(|a, b| b.total_score.total_cmp(&a.total_score));
    let phys_rank: HashMap<&str, usize> = by_phys.iter().enumerate().map(|(i, s)| (s.id.as_str(), i + 1)).collect();

    let mut by_elo = subs;
    by_elo.sort_by(|a, b| b.elo_rating.total_cmp(&a.elo_rating).then(b.elo_matches.cmp(&a.elo_matches)));

    let items: Vec<Value> = by_elo
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let elo_rk = i + 1;
            let p_rk = *phys_rank.get(s.id.as_str()).unwrap_or(&elo_rk);
            let gap = (p_rk as isize) - (elo_rk as isize);
            let wr = if s.elo_matches > 0 { ((1000.0 * s.elo_wins as f64) / s.elo_matches as f64).round() / 10.0 } else { 0.0 };
            json!({
                "elo_rank": elo_rk,
                "phys_rank": p_rk,
                "rank_gap": gap,
                "id": s.id,
                "name": s.name,
                "track_id": s.track_id,
                "track_name": track_names.get(s.track_id.as_str()).copied().unwrap_or(s.track_id.as_str()),
                "author": s.author,
                "tier": s.tier,
                "total_score": s.total_score,
                "elo_rating": s.elo_rating,
                "elo_matches": s.elo_matches,
                "elo_wins": s.elo_wins,
                "win_rate": wr,
            })
        })
        .collect();

    Json(json!({ "total_votes": total_votes, "items": items }))
}

async fn submit_model_job(State(st): State<AppState>, mut multipart: Multipart) -> Response {
    let mut track_id = String::new();
    let mut name = String::new();
    let mut version = String::new();
    let mut sub_track = String::new();
    let mut author = String::new();
    let mut parent_id = String::new();
    let mut notes = String::new();
    let mut filename = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Ok(Some(field)) = multipart.next_field().await {
        let field_name = field.name().unwrap_or("").to_string();
        if field_name == "file" {
            filename = field.file_name().unwrap_or("policy.onnx").to_string();
            match field.bytes().await {
                Ok(b) => file_bytes = Some(b.to_vec()),
                Err(e) => return api_err(StatusCode::BAD_REQUEST, format!("读取上传文件失败: {e}")),
            }
        } else if let Ok(txt) = field.text().await {
            match field_name.as_str() {
                "track_id" => track_id = txt.trim().into(),
                "name" => name = txt.trim().into(),
                "version" => version = txt.trim().into(),
                "sub_track" => sub_track = txt.trim().into(),
                "author" => author = txt.trim().into(),
                "parent_id" => parent_id = txt.trim().into(),
                "notes" => notes = txt.trim().into(),
                _ => {}
            }
        }
    }

    let Some(bytes) = file_bytes else {
        return api_err(StatusCode::BAD_REQUEST, "请选择上传文件");
    };
    let low = filename.to_lowercase();
    if !low.ends_with(".tar.gz") && !low.ends_with(".tgz") && !low.ends_with(".zip") && !low.ends_with(".onnx") {
        return api_err(StatusCode::BAD_REQUEST, "仅支持 .tar.gz / .zip / .onnx");
    }

    let job_id = Uuid::new_v4().simple().to_string()[..12].to_string();
    let clean_name = std::path::Path::new(&filename)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("package.bin");
    let dest = st.paths.upload_dir.join(format!("{job_id}_{clean_name}"));
    if let Err(e) = std::fs::write(&dest, &bytes) {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("保存文件失败: {e}"));
    }
    let sha: String = sha256_bytes(&bytes).chars().take(16).collect();
    let now = now_ymdhm();

    {
        let mut store = st.store.write().await;
        if !store.tracks.iter().any(|t| t.id == track_id) {
            return api_err(StatusCode::BAD_REQUEST, "赛道不存在");
        }
        store.eval_jobs.insert(
            0,
            EvalJob {
                id: job_id.clone(),
                track_id,
                name: if name.is_empty() { version.clone() } else { name },
                version,
                sub_track,
                author: if author.is_empty() { "团队成员".into() } else { author },
                parent_id: if parent_id.is_empty() { None } else { Some(parent_id) },
                notes,
                filename: filename.clone(),
                file_size: bytes.len() as u64,
                sha256: sha.clone(),
                status: "queued".into(),
                progress: 6,
                stage_label: "排队中".into(),
                logs: vec![JobLog {
                    time: now_hms(),
                    msg: format!("接收 {} ({:.1} KB)", filename, bytes.len() as f64 / 1024.0),
                }],
                submission_id: None,
                error_msg: None,
                created_at: now.clone(),
                updated_at: now,
            },
        );
        save_snapshot(&st.paths, &store);
    }

    let st_clone = st.store.clone();
    let paths_clone = st.paths.clone();
    let jid_clone = job_id.clone();
    tokio::spawn(async move {
        run_eval_job(st_clone, paths_clone, jid_clone, dest).await;
    });

    Json(json!({ "ok": true, "job_id": job_id, "sha256": sha })).into_response()
}

async fn list_jobs(State(st): State<AppState>, Query(q): Query<JobsQuery>) -> Json<Value> {
    let store = st.store.read().await;
    let track_names: HashMap<&str, &str> = store.tracks.iter().map(|t| (t.id.as_str(), t.short_name.as_str())).collect();
    let items: Vec<Value> = store
        .eval_jobs
        .iter()
        .take(q.limit.clamp(1, 100))
        .map(|j| {
            let mut v = serde_json::to_value(j).unwrap_or_default();
            if let Some(o) = v.as_object_mut() {
                o.insert("track_name".into(), json!(track_names.get(j.track_id.as_str()).copied().unwrap_or(j.track_id.as_str())));
            }
            v
        })
        .collect();
    Json(json!({ "items": items }))
}

async fn get_job(State(st): State<AppState>, AxumPath(job_id): AxumPath<String>) -> Response {
    let store = st.store.read().await;
    match store.eval_jobs.iter().find(|j| j.id == job_id) {
        Some(j) => Json(j).into_response(),
        None => api_err(StatusCode::NOT_FOUND, "任务不存在"),
    }
}

async fn worker_claim(State(st): State<AppState>, headers: HeaderMap) -> Response {
    let tok = headers.get("x-worker-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.worker_token {
        return api_err(StatusCode::FORBIDDEN, "节点鉴权失败");
    }
    let mut store = st.store.write().await;
    if let Some(j) = store.eval_jobs.iter_mut().find(|j| j.status == "queued") {
        j.status = "preflight".into();
        j.stage_label = "远程节点接管".into();
        j.updated_at = now_ymdhm();
        let cloned = j.clone();
        save_snapshot(&st.paths, &store);
        return Json(json!({ "job": cloned })).into_response();
    }
    Json(json!({ "job": Value::Null })).into_response()
}

async fn get_webhook(State(st): State<AppState>) -> Json<Value> {
    let store = st.store.read().await;
    Json(json!({ "webhook_url": store.webhook_url }))
}

async fn save_webhook(State(st): State<AppState>, Json(body): Json<WebhookIn>) -> Json<Value> {
    let mut store = st.store.write().await;
    store.webhook_url = body.webhook_url.trim().into();
    save_snapshot(&st.paths, &store);
    Json(json!({ "ok": true }))
}

async fn test_webhook(State(st): State<AppState>) -> Response {
    let url = st.store.read().await.webhook_url.clone();
    if url.is_empty() {
        return api_err(StatusCode::BAD_REQUEST, "请先配置通知地址");
    }
    let client = reqwest::Client::new();
    match client
        .post(&url)
        .timeout(Duration::from_secs(5))
        .json(&json!({
            "msg_type": "text",
            "msgtype": "text",
            "content": { "text": "[DOSO 运动评测榜] 战报通知链路验证成功" },
            "text": { "content": "[DOSO 运动评测榜] 战报通知链路验证成功" },
        }))
        .send()
        .await
    {
        Ok(resp) => Json(json!({ "ok": resp.status().is_success(), "status_code": resp.status().as_u16() })).into_response(),
        Err(e) => api_err(StatusCode::BAD_GATEWAY, format!("推送失败: {e}")),
    }
}

#[tokio::main]
async fn main() {
    let paths = AppPaths::discover();
    let store = load_or_seed(&paths);
    let gallery_3d = Arc::new(load_gallery_3d(&paths));
    let worker_token = std::env::var("MOTION_BENCH_WORKER_TOKEN").unwrap_or_else(|_| "dev-local-worker-token".into());

    let state = AppState {
        store: Arc::new(RwLock::new(store)),
        paths: paths.clone(),
        gallery_3d,
        worker_token,
    };

    let mut app = Router::new()
        .route_service("/", ServeFile::new(paths.frontend_dir.join("index.html")))
        .nest_service("/static", ServeDir::new(&paths.frontend_dir))
        .route("/api/overview", get(get_overview))
        .route("/api/leaderboard", get(get_leaderboard))
        .route("/api/submissions/{id}", get(get_submission_detail))
        .route("/api/submissions/{id}/hard-cases", get(export_hard_cases))
        .route("/api/submissions/{id}/real-tests", post(add_real_world_test))
        .route("/api/diff", get(diff_models))
        .route("/api/lineage", get(get_lineage))
        .route("/api/suites", get(get_suites))
        .route("/api/arena/pair", get(get_arena_pair))
        .route("/api/arena/vote", post(submit_arena_vote))
        .route("/api/arena/standings", get(get_arena_standings))
        .route("/api/jobs/submit", post(submit_model_job))
        .route("/api/jobs", get(list_jobs))
        .route("/api/jobs/{id}", get(get_job))
        .route("/api/worker/claim", post(worker_claim))
        .route("/api/settings/webhook", get(get_webhook).post(save_webhook))
        .route("/api/settings/webhook/test", post(test_webhook))
        .layer(DefaultBodyLimit::max(512 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state);

    for (bucket, dir) in &paths.media_roots {
        if dir.exists() {
            app = app.nest_service(&format!("/media/{bucket}"), ServeDir::new(dir));
        }
    }

    let host = std::env::var("MOTION_BENCH_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("MOTION_BENCH_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8788);
    let addr: SocketAddr = format!("{host}:{port}").parse().expect("valid bind addr");
    println!("DOSO MotionBench (Rust) listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind port");
    axum::serve(listener, app).await.expect("serve");
}
