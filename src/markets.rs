use crate::models::{MarketOverview, StockQuote};
use chrono::{TimeZone, Utc};
use reqwest::Client;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

struct TickerSpec {
    order: usize,
    api_source: &'static str, // "vndirect" | "yahoo"
    api_symbol: &'static str,
    fallback_yahoo: Option<&'static str>,
    display_symbol: &'static str,
    name: &'static str,
    role_en: &'static str,
    role_vi: &'static str,
    group: &'static str,    // "index" | "vn" | "us"
    currency: &'static str, // "pts" | "VND" | "USD"
    detail_url: &'static str,
}

const TICKERS: &[TickerSpec] = &[
    // GROUP 1: GLOBAL & VIETNAM BENCHMARK INDICES + MACRO
    TickerSpec {
        order: 0,
        api_source: "vndirect",
        api_symbol: "VNINDEX",
        fallback_yahoo: Some("E1VFVN30.VN"),
        display_symbol: "VN-INDEX",
        name: "Vietnam HOSE Index",
        role_en: "Vietnam Stock Market Benchmark",
        role_vi: "Chỉ số chung sàn HOSE Việt Nam",
        group: "index",
        currency: "pts",
        detail_url: "https://iboard.ssi.com.vn/",
    },
    TickerSpec {
        order: 1,
        api_source: "vndirect",
        api_symbol: "VN30",
        fallback_yahoo: Some("FUEVFVND.VN"),
        display_symbol: "VN30",
        name: "Vietnam Top 30 Large-Cap",
        role_en: "30 Largest Companies in Vietnam",
        role_vi: "30 cổ phiếu vốn hóa lớn nhất VN",
        group: "index",
        currency: "pts",
        detail_url: "https://iboard.ssi.com.vn/",
    },
    TickerSpec {
        order: 2,
        api_source: "yahoo",
        api_symbol: "%5EGSPC",
        fallback_yahoo: None,
        display_symbol: "S&P 500",
        name: "US Large-Cap 500",
        role_en: "500 Leading US Corporations",
        role_vi: "500 tập đoàn hàng đầu nước Mỹ",
        group: "index",
        currency: "pts",
        detail_url: "https://finance.yahoo.com/quote/%5EGSPC/",
    },
    TickerSpec {
        order: 3,
        api_source: "yahoo",
        api_symbol: "%5EIXIC",
        fallback_yahoo: None,
        display_symbol: "NASDAQ",
        name: "US Tech Composite",
        role_en: "Wall Street Tech & Growth Index",
        role_vi: "Chỉ số sàn công nghệ Mỹ",
        group: "index",
        currency: "pts",
        detail_url: "https://finance.yahoo.com/quote/%5EIXIC/",
    },
    TickerSpec {
        order: 4,
        api_source: "yahoo",
        api_symbol: "%5EDJI",
        fallback_yahoo: None,
        display_symbol: "DOW 30",
        name: "Dow Jones Industrial",
        role_en: "30 Blue-Chip US Industrials",
        role_vi: "30 tập đoàn công nghiệp trụ cột Mỹ",
        group: "index",
        currency: "pts",
        detail_url: "https://finance.yahoo.com/quote/%5EDJI/",
    },
    TickerSpec {
        order: 5,
        api_source: "yahoo",
        api_symbol: "GC%3DF",
        fallback_yahoo: None,
        display_symbol: "GOLD",
        name: "Spot Gold Futures",
        role_en: "Global Safe-Haven Metal (USD/oz)",
        role_vi: "Giá Vàng thế giới (USD/ounce)",
        group: "index",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/GC%3DF/",
    },
    TickerSpec {
        order: 6,
        api_source: "yahoo",
        api_symbol: "BTC-USD",
        fallback_yahoo: None,
        display_symbol: "BTC",
        name: "Bitcoin",
        role_en: "Leading Digital Asset (24/7)",
        role_vi: "Tài sản số vốn hóa lớn nhất",
        group: "index",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/BTC-USD/",
    },
    TickerSpec {
        order: 7,
        api_source: "yahoo",
        api_symbol: "VND%3DX",
        fallback_yahoo: None,
        display_symbol: "USD/VND",
        name: "US Dollar / Vietnam Dong",
        role_en: "FX Exchange Rate (1 USD -> VND)",
        role_vi: "Tỷ giá Đô la Mỹ sang VNĐ",
        group: "index",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/VND%3DX/",
    },
    // GROUP 2: VIETNAM BLUE-CHIP EQUITIES (HOSE)
    TickerSpec {
        order: 10,
        api_source: "yahoo",
        api_symbol: "FPT.VN",
        fallback_yahoo: None,
        display_symbol: "FPT",
        name: "FPT Corporation",
        role_en: "IT Services, Telecom & AI Leader",
        role_vi: "Tập đoàn Công nghệ, Viễn thông & AI",
        group: "vn",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/FPT.VN/",
    },
    TickerSpec {
        order: 11,
        api_source: "yahoo",
        api_symbol: "VCB.VN",
        fallback_yahoo: None,
        display_symbol: "VCB",
        name: "Vietcombank",
        role_en: "Largest Commercial Bank in VN",
        role_vi: "Ngân hàng vốn hóa lớn nhất VN",
        group: "vn",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/VCB.VN/",
    },
    TickerSpec {
        order: 12,
        api_source: "yahoo",
        api_symbol: "HPG.VN",
        fallback_yahoo: None,
        display_symbol: "HPG",
        name: "Hoa Phat Group",
        role_en: "Steel & Industrial Manufacturing",
        role_vi: "Thép Hòa Phát — Công nghiệp nặng",
        group: "vn",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/HPG.VN/",
    },
    TickerSpec {
        order: 13,
        api_source: "yahoo",
        api_symbol: "MWG.VN",
        fallback_yahoo: None,
        display_symbol: "MWG",
        name: "Mobile World (The Gioi Di Dong)",
        role_en: "Consumer Electronics & Grocery Retail",
        role_vi: "Bán lẻ Thế Giới Di Động & Bách Hóa Xanh",
        group: "vn",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/MWG.VN/",
    },
    TickerSpec {
        order: 14,
        api_source: "yahoo",
        api_symbol: "MBB.VN",
        fallback_yahoo: None,
        display_symbol: "MBB",
        name: "MB Bank",
        role_en: "Military Commercial Joint Stock Bank",
        role_vi: "Ngân hàng TMCP Quân Đội",
        group: "vn",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/MBB.VN/",
    },
    TickerSpec {
        order: 15,
        api_source: "yahoo",
        api_symbol: "VIC.VN",
        fallback_yahoo: None,
        display_symbol: "VIC",
        name: "Vingroup",
        role_en: "Conglomerate, Real Estate & EV",
        role_vi: "Tập đoàn Vingroup — Đa ngành",
        group: "vn",
        currency: "VND",
        detail_url: "https://finance.yahoo.com/quote/VIC.VN/",
    },
    // GROUP 3: WALL STREET TECH GIANTS
    TickerSpec {
        order: 20,
        api_source: "yahoo",
        api_symbol: "NVDA",
        fallback_yahoo: None,
        display_symbol: "NVDA",
        name: "Nvidia Corp.",
        role_en: "AI GPUs & Accelerated Computing",
        role_vi: "Chip AI, GPU & Trung tâm dữ liệu",
        group: "us",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/NVDA/",
    },
    TickerSpec {
        order: 21,
        api_source: "yahoo",
        api_symbol: "AAPL",
        fallback_yahoo: None,
        display_symbol: "AAPL",
        name: "Apple Inc.",
        role_en: "iPhone, Mac & Consumer Ecosystem",
        role_vi: "iPhone, Mac & Hệ sinh thái thiết bị",
        group: "us",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/AAPL/",
    },
    TickerSpec {
        order: 22,
        api_source: "yahoo",
        api_symbol: "MSFT",
        fallback_yahoo: None,
        display_symbol: "MSFT",
        name: "Microsoft Corp.",
        role_en: "Azure Cloud, Enterprise & Copilot",
        role_vi: "Đám mây Azure, Phần mềm & AI",
        group: "us",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/MSFT/",
    },
    TickerSpec {
        order: 23,
        api_source: "yahoo",
        api_symbol: "GOOGL",
        fallback_yahoo: None,
        display_symbol: "GOOGL",
        name: "Alphabet (Google)",
        role_en: "Search, YouTube, Cloud & Gemini",
        role_vi: "Google Search, YouTube & AI Gemini",
        group: "us",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/GOOGL/",
    },
    TickerSpec {
        order: 24,
        api_source: "yahoo",
        api_symbol: "AMZN",
        fallback_yahoo: None,
        display_symbol: "AMZN",
        name: "Amazon.com Inc.",
        role_en: "Global E-Commerce & AWS Cloud",
        role_vi: "Thương mại điện tử & Đám mây AWS",
        group: "us",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/AMZN/",
    },
    TickerSpec {
        order: 25,
        api_source: "yahoo",
        api_symbol: "TSLA",
        fallback_yahoo: None,
        display_symbol: "TSLA",
        name: "Tesla Inc.",
        role_en: "Electric Vehicles, Energy & Robotics",
        role_vi: "Xe điện, Năng lượng & Robot tự hành",
        group: "us",
        currency: "USD",
        detail_url: "https://finance.yahoo.com/quote/TSLA/",
    },
];

