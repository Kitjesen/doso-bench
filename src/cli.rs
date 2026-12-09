use clap::{Parser, Subcommand};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "doso-bench", about = "DOSO MotionBench CLI (Rust)")]
struct Cli {
    #[arg(long, env = "MOTION_BENCH_URL", default_value = "http://127.0.0.1:8788")]
    server: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 上传策略包参与评测入榜
    Submit {
        package: PathBuf,
        #[arg(long)]
        track: String,
        #[arg(long)]
        version: String,
        #[arg(long, default_value = "")]
        name: String,
        #[arg(long, default_value = "")]
        sub_track: String,
        #[arg(long)]
        author: String,
        #[arg(long, default_value = "")]
        parent: String,
        #[arg(long, default_value = "")]
        notes: String,
        #[arg(long)]
        wait: bool,
    },
    /// 查看排行榜
    Board {
        #[arg(long, default_value = "all")]
        track: String,
        #[arg(long, default_value = "total_score")]
        sort: String,
        #[arg(long, default_value_t = 15)]
        limit: usize,
    },
    /// 对比两个版本的升级幅度与回归项
    Diff {
        base_id: String,
        cand_id: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let base = cli.server.trim_end_matches('/').to_string();
    let client = reqwest::Client::new();

    match cli.command {
        Commands::Submit {
            package,
            track,
            version,
            name,
            sub_track,
            author,
            parent,
            notes,
            wait,
        } => {
            let Ok(bytes) = std::fs::read(&package) else {
                eprintln!("无法读取文件: {}", package.display());
                std::process::exit(1);
            };
            let fname = package
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("policy.tar.gz")
                .to_string();
            let display_name = if name.is_empty() {
                format!("{version} · {}", package.file_stem().and_then(|s| s.to_str()).unwrap_or("model"))
            } else {
                name
            };
            let part = reqwest::multipart::Part::bytes(bytes).file_name(fname);
            let form = reqwest::multipart::Form::new()
                .part("file", part)
                .text("track_id", track)
                .text("name", display_name)
                .text("version", version)
                .text("sub_track", sub_track)
                .text("author", author)
                .text("parent_id", parent)
                .text("notes", notes);

            let resp = client
                .post(format!("{base}/api/jobs/submit"))
                .multipart(form)
                .send()
                .await
                .expect("submit request");
            if !resp.status().is_success() {
                eprintln!("提交失败 ({}): {}", resp.status(), resp.text().await.unwrap_or_default());
                std::process::exit(1);
            }
            let info: Value = resp.json().await.expect("json");
            let jid = info["job_id"].as_str().unwrap_or("");
            println!("已提交评测任务 {} (摘要 {})", jid, info["sha256"].as_str().unwrap_or(""));
            if !wait {
                return;
            }
            loop {
                tokio::time::sleep(Duration::from_millis(800)).await;
                let j: Value = client
                    .get(format!("{base}/api/jobs/{jid}"))
                    .send()
                    .await
                    .expect("poll")
                    .json()
                    .await
                    .expect("json");
                println!("  [{:>3}%] {}", j["progress"].as_u64().unwrap_or(0), j["stage_label"].as_str().unwrap_or(""));
                match j["status"].as_str().unwrap_or("") {
                    "completed" => {
                        println!("评测完成，入榜编号: {}", j["submission_id"].as_str().unwrap_or(""));
                        break;
                    }
                    "failed" => {
                        eprintln!("评测失败: {}", j["error_msg"].as_str().unwrap_or(""));
                        std::process::exit(2);
                    }
                    _ => {}
                }
            }
        }
        Commands::Board { track, sort, limit } => {
            let v: Value = client
                .get(format!("{base}/api/leaderboard"))
                .query(&[("track_id", track.as_str()), ("sort_by", sort.as_str())])
                .send()
                .await
                .expect("board")
                .json()
                .await
                .expect("json");
            println!("{:<4} {:<10} {:<26} {:<5} {:>7} {:>7} {:>7} {:<6}", "排名", "赛道", "名称", "认证", "总分", "隐藏", "Elo", "作者");
            println!("{}", "-".repeat(82));
            if let Some(arr) = v["items"].as_array() {
                for it in arr.iter().take(limit) {
                    println!(
                        "#{:<3} {:<10} {:<26} {:<5} {:>7.2} {:>7.2} {:>7.1} {:<6}",
                        it["rank"].as_u64().unwrap_or(0),
                        it["track_name"].as_str().unwrap_or(""),
                        it["name"].as_str().unwrap_or(""),
                        it["tier"].as_str().unwrap_or(""),
                        it["total_score"].as_f64().unwrap_or(0.0),
                        it["hidden_score"].as_f64().unwrap_or(0.0),
                        it["elo_rating"].as_f64().unwrap_or(1500.0),
                        it["author"].as_str().unwrap_or(""),
                    );
                }
            }
        }
        Commands::Diff { base_id, cand_id } => {
            let v: Value = client
                .get(format!("{base}/api/diff"))
                .query(&[("base_id", base_id.as_str()), ("cand_id", cand_id.as_str())])
                .send()
                .await
                .expect("diff")
                .json()
                .await
                .expect("json");
            let s = &v["summary"];
            let r = &v["regression"];
            println!("对比: {} -> {}", v["base"]["name"].as_str().unwrap_or(""), v["cand"]["name"].as_str().unwrap_or(""));
            println!(
                "总分 {:+.2} | 隐藏 {:+.2} | Elo {:+.1} | 回馈 {:+.0} W | 力矩 {:+.1} Nm",
                s["total_delta"].as_f64().unwrap_or(0.0),
                s["hidden_delta"].as_f64().unwrap_or(0.0),
                s["elo_delta"].as_f64().unwrap_or(0.0),
                s["regen_delta_w"].as_f64().unwrap_or(0.0),
                s["torque_delta_nm"].as_f64().unwrap_or(0.0),
            );
            println!(
                "回归: 新修好 {} | 退化 {} | 同通过 {}",
                r["fixed_count"].as_u64().unwrap_or(0),
                r["regressed_count"].as_u64().unwrap_or(0),
                r["both_pass_count"].as_u64().unwrap_or(0),
            );
        }
    }
}
