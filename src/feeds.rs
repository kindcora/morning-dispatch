use crate::models::{GithubRepo, HnStory, NewsItem, TopicPulse};
use std::collections::HashMap;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use reqwest::Client;
use serde::Deserialize;
use tokio::task::JoinSet;

const WORLD_FEEDS: &[(&str, &str)] = &[
    ("BBC World", "https://feeds.bbci.co.uk/news/world/rss.xml"),
    ("The Guardian", "https://www.theguardian.com/world/rss"),
    ("Al Jazeera", "https://www.aljazeera.com/xml/rss/all.xml"),
    ("NYT World", "https://rss.nytimes.com/services/xml/rss/nyt/World.xml"),
];

const TECH_FEEDS: &[(&str, &str)] = &[
    ("The Verge", "https://www.theverge.com/rss/index.xml"),
    ("Ars Technica", "https://feeds.arstechnica.com/arstechnica/index"),
    ("TechCrunch", "https://techcrunch.com/feed/"),
    ("Lobsters", "https://lobste.rs/rss"),
    ("MIT Tech Review", "https://www.technologyreview.com/feed/"),
];

pub async fn fetch_world_news(client: &Client) -> Vec<NewsItem> {
    fetch_rss_group(client, WORLD_FEEDS, "World", 8, 28).await
}

pub async fn fetch_tech_news(client: &Client) -> Vec<NewsItem> {
    fetch_rss_group(client, TECH_FEEDS, "Tech", 7, 28).await
}

async fn fetch_rss_group(
    client: &Client,
    sources: &[(&'static str, &'static str)],
    category: &'static str,
    per_source: usize,
    max_total: usize,
) -> Vec<NewsItem> {
    let mut set = JoinSet::new();

    for &(source_name, url) in sources {
        let c = client.clone();
        set.spawn(async move {
            match c.get(url).send().await {
                Ok(resp) => match resp.text().await {
                    Ok(xml) => parse_feed_xml(&xml, source_name, category, per_source),
                    Err(_) => Vec::new(),
                },
                Err(_) => Vec::new(),
            }
        });
    }

    let mut items = Vec::new();
    while let Some(Ok(mut batch)) = set.join_next().await {
        items.append(&mut batch);
    }

    items.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    items.truncate(max_total);
    items
}