pub async fn fetch_market_overview(client: &Client) -> MarketOverview {
    let mut set = JoinSet::new();
    let sem = Arc::new(Semaphore::new(6));

    for spec in TICKERS {
        let c = client.clone();
        let permit_pool = sem.clone();
        set.spawn(async move {
            let _permit = permit_pool.acquire().await.ok();
            let quote = fetch_single_ticker(&c, spec).await;
            (spec.order, quote)
        });
    }

    let mut collected = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok((order, Some(q))) = res {
            collected.push((order, q));
        }
    }
    collected.sort_by_key(|(o, _)| *o);

    let mut advancing = 0usize;
    let mut declining = 0usize;
    let mut unchanged = 0usize;
    let mut indices = Vec::new();
    let mut vn_stocks = Vec::new();
    let mut us_tech = Vec::new();

    for (_, q) in collected {
        if q.change_pct > 0.03 {
            advancing += 1;
        } else if q.change_pct < -0.03 {
            declining += 1;
        } else {
            unchanged += 1;
        }

        match q.group.as_str() {
            "index" => indices.push(q),
            "vn" => vn_stocks.push(q),
            _ => us_tech.push(q),
        }
    }

    MarketOverview {
        advancing,
        declining,
        unchanged,
        indices,
        vn_stocks,
        us_tech,
    }
}

