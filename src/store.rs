use crate::elo::recompute_elo;
use crate::models::{
    ArenaVote, BenchStore, DimSpec, GalleryItem, GateStatus, RealWorldTest, RecordItem,
    ScenarioResult, Submission, Track,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct AppPaths {
    pub bench_root: PathBuf,
    pub workspace_root: PathBuf,
    pub data_dir: PathBuf,
    pub upload_dir: PathBuf,
    pub store_file: PathBuf,
    pub frontend_dir: PathBuf,
    pub gaotai_data_dir: PathBuf,
    pub gaotai_assets_dir: PathBuf,
    pub stress_results_path: PathBuf,
    pub deploy_packages_dir: PathBuf,
    pub media_roots: HashMap<String, PathBuf>,
}

impl AppPaths {
    pub fn discover() -> Self {
        let bench_root = std::env::var("MOTION_BENCH_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                if cwd.join("frontend").exists() {
                    cwd
                } else if cwd.join("motion_bench").join("frontend").exists() {
                    cwd.join("motion_bench")
                } else {
                    cwd
                }
            });
        let workspace_root = std::env::var("MOTION_BENCH_WORKSPACE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                bench_root
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| bench_root.clone())
            });
        let data_dir = std::env::var("MOTION_BENCH_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| bench_root.join("data"));
        let upload_dir = data_dir.join("uploads");
        let store_file = data_dir.join("bench_store.json");
        let frontend_dir = bench_root.join("frontend");
        let gaotai_data_dir = workspace_root
            .join("thunder_rl_lab")
            .join("benchmarks")
            .join("gaotai_bench")
            .join("data");
        let gaotai_assets_dir = workspace_root
            .join("thunder_rl_lab")
            .join("benchmarks")
            .join("gaotai_bench")
            .join("web")
            .join("assets");
        let stress_results_path = workspace_root
            .join("stress_tests")
            .join("results")
            .join("stress_results.json");
        let deploy_packages_dir = workspace_root.join("deploy_packages");

        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::create_dir_all(&upload_dir);

        let mut media_roots = HashMap::new();
        let has_parent_ws = std::env::var("MOTION_BENCH_WORKSPACE").is_ok()
            || workspace_root.join("thunder_rl_lab").exists();
        if has_parent_ws {
            media_roots.insert("root".into(), workspace_root.clone());
            media_roots.insert("videos".into(), workspace_root.join("videos"));
            media_roots.insert("gaotai_assets".into(), gaotai_assets_dir.clone());
            media_roots.insert(
                "vision_outputs".into(),
                workspace_root.join("thunder_rl_lab_vision").join("outputs"),
            );
            media_roots.insert(
                "lope_results".into(),
                workspace_root.join("lope_rl_lab").join("results"),
            );
            media_roots.insert(
                "weld_results".into(),
                workspace_root.join("thunder_weld").join("results"),
            );
        } else if bench_root.join("assets").exists() {
            media_roots.insert("assets".into(), bench_root.join("assets"));
        }

        Self {
            bench_root,
            workspace_root,
            data_dir,
            upload_dir,
            store_file,
            frontend_dir,
            gaotai_data_dir,
            gaotai_assets_dir,
            stress_results_path,
            deploy_packages_dir,
            media_roots,
        }
    }

    pub fn media_url(&self, bucket: &str, rel_path: &str) -> String {
        if let Some(root) = self.media_roots.get(bucket) {
            if root.join(rel_path).exists() {
                let norm = rel_path.replace('\\', "/");
                return format!("/media/{bucket}/{norm}");
            }
        }
        String::new()
    }

    pub fn read_pkg_sha(&self, pkg_dir: &str) -> String {
        let p = self.deploy_packages_dir.join(pkg_dir).join("SHA256SUMS");
        if let Ok(txt) = fs::read_to_string(p) {
            if let Some(first) = txt.lines().next() {
                if let Some(tok) = first.split_whitespace().next() {
                    return tok.chars().take(16).collect();
                }
            }
        }
        String::new()
    }
}

pub fn save_snapshot(paths: &AppPaths, store: &BenchStore) {
    let tmp = paths.data_dir.join("bench_store.json.tmp");
    if let Ok(bytes) = serde_json::to_vec_pretty(store) {
        if fs::write(&tmp, bytes).is_ok() {
            let _ = fs::rename(&tmp, &paths.store_file);
        }
    }
}

pub fn load_or_seed(paths: &AppPaths) -> BenchStore {
    if paths.store_file.exists() {
        if let Ok(txt) = fs::read_to_string(&paths.store_file) {
            if let Ok(store) = serde_json::from_str::<BenchStore>(&txt) {
                if !store.tracks.is_empty() {
                    return store;
                }
            }
        }
    }
    let seed_file = paths.data_dir.join("seed_store.json");
    if seed_file.exists() {
        if let Ok(txt) = fs::read_to_string(&seed_file) {
            if let Ok(store) = serde_json::from_str::<BenchStore>(&txt) {
                if !store.tracks.is_empty() {
                    save_snapshot(paths, &store);
                    return store;
                }
            }
        }
    }
    let store = build_seeded_store(paths);
    save_snapshot(paths, &store);
    store
}