fn parse_feed_xml(xml: &str, source: &str, category: &str, limit: usize) -> Vec<NewsItem> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut items = Vec::new();
    let mut in_item = false;
    let mut current_tag = String::new();

    let mut title = String::new();
    let mut link = String::new();
    let mut summary = String::new();
    let mut pub_date = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let local = local_tag_name(e.name().as_ref());
                if local == "item" || local == "entry" {
                    in_item = true;
                    title.clear();
                    link.clear();
                    summary.clear();
                    pub_date.clear();
                } else if in_item {
                    if local == "link" {
                        let mut href_val = None;
                        let mut is_alt = false;
                        for attr in e.attributes().flatten() {
                            let k = attr.key.as_ref();
                            let v = String::from_utf8_lossy(&attr.value).to_string();
                            if k == b"href" {
                                href_val = Some(v);
                            } else if k == b"rel" && v == "alternate" {
                                is_alt = true;
                            }
                        }
                        if let Some(h) = href_val {
                            if link.is_empty() || is_alt {
                                link = h;
                            }
                        }
                    }
                    current_tag = local;
                }
            }
            Ok(Event::Empty(e)) => {
                if in_item && local_tag_name(e.name().as_ref()) == "link" {
                    let mut href_val = None;
                    let mut is_alt = false;
                    for attr in e.attributes().flatten() {
                        let k = attr.key.as_ref();
                        let v = String::from_utf8_lossy(&attr.value).to_string();
                        if k == b"href" {
                            href_val = Some(v);
                        } else if k == b"rel" && v == "alternate" {
                            is_alt = true;
                        }
                    }
                    if let Some(h) = href_val {
                        if link.is_empty() || is_alt {
                            link = h;
                        }
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if in_item && !current_tag.is_empty() {
                    if let Ok(txt) = e.unescape() {
                        append_field(
                            &current_tag,
                            &txt,
                            &mut title,
                            &mut link,
                            &mut summary,
                            &mut pub_date,
                        );
                    }
                }
            }
            Ok(Event::CData(e)) => {
                if in_item && !current_tag.is_empty() {
                    let txt = String::from_utf8_lossy(e.as_ref());
                    append_field(
                        &current_tag,
                        &txt,
                        &mut title,
                        &mut link,
                        &mut summary,
                        &mut pub_date,
                    );
                }
            }
            Ok(Event::End(e)) => {
                let local = local_tag_name(e.name().as_ref());
                if local == "item" || local == "entry" {
                    in_item = false;
                    let clean_t = clean_text(&title);
                    let clean_l = link.trim().to_string();
                    if !clean_t.is_empty() && !clean_l.is_empty() {
                        let (ts, rel) = parse_date_info(&pub_date);
                        let clean_s = truncate_chars(&clean_text(&summary), 210);
                        items.push(NewsItem {
                            title: clean_t,
                            link: clean_l,
                            source: source.to_string(),
                            category: category.to_string(),
                            summary: clean_s,
                            published_at: rel,
                            timestamp: ts,
                        });
                        if items.len() >= limit {
                            break;
                        }
                    }
                } else if in_item {
                    current_tag.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    items
}

fn append_field(
    tag: &str,
    val: &str,
    title: &mut String,
    link: &mut String,
    summary: &mut String,
    pub_date: &mut String,
) {
    match tag {
        "title" => title.push_str(val),
        "link" if link.is_empty() => link.push_str(val),
        "description" | "summary" => summary.push_str(val),
        "content" | "encoded" if summary.is_empty() => summary.push_str(val),
        "pubdate" | "published" | "updated" | "date" if pub_date.is_empty() => {
            pub_date.push_str(val)
        }
        _ => {}
    }
}

fn local_tag_name(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw).to_lowercase();
    s.rsplit(':').next().unwrap_or(&s).to_string()
}

#[derive(Deserialize)]
struct AlgoliaHnResp {
    hits: Vec<AlgoliaHnHit>,
}

#[derive(Deserialize)]
struct AlgoliaHnHit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    points: Option<u32>,
    num_comments: Option<u32>,
    author: Option<String>,
    created_at_i: Option<i64>,
}

#[derive(Deserialize)]
struct RawHnItem {
    id: u64,
    title: Option<String>,
    url: Option<String>,
    score: Option<u32>,
    descendants: Option<u32>,
    by: Option<String>,
    time: Option<i64>,
}

pub async fn fetch_hacker_news(client: &Client) -> Vec<HnStory> {
    // Primary: HN Algolia Front Page API (1 fast request instead of 19 separate calls)
    if let Ok(resp) = client
        .get("https://hn.algolia.com/api/v1/search?tags=front_page&hitsPerPage=20")
        .send()
        .await
    {
        if let Ok(algolia) = resp.json::<AlgoliaHnResp>().await {
            let stories: Vec<HnStory> = algolia
                .hits
                .into_iter()
                .filter_map(|hit| {
                    let id: u64 = hit.object_id.parse().ok()?;
                    let title = clean_text(&hit.title?);
                    if title.is_empty() {
                        return None;
                    }
                    let hn_url = format!("https://news.ycombinator.com/item?id={id}");
                    let target_url = hit
                        .url
                        .filter(|u| !u.trim().is_empty())
                        .unwrap_or_else(|| hn_url.clone());
                    let domain = extract_domain(&target_url);
                    let time_ago = hit
                        .created_at_i
                        .map(format_unix_ago)
                        .unwrap_or_else(|| "Today".to_string());

                    Some(HnStory {
                        id,
                        title,
                        url: target_url,
                        hn_url,
                        domain,
                        score: hit.points.unwrap_or(0),
                        comments: hit.num_comments.unwrap_or(0),
                        by: hit.author.unwrap_or_else(|| "anon".to_string()),
                        time_ago,
                    })
                })
                .collect();

            if !stories.is_empty() {
                return stories;
            }
        }
    }

    // Fallback: Firebase HN API
    let ids: Vec<u64> = match client
        .get("https://hacker-news.firebaseio.com/v0/topstories.json")
        .send()
        .await
    {
        Ok(resp) => resp.json().await.unwrap_or_default(),
        Err(_) => return Vec::new(),
    };

    let mut set = JoinSet::new();
    for (rank, id) in ids.into_iter().take(15).enumerate() {
        let c = client.clone();
        set.spawn(async move {
            let url = format!("https://hacker-news.firebaseio.com/v0/item/{id}.json");
            let item: Option<RawHnItem> = match c.get(&url).send().await {
                Ok(r) => r.json().await.ok(),
                Err(_) => None,
            };
            (rank, item)
        });
    }

    let mut ranked = Vec::new();
    while let Some(res) = set.join_next().await {
        let (rank, item) = match res {
            Ok((r, Some(i))) => (r, i),
            _ => continue,
        };
        if let Some(title) = item.title {
            let hn_url = format!("https://news.ycombinator.com/item?id={}", item.id);
            let target_url = item.url.clone().unwrap_or_else(|| hn_url.clone());
            let domain = extract_domain(&target_url);
            let time_ago = item
                .time
                .map(format_unix_ago)
                .unwrap_or_else(|| "just now".to_string());

            ranked.push((
                rank,
                HnStory {
                    id: item.id,
                    title: clean_text(&title),
                    url: target_url,
                    hn_url,
                    domain,
                    score: item.score.unwrap_or(0),
                    comments: item.descendants.unwrap_or(0),
                    by: item.by.unwrap_or_else(|| "anon".to_string()),
                    time_ago,
                },
            ));
        }
    }

    ranked.sort_by_key(|(r, _)| *r);
    ranked.into_iter().map(|(_, s)| s).collect()
}

pub async fn fetch_github_trending(client: &Client, lang: &str) -> Vec<GithubRepo> {
    let clean_lang = sanitize_lang(lang);
    let url = if clean_lang.is_empty() {
        "https://github.com/trending?since=daily".to_string()
    } else {
        format!("https://github.com/trending/{clean_lang}?since=daily")
    };

    if let Ok(resp) = client
        .get(&url)
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
    {
        if let Ok(html) = resp.text().await {
            let parsed = parse_github_trending_html(&html);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }

    fetch_github_fallback_api(client, &clean_lang).await
}

fn sanitize_lang(lang: &str) -> String {
    let l = lang.trim().to_lowercase();
    if l.is_empty() || l == "all" {
        return String::new();
    }
    l.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '-' || *c == '#')
        .collect()
}

fn parse_github_trending_html(html: &str) -> Vec<GithubRepo> {
    let mut repos = Vec::new();
    for block in html.split("<article").skip(1) {
        let article = match block.split("</article>").next() {
            Some(a) => a,
            None => continue,
        };

        // Extract repo full_name from <h2 ...><a ... href="/owner/repo"
        let h2_part = match article.split("<h2").nth(1).and_then(|s| s.split("</h2>").next()) {
            Some(h) => h,
            None => continue,
        };
        let href = match extract_attr(h2_part, "href=\"") {
            Some(h) if h.starts_with('/') => h,
            _ => continue,
        };
        let full_name = href.trim_start_matches('/').trim().to_string();
        if !full_name.contains('/') {
            continue;
        }

        let description = article
            .split("<p")
            .nth(1)
            .and_then(|p| p.split('>').nth(1))
            .and_then(|p| p.split("</p>").next())
            .map(clean_text)
            .unwrap_or_default();

        let language = article
            .split("itemprop=\"programmingLanguage\"")
            .nth(1)
            .and_then(|s| s.split('>').nth(1))
            .and_then(|s| s.split("</span>").next())
            .map(clean_text)
            .unwrap_or_else(|| "Code".to_string());

        let stargazers_marker = format!("href=\"/{full_name}/stargazers\"");
        let stars = article
            .split(&stargazers_marker)
            .nth(1)
            .and_then(|s| s.split("</a>").next())
            .and_then(|s| s.split_once('>').map(|(_, inner)| inner))
            .map(clean_text)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "—".to_string());

        let stars_today = article
            .split("stars today")
            .next()
            .and_then(|before| before.rsplit('>').next())
            .map(|s| {
                let num = clean_text(s);
                if num.is_empty() {
                    String::new()
                } else {
                    format!("+{num} today")
                }
            })
            .unwrap_or_default();

        repos.push(GithubRepo {
            url: format!("https://github.com/{full_name}"),
            full_name,
            description: truncate_chars(&description, 180),
            language,
            stars,
            stars_today,
        });

        if repos.len() >= 15 {
            break;
        }
    }
    repos
}