async fn fetch_single_ticker(client: &Client, spec: &'static TickerSpec) -> Option<StockQuote> {
    if spec.api_source == "vndirect" {
        if let Some(q) = fetch_from_vndirect(client, spec).await {
            return Some(q);
        }
        if let Some(fb_sym) = spec.fallback_yahoo {
            return fetch_from_yahoo(client, spec, fb_sym, true).await;
        }
        None
    } else {
        fetch_from_yahoo(client, spec, spec.api_symbol, false).await
    }
}

#[derive(Deserialize)]
struct VnDirectResp {
    s: Option<String>,
    t: Option<Vec<i64>>,
    c: Option<Vec<f64>>,
}

async fn fetch_from_vndirect(client: &Client, spec: &TickerSpec) -> Option<StockQuote> {
    let now = Utc::now().timestamp();
    let from = now - 42 * 86400;
    let url = format!(
        "https://dchart-api.vndirect.com.vn/dchart/history?resolution=D&symbol={}&from={from}&to={}",
        spec.api_symbol,
        now + 86400
    );

    let resp = match client
        .get(&url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .header("Accept", "*/*")
        .header("Referer", "https://dchart.vndirect.com.vn/")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => return None,
    };
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    let data: VnDirectResp = serde_json::from_str(&text).ok()?;
    if data.s.as_deref() != Some("ok") {
        return None;
    }

    let timestamps = data.t?;
    let closes = data.c?;
    if closes.len() < 2 || closes.len() != timestamps.len() {
        return None;
    }

    let series: Vec<(i64, f64)> = timestamps
        .into_iter()
        .zip(closes.into_iter())
        .filter(|(_, v)| *v > 0.0 && v.is_finite())
        .collect();

    build_quote_from_series(spec, &series, None, false)
}

#[derive(Deserialize)]
struct YahooChartEnvelope {
    chart: YahooChartBody,
}

#[derive(Deserialize)]
struct YahooChartBody {
    result: Option<Vec<YahooChartResult>>,
}

#[derive(Deserialize)]
struct YahooChartResult {
    meta: YahooMeta,
    timestamp: Option<Vec<i64>>,
    indicators: YahooIndicators,
}

#[derive(Deserialize)]
struct YahooMeta {
    #[serde(rename = "regularMarketPrice")]
    regular_market_price: Option<f64>,
}

