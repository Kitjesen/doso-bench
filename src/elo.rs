use crate::models::BenchStore;
use std::collections::HashMap;

/// Deterministically recompute Bradley-Terry / Elo ratings from all arena votes.
pub fn recompute_elo(store: &mut BenchStore, track_filter: Option<&str>) {
    let mut ratings: HashMap<String, f64> = HashMap::new();
    let mut matches: HashMap<String, usize> = HashMap::new();
    let mut wins: HashMap<String, usize> = HashMap::new();

    for s in &store.submissions {
        if let Some(tid) = track_filter {
            if s.track_id != tid {
                continue;
            }
        }
        let prior = 1500.0 + (s.total_score - 75.0) * 1.5;
        ratings.insert(s.id.clone(), (prior * 100.0).round() / 100.0);
    }

    let k = 28.0_f64;
    for v in &store.arena_votes {
        if let Some(tid) = track_filter {
            if v.track_id != tid {
                continue;
            }
        }
        let (Some(&ra), Some(&rb)) = (ratings.get(&v.model_a_id), ratings.get(&v.model_b_id)) else {
            continue;
        };
        let ea = 1.0 / (1.0 + 10.0_f64.powf((rb - ra) / 400.0));
        let eb = 1.0 - ea;
        *matches.entry(v.model_a_id.clone()).or_default() += 1;
        *matches.entry(v.model_b_id.clone()).or_default() += 1;

        match v.winner.as_str() {
            "A" => {
                ratings.insert(v.model_a_id.clone(), ra + k * (1.0 - ea));
                ratings.insert(v.model_b_id.clone(), rb + k * (0.0 - eb));
                *wins.entry(v.model_a_id.clone()).or_default() += 1;
            }
            "B" => {
                ratings.insert(v.model_a_id.clone(), ra + k * (0.0 - ea));
                ratings.insert(v.model_b_id.clone(), rb + k * (1.0 - eb));
                *wins.entry(v.model_b_id.clone()).or_default() += 1;
            }
            "TIE" => {
                ratings.insert(v.model_a_id.clone(), ra + k * (0.5 - ea));
                ratings.insert(v.model_b_id.clone(), rb + k * (0.5 - eb));
            }
            _ => {
                ratings.insert(v.model_a_id.clone(), ra - 8.0);
                ratings.insert(v.model_b_id.clone(), rb - 8.0);
            }
        }
    }

    for s in &mut store.submissions {
        if let Some(&r) = ratings.get(&s.id) {
            s.elo_rating = (r * 10.0).round() / 10.0;
            s.elo_matches = *matches.get(&s.id).unwrap_or(&0);
            s.elo_wins = *wins.get(&s.id).unwrap_or(&0);
        }
    }
}