#[derive(Deserialize)]
struct GhSearchResp {
    items: Option<Vec<GhSearchItem>>,
}

#[derive(Deserialize)]
struct GhSearchItem {
    full_name: String,
    html_url: String,
    description: Option<String>,
    language: Option<String>,
    stargazers_count: u64,
}

async fn fetch_github_fallback_api(client: &Client, lang: &str) -> Vec<GithubRepo> {
    let since = (Utc::now() - ChronoDuration::days(7))
        .format("%Y-%m-%d")
        .to_string();
    let q = if lang.is_empty() {
        format!("created:>{since}")
    } else {
        format!("created:>{since}+language:{lang}")
    };
    let url = format!(
        "https://api.github.com/search/repositories?q={q}&sort=stars&order=desc&per_page=12"
    );

    let resp: Option<GhSearchResp> = match client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(r) => r.json().await.ok(),
        Err(_) => None,
    };

    resp.and_then(|r| r.items)
        .unwrap_or_default()
        .into_iter()
        .map(|item| GithubRepo {
            full_name: item.full_name,
            url: item.html_url,
            description: truncate_chars(&item.description.unwrap_or_default(), 180),
            language: item.language.unwrap_or_else(|| "Code".to_string()),
            stars: format!("{}", item.stargazers_count),
            stars_today: "Trending this week".to_string(),
        })
        .collect()
}

fn extract_attr(s: &str, prefix: &str) -> Option<String> {
    let rest = s.split(prefix).nth(1)?;
    let val = rest.split('"').next()?;
    Some(val.to_string())
}