#[derive(Deserialize)]
struct YahooIndicators {
    quote: Option<Vec<YahooQuoteSeries>>,
}

#[derive(Deserialize)]
struct YahooQuoteSeries {
    close: Option<Vec<Option<f64>>>,
}

async fn fetch_from_yahoo(
    client: &Client,
    spec: &TickerSpec,
    yahoo_sym: &str,
    is_vn_etf_fallback: bool,
) -> Option<StockQuote> {
    let urls = [
        format!("https://query1.finance.yahoo.com/v8/finance/chart/{yahoo_sym}?interval=1d&range=1mo"),
        format!("https://query2.finance.yahoo.com/v8/finance/chart/{yahoo_sym}?interval=1d&range=1mo"),
    ];

    let mut parsed_env: Option<YahooChartEnvelope> = None;
    for url in &urls {
        if let Ok(resp) = client
            .get(url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            )
            .header("Accept", "*/*")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(d) = resp.json::<YahooChartEnvelope>().await {
                    parsed_env = Some(d);
                    break;
                }
            }
        }
    }

    let env = parsed_env?;
    let first = env.chart.result?.into_iter().next()?;
    let live_price = first.meta.regular_market_price;
    let timestamps = first.timestamp.unwrap_or_default();
    let raw_closes = first
        .indicators
        .quote
        .and_then(|mut q| q.pop())
        .and_then(|q| q.close)
        .unwrap_or_default();

    let mut series: Vec<(i64, f64)> = timestamps
        .into_iter()
        .zip(raw_closes.into_iter())
        .filter_map(|(ts, opt_c)| {
            let c = opt_c?;
            if c > 0.0 && c.is_finite() {
                Some((ts, c))
            } else {
                None
            }
        })
        .collect();

    if series.is_empty() {
        if let Some(lp) = live_price {
            series.push((Utc::now().timestamp(), lp));
        } else {
            return None;
        }
    }

    build_quote_from_series(spec, &series, live_price, is_vn_etf_fallback)
}

fn build_quote_from_series(
    spec: &TickerSpec,
    series: &[(i64, f64)],
    live_override: Option<f64>,
    is_vn_etf_fallback: bool,
) -> Option<StockQuote> {
    if series.is_empty() {
        return None;
    }

    let mut points: Vec<f64> = series.iter().map(|(_, v)| *v).collect();
    let dates: Vec<String> = series
        .iter()
        .map(|(ts, _)| {
            Utc.timestamp_opt(*ts, 0)
                .single()
                .map(|dt| dt.format("%d/%m").to_string())
                .unwrap_or_else(|| "--/--".to_string())
        })
        .collect();

    let last_bar = *points.last()?;
    let price = live_override.filter(|p| *p > 0.0).unwrap_or(last_bar);
    if let Some(last_slot) = points.last_mut() {
        *last_slot = price;
    }

    let prev_close = if points.len() >= 2 {
        points[points.len() - 2]
    } else {
        points[0]
    };

    let first_close = points[0];
    let change = round2(price - prev_close);
    let change_pct = if prev_close > 0.0 {
        round2((price - prev_close) / prev_close * 100.0)
    } else {
        0.0
    };
    let month_change_pct = if first_close > 0.0 {
        round2((price - first_close) / first_close * 100.0)
    } else {
        0.0
    };

    let low_30d = points
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let high_30d = points
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);

    let (disp_sym, name, currency) = if is_vn_etf_fallback {
        (
            if spec.display_symbol == "VN-INDEX" {
                "VN30-ETF"
            } else {
                "VND-ETF"
            },
            "Vietnam HOSE Benchmark ETF",
            "VND",
        )
    } else {
        (spec.display_symbol, spec.name, spec.currency)
    };

    Some(StockQuote {
        symbol: spec.api_symbol.to_string(),
        display_symbol: disp_sym.to_string(),
        name: name.to_string(),
        role_en: spec.role_en.to_string(),
        role_vi: spec.role_vi.to_string(),
        group: spec.group.to_string(),
        currency: currency.to_string(),
        price: round2(price),
        change,
        change_pct,
        month_change_pct,
        low_30d: round2(low_30d),
        high_30d: round2(high_30d),
        sparkline: points.into_iter().map(round2).collect(),
        dates,
        detail_url: spec.detail_url.to_string(),
    })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