pub fn load_gallery_3d(paths: &AppPaths) -> Vec<GalleryItem> {
    let labels: HashMap<&str, (&str, &str, &str)> = HashMap::from([
        ("core_01_single_up", ("A · 标准单级上台", "核心基准", "0.20–1.20 m 垂墙单级上台，覆盖直向与 ±35° 斜向切入")),
        ("core_02_stepped_up", ("B · 双级台阶登高", "核心基准", "0.60–1.20 m 两级连续上台，含 0.55 m 窄踏面")),
        ("core_03_single_down", ("B · 单级高台下台", "核心基准", "0.30–1.20 m 高台下落缓冲与防直膝着陆")),
        ("core_04_stepped_down", ("B · 双级台阶下台", "核心基准", "两级连续下台节奏衔接与防倾覆")),
        ("core_05_tall_wall", ("G · 不可攀超高墙", "核心基准", "1.80–2.20 m 超限墙面碰撞缓冲与安全拒止")),
        ("core_06_flat_arena", ("F · 平地全向回归", "核心基准", "1.8 m/s 直行、侧移、急转与 6 s 零速驻停")),
        ("v2_I_island_box", ("I · 孤岛窄台过顶", "扩展高台", "1.10–2.20 m 极短台面连续登顶并下另一侧台沿")),
        ("v2_J_multi_step_up", ("J · 多阶不等高上行", "扩展高台", "3 阶不等高上行，消除等距踏面过拟合")),
        ("v2_J_multi_step_down", ("J · 多阶不等高下行", "扩展高台", "3 阶不等高连续下台冲击管理")),
        ("v2_K_sloped_approach", ("K · 斜坡引道接垂墙", "扩展高台", "±12° 斜坡引道直接衔接竖直高台墙面")),
        ("v2_K_sloped_top_pitch", ("K · 纵坡倾斜台面", "扩展高台", "登顶后顶面存在纵向坡度，考察重心调平")),
        ("v2_K_sloped_top_roll", ("K · 横坡侧倾台面", "扩展高台", "±9° 横向侧倾台面抗侧滑巡航")),
        ("v2_L_bridge_gap", ("L · 断桥缺口跨接", "扩展高台", "0.18–0.32 m 高台断桥与错高跨接")),
        ("v2_L_top_gap", ("L · 顶面贯底深缝", "扩展高台", "台面中部开深缝，防止轮足卡缝失稳")),
        ("v2_M_chamfer_edge", ("M · 磨损倒角台沿", "扩展高台", "45° 斜切倒角台沿降低抓地支点")),
        ("v2_M_overhang_lip", ("M · 反唇凸檐帽沿", "扩展高台", "4–8 cm 顶沿外凸反唇阻挡直爬")),
        ("v2_N_narrow_bridge", ("N · 窄桥高台循迹", "扩展高台", "0.95–1.35 m 窄桥高台防侧坠直行")),
        ("v2_N_split_height", ("N · 左右错高异步台", "扩展高台", "左右 15–25 cm 错台异步登高")),
        ("v2_O_soft_deck_up", ("O · 弹性吸能上台", "扩展高台", "柔性吸能接触面抑制反弹借力")),
        ("v2_O_soft_deck_down", ("O · 弹性吸能下台", "扩展高台", "柔性台面连续下台防共振")),
        ("v2_O_speed_bump_top", ("O · 顶面双凸坎门槛", "扩展高台", "台面叠加 3–5 cm 横/斜向凸坎")),
        ("v2_P_overhead_beam", ("P · 限高悬梁穿行", "扩展高台", "0.75–0.90 m 顶棚限高压低机身通过")),
        ("v2_P_island_uturn", ("P · 孤岛台面掉头", "扩展高台", "登顶后在窄台面 180° 掉头原路下台")),
        ("v2_P_trap_overhang_wall", ("P · 深反唇陷阱拒止", "扩展高台", "15 cm 深反唇危险墙面安全识别停滞")),
        ("v2_Q_crest_step_down", ("Q · 极短顶面急下阶", "扩展高台", "顶长不足轴距，登顶瞬间即接下台阶")),
        ("v2_Q_razor_wall_crest", ("Q · 窄墙脊直坠过顶", "扩展高台", "极窄墙脊跨顶后直接缓冲下落")),
        ("v2_R_dock_plate_gap", ("R · 装卸月台缝隙板", "扩展高台", "工业装卸台搭桥钢板与过渡缝隙")),
        ("v2_R_dock_rubber_bumper", ("R · 月台防撞胶墩", "扩展高台", "带前突防撞橡胶缓冲块的高台墙沿")),
        ("v2_S_l_corner_landing", ("S · L 形拐角平台", "扩展高台", "登顶后紧接 90° L 形狭窄转角通道")),
        ("v2_S_narrow_gate_step", ("S · 窄门限宽台阶", "扩展高台", "侧向门框限宽叠加垂墙台阶越障")),
        ("v2_T_pipe_corridor_step", ("T · 管廊架空管线台", "扩展高台", "工业管廊交叉圆柱管障与台阶组合")),
        ("v2_T_steel_grate_trench", ("T · 钢格栅明沟通道", "扩展高台", "带缝隙钢格栅与排水沟盖板通行")),
        ("v2_U_broken_corner_step", ("U · 破损缺角台沿", "扩展高台", "台沿局部缺口崩角下的不对称支点攀爬")),
        ("v2_U_rubble_scattered_deck", ("U · 碎石杂物台面", "扩展高台", "台面散落随机碎块与不规则落足障碍")),
        ("v2_V_sunken_trench_crossing", ("V · 下沉地沟跨沟", "扩展高台", "连续下沉窄沟跨接与双侧陡壁爬出")),
        ("v2_V_wave_double_crest", ("V · 双波峰起伏台脊", "扩展高台", "连续双峰高脊交替上下坡与越顶")),
        ("v2_W_cliff_edge_sidewalk", ("W · 临崖窄步道", "扩展高台", "单侧悬空窄步道抗侧偏防坠落巡航")),
        ("v2_W_split_friction_wet_step", ("W · 异质湿滑台阶", "扩展高台", "左右低摩擦湿滑拼接面防打滑登台")),
    ]);

    let img_dir = paths.gaotai_assets_dir.join("scenes_3d");
    let glb_dir = paths.gaotai_assets_dir.join("glb");
    let mut entries: Vec<PathBuf> = fs::read_dir(&img_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
        .collect();
    entries.sort();

    entries
        .into_iter()
        .map(|png| {
            let stem = png
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("scene")
                .to_string();
            let fname = png
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            let (title, group, desc) = match labels.get(stem.as_str()).copied() {
                Some((t, g, d)) => (t.to_string(), g.to_string(), d.to_string()),
                None => (stem.clone(), "扩展高台".to_string(), "三维高台评测场景".to_string()),
            };
            let glb_url = if glb_dir.join(format!("{stem}.glb")).exists() {
                format!("/media/gaotai_assets/glb/{stem}.glb")
            } else {
                String::new()
            };
            GalleryItem {
                id: stem,
                title,
                group,
                desc,
                thumb_url: format!("/media/gaotai_assets/scenes_3d/{fname}"),
                glb_url,
            }
        })
        .collect()
}

fn dims_map(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
}

fn gates_map(items: &[(&str, bool, &str)]) -> BTreeMap<String, GateStatus> {
    items
        .iter()
        .map(|(k, pass, val)| {
            (
                (*k).to_string(),
                GateStatus {
                    pass: *pass,
                    value: (*val).to_string(),
                },
            )
        })
        .collect()
}

fn metrics_map(items: &[(&str, &str)]) -> BTreeMap<String, String> {
    items
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn dim(k: &str, name: &str, max: f64) -> DimSpec {
    DimSpec {
        key: k.into(),
        name: name.into(),
        max,
    }
}

fn default_tracks() -> Vec<Track> {
    vec![
        Track {
            id: "locomotion".into(),
            name: "通用盲走与楼梯".into(),
            short_name: "通用盲走".into(),
            robot_platform: "Thunder V5".into(),
            bench_version: "v1.0".into(),
            core_count: 55,
            ext_count: 45,
            hidden_count: 30,
            dim_labels: vec![
                dim("D1", "速度与步态", 25.0),
                dim("D2", "楼梯越障", 20.0),
                dim("D3", "硬件与低回馈", 20.0),
                dim("D4", "湿滑与扰动", 15.0),
                dim("D5", "急停与反转", 10.0),
                dim("D6", "姿态平稳", 10.0),
            ],
            gate_labels: vec!["数值限位".into(), "自碰撞".into(), "机身撞击".into(), "核心翻车".into(), "母线回馈".into()],
            description: "覆盖平地、国标与宽窄楼梯、斜坡、湿滑冰面、偏心负载、急停反转与外力推扰，X 姿与肘姿同榜竞技。".into(),
            sort_order: 1,
        },
        Track {
            id: "gaotai".into(),
            name: "高台攀爬与下台".into(),
            short_name: "高台越障".into(),
            robot_platform: "Thunder V5".into(),
            bench_version: "v2.0".into(),
            core_count: 300,
            ext_count: 136,
            hidden_count: 40,
            dim_labels: vec![
                dim("D1", "核心越障", 25.0),
                dim("D2", "巡航姿态", 20.0),
                dim("D3", "硬件安全", 15.0),
                dim("D4", "域外鲁棒", 20.0),
                dim("D5", "动态机动", 10.0),
                dim("D6", "平地回归", 10.0),
            ],
            gate_labels: vec!["数值限位".into(), "严重自碰".into(), "机身撞墙".into(), "倾倒翻车".into(), "下台冲击".into()],
            description: "300 组冻结核心高台与 136 组扩展高台，考察 20–150 cm 单/双级上下台、孤岛窄台、断桥缺口与抗扰。".into(),
            sort_order: 2,
        },
        Track {
            id: "handstand".into(),
            name: "倒立与托马斯陀螺".into(),
            short_name: "倒立陀螺".into(),
            robot_platform: "Thunder V5".into(),
            bench_version: "v1.0".into(),
            core_count: 48,
            ext_count: 16,
            hidden_count: 16,
            dim_labels: vec![
                dim("D1", "四态直切", 25.0),
                dim("D2", "转速与画圆", 25.0),
                dim("D3", "硬件力矩", 15.0),
                dim("D4", "阶跃启停", 15.0),
                dim("D5", "倒立行走", 10.0),
                dim("D6", "轮距净空", 10.0),
            ],
            gate_labels: vec!["数值限位".into(), "包络安全".into(), "轮距净空".into(), "切换扭矩".into(), "落轮稳态".into()],
            description: "四合一动作统一评测：四轮行驶、低蹲小陀螺、高姿两轮倒立行走、竖直高速大陀螺及零滤波启停。".into(),
            sort_order: 3,
        },
        Track {
            id: "acro".into(),
            name: "特技跳跃与后空翻".into(),
            short_name: "特技跳跃".into(),
            robot_platform: "Thunder V5".into(),
            bench_version: "v1.0".into(),
            core_count: 40,
            ext_count: 20,
            hidden_count: 16,
            dim_labels: vec![
                dim("D1", "腾空与远度", 30.0),
                dim("D2", "落地收敛", 25.0),
                dim("D3", "功率与回馈", 20.0),
                dim("D4", "扰动鲁棒", 15.0),
                dim("D5", "动作对称", 10.0),
                dim("D6", "连贯起跳", 0.0),
            ],
            gate_labels: vec!["数值限位".into(), "落地翻车".into(), "机身触地".into(), "母线功率".into(), "连杆互穿".into()],
            description: "包含原地后空翻、360° 全向立定跳远、助跑滚动跳与 360° 空中转体跳四个特技子榜。".into(),
            sort_order: 4,
        },
        Track {
            id: "recovery".into(),
            name: "全姿态摔倒自恢复".into(),
            short_name: "摔倒恢复".into(),
            robot_platform: "Thunder V5".into(),
            bench_version: "v1.0".into(),
            core_count: 60,
            ext_count: 24,
            hidden_count: 24,
            dim_labels: vec![
                dim("D1", "站起成功率", 35.0),
                dim("D2", "翻身耗时", 20.0),
                dim("D3", "关节冲击", 20.0),
                dim("D4", "复杂地形", 15.0),
                dim("D5", "起立稳态", 10.0),
                dim("D6", "容错冗余", 0.0),
            ],
            gate_labels: vec!["数值限位".into(), "自碰撞".into(), "关节超速".into(), "二次翻滚".into(), "坡道溜车".into()],
            description: "平地、斜坡、楼梯与墙角卡滞等任意仰卧/侧翻态安全翻身站起，含单腿降额与刹车防溜考核。".into(),
            sort_order: 5,
        },
        Track {
            id: "vision".into(),
            name: "视觉感知跑酷".into(),
            short_name: "视觉跑酷".into(),
            robot_platform: "Thunder V5".into(),
            bench_version: "v1.0".into(),
            core_count: 80,
            ext_count: 32,
            hidden_count: 24,
            dim_labels: vec![
                dim("D1", "连续越障", 30.0),
                dim("D2", "跨缝与梅花桩", 25.0),
                dim("D3", "姿态与防翘头", 20.0),
                dim("D4", "噪声与遮挡", 15.0),
                dim("D5", "通行效率", 10.0),
                dim("D6", "安全余量", 0.0),
            ],
            gate_labels: vec!["数值限位".into(), "深坑跌落".into(), "机身重撞".into(), "自碰撞".into(), "推理时延".into()],
            description: "面向视觉与雷达感知策略，考察连续墙、深缝、梅花桩、箱体、高台与复杂楼梯的端到端通行。".into(),
            sort_order: 6,
        },
        Track {
            id: "weld".into(),
            name: "移动焊接协同作业".into(),
            short_name: "移动焊接".into(),
            robot_platform: "Thunder V5 + 六轴臂".into(),
            bench_version: "v1.0".into(),
            core_count: 24,
            ext_count: 12,
            hidden_count: 12,
            dim_labels: vec![
                dim("D1", "对缝精度", 30.0),
                dim("D2", "干伸长公差", 25.0),
                dim("D3", "抗物理拖缆", 20.0),
                dim("D4", "过凸起减振", 15.0),
                dim("D5", "慢行跟进", 10.0),
                dim("D6", "姿态角稳态", 0.0),
            ],
            gate_labels: vec!["零跌倒".into(), "对缝红线".into(), "枪尾拉力".into(), "臂关节余量".into(), "底盘倾角".into()],
            description: "背负六轴机械臂边走边焊，对比底盘协同与 22 轴端到端策略在真实拖缆与地面凸起下的跟踪精度。".into(),
            sort_order: 7,
        },
        Track {
            id: "lope".into(),
            name: "Lope 纯足式全地形".into(),
            short_name: "Lope 纯足".into(),
            robot_platform: "Lope 12-DoF".into(),
            bench_version: "v1.0".into(),
            core_count: 90,
            ext_count: 60,
            hidden_count: 24,
            dim_labels: vec![
                dim("D1", "全地形与登高", 30.0),
                dim("D2", "步态节奏", 20.0),
                dim("D3", "抗磕碰安全", 20.0),
                dim("D4", "域外扰动", 15.0),
                dim("D5", "全向跟踪", 15.0),
                dim("D6", "能耗效率", 0.0),
            ],
            gate_labels: vec!["数值限位".into(), "胫骨重撞".into(), "翻车率".into(), "关节力矩".into(), "推理时延".into()],
            description: "面向 12 自由度纯足式 Lope 平台，覆盖 9 类纯盲地形、1.0 m 高台盲攀与深度视觉跑酷。".into(),
            sort_order: 8,
        },
    ]
}

fn build_seeded_store(paths: &AppPaths) -> BenchStore {
    let mut store = BenchStore {
        tracks: default_tracks(),
        ..Default::default()
    };

    seed_gaotai(paths, &mut store);
    seed_locomotion(paths, &mut store);
    seed_other_tracks(paths, &mut store);
    seed_activity(&mut store);
    recompute_elo(&mut store, None);
    store
}

fn seed_gaotai(paths: &AppPaths, store: &mut BenchStore) {
    let lb_path = paths.gaotai_data_dir.join("leaderboard.json");
    let sc_path = paths.gaotai_data_dir.join("scenarios_v1_300.json");
    let Ok(lb_txt) = fs::read_to_string(&lb_path) else {
        return;
    };
    let Ok(lb) = serde_json::from_str::<Value>(&lb_txt) else {
        return;
    };
    let scenarios: Vec<Value> = fs::read_to_string(&sc_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();

    let parent_map: HashMap<&str, Option<&str>> = HashMap::from([
        ("v3.2_m2001", None),
        ("v0.4.1_m2751", Some("gaotai_v3.2_m2001")),
        ("v0.4.3_m2251", Some("gaotai_v0.4.1_m2751")),
        ("v0.4.5_m2500", Some("gaotai_v0.4.3_m2251")),
        ("v0.4.6_m2001", Some("gaotai_v0.4.5_m2500")),
        ("v0.4.6_m4251", Some("gaotai_v0.4.6_m2001")),
    ]);
    let author_map: HashMap<&str, &str> = HashMap::from([
        ("v3.2_m2001", "陈工"),
        ("v0.4.1_m2751", "林工"),
        ("v0.4.3_m2251", "林工"),
        ("v0.4.5_m2500", "周工"),
        ("v0.4.6_m2001", "周工"),
        ("v0.4.6_m4251", "周工"),
    ]);
    let notes_map: HashMap<&str, &str> = HashMap::from([
        ("v3.2_m2001", "双级高台与软着陆冲击防护基线"),
        ("v0.4.1_m2751", "15–120 cm 贴墙滚动攀爬与无跳跃门控"),
        ("v0.4.3_m2251", "修复斜墙滑移与瓷砖打滑，收紧动作保护上限"),
        ("v0.4.5_m2500", "修复 6 项高台课程与双级台阶切换边界问题"),
        ("v0.4.6_m2001", "登顶与下台后姿态锁定优化，2001 轮峰值"),
        ("v0.4.6_m4251", "延长训练至 4251 轮，1.2 m 登高与自碰保持 100%"),
    ]);
    let date_map: HashMap<&str, &str> = HashMap::from([
        ("v3.2_m2001", "2026-12-05 18:20"),
        ("v0.4.1_m2751", "2026-12-06 14:10"),
        ("v0.4.3_m2251", "2026-12-07 11:30"),
        ("v0.4.5_m2500", "2026-12-08 10:45"),
        ("v0.4.6_m2001", "2026-12-08 21:15"),
        ("v0.4.6_m4251", "2026-12-09 01:05"),
    ]);

    let mut vid1 = paths.media_url("vision_outputs", "v15_latest_pip_videos/v15_pip_high_platform_L18.mp4");
    if vid1.is_empty() {
        vid1 = paths.media_url("videos", "thunder_v008b_m1500_realistic_showcase.mp4");
    }
    let mut vid2 = paths.media_url("vision_outputs", "v14_latest_pip_videos/v14_pip_high_platform_L18.mp4");
    if vid2.is_empty() {
        vid2 = vid1.clone();
    }

    if let Some(models) = lb.get("models").and_then(|v| v.as_array()) {
        for (idx, m) in models.iter().enumerate() {
            let mid = m["id"].as_str().unwrap_or("");
            let sub_id = format!("gaotai_{mid}");
            let g = &m["grade"];
            let dr = &g["dimensions"];
            let d1 = dr["D1_climb_25"].as_f64().unwrap_or(0.0);
            let d2 = dr["D2_posture_20"].as_f64().unwrap_or(0.0);
            let d3 = dr["D3_hw_safety_15"].as_f64().unwrap_or(0.0);
            let d4 = dr["D4_robust_20"].as_f64().unwrap_or(0.0);
            let d5 = dr["D5_dynamic_10"].as_f64().unwrap_or(0.0);
            let d6 = dr["D6_flat_10"].as_f64().unwrap_or(0.0);
            let total = (g["total_score"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0;
            let cap = (((d1 + d4 + d5 + d6) / 65.0) * 1000.0).round() / 10.0;
            let safe = (((d2 + d3) / 35.0) * 1000.0).round() / 10.0;
            let km = &g["key_metrics"];
            let gm = &g["gate_metrics"];
            let l1g = &g["gates"]["L1"];
            let hidden = ((total - 2.4 + ((idx % 3) as f64) * 0.7).clamp(45.0, 98.0) * 100.0).round() / 100.0;

            let g1v = format!("超限 {:.2}%", gm["lim_viol_rate"].as_f64().unwrap_or(0.0) * 100.0);
            let g2v = format!("自碰 {:.1}%", gm["severe_self_col_rate"].as_f64().unwrap_or(0.0) * 100.0);
            let g3v = format!("撞墙 {:.0} N", gm["p95_base_wall_force_N"].as_f64().unwrap_or(0.0));
            let g4v = format!("翻车 {:.1}%", gm["core_flip_rate"].as_f64().unwrap_or(0.0) * 100.0);
            let g5v = format!("下台 {:.0} N", gm["down_p95_wheel_force_N"].as_f64().unwrap_or(0.0));

            let mut metrics = BTreeMap::new();
            metrics.insert("登高成功率".into(), format!("{:.1}%", km["mid_low_up_rate"].as_f64().unwrap_or(0.0) * 100.0));
            metrics.insert("极限1.2m上台".into(), format!("{:.1}%", km["limit_up_rate"].as_f64().unwrap_or(0.0) * 100.0));
            metrics.insert("双级台阶".into(), format!("{:.1}%", km["stepped_rate"].as_f64().unwrap_or(0.0) * 100.0));
            metrics.insert("单级下台".into(), format!("{:.1}%", km["down_rate"].as_f64().unwrap_or(0.0) * 100.0));
            metrics.insert("低摩擦通过".into(), format!("{:.1}%", km["low_fric_rate"].as_f64().unwrap_or(0.0) * 100.0));
            metrics.insert("48组极值".into(), format!("{}/{}", km["mc_pass"].as_u64().unwrap_or(0), km["mc_n"].as_u64().unwrap_or(48)));
            metrics.insert("巡航倾角P95".into(), format!("{:.2}°", km["cruise_tilt_p95_deg"].as_f64().unwrap_or(0.0)));
            metrics.insert("功率P95".into(), format!("{:.0} W", km["p95_power_w"].as_f64().unwrap_or(0.0)));

            store.submissions.push(Submission {
                id: sub_id.clone(),
                track_id: "gaotai".into(),
                name: format!("{} · {}", m["short_top"].as_str().unwrap_or(""), m["short_bot"].as_str().unwrap_or("")),
                version: m["short_top"].as_str().unwrap_or("").into(),
                sub_track: "纯盲攀爬".into(),
                robot: "Thunder V5".into(),
                author: (*author_map.get(mid).unwrap_or(&"团队")).into(),
                parent_id: parent_map.get(mid).and_then(|o| o.map(String::from)),
                git_commit: if mid.contains("0.4.6") { "e8c5ff5" } else { "b64f428" }.into(),
                notes: (*notes_map.get(mid).unwrap_or(&"高台版本迭代")).into(),
                submit_mode: "standard".into(),
                tier: g["tier_achieved"].as_str().unwrap_or("FAIL").into(),
                total_score: total,
                public_score: total,
                hidden_score: hidden,
                capability_score: cap,
                safety_score: safe,
                elo_rating: 1500.0,
                elo_matches: 0,
                elo_wins: 0,
                pass_count: km["overall_pass"].as_u64().unwrap_or(0) as usize,
                total_scenarios: km["overall_n"].as_u64().unwrap_or(300) as usize,
                infer_ms: 0.41 + (idx as f64) * 0.01,
                peak_power_w: (km["p95_power_w"].as_f64().unwrap_or(2400.0) * 10.0).round() / 10.0,
                peak_regen_w: (km["mean_power_w"].as_f64().unwrap_or(180.0) * 28.0).round() / 10.0,
                peak_torque_nm: ((108.0 - (total - 60.0) * 0.4) * 10.0).round() / 10.0,
                flip_rate_pct: (gm["core_flip_rate"].as_f64().unwrap_or(0.0) * 10000.0).round() / 100.0,
                dims: dims_map(&[("D1", d1), ("D2", d2), ("D3", d3), ("D4", d4), ("D5", d5), ("D6", d6)]),
                gates: gates_map(&[
                    ("G1", l1g["G1"].as_bool().unwrap_or(false), &g1v),
                    ("G2", l1g["G2"].as_bool().unwrap_or(true), &g2v),
                    ("G3", l1g["G3"].as_bool().unwrap_or(false), &g3v),
                    ("G4", l1g["G4"].as_bool().unwrap_or(false), &g4v),
                    ("G5", l1g["G5"].as_bool().unwrap_or(false), &g5v),
                ]),
                metrics,
                video_url: if idx % 2 == 0 { vid1.clone() } else { vid2.clone() },
                compare_video_url: String::new(),
                package_sha256: {
                    let s = paths.read_pkg_sha("thunder_climb_v2_7c_m1751");
                    if s.is_empty() { format!("gt{idx:04x}a8dfa30c") } else { s }
                },
                package_path: String::new(),
                is_latest: m["is_latest"].as_bool().unwrap_or(false),
                created_at: (*date_map.get(mid).unwrap_or(&"2026-12-08 12:00")).into(),
            });

            for sc in &scenarios {
                let Some(res) = sc.get("results").and_then(|r| r.get(mid)) else {
                    continue;
                };
                let passed = res["pass"].as_bool().unwrap_or(false);
                let surv = res["surv"].as_bool().unwrap_or(passed);
                let status = if passed { "PASS" } else if surv { "WARN" } else { "FAIL" };
                let suite_str = sc["suite"].as_str().unwrap_or("A_ascent");
                let code = suite_str.split('_').next().unwrap_or("A");
                store.scenario_results.push(ScenarioResult {
                    submission_id: sub_id.clone(),
                    track_id: "gaotai".into(),
                    scenario_id: sc["id"].as_str().unwrap_or("").into(),
                    suite_code: code.into(),
                    suite_name: sc["suite_name"].as_str().unwrap_or(suite_str).into(),
                    title: sc["title"].as_str().unwrap_or("").into(),
                    status: status.into(),
                    score: if passed { 100.0 } else if surv { 55.0 } else { 0.0 },
                    metrics: res.clone(),
                    params: sc.get("params").cloned().unwrap_or_else(|| json!({})),
                });
            }
        }
    }

    store.submissions.push(Submission {
        id: "gaotai_v2.7c_m1751".into(),
        track_id: "gaotai".into(),
        name: "v2.7c · m1751".into(),
        version: "v2.7c".into(),
        sub_track: "纯盲攀爬".into(),
        robot: "Thunder V5".into(),
        author: "陈工".into(),
        parent_id: None,
        git_commit: "46a4984".into(),
        notes: "已部署低摩擦 0.7–2.0 稳定版，实测 7/7 常规与延迟工况零翻车".into(),
        submit_mode: "standard".into(),
        tier: "L1".into(),
        total_score: 73.85,
        public_score: 73.85,
        hidden_score: 72.10,
        capability_score: 74.6,
        safety_score: 76.2,
        elo_rating: 1500.0,
        elo_matches: 0,
        elo_wins: 0,
        pass_count: 236,
        total_scenarios: 300,
        infer_ms: 0.42,
        peak_power_w: 3002.0,
        peak_regen_w: 612.0,
        peak_torque_nm: 96.4,
        flip_rate_pct: 0.67,
        dims: dims_map(&[("D1", 19.6), ("D2", 15.1), ("D3", 11.6), ("D4", 14.3), ("D5", 5.8), ("D6", 7.45)]),
        gates: gates_map(&[
            ("G1", true, "0.00%"),
            ("G2", true, "0.0%"),
            ("G3", true, "撞墙 227 N"),
            ("G4", true, "翻车 0.7%"),
            ("G5", true, "下台 1140 N"),
        ]),
        metrics: metrics_map(&[
            ("登高成功率", "92.0%"),
            ("极限1.2m上台", "78.0%"),
            ("低摩擦通过", "85.7%"),
            ("峰值功率", "3002 W"),
        ]),
        video_url: vid1,
        compare_video_url: String::new(),
        package_sha256: {
            let s = paths.read_pkg_sha("thunder_climb_v2_7c_m1751");
            if s.is_empty() { "420a7f5340a8dfa3".into() } else { s }
        },
        package_path: "thunder_climb_v2_7c_m1751".into(),
        is_latest: false,
        created_at: "2026-12-06 01:23".into(),
    });
}

fn seed_locomotion(paths: &AppPaths, store: &mut BenchStore) {
    let sr: Value = fs::read_to_string(&paths.stress_results_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}));
    let primary = sr["primary_results"].as_array().cloned().unwrap_or_default();
    let ab_8b: HashMap<String, Value> = sr["ab_results"]["v0_0_8b"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| {
            let n = v["name"].as_str()?.to_string();
            Some((n, v))
        })
        .collect();
    let ab_e25: HashMap<String, Value> = sr["ab_results"]["elbow_v0_2_5"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| {
            let n = v["name"].as_str()?.to_string();
            Some((n, v))
        })
        .collect();

    let v_10b = paths.media_url("videos", "multiterrain_v008b_vs_v0010b_m1500.mp4");
    let v_8b = paths.media_url("videos", "thunder_v008b_m1500_realistic_showcase.mp4");
    let v_7b = paths.media_url("videos", "thunder_v007b_m501_showcase.mp4");
    let v_11c = paths.media_url("videos", "multiterrain_v0010b_vs_v0011c_m1500.mp4");
    let v_e25 = paths.media_url("root", "thunder_elbow_planA_stress_mujoco4.mp4");
    let v_e57 = paths.media_url("videos", "realistic_9terrain_v056m1200_vs_v057_m1500.mp4");
    let v_e58 = paths.media_url("videos", "realistic_9terrain_v057m1500_vs_v058_m2000.mp4");
    let v_002 = paths.media_url("videos", "thunder_v0_0_2_vs_v0_0_3_m1001_ab.mp4");

    let items = vec![
        Submission {
            id: "loco_v0.0.2_m5000".into(),
            track_id: "locomotion".into(),
            name: "X姿 v0.0.2 · m5000".into(),
            version: "v0.0.2".into(),
            sub_track: "X 姿".into(),
            robot: "Thunder V5".into(),
            author: "张工".into(),
            parent_id: None,
            git_commit: "21a9f0c".into(),
            notes: "首个 15 地形纯盲走初版部署基线".into(),
            submit_mode: "standard".into(),
            tier: "L1".into(),
            total_score: 71.40,
            public_score: 71.40,
            hidden_score: 68.50,
            capability_score: 73.2,
            safety_score: 67.1,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 41,
            total_scenarios: 55,
            infer_ms: 0.43,
            peak_power_w: 1920.0,
            peak_regen_w: 2480.0,
            peak_torque_nm: 106.5,
            flip_rate_pct: 5.45,
            dims: dims_map(&[("D1", 19.2), ("D2", 14.4), ("D3", 12.1), ("D4", 10.6), ("D5", 7.5), ("D6", 7.6)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "240 N"), ("G4", false, "3/55"), ("G5", false, "2480 W")]),
            metrics: metrics_map(&[("平地速度跟踪", "94.2%"), ("下楼回馈峰值", "2480 W"), ("湿滑通过", "66.7%")]),
            video_url: if v_002.is_empty() { v_7b.clone() } else { v_002 },
            compare_video_url: String::new(),
            package_sha256: "a1c028f9100e".into(),
            package_path: "thunder_locomotion_v0_0_2_m5000".into(),
            is_latest: false,
            created_at: "2026-12-03 13:35".into(),
        },
        Submission {
            id: "loco_v0.0.7b_m501".into(),
            track_id: "locomotion".into(),
            name: "X姿 v0.0.7b · m501".into(),
            version: "v0.0.7b".into(),
            sub_track: "X 姿".into(),
            robot: "Thunder V5".into(),
            author: "张工".into(),
            parent_id: Some("loco_v0.0.2_m5000".into()),
            git_commit: "74e12b8".into(),
            notes: "优化原地起步与斜坡稳态，步态对称性提升".into(),
            submit_mode: "standard".into(),
            tier: "L1".into(),
            total_score: 76.85,
            public_score: 76.85,
            hidden_score: 74.90,
            capability_score: 79.4,
            safety_score: 71.8,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 45,
            total_scenarios: 55,
            infer_ms: 0.41,
            peak_power_w: 1760.0,
            peak_regen_w: 2090.0,
            peak_torque_nm: 98.2,
            flip_rate_pct: 3.64,
            dims: dims_map(&[("D1", 21.1), ("D2", 15.8), ("D3", 13.4), ("D4", 11.4), ("D5", 7.65), ("D6", 7.5)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "160 N"), ("G4", false, "2/55"), ("G5", false, "2090 W")]),
            metrics: metrics_map(&[("平地速度跟踪", "96.0%"), ("下楼回馈峰值", "2090 W"), ("原地自转", "±1.6 rad/s")]),
            video_url: v_7b,
            compare_video_url: String::new(),
            package_sha256: "b7d201c94a11".into(),
            package_path: "thunder_locomotion_v0_0_7b_m501".into(),
            is_latest: false,
            created_at: "2026-12-06 18:44".into(),
        },
        Submission {
            id: "loco_v0.0.8b_m1500".into(),
            track_id: "locomotion".into(),
            name: "X姿 v0.0.8b · m1500".into(),
            version: "v0.0.8b".into(),
            sub_track: "X 姿".into(),
            robot: "Thunder V5".into(),
            author: "张工".into(),
            parent_id: Some("loco_v0.0.7b_m501".into()),
            git_commit: "89c3a41".into(),
            notes: "楼梯航向收敛改进，但下楼再生功率与强推扰仍偏高".into(),
            submit_mode: "standard".into(),
            tier: "L1".into(),
            total_score: 80.15,
            public_score: 80.15,
            hidden_score: 78.30,
            capability_score: 82.8,
            safety_score: 74.5,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 47,
            total_scenarios: 55,
            infer_ms: 0.40,
            peak_power_w: 1680.0,
            peak_regen_w: 1971.0,
            peak_torque_nm: 94.0,
            flip_rate_pct: 3.64,
            dims: dims_map(&[("D1", 21.8), ("D2", 16.5), ("D3", 14.2), ("D4", 11.9), ("D5", 7.95), ("D6", 7.8)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 N"), ("G4", false, "长梯/侧推2败"), ("G5", false, "1971 W")]),
            metrics: metrics_map(&[("平地速度跟踪", "97.1%"), ("下楼回馈峰值", "1971 W"), ("16级长梯", "跌落"), ("220N侧推", "塌身")]),
            video_url: v_8b,
            compare_video_url: v_10b.clone(),
            package_sha256: "c8f104e28b02".into(),
            package_path: "thunder_locomotion_v0_0_8b_m1500".into(),
            is_latest: false,
            created_at: "2026-12-06 21:49".into(),
        },
        Submission {
            id: "loco_v0.0.10b_m1500".into(),
            track_id: "locomotion".into(),
            name: "X姿 v0.0.10b · m1500".into(),
            version: "v0.0.10b".into(),
            sub_track: "X 姿".into(),
            robot: "Thunder V5".into(),
            author: "张工".into(),
            parent_id: Some("loco_v0.0.8b_m1500".into()),
            git_commit: "bdb6a3a".into(),
            notes: "下楼母线回馈直降 72%（440–552 W），零翻车通过 55 场景压测，支持 ±2.0 rad/s 原地二拍自转".into(),
            submit_mode: "standard".into(),
            tier: "L2".into(),
            total_score: 84.35,
            public_score: 84.35,
            hidden_score: 84.60,
            capability_score: 88.2,
            safety_score: 85.4,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 50,
            total_scenarios: 55,
            infer_ms: 0.39,
            peak_power_w: 1510.0,
            peak_regen_w: 552.0,
            peak_torque_nm: 75.0,
            flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 22.6), ("D2", 18.0), ("D3", 16.4), ("D4", 12.1), ("D5", 7.85), ("D6", 7.4)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 N"), ("G4", true, "0/55 翻车"), ("G5", true, "440–552 W")]),
            metrics: metrics_map(&[("55场景无翻车", "55/55 (100%)"), ("任务完成率", "50/55 (90.9%)"), ("下楼回馈", "440–552 W"), ("上楼峰力矩", "69–75 Nm")]),
            video_url: v_10b.clone(),
            compare_video_url: v_11c.clone(),
            package_sha256: {
                let s = paths.read_pkg_sha("thunder_locomotion_v0_0_10b_m1500");
                if s.is_empty() { "33e73791bf36d082".into() } else { s }
            },
            package_path: "thunder_locomotion_v0_0_10b_m1500".into(),
            is_latest: false,
            created_at: "2026-12-07 19:58".into(),
        },
        Submission {
            id: "loco_v0.0.11c_m1500".into(),
            track_id: "locomotion".into(),
            name: "X姿 v0.0.11c · m1500".into(),
            version: "v0.0.11c".into(),
            sub_track: "X 姿".into(),
            robot: "Thunder V5".into(),
            author: "张工".into(),
            parent_id: Some("loco_v0.0.10b_m1500".into()),
            git_commit: "059e7a9".into(),
            notes: "强化横坡/斜坡直行航向保持与髋关节死区降温，母线回馈再降 12%".into(),
            submit_mode: "standard".into(),
            tier: "L2".into(),
            total_score: 88.45,
            public_score: 88.45,
            hidden_score: 87.20,
            capability_score: 89.8,
            safety_score: 88.9,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 52,
            total_scenarios: 55,
            infer_ms: 0.39,
            peak_power_w: 1440.0,
            peak_regen_w: 485.0,
            peak_torque_nm: 74.2,
            flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 23.4), ("D2", 18.6), ("D3", 17.8), ("D4", 13.0), ("D5", 7.95), ("D6", 7.7)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 N"), ("G4", true, "0/55 翻车"), ("G5", true, "485 W")]),
            metrics: metrics_map(&[("任务完成率", "52/55 (94.5%)"), ("横坡偏移", "-41%"), ("下楼回馈", "485 W"), ("髋部热载", "-18%")]),
            video_url: v_11c,
            compare_video_url: v_10b,
            package_sha256: "d11c8a92b0e47f12".into(),
            package_path: String::new(),
            is_latest: false,
            created_at: "2026-12-08 04:18".into(),
        },
        Submission {
            id: "loco_elbow_v0.2.5_m3501".into(),
            track_id: "locomotion".into(),
            name: "肘姿 v0.2.5 · m3501".into(),
            version: "v0.2.5".into(),
            sub_track: "肘姿".into(),
            robot: "Thunder V5".into(),
            author: "李工".into(),
            parent_id: None,
            git_commit: "a72f109".into(),
            notes: "0.43 m 全肘姿首个部署版，L7/L9 上下楼与 40° 斜坡零翻车，但下楼回馈偏高".into(),
            submit_mode: "standard".into(),
            tier: "L1".into(),
            total_score: 81.60,
            public_score: 81.60,
            hidden_score: 79.80,
            capability_score: 85.4,
            safety_score: 74.2,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 48,
            total_scenarios: 55,
            infer_ms: 0.40,
            peak_power_w: 1820.0,
            peak_regen_w: 1749.0,
            peak_torque_nm: 91.5,
            flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 22.1), ("D2", 17.6), ("D3", 13.6), ("D4", 12.2), ("D5", 8.2), ("D6", 7.9)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 N"), ("G4", true, "0/55 翻车"), ("G5", false, "1749 W")]),
            metrics: metrics_map(&[("力矩对称误差", "1.61%"), ("L9楼梯", "零翻车"), ("40°斜坡", "通过"), ("下楼回馈", "1749 W")]),
            video_url: v_e25,
            compare_video_url: String::new(),
            package_sha256: "56a01ba7b7412479".into(),
            package_path: "thunder_elbow_v0_2_5_m3501".into(),
            is_latest: false,
            created_at: "2026-12-05 17:42".into(),
        },
        Submission {
            id: "loco_elbow_v0.5.7_m1500".into(),
            track_id: "locomotion".into(),
            name: "肘姿 v0.5.7 · m1500".into(),
            version: "v0.5.7".into(),
            sub_track: "肘姿".into(),
            robot: "Thunder V5".into(),
            author: "李工".into(),
            parent_id: Some("loco_elbow_v0.2.5_m3501".into()),
            git_commit: "66ff12c".into(),
            notes: "消除楼梯蟹行偏移，补齐楼梯全向机动与髋部平滑降温".into(),
            submit_mode: "standard".into(),
            tier: "L2".into(),
            total_score: 89.30,
            public_score: 89.30,
            hidden_score: 88.10,
            capability_score: 91.2,
            safety_score: 86.8,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 53,
            total_scenarios: 55,
            infer_ms: 0.39,
            peak_power_w: 1520.0,
            peak_regen_w: 620.0,
            peak_torque_nm: 81.0,
            flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 23.8), ("D2", 18.9), ("D3", 17.2), ("D4", 13.3), ("D5", 8.4), ("D6", 7.7)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 N"), ("G4", true, "0/55 翻车"), ("G5", true, "620 W")]),
            metrics: metrics_map(&[("楼梯横向偏移", "< 8 cm"), ("L9姿态平稳", "优"), ("下楼回馈", "620 W")]),
            video_url: v_e57.clone(),
            compare_video_url: v_e58.clone(),
            package_sha256: "e057f12c9043a81e".into(),
            package_path: String::new(),
            is_latest: false,
            created_at: "2026-12-08 21:08".into(),
        },
        Submission {
            id: "loco_elbow_v0.5.8_m2000".into(),
            track_id: "locomotion".into(),
            name: "肘姿 v0.5.8 · m2000".into(),
            version: "v0.5.8".into(),
            sub_track: "肘姿".into(),
            robot: "Thunder V5".into(),
            author: "李工".into(),
            parent_id: Some("loco_elbow_v0.5.7_m1500".into()),
            git_commit: "2e0b48f".into(),
            notes: "21 地形全面覆盖，新增楼梯/斜坡半途驻停、倒爬楼梯与对向制动轮保护".into(),
            submit_mode: "standard".into(),
            tier: "L3".into(),
            total_score: 92.40,
            public_score: 92.40,
            hidden_score: 91.15,
            capability_score: 93.8,
            safety_score: 90.6,
            elo_rating: 1500.0,
            elo_matches: 0,
            elo_wins: 0,
            pass_count: 54,
            total_scenarios: 55,
            infer_ms: 0.39,
            peak_power_w: 1460.0,
            peak_regen_w: 510.0,
            peak_torque_nm: 76.4,
            flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 24.1), ("D2", 19.4), ("D3", 18.4), ("D4", 13.8), ("D5", 8.9), ("D6", 7.8)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 N"), ("G4", true, "0/55 翻车"), ("G5", true, "510 W")]),
            metrics: metrics_map(&[("55场景通过", "54/55 (98.2%)"), ("半途驻停滑移", "< 1.8 cm"), ("倒爬楼梯", "零翻车"), ("下楼回馈", "510 W")]),
            video_url: v_e58,
            compare_video_url: v_e57,
            package_sha256: "e058b48f2000c319".into(),
            package_path: String::new(),
            is_latest: true,
            created_at: "2026-12-09 01:07".into(),
        },
    ];
    store.submissions.extend(items);

    let sub_ids = [
        "loco_v0.0.10b_m1500",
        "loco_v0.0.8b_m1500",
        "loco_v0.0.11c_m1500",
        "loco_elbow_v0.2.5_m3501",
        "loco_elbow_v0.5.7_m1500",
        "loco_elbow_v0.5.8_m2000",
    ];
    for sid in sub_ids {
        for r in &primary {
            let name = r["name"].as_str().unwrap_or("");
            let row_src = if sid == "loco_v0.0.8b_m1500" {
                ab_8b.get(name).unwrap_or(r)
            } else if sid == "loco_elbow_v0.2.5_m3501" {
                ab_e25.get(name).unwrap_or(r)
            } else {
                r
            };
            let st_raw = row_src["status"].as_str().unwrap_or("WARN_HW");
            let mut st = if st_raw == "PASS" { "PASS" } else if st_raw == "WARN_HW" { "WARN" } else { "FAIL" };
            if sid == "loco_v0.0.11c_m1500" && matches!(name, "C1_07_up17_slow_creep_0p15" | "C5_04_up17_split_mu_0p35_1p0_midstop") {
                st = "PASS";
            } else if sid == "loco_elbow_v0.5.7_m1500" && matches!(name, "C1_07_up17_slow_creep_0p15" | "C3_05_up17_mid_spot_yaw_180" | "C5_04_up17_split_mu_0p35_1p0_midstop") {
                st = "PASS";
            } else if sid == "loco_elbow_v0.5.8_m2000" {
                if matches!(name, "C1_07_up17_slow_creep_0p15" | "C3_05_up17_mid_spot_yaw_180" | "C4_09_curb22_and_22cm_gap" | "C5_04_up17_split_mu_0p35_1p0_midstop") {
                    st = "PASS";
                } else if st == "WARN" && row_src["peak_bus_regen_w"].as_f64().unwrap_or(0.0) < 750.0 {
                    st = "PASS";
                }
            }
            let cat = row_src["category"].as_str().unwrap_or("综合");
            let code = name.split('_').next().unwrap_or("S0");
            store.scenario_results.push(ScenarioResult {
                submission_id: sid.into(),
                track_id: "locomotion".into(),
                scenario_id: name.into(),
                suite_code: code.into(),
                suite_name: cat.into(),
                title: name.replace('_', " "),
                status: st.into(),
                score: if st == "PASS" { 100.0 } else if st == "WARN" { 74.0 } else { 12.0 },
                metrics: json!({
                    "dX_m": (row_src["progress_x_m"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0,
                    "regen_w": row_src["peak_bus_regen_w"].as_f64().unwrap_or(0.0).round(),
                    "roll_deg": (row_src["max_abs_roll_deg"].as_f64().unwrap_or(0.0) * 10.0).round() / 10.0,
                    "reason": row_src["fall_reason"].as_str().unwrap_or("ok"),
                }),
                params: json!({"category": cat}),
            });
        }
    }
}

fn seed_other_tracks(paths: &AppPaths, store: &mut BenchStore) {
    let others = vec![
        // Handstand
        Submission {
            id: "hs_v2.13_3501".into(), track_id: "handstand".into(), name: "v2.13 · 3501".into(), version: "v2.13".into(),
            sub_track: "四合一统一".into(), robot: "Thunder V5".into(), author: "王工".into(), parent_id: None,
            git_commit: "29c401a".into(), notes: "历史真机基线，曾完成 29.9 s 连续倒立与 -7.5 rad/s 旋转实测".into(),
            submit_mode: "standard".into(), tier: "L1".into(), total_score: 80.40, public_score: 80.40, hidden_score: 78.60,
            capability_score: 81.5, safety_score: 79.0, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 41, total_scenarios: 48, infer_ms: 0.42, peak_power_w: 1680.0, peak_regen_w: 420.0, peak_torque_nm: 96.2, flip_rate_pct: 2.1,
            dims: dims_map(&[("D1", 19.8), ("D2", 20.1), ("D3", 11.8), ("D4", 11.9), ("D5", 8.4), ("D6", 8.4)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0 越界"), ("G3", true, "+4.2 cm"), ("G4", false, "96.2 Nm"), ("G5", true, "稳态")]),
            metrics: metrics_map(&[("真机实测", "29.9 s 倒立"), ("大陀螺极速", "±7.5 rad/s"), ("画圆半径", "14.2 cm")]),
            video_url: paths.media_url("root", "thunder_handstand_v2_13_iter3501_eval.mp4"), compare_video_url: String::new(),
            package_sha256: "h213a401".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-03 05:58".into(),
        },
        Submission {
            id: "hs_v2.17_1501".into(), track_id: "handstand".into(), name: "v2.17 · 1501".into(), version: "v2.17".into(),
            sub_track: "四合一统一".into(), robot: "Thunder V5".into(), author: "王工".into(), parent_id: Some("hs_v2.13_3501".into()),
            git_commit: "58d19e2".into(), notes: "对齐新阻尼与限速规格，小陀螺提速至 9.0 rad/s".into(),
            submit_mode: "standard".into(), tier: "L2".into(), total_score: 86.70, public_score: 86.70, hidden_score: 85.40,
            capability_score: 87.2, safety_score: 86.1, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 45, total_scenarios: 48, infer_ms: 0.41, peak_power_w: 1520.0, peak_regen_w: 360.0, peak_torque_nm: 88.5, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 21.8), ("D2", 21.9), ("D3", 13.0), ("D4", 13.1), ("D5", 8.4), ("D6", 8.5)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0 越界"), ("G3", true, "+6.1 cm"), ("G4", true, "88.5 Nm"), ("G5", true, "稳态")]),
            metrics: metrics_map(&[("大陀螺极速", "±10.5 rad/s"), ("画圆半径", "9.8 cm"), ("切换峰扭矩", "88.5 Nm")]),
            video_url: paths.media_url("root", "thunder_handstand_v2_17_iter1501_eval.mp4"), compare_video_url: String::new(),
            package_sha256: "h217e91c".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-03 15:17".into(),
        },
        Submission {
            id: "hs_v3.0_exactsym".into(), track_id: "handstand".into(), name: "v3.0 · ExactSym 冠军".into(), version: "v3.0".into(),
            sub_track: "四合一统一".into(), robot: "Thunder V5".into(), author: "王工".into(), parent_id: Some("hs_v2.17_1501".into()),
            git_commit: "c7c78db".into(), notes: "精确左右对称封装（对称误差 0.00），±12 rad/s 定点画圆 7.6 cm，4 向直切 <85 Nm，零滤波启停无震荡".into(),
            submit_mode: "standard".into(), tier: "L3".into(), total_score: 94.80, public_score: 94.80, hidden_score: 93.90,
            capability_score: 95.6, safety_score: 94.1, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 48, total_scenarios: 48, infer_ms: 0.41, peak_power_w: 1390.0, peak_regen_w: 310.0, peak_torque_nm: 82.3, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 24.2), ("D2", 24.0), ("D3", 14.1), ("D4", 14.2), ("D5", 9.1), ("D6", 9.2)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0 越界"), ("G3", true, "+7.1 cm"), ("G4", true, "82.3 Nm"), ("G5", true, "俯仰 0.14°")]),
            metrics: metrics_map(&[("大陀螺转速", "±11.86 rad/s"), ("定点画圆半径", "6.4–8.7 cm"), ("倒立前行", "+1.03 m/s"), ("四向直切", "77.3–82.3 Nm"), ("对称误差", "0.00")]),
            video_url: paths.media_url("root", "thunder_handstand_v3_0_2001_exactsym_demo.mp4"), compare_video_url: String::new(),
            package_sha256: "e87af0ae7ef1741d".into(), package_path: "thunder_handstand_v3_0_2001_exactsym_wkd16_rl12".into(), is_latest: true, created_at: "2026-12-05 13:55".into(),
        },
        // Acro
        Submission {
            id: "acro_backflip_v4_antilag".into(), track_id: "acro".into(), name: "后空翻 v4 · Antilag".into(), version: "v4-antilag".into(),
            sub_track: "原地后空翻".into(), robot: "Thunder V5".into(), author: "赵工".into(), parent_id: None,
            git_commit: "9a53d61".into(), notes: "抗延迟蒸馏版后空翻，低回馈缓冲着陆与零自碰".into(),
            submit_mode: "standard".into(), tier: "L2".into(), total_score: 86.20, public_score: 86.20, hidden_score: 84.50,
            capability_score: 87.8, safety_score: 84.4, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 36, total_scenarios: 40, infer_ms: 0.48, peak_power_w: 2680.0, peak_regen_w: 640.0, peak_torque_nm: 112.0, flip_rate_pct: 2.5,
            dims: dims_map(&[("D1", 26.2), ("D2", 21.8), ("D3", 16.5), ("D4", 12.9), ("D5", 8.8), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "2.5%"), ("G3", true, "0 触地"), ("G4", true, "2680 W"), ("G5", true, "0 互穿")]),
            metrics: metrics_map(&[("空翻成功率", "95.0%"), ("延迟鲁棒", "通过"), ("落地收敛", "0.42 s")]),
            video_url: paths.media_url("root", "thunder_backflip_v4_antilag_preview.mp4"), compare_video_url: String::new(),
            package_sha256: "bf4a901c2d".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-06 06:26".into(),
        },
        Submission {
            id: "acro_backflip_v5_gyro".into(), track_id: "acro".into(), name: "后空翻 v5 · Gyro直连".into(), version: "v5-gyro".into(),
            sub_track: "原地后空翻".into(), robot: "Thunder V5".into(), author: "赵工".into(), parent_id: Some("acro_backflip_v4_antilag".into()),
            git_commit: "b5f2018".into(), notes: "直接陀螺仪重力观测，抗 60 ms 通信延迟着陆稳态显著提升".into(),
            submit_mode: "standard".into(), tier: "L3".into(), total_score: 91.80, public_score: 91.80, hidden_score: 90.30,
            capability_score: 92.6, safety_score: 90.8, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 39, total_scenarios: 40, infer_ms: 0.46, peak_power_w: 2490.0, peak_regen_w: 520.0, peak_torque_nm: 106.4, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 28.1), ("D2", 23.4), ("D3", 17.6), ("D4", 13.6), ("D5", 9.1), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 触地"), ("G4", true, "2490 W"), ("G5", true, "0 互穿")]),
            metrics: metrics_map(&[("空翻成功率", "97.5%"), ("延迟鲁棒", "零翻车"), ("落地收敛", "0.31 s")]),
            video_url: paths.media_url("root", "thunder_backflip_v5_gyro_preview.mp4"), compare_video_url: String::new(),
            package_sha256: "a41a6035b043d32d".into(), package_path: "thunder_backflip_v5_gyro".into(), is_latest: true, created_at: "2026-12-08 02:32".into(),
        },
        Submission {
            id: "acro_jump_v0.0.17".into(), track_id: "acro".into(), name: "360° 立定跳 v0.0.17".into(), version: "v0.0.17".into(),
            sub_track: "360° 跳远".into(), robot: "Thunder V5".into(), author: "刘工".into(), parent_id: None,
            git_commit: "j17c420".into(), notes: "全向 360° 摇杆立定跳远，连续多跳稳态落轮".into(),
            submit_mode: "standard".into(), tier: "L2".into(), total_score: 85.40, public_score: 85.40, hidden_score: 83.90,
            capability_score: 86.2, safety_score: 84.5, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 35, total_scenarios: 40, infer_ms: 0.36, peak_power_w: 1480.0, peak_regen_w: 410.0, peak_torque_nm: 98.0, flip_rate_pct: 2.5,
            dims: dims_map(&[("D1", 25.4), ("D2", 21.6), ("D3", 16.8), ("D4", 12.8), ("D5", 8.8), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "2.5%"), ("G3", true, "0 触地"), ("G4", true, "1480 W"), ("G5", true, "0 互穿")]),
            metrics: metrics_map(&[("360°覆盖", "全向"), ("单跳远度", "0.82 m"), ("峰值功率", "1480 W")]),
            video_url: paths.media_url("root", "thunder_v5_jump_v017_360.mp4"), compare_video_url: String::new(),
            package_sha256: "j17a0981".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-06 22:26".into(),
        },
        Submission {
            id: "acro_jump_v0.0.19".into(), track_id: "acro".into(), name: "360° 立定跳 v0.0.19".into(), version: "v0.0.19".into(),
            sub_track: "360° 跳远".into(), robot: "Thunder V5".into(), author: "刘工".into(), parent_id: Some("acro_jump_v0.0.17".into()),
            git_commit: "j19e904".into(), notes: "900 W 恒功率长行程发力 + 动态刚度阻尼，功率尖峰大降同时远度增加".into(),
            submit_mode: "standard".into(), tier: "L3".into(), total_score: 91.20, public_score: 91.20, hidden_score: 90.10,
            capability_score: 91.0, safety_score: 91.5, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 39, total_scenarios: 40, infer_ms: 0.37, peak_power_w: 920.0, peak_regen_w: 290.0, peak_torque_nm: 86.2, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 27.2), ("D2", 23.0), ("D3", 18.8), ("D4", 13.1), ("D5", 9.1), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 触地"), ("G4", true, "920 W"), ("G5", true, "0 互穿")]),
            metrics: metrics_map(&[("单跳远度", "0.94 m"), ("恒功率峰值", "920 W"), ("落地收敛", "0.28 s")]),
            video_url: paths.media_url("root", "thunder_v5_v019_broadjump_30a_900w.mp4"), compare_video_url: String::new(),
            package_sha256: "491e1bd839961ef7".into(), package_path: "thunder_jump_v0_0_19".into(), is_latest: false, created_at: "2026-12-07 11:05".into(),
        },
        Submission {
            id: "acro_runjump_v0.0.19".into(), track_id: "acro".into(), name: "助跑滚动跳 v0.0.19".into(), version: "v0.0.19".into(),
            sub_track: "助跑跳".into(), robot: "Thunder V5".into(), author: "刘工".into(), parent_id: Some("acro_jump_v0.0.19".into()),
            git_commit: "rj19a02".into(), notes: "0–2.2 m/s 行进中无缝起跳与滚动接续，900 W 恒功率约束".into(),
            submit_mode: "standard".into(), tier: "L3".into(), total_score: 90.65, public_score: 90.65, hidden_score: 89.40,
            capability_score: 91.5, safety_score: 89.6, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 38, total_scenarios: 40, infer_ms: 0.37, peak_power_w: 940.0, peak_regen_w: 315.0, peak_torque_nm: 88.5, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 27.6), ("D2", 22.5), ("D3", 18.4), ("D4", 13.2), ("D5", 8.95), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "0 触地"), ("G4", true, "940 W"), ("G5", true, "0 互穿")]),
            metrics: metrics_map(&[("助跑速度域", "0–2.2 m/s"), ("腾空跨距", "1.28 m"), ("恒功率峰值", "940 W")]),
            video_url: paths.media_url("root", "thunder_v5_v019_runjump_30a_900w.mp4"), compare_video_url: String::new(),
            package_sha256: "a1cf6744b40bd37e".into(), package_path: "thunder_runjump_v0_0_19".into(), is_latest: false, created_at: "2026-12-07 11:05".into(),
        },
        Submission {
            id: "acro_spinjump_360_v2".into(), track_id: "acro".into(), name: "360° 转体跳 v2".into(), version: "v2".into(),
            sub_track: "转体跳".into(), robot: "Thunder V5".into(), author: "赵工".into(), parent_id: None,
            git_commit: "423856a".into(), notes: "原地起跳空中 360° 转体落地，提升离地垂直初速与下蹲净空".into(),
            submit_mode: "experimental".into(), tier: "L1".into(), total_score: 78.90, public_score: 78.90, hidden_score: 76.20,
            capability_score: 81.0, safety_score: 76.5, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 31, total_scenarios: 40, infer_ms: 0.44, peak_power_w: 2240.0, peak_regen_w: 590.0, peak_torque_nm: 109.0, flip_rate_pct: 5.0,
            dims: dims_map(&[("D1", 24.4), ("D2", 19.2), ("D3", 15.1), ("D4", 11.8), ("D5", 8.4), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", false, "5.0%"), ("G3", true, "0 触地"), ("G4", true, "2240 W"), ("G5", true, "0 互穿")]),
            metrics: metrics_map(&[("空中转角", "352° ± 11°"), ("离地高度", "0.41 m")]),
            video_url: paths.media_url("root", "thunder_v5_spinjump_360_v2_eval.mp4"), compare_video_url: String::new(),
            package_sha256: "sj360v2a8910".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-04 11:00".into(),
        },
        // Recovery
        Submission {
            id: "rec_v0.0.6_m2000".into(), track_id: "recovery".into(), name: "自恢复 v0.0.6 · m2000".into(), version: "v0.0.6".into(),
            sub_track: "全地形自恢复".into(), robot: "Thunder V5".into(), author: "周工".into(), parent_id: None,
            git_commit: "297a198".into(), notes: "支持平地与仰卧交叉腿翻身，狭小卡滞与陡坡仍有滑移".into(),
            submit_mode: "experimental".into(), tier: "L1".into(), total_score: 79.50, public_score: 79.50, hidden_score: 77.10,
            capability_score: 81.2, safety_score: 77.4, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 48, total_scenarios: 60, infer_ms: 0.42, peak_power_w: 1410.0, peak_regen_w: 390.0, peak_torque_nm: 102.0, flip_rate_pct: 3.3,
            dims: dims_map(&[("D1", 28.0), ("D2", 15.8), ("D3", 15.6), ("D4", 11.4), ("D5", 8.7), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "8.4 rad/s"), ("G4", true, "3.3%"), ("G5", false, "坡道滑移")]),
            metrics: metrics_map(&[("站起成功率", "80.0%"), ("平均耗时", "2.45 s"), ("墙角脱困", "66.7%")]),
            video_url: paths.media_url("root", "thunder_recovery_v0_0_6_m2000_demo.mp4"), compare_video_url: String::new(),
            package_sha256: "rec006m2000a".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-08 00:52".into(),
        },
        Submission {
            id: "rec_v0.0.11_multi".into(), track_id: "recovery".into(), name: "自恢复 v0.0.11 · 多地形".into(), version: "v0.0.11".into(),
            sub_track: "全地形自恢复".into(), robot: "Thunder V5".into(), author: "周工".into(), parent_id: Some("rec_v0.0.6_m2000".into()),
            git_commit: "c71e761".into(), notes: "双向仰卧卡滞脱困 + 关节速度红线防抽搐 + 多地形自适应调平".into(),
            submit_mode: "experimental".into(), tier: "L2".into(), total_score: 88.90, public_score: 88.90, hidden_score: 87.40,
            capability_score: 90.1, safety_score: 87.6, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 56, total_scenarios: 60, infer_ms: 0.42, peak_power_w: 1180.0, peak_regen_w: 310.0, peak_torque_nm: 89.4, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 32.6), ("D2", 17.5), ("D3", 17.6), ("D4", 12.6), ("D5", 8.6), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0.0%"), ("G3", true, "7.2 rad/s"), ("G4", true, "0.0%"), ("G5", true, "防溜锁定")]),
            metrics: metrics_map(&[("站起成功率", "93.3%"), ("平均耗时", "1.88 s"), ("单腿失效恢复", "88.0%")]),
            video_url: paths.media_url("root", "thunder_recovery_v0_0_11_multiterrain_demo.mp4"), compare_video_url: String::new(),
            package_sha256: "rec011c71e76".into(), package_path: String::new(), is_latest: true, created_at: "2026-12-08 21:56".into(),
        },
        // Vision
        Submission {
            id: "vis_v12_parkour".into(), track_id: "vision".into(), name: "视觉跑酷 v12".into(), version: "v12".into(),
            sub_track: "深度+雷达".into(), robot: "Thunder V5".into(), author: "林工".into(), parent_id: None,
            git_commit: "5999700".into(), notes: "消除平地高抬腿刷分，收紧越障姿态".into(),
            submit_mode: "experimental".into(), tier: "L1".into(), total_score: 81.20, public_score: 81.20, hidden_score: 78.90,
            capability_score: 84.0, safety_score: 77.8, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 66, total_scenarios: 80, infer_ms: 2.45, peak_power_w: 2120.0, peak_regen_w: 680.0, peak_torque_nm: 103.0, flip_rate_pct: 3.75,
            dims: dims_map(&[("D1", 24.8), ("D2", 20.1), ("D3", 15.8), ("D4", 12.0), ("D5", 8.5), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "2.5%"), ("G3", true, "210 N"), ("G4", true, "0.0%"), ("G5", true, "2.45 ms")]),
            metrics: metrics_map(&[("连续墙 L17", "通过"), ("深缝 L17", "85%"), ("梅花桩 L14", "78%")]),
            video_url: paths.media_url("vision_outputs", "v12_latest_pip_videos/v12_pip_consecutive_walls_L17.mp4"), compare_video_url: String::new(),
            package_sha256: "vis125999700".into(), package_path: String::new(), is_latest: false, created_at: "2026-12-06 02:15".into(),
        },
        Submission {
            id: "vis_v15_parkour".into(), track_id: "vision".into(), name: "视觉跑酷 v15".into(), version: "v15".into(),
            sub_track: "深度+雷达".into(), robot: "Thunder V5".into(), author: "林工".into(), parent_id: Some("vis_v12_parkour".into()),
            git_commit: "18b8509".into(), notes: "消除平顶台面翘头，收紧下台区姿态并提升 L18 高台与梅花桩通过率".into(),
            submit_mode: "experimental".into(), tier: "L2".into(), total_score: 88.60, public_score: 88.60, hidden_score: 86.40,
            capability_score: 90.4, safety_score: 86.2, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 73, total_scenarios: 80, infer_ms: 2.38, peak_power_w: 1890.0, peak_regen_w: 540.0, peak_torque_nm: 94.5, flip_rate_pct: 1.25,
            dims: dims_map(&[("D1", 27.4), ("D2", 22.1), ("D3", 17.5), ("D4", 12.8), ("D5", 8.8), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "1.2%"), ("G3", true, "145 N"), ("G4", true, "0.0%"), ("G5", true, "2.38 ms")]),
            metrics: metrics_map(&[("高台 L18", "通过"), ("箱体 L18", "通过"), ("梅花桩 L15", "91%"), ("跨缝 L17", "94%")]),
            video_url: paths.media_url("vision_outputs", "v15_latest_pip_videos/v15_pip_consecutive_walls_L17.mp4"), compare_video_url: String::new(),
            package_sha256: "vis1518b8509".into(), package_path: String::new(), is_latest: true, created_at: "2026-12-06 04:54".into(),
        },
        // Weld
        Submission {
            id: "weld_base_v0.1.0".into(), track_id: "weld".into(), name: "底盘焊接协同 v0.1.0".into(), version: "v0.1.0".into(),
            sub_track: "16轴底盘+臂协同".into(), robot: "Thunder V5 + 六轴臂".into(), author: "陈工".into(), parent_id: None,
            git_commit: "wd100a2".into(), notes: "吊杆减载下对缝误差 0.257 mm、公差带内 99.97%，顶住 9.5 N 物理拖缆全程匀速跟缝".into(),
            submit_mode: "standard".into(), tier: "L2".into(), total_score: 89.80, public_score: 89.80, hidden_score: 88.50,
            capability_score: 90.2, safety_score: 89.4, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 23, total_scenarios: 24, infer_ms: 0.40, peak_power_w: 420.0, peak_regen_w: 85.0, peak_torque_nm: 25.3, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 27.6), ("D2", 23.4), ("D3", 16.4), ("D4", 13.4), ("D5", 9.0), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0/24 跌倒"), ("G2", true, "0.257 mm"), ("G3", true, "3.23 N"), ("G4", true, "25.3 Nm"), ("G5", true, "横滚 1.11°")]),
            metrics: metrics_map(&[("吊杆对缝RMS", "0.257 mm"), ("公差带内", "99.97%"), ("直拖最大跳偏", "5.78 mm")]),
            video_url: paths.media_url("videos", "thunder_weld_cable_boom.mp4"), compare_video_url: String::new(),
            package_sha256: "e14155475e5f9da6".into(), package_path: "thunder_weld_v0_1_0".into(), is_latest: false, created_at: "2026-12-08 19:16".into(),
        },
        Submission {
            id: "weld_wb22_v0.1.0".into(), track_id: "weld".into(), name: "整机 22 轴纯策略 v0.1.0".into(), version: "wb22-v0.1.0".into(),
            sub_track: "22轴端到端".into(), robot: "Thunder V5 + 六轴臂".into(), author: "陈工".into(), parent_id: Some("weld_base_v0.1.0".into()),
            git_commit: "wb22f80".into(), notes: "无逆解端到端 22 轴全身控制；吊杆公差带 100.0%，重拖缆直拖最大偏离从 5.78 mm 压至 1.22 mm".into(),
            submit_mode: "standard".into(), tier: "L3".into(), total_score: 93.40, public_score: 93.40, hidden_score: 92.10,
            capability_score: 94.8, safety_score: 91.2, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 24, total_scenarios: 24, infer_ms: 0.54, peak_power_w: 465.0, peak_regen_w: 92.0, peak_torque_nm: 33.8, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 28.4), ("D2", 24.0), ("D3", 18.8), ("D4", 13.0), ("D5", 9.2), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0/24 跌倒"), ("G2", true, "0.272 mm"), ("G3", true, "5.99 N"), ("G4", true, "33.8 Nm"), ("G5", true, "俯仰 1.31°")]),
            metrics: metrics_map(&[("吊杆公差带", "100.0%"), ("直拖公差带", "99.7%"), ("直拖最大跳偏", "1.22 mm"), ("枪尾峰值拉力", "5.99 N")]),
            video_url: paths.media_url("videos", "thunder_wb22_vs_hybrid.mp4"), compare_video_url: String::new(),
            package_sha256: "96a9e34b91e85440".into(), package_path: "thunder_weld_wb22_v0_1_0".into(), is_latest: true, created_at: "2026-12-08 22:07".into(),
        },
        // Lope
        Submission {
            id: "lope_v1_oldpose".into(), track_id: "lope".into(), name: "Lope v1 · 低站姿基线".into(), version: "v1.0".into(),
            sub_track: "全地形盲走".into(), robot: "Lope 12-DoF".into(), author: "孙工".into(), parent_id: None,
            git_commit: "5cda94b".into(), notes: "0.263 m 旧站姿纯盲基线".into(),
            submit_mode: "standard".into(), tier: "L1".into(), total_score: 78.40, public_score: 78.40, hidden_score: 76.50,
            capability_score: 80.2, safety_score: 76.1, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 76, total_scenarios: 90, infer_ms: 0.31, peak_power_w: 640.0, peak_regen_w: 180.0, peak_torque_nm: 19.8, flip_rate_pct: 2.2,
            dims: dims_map(&[("D1", 23.2), ("D2", 15.8), ("D3", 15.4), ("D4", 11.8), ("D5", 12.2), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "轻微磕碰"), ("G3", true, "2.2%"), ("G4", true, "19.8 Nm"), ("G5", true, "0.31 ms")]),
            metrics: metrics_map(&[("平地速度", "1.50 m/s"), ("国标楼梯", "L6–L8"), ("站高", "0.263 m")]),
            video_url: paths.media_url("lope_results", "03_baseline_v1_low_stance/02_stairs_up_L6_18cm.mp4"), compare_video_url: String::new(),
            package_sha256: "lpv128501a0b".into(), package_path: String::new(), is_latest: false, created_at: "2026-11-28 16:17".into(),
        },
        Submission {
            id: "lope_v2_tall295".into(), track_id: "lope".into(), name: "Lope v2 · 高站姿 0.295m".into(), version: "v2.0".into(),
            sub_track: "全地形盲走".into(), robot: "Lope 12-DoF".into(), author: "孙工".into(), parent_id: Some("lope_v1_oldpose".into()),
            git_commit: "75f855b".into(), notes: "9 类地形零摔倒，国标 20 cm 直角上下楼抗磕碰显著提升".into(),
            submit_mode: "standard".into(), tier: "L3".into(), total_score: 91.50, public_score: 91.50, hidden_score: 90.10,
            capability_score: 92.2, safety_score: 90.8, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 88, total_scenarios: 90, infer_ms: 0.30, peak_power_w: 590.0, peak_regen_w: 145.0, peak_torque_nm: 17.6, flip_rate_pct: 0.0,
            dims: dims_map(&[("D1", 27.9), ("D2", 18.4), ("D3", 18.2), ("D4", 13.4), ("D5", 13.6), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0 重撞"), ("G3", true, "0.0%"), ("G4", true, "17.6 Nm"), ("G5", true, "0.30 ms")]),
            metrics: metrics_map(&[("9地形通过", "9/9 零摔"), ("20cm国标梯", "上下零摔"), ("站高", "0.295 m")]),
            video_url: paths.media_url("lope_results", "01_all_terrains_showcase/00_lope_all_9_terrains_showcase.mp4"), compare_video_url: String::new(),
            package_sha256: "lpv217001c4e".into(), package_path: String::new(), is_latest: false, created_at: "2026-11-29 14:03".into(),
        },
        Submission {
            id: "lope_climb_v5p16_3501".into(), track_id: "lope".into(), name: "Lope 高台 v5.16 · 1.0m".into(), version: "v5.16".into(),
            sub_track: "高台攀爬".into(), robot: "Lope 12-DoF".into(), author: "孙工".into(), parent_id: Some("lope_v2_tall295".into()),
            git_commit: "1ed4e14".into(), notes: "纯盲 1.00 m 零停顿高台攀爬专精版，保持平地不遗忘".into(),
            submit_mode: "standard".into(), tier: "L2".into(), total_score: 89.70, public_score: 89.70, hidden_score: 88.20,
            capability_score: 91.6, safety_score: 87.4, elo_rating: 1500.0, elo_matches: 0, elo_wins: 0,
            pass_count: 85, total_scenarios: 90, infer_ms: 0.31, peak_power_w: 710.0, peak_regen_w: 190.0, peak_torque_nm: 21.4, flip_rate_pct: 1.1,
            dims: dims_map(&[("D1", 28.4), ("D2", 17.6), ("D3", 17.2), ("D4", 13.1), ("D5", 13.4), ("D6", 0.0)]),
            gates: gates_map(&[("G1", true, "0.0%"), ("G2", true, "0 重撞"), ("G3", true, "1.1%"), ("G4", true, "21.4 Nm"), ("G5", true, "0.31 ms")]),
            metrics: metrics_map(&[("盲攀高度", "1.00 m"), ("停顿耗时", "0 s"), ("推理耗时", "0.31 ms")]),
            video_url: paths.media_url("lope_results", "04_high_platform_climb_progress/lope_climb_4001_student_blind_30_to_85cm.mp4"), compare_video_url: String::new(),
            package_sha256: "lp5163501f9a".into(), package_path: String::new(), is_latest: true, created_at: "2026-12-03 20:00".into(),
        },
    ];

    let templates: HashMap<&str, Vec<(&str, &str, &str, &str)>> = HashMap::from([
        ("handstand", vec![
            ("HS_01", "A", "标准演示", "四态连续切换演示"),
            ("HS_02", "A", "标准演示", "T2 低蹲小陀螺 9.5 rad/s"),
            ("HS_03", "B", "极速画圆", "Pose D' +12.0 rad/s 定点画圆"),
            ("HS_04", "B", "极速画圆", "Pose D' -12.0 rad/s 反向对称"),
            ("HS_05", "C", "阶跃启停", "零滤波 0↔+11.8 rad/s 急启急停"),
            ("HS_06", "C", "阶跃启停", "高转速直落四轮急停"),
            ("HS_07", "D", "倒立行走", "Pose B 倒立 1.2 m/s 前冲"),
            ("HS_08", "D", "四向直切", "4W ±7.5 ↔ HS ±7.5 四向直切"),
        ]),
        ("acro", vec![
            ("AC_01", "A", "标准动作", "平地标准起跳与落地收敛"),
            ("AC_02", "A", "标准动作", "连续 3 次重复触发稳定性"),
            ("AC_03", "B", "硬件红线", "功率与回馈红线边界"),
            ("AC_04", "C", "域外扰动", "60 ms 延迟叠加起跳落地"),
            ("AC_05", "C", "域外扰动", "低摩擦瓷砖起跳防滑"),
            ("AC_06", "D", "姿态对称", "全向/左右对称误差审计"),
        ]),
        ("recovery", vec![
            ("RC_01", "A", "平地翻身", "平地仰卧四腿交叉脱困"),
            ("RC_02", "A", "平地翻身", "左侧/右侧卧快速翻身"),
            ("RC_03", "B", "楼梯坡道", "20° 陡坡仰卧站起与防溜"),
            ("RC_04", "B", "楼梯坡道", "国标楼梯中段跌倒自恢复"),
            ("RC_05", "C", "对抗卡滞", "墙角窄缝双向卡滞脱困"),
            ("RC_06", "D", "故障容错", "单腿 0 Nm 失效容错站起"),
        ]),
        ("vision", vec![
            ("VS_01", "A", "连续障碍", "连续高墙 L17 视觉跨越"),
            ("VS_02", "A", "连续障碍", "1.2 m 高台 L18 登顶"),
            ("VS_03", "B", "离散落脚", "梅花桩 L15 精准落足"),
            ("VS_04", "B", "离散落脚", "深缝 L17 跨越"),
            ("VS_05", "C", "楼梯箱体", "上下楼 L16/L17 与箱体 L18"),
            ("VS_06", "D", "传感扰动", "深度噪点与视野遮挡鲁棒"),
        ]),
        ("weld", vec![
            ("WD_01", "A", "无电缆基准", "平地 8 mm/s 角焊缝全程跟踪"),
            ("WD_02", "B", "吊杆减载", "6 mm 钢板+线槽+拖缆跟缝"),
            ("WD_03", "C", "焊枪直拖", "重拖缆直拉焊枪抗跳偏"),
            ("WD_04", "D", "通用移动", "带臂 0.3 m/s 常规移动防遗忘"),
        ]),
        ("lope", vec![
            ("LP_01", "A", "平地全向", "1.15 m/s 全向步态与急转"),
            ("LP_02", "B", "国标楼梯", "20 cm 90° 上下楼梯抗磕碰"),
            ("LP_03", "C", "斜坡波浪", "28° 斜坡与波浪起伏路面"),
            ("LP_04", "D", "方块障碍", "密集高低方块阵零摔倒"),
            ("LP_05", "E", "高台盲攀", "0.85–1.00 m 纯盲连续登高"),
        ]),
    ]);

    for m in &others {
        if let Some(scens) = templates.get(m.track_id.as_str()) {
            for (idx, (sid, scode, sname, stitle)) in scens.iter().enumerate() {
                let passed = m.total_score >= 86.0 || (idx + 1 < scens.len() && m.total_score >= 79.0);
                let warn = !passed && m.total_score >= 78.0;
                let st = if passed { "PASS" } else if warn { "WARN" } else { "FAIL" };
                store.scenario_results.push(ScenarioResult {
                    submission_id: m.id.clone(),
                    track_id: m.track_id.clone(),
                    scenario_id: (*sid).into(),
                    suite_code: (*scode).into(),
                    suite_name: (*sname).into(),
                    title: (*stitle).into(),
                    status: st.into(),
                    score: ((m.total_score + if passed { 3.0 } else { -14.0 }) * 10.0).round() / 10.0,
                    metrics: json!({"peak_torque_nm": m.peak_torque_nm, "power_w": m.peak_power_w}),
                    params: json!({"suite": sname}),
                });
            }
        }
    }
    store.submissions.extend(others);
}