fn extract_domain(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or("")
        .trim_start_matches("www.")
        .to_string()
}

fn clean_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }

    let named = out
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&rsquo;", "’")
        .replace("&lsquo;", "‘")
        .replace("&rdquo;", "”")
        .replace("&ldquo;", "“")
        .replace("&ndash;", "–")
        .replace("&mdash;", "—");

    let decoded = decode_numeric_entities(&named);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_numeric_entities(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("&#") {
        result.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(semi) = after.find(';') {
            if semi <= 8 {
                let code_str = &after[..semi];
                let parsed = if let Some(hex) = code_str.strip_prefix('x').or_else(|| code_str.strip_prefix('X')) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    code_str.parse::<u32>().ok()
                };
                if let Some(ch) = parsed.and_then(char::from_u32) {
                    result.push(ch);
                    rest = &after[semi + 1..];
                    continue;
                }
            }
        }
        result.push_str("&#");
        rest = after;
    }
    result.push_str(rest);
    result
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut truncated: String = s.chars().take(max_chars).collect();
        if let Some(space_idx) = truncated.rfind(' ') {
            truncated.truncate(space_idx);
        }
        truncated.push('…');
        truncated
    }
}

fn parse_date_info(raw: &str) -> (i64, String) {
    let trimmed = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc2822(trimmed) {
        let ts = dt.timestamp();
        return (ts, format_unix_ago(ts));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        let ts = dt.timestamp();
        return (ts, format_unix_ago(ts));
    }
    (Utc::now().timestamp() - 3600, "Today".to_string())
}

fn format_unix_ago(ts: i64) -> String {
    let now = Utc::now().timestamp();
    let diff = (now - ts).max(0);
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86400)
    }
}

pub fn compute_hot_topics(
    world: &[NewsItem],
    tech: &[NewsItem],
    hn: &[HnStory],
    gh: &[GithubRepo],
) -> Vec<TopicPulse> {
    let mut corpus = Vec::new();
    for w in world {
        corpus.push(format!("{} {}", w.title, w.summary));
    }
    for t in tech {
        corpus.push(format!("{} {}", t.title, t.summary));
    }
    for h in hn {
        corpus.push(h.title.clone());
    }
    for g in gh {
        corpus.push(format!("{} {} {}", g.full_name, g.description, g.language));
    }

    let tracked: &[(&str, &[&str])] = &[
        ("AI & LLM", &[" ai ", "llm", "openai", "claude", "anthropic", "gemini", "gpt", "agent"]),
        ("Security", &["security", "cyber", "hack", "breach", "vulnerability", "incident", "exploit"]),
        ("Rust", &["rust", "cargo", "crate"]),
        ("Python", &["python", "pytorch"]),
        ("Chip & GPU", &["nvidia", "chip", "semiconductor", "gpu", "intel", "amd", "tsmc"]),
        ("Geopolitics", &["trump", "ukraine", "russia", "china", "israel", "gaza", "eu ", "nato", "tariff"]),
        ("Open Source", &["open-source", "open source", "github", "linux", "cli"]),
        ("Cloud & Infra", &["cloud", "aws", "kubernetes", "docker", "database", "postgres", "server"]),
        ("Apple & Mobile", &["apple", "iphone", "ios", "android", "google"]),
        ("Web & Browser", &["browser", "chrome", "typescript", "react", "web"]),
    ];

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for text in &corpus {
        let padded = format!(" {} ", text.to_lowercase());
        for &(label, needles) in tracked {
            if needles.iter().any(|n| padded.contains(n)) {
                *counts.entry(label).or_insert(0) += 1;
            }
        }
    }

    let mut pulses: Vec<TopicPulse> = counts
        .into_iter()
        .filter(|(_, c)| *c >= 2)
        .map(|(tag, count)| TopicPulse {
            tag: tag.to_string(),
            count,
        })
        .collect();

    pulses.sort_by(|a, b| b.count.cmp(&a.count));
    pulses.truncate(8);
    pulses
}

pub fn build_executive_bullets(
    world: &[NewsItem],
    tech: &[NewsItem],
    hn: &[HnStory],
    gh: &[GithubRepo],
) -> Vec<String> {
    let mut bullets = Vec::new();
    if let Some(w) = world.first() {
        bullets.push(format!("World ({}) — {}", w.source, w.title));
    }
    if let Some(h) = hn.first() {
        bullets.push(format!(
            "Engineering ({} pts, {} comments) — {}",
            h.score, h.comments, h.title
        ));
    }
    if let Some(t) = tech.first() {
        bullets.push(format!("Tech Desk ({}) — {}", t.source, t.title));
    }
    if let Some(g) = gh.first() {
        bullets.push(format!(
            "Top Open Source — {} ({}, ★ {})",
            g.full_name, g.language, g.stars
        ));
    }
    bullets
}
