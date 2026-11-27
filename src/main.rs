mod feeds;
mod markets;
mod models;
mod telegram;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use chrono::Local;
use models::{BriefingResponse, GithubRepo, TelegramSendRequest, TelegramSendResponse};
use reqwest::Client;
use serde::Deserialize;
use std::{
    collections::HashMap,
    env, fs,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::RwLock;

const INDEX_HTML_EMBED: &str = include_str!("../static/index.html");
const CACHE_TTL: Duration = Duration::from_secs(300); // 5 minutes

#[derive(Clone)]
struct AppState {
    client: Client,
    cache: Arc<RwLock<Option<(Instant, BriefingResponse)>>>,
    gh_cache: Arc<RwLock<HashMap<String, (Instant, Vec<GithubRepo>)>>>,
}

#[derive(Deserialize)]
struct BriefingQuery {
    refresh: Option<bool>,
    gh_lang: Option<String>,
}

#[derive(Deserialize)]
struct GithubQuery {
    lang: Option<String>,
    refresh: Option<bool>,
}

#[tokio::main]
async fn main() {
    load_dotenv();

    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3030);

    let client = Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) MorningBriefingRust/1.0")
        .timeout(Duration::from_secs(12))
        .build()
        .expect("Failed to create HTTP client");

    let state = AppState {
        client,
        cache: Arc::new(RwLock::new(None)),
        gh_cache: Arc::new(RwLock::new(HashMap::new())),
    };

    // CLI Mode: `--export-static <dir>` generates static JSON + HTML for GitHub Pages / CDN hosting
    let args: Vec<String> = env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--export-static") {
        let out_dir = args
            .get(pos + 1)
            .map(|s| s.as_str())
            .unwrap_or("dist");
        export_static_site(&state, out_dir).await;
        return;
    }

    // CLI Mode: `--send-telegram` pushes a fresh digest to Telegram and exits
    if args.iter().any(|a| a == "--send-telegram") {
        let token = env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
        let chat_id = env::var("TELEGRAM_CHAT_ID").unwrap_or_default();
        let briefing = build_or_get_briefing(&state, true, "all").await;
        let res =
            telegram::send_briefing_to_telegram(&state.client, &briefing, &token, &chat_id).await;
        println!("{}", res.message);
        if !res.ok {
            std::process::exit(1);
        }
        return;
    }

    // Pre-warm cache asynchronously on startup
    let warm_state = state.clone();
    tokio::spawn(async move {
        let _ = build_or_get_briefing(&warm_state, false, "all").await;
    });

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/api/briefing", get(api_briefing))
        .route("/api/markets", get(api_markets))
        .route("/api/github", get(api_github))
        .route("/api/telegram/send", post(api_telegram_send))
        .with_state(state);

    let addr = format!("127.0.0.1:{port}");
    println!("======================================================");
    println!("  Morning Briefing Dashboard (Rust + Axum)");
    println!("  Mở trình duyệt tại: http://{addr}");
    println!("======================================================");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("Không thể mở cổng {addr}: {e}"));

    axum::serve(listener, app).await.unwrap();
}

async fn serve_index() -> impl IntoResponse {
    // Prefer reading static/index.html from disk in dev so UI edits reflect immediately
    let manifest_static = concat!(env!("CARGO_MANIFEST_DIR"), "/static/index.html");
    if let Ok(disk_html) = fs::read_to_string("static/index.html")
        .or_else(|_| fs::read_to_string(manifest_static))
    {
        Html(disk_html)
    } else {
        Html(INDEX_HTML_EMBED.to_string())
    }
}

async fn api_briefing(
    State(state): State<AppState>,
    Query(q): Query<BriefingQuery>,
) -> impl IntoResponse {
    let force = q.refresh.unwrap_or(false);
    let gh_lang = q.gh_lang.unwrap_or_else(|| "all".to_string());
    let data = build_or_get_briefing(&state, force, &gh_lang).await;
    (StatusCode::OK, Json(data))
}

async fn api_markets(State(state): State<AppState>) -> impl IntoResponse {
    let overview = markets::fetch_market_overview(&state.client).await;
    (StatusCode::OK, Json(overview))
}

async fn api_github(
    State(state): State<AppState>,
    Query(q): Query<GithubQuery>,
) -> impl IntoResponse {
    let lang = q.lang.unwrap_or_else(|| "all".to_string()).to_lowercase();
    let force = q.refresh.unwrap_or(false);

    if !force {
        let guard = state.gh_cache.read().await;
        if let Some((ts, cached_repos)) = guard.get(&lang) {
            if ts.elapsed() < CACHE_TTL {
                return (StatusCode::OK, Json(cached_repos.clone()));
            }
        }
    }

    let repos = feeds::fetch_github_trending(&state.client, &lang).await;
    {
        let mut guard = state.gh_cache.write().await;
        guard.insert(lang, (Instant::now(), repos.clone()));
    }
    (StatusCode::OK, Json(repos))
}

