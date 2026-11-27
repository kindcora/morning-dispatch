use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BriefingResponse {
    pub generated_at: String,
    pub cached: bool,
    pub github_lang: String,
    pub hot_topics: Vec<TopicPulse>,
    pub executive_bullets: Vec<String>,
    pub markets: MarketOverview,
    pub world_news: Vec<NewsItem>,
    pub tech_news: Vec<NewsItem>,
    pub hacker_news: Vec<HnStory>,
    pub github_trending: Vec<GithubRepo>,
    pub telegram_configured: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MarketOverview {
    pub advancing: usize,
    pub declining: usize,
    pub unchanged: usize,
    pub indices: Vec<StockQuote>,
    pub vn_stocks: Vec<StockQuote>,
    pub us_tech: Vec<StockQuote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockQuote {
    pub symbol: String,
    pub display_symbol: String,
    pub name: String,
    pub role_en: String,
    pub role_vi: String,
    pub group: String,
    pub currency: String,
    pub price: f64,
    pub change: f64,
    pub change_pct: f64,
    pub month_change_pct: f64,
    pub low_30d: f64,
    pub high_30d: f64,
    pub sparkline: Vec<f64>,
    pub dates: Vec<String>,
    pub detail_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicPulse {
    pub tag: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsItem {
    pub title: String,
    pub link: String,
    pub source: String,
    pub category: String,
    pub summary: String,
    pub published_at: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HnStory {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub hn_url: String,
    pub domain: String,
    pub score: u32,
    pub comments: u32,
    pub by: String,
    pub time_ago: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GithubRepo {
    pub full_name: String,
    pub url: String,
    pub description: String,
    pub language: String,
    pub stars: String,
    pub stars_today: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TelegramSendRequest {
    pub bot_token: Option<String>,
    pub chat_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelegramSendResponse {
    pub ok: bool,
    pub message: String,
}