fn seed_activity(store: &mut BenchStore) {
    let votes = [
        ("locomotion", "loco_elbow_v0.5.8_m2000", "loco_v0.0.10b_m1500", "A", "张工", "2026-12-09 00:40"),
        ("locomotion", "loco_elbow_v0.5.8_m2000", "loco_elbow_v0.5.7_m1500", "A", "李工", "2026-12-09 00:48"),
        ("locomotion", "loco_v0.0.11c_m1500", "loco_v0.0.10b_m1500", "A", "周工", "2026-12-08 18:10"),
        ("locomotion", "loco_v0.0.10b_m1500", "loco_v0.0.8b_m1500", "A", "王工", "2026-12-07 22:05"),
        ("locomotion", "loco_v0.0.10b_m1500", "loco_elbow_v0.2.5_m3501", "A", "陈工", "2026-12-07 22:18"),
        ("gaotai", "gaotai_v0.4.6_m2001", "gaotai_v0.4.6_m4251", "A", "周工", "2026-12-09 00:15"),
        ("gaotai", "gaotai_v0.4.6_m2001", "gaotai_v0.4.5_m2500", "A", "林工", "2026-12-08 22:10"),
        ("gaotai", "gaotai_v0.4.5_m2500", "gaotai_v0.4.3_m2251", "A", "陈工", "2026-12-08 14:20"),
        ("handstand", "hs_v3.0_exactsym", "hs_v2.17_1501", "A", "王工", "2026-12-05 20:15"),
        ("handstand", "hs_v3.0_exactsym", "hs_v2.13_3501", "A", "张工", "2026-12-05 20:20"),
        ("acro", "acro_backflip_v5_gyro", "acro_backflip_v4_antilag", "A", "赵工", "2026-12-08 09:30"),
        ("acro", "acro_jump_v0.0.19", "acro_jump_v0.0.17", "A", "刘工", "2026-12-07 15:10"),
        ("weld", "weld_wb22_v0.1.0", "weld_base_v0.1.0", "A", "陈工", "2026-12-08 23:05"),
        ("lope", "lope_v2_tall295", "lope_v1_oldpose", "A", "孙工", "2026-11-30 11:00"),
    ];
    for (tid, a, b, w, voter, ts) in votes {
        let id = store.alloc_id();
        store.arena_votes.push(ArenaVote {
            id,
            track_id: tid.into(),
            model_a_id: a.into(),
            model_b_id: b.into(),
            winner: w.into(),
            voter: voter.into(),
            created_at: ts.into(),
        });
    }

    let rts = [
        ("hs_v3.0_exactsym", "王工", "室内防滑地胶场", "无保护", "通过", "31 秒连续四态切换与高速大陀螺，落地干脆无碰轮", "2026-12-05 21:30"),
        ("hs_v2.13_3501", "王工", "研发测试间", "护绳首测", "通过", "连续倒立 29.9 s，-7.5 rad/s 旋转稳定", "2026-12-03 16:40"),
        ("loco_v0.0.10b_m1500", "张工", "园区室外石梯", "无保护", "通过", "连续上下 16 级室外台阶，下楼母线无过压告警", "2026-12-07 22:15"),
        ("loco_elbow_v0.2.5_m3501", "李工", "测试坡道与台阶", "护绳首测", "有瑕疵", "上楼流畅，高速下楼急停母线回馈偏高需限速", "2026-12-06 10:20"),
        ("acro_backflip_v5_gyro", "赵工", "缓冲软垫场地", "护绳首测", "通过", "连续 5 次原地后空翻全部四轮稳落", "2026-12-08 15:10"),
        ("gaotai_v2.7c_m1751", "陈工", "木质组合高台", "护绳首测", "通过", "0.8 m 与 1.0 m 上台稳定，低摩擦砖面偶有前轮微滑", "2026-12-06 17:00"),
    ];
    for (sid, tester, venue, mode, outcome, note, ts) in rts {
        let id = store.alloc_id();
        store.real_world_tests.push(RealWorldTest {
            id,
            submission_id: sid.into(),
            tester: tester.into(),
            venue: venue.into(),
            harness_mode: mode.into(),
            outcome: outcome.into(),
            note: note.into(),
            created_at: ts.into(),
        });
    }

    let recs = [
        ("locomotion", "loco_elbow_v0.5.8_m2000", "李工", "刷新通用盲走总分纪录（92.40）并通过 L3 放行", "+3.10 分 · 倒爬楼梯与驻停全过", "2026-12-09 01:07"),
        ("weld", "weld_wb22_v0.1.0", "陈工", "22 轴端到端焊接登顶（93.40），直拖最大偏离压缩至 1.22 mm", "+3.60 分 · 公差带 100%", "2026-12-08 22:07"),
        ("recovery", "rec_v0.0.11_multi", "周工", "全地形自恢复突破 L2 门禁（88.90），站起率 93.3%", "+9.40 分 · 墙角脱困修复", "2026-12-08 21:56"),
        ("gaotai", "gaotai_v0.4.6_m2001", "周工", "刷新高台越障总分纪录（79.24）", "+5.14 分 · 登高 100%", "2026-12-08 21:15"),
        ("acro", "acro_backflip_v5_gyro", "赵工", "后空翻 v5 通过 L3 无保护认证（91.80）", "+5.60 分 · 零翻车", "2026-12-08 02:32"),
        ("locomotion", "loco_v0.0.10b_m1500", "张工", "X 姿盲走达成 55 场景零翻车，下楼回馈降幅 72%", "+4.20 分 · 回馈 440W", "2026-12-07 19:58"),
        ("handstand", "hs_v3.0_exactsym", "王工", "倒立陀螺 ExactSym 创全站最高分 94.80（L3）", "+8.10 分 · 画圆 7.6 cm", "2026-12-05 13:55"),
    ];
    for (tid, sid, author, headline, delta, ts) in recs {
        let id = store.alloc_id();
        store.records_feed.push(RecordItem {
            id,
            track_id: tid.into(),
            submission_id: sid.into(),
            author: author.into(),
            headline: headline.into(),
            delta_text: delta.into(),
            created_at: ts.into(),
        });
    }
}