async fn api_telegram_send(
    State(state): State<AppState>,
    Json(req): Json<TelegramSendRequest>,
) -> impl IntoResponse {
    let token = req
        .bot_token
        .filter(|s| !s.trim().is_empty())
        .or_else(|| env::var("TELEGRAM_BOT_TOKEN").ok())
        .unwrap_or_default();

    let chat_id = req
        .chat_id
        .filter(|s| !s.trim().is_empty())
        .or_else(|| env::var("TELEGRAM_CHAT_ID").ok())
        .unwrap_or_default();

    let briefing = build_or_get_briefing(&state, false, "all").await;
    let res: TelegramSendResponse =
        telegram::send_briefing_to_telegram(&state.client, &briefing, &token, &chat_id).await;

    let code = if res.ok {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    (code, Json(res))
}

async fn build_or_get_briefing(
    state: &AppState,
    force_refresh: bool,
    gh_lang: &str,
) -> BriefingResponse {
    let tg_configured = env::var("TELEGRAM_BOT_TOKEN")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        && env::var("TELEGRAM_CHAT_ID")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);

    if !force_refresh && (gh_lang == "all" || gh_lang.is_empty()) {
        let guard = state.cache.read().await;
        if let Some((ts, cached)) = &*guard {
            if ts.elapsed() < CACHE_TTL {
                let mut out = cached.clone();
                out.cached = true;
                out.telegram_configured = tg_configured;
                return out;
            }
        }
    }

    let (world_news, tech_news, hacker_news, github_trending, market_overview) = tokio::join!(
        feeds::fetch_world_news(&state.client),
        feeds::fetch_tech_news(&state.client),
        feeds::fetch_hacker_news(&state.client),
        feeds::fetch_github_trending(&state.client, gh_lang),
        markets::fetch_market_overview(&state.client),
    );

    let generated_at = Local::now().format("%H:%M:%S — %d/%m/%Y").to_string();
    let hot_topics =
        feeds::compute_hot_topics(&world_news, &tech_news, &hacker_news, &github_trending);
    let executive_bullets =
        feeds::build_executive_bullets(&world_news, &tech_news, &hacker_news, &github_trending);

    let response = BriefingResponse {
        generated_at,
        cached: false,
        github_lang: gh_lang.to_string(),
        hot_topics,
        executive_bullets,
        markets: market_overview,
        world_news,
        tech_news,
        hacker_news,
        github_trending: github_trending.clone(),
        telegram_configured: tg_configured,
    };

    {
        let mut gh_guard = state.gh_cache.write().await;
        gh_guard.insert(gh_lang.to_lowercase(), (Instant::now(), github_trending));
    }

    if gh_lang == "all" || gh_lang.is_empty() {
        let mut guard = state.cache.write().await;
        *guard = Some((Instant::now(), response.clone()));
    }

    response
}

async fn export_static_site(state: &AppState, out_dir: &str) {
    println!("Fetching live international feeds for static edition -> {out_dir}/ ...");
    let api_dir = format!("{out_dir}/api");
    fs::create_dir_all(&api_dir).expect("Failed to create output api directory");

    let (briefing, gh_rust, gh_python, gh_ts, gh_go) = tokio::join!(
        build_or_get_briefing(state, true, "all"),
        feeds::fetch_github_trending(&state.client, "rust"),
        feeds::fetch_github_trending(&state.client, "python"),
        feeds::fetch_github_trending(&state.client, "typescript"),
        feeds::fetch_github_trending(&state.client, "go"),
    );

    let briefing_json =
        serde_json::to_string_pretty(&briefing).expect("Failed to serialize briefing.json");
    fs::write(format!("{api_dir}/briefing.json"), briefing_json)
        .expect("Failed to write briefing.json");

    let markets_json =
        serde_json::to_string_pretty(&briefing.markets).expect("Failed to serialize markets.json");
    fs::write(format!("{api_dir}/markets.json"), markets_json)
        .expect("Failed to write markets.json");

    let lang_sets = [
        ("all", &briefing.github_trending),
        ("rust", &gh_rust),
        ("python", &gh_python),
        ("typescript", &gh_ts),
        ("go", &gh_go),
    ];

    for (lang, repos) in lang_sets {
        let json_str = serde_json::to_string_pretty(repos).expect("Failed to serialize gh repos");
        fs::write(format!("{api_dir}/github-{lang}.json"), json_str)
            .expect("Failed to write github lang json");
    }

    let manifest_static = concat!(env!("CARGO_MANIFEST_DIR"), "/static/index.html");
    let html = fs::read_to_string("static/index.html")
        .or_else(|_| fs::read_to_string(manifest_static))
        .unwrap_or_else(|_| INDEX_HTML_EMBED.to_string());

    fs::write(format!("{out_dir}/index.html"), html).expect("Failed to write index.html");
    fs::write(format!("{out_dir}/.nojekyll"), "").expect("Failed to write .nojekyll");

    let mkt_total = briefing.markets.indices.len()
        + briefing.markets.vn_stocks.len()
        + briefing.markets.us_tech.len();
    println!(
        "Static edition ready: {} market tickers, {} world, {} tech, {} HN, {} GitHub repos.",
        mkt_total,
        briefing.world_news.len(),
        briefing.tech_news.len(),
        briefing.hacker_news.len(),
        briefing.github_trending.len()
    );
}

fn load_dotenv() {
    if let Ok(content) = fs::read_to_string(".env") {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim().trim_matches('"').trim_matches('\'');
                if env::var_os(key).is_none() && !val.is_empty() {
                    env::set_var(key, val);
                }
            }
        }
    }
}
