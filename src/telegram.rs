use crate::models::{BriefingResponse, TelegramSendResponse};
use reqwest::Client;
use serde_json::json;

pub async fn send_briefing_to_telegram(
    client: &Client,
    briefing: &BriefingResponse,
    bot_token: &str,
    chat_id: &str,
) -> TelegramSendResponse {
    if bot_token.trim().is_empty() || chat_id.trim().is_empty() {
        return TelegramSendResponse {
            ok: false,
            message: "Thiếu TELEGRAM_BOT_TOKEN hoặc TELEGRAM_CHAT_ID. Bạn hãy nhập trên giao diện hoặc cấu hình trong file .env nhé!".to_string(),
        };
    }

    let html = format_telegram_digest(briefing);
    let url = format!("https://api.telegram.org/bot{}/sendMessage", bot_token.trim());

    let payload = json!({
        "chat_id": chat_id.trim(),
        "text": html,
        "parse_mode": "HTML",
        "disable_web_page_preview": true
    });

    match client.post(&url).json(&payload).send().await {
        Ok(resp) => {
            if resp.status().is_success() {
                TelegramSendResponse {
                    ok: true,
                    message: "Đã gửi bản tin Morning Briefing qua Telegram thành công!".to_string(),
                }
            } else {
                let err_txt = resp.text().await.unwrap_or_default();
                TelegramSendResponse {
                    ok: false,
                    message: format!("Telegram API trả về lỗi: {err_txt}"),
                }
            }
        }
        Err(e) => TelegramSendResponse {
            ok: false,
            message: format!("Không thể kết nối Telegram API: {e}"),
        },
    }
}

fn format_telegram_digest(b: &BriefingResponse) -> String {
    let mut msg = String::with_capacity(3500);
    msg.push_str(&format!(
        "☀️ <b>THE MORNING DISPATCH</b>\n<i>Updated: {}</i>\n\n",
        escape_html(&b.generated_at)
    ));

    if !b.markets.indices.is_empty() {
        msg.push_str("📈 <b>MARKET PULSE</b>\n");
        for q in b.markets.indices.iter().take(5) {
            let arrow = if q.change_pct >= 0.0 { "🟢 ▲" } else { "🔴 ▼" };
            msg.push_str(&format!(
                "• <b>{}</b>: {} ({} {:+.2}%)\n",
                escape_html(&q.display_symbol),
                q.price,
                arrow,
                q.change_pct
            ));
        }
        msg.push('\n');
    }

    msg.push_str("🌍 <b>TIN TỨC QUỐC TẾ</b>\n");
    for (i, item) in b.world_news.iter().take(4).enumerate() {
        msg.push_str(&format!(
            "{}. <a href=\"{}\">{}</a> <i>({})</i>\n",
            i + 1,
            escape_attr(&item.link),
            escape_html(&item.title),
            escape_html(&item.source)
        ));
    }

    msg.push_str("\n🔥 <b>HACKER NEWS NỔI BẬT</b>\n");
    for (i, story) in b.hacker_news.iter().take(4).enumerate() {
        msg.push_str(&format!(
            "{}. <a href=\"{}\">{}</a> (⬆️ {} | 💬 <a href=\"{}\">{}</a>)\n",
            i + 1,
            escape_attr(&story.url),
            escape_html(&story.title),
            story.score,
            escape_attr(&story.hn_url),
            story.comments
        ));
    }

    msg.push_str("\n💻 <b>TIN CÔNG NGHỆ QUỐC TẾ</b>\n");
    for (i, item) in b.tech_news.iter().take(4).enumerate() {
        msg.push_str(&format!(
            "{}. <a href=\"{}\">{}</a> <i>({})</i>\n",
            i + 1,
            escape_attr(&item.link),
            escape_html(&item.title),
            escape_html(&item.source)
        ));
    }

    msg.push_str("\n⭐ <b>GITHUB TRENDING</b>\n");
    for (i, repo) in b.github_trending.iter().take(4).enumerate() {
        msg.push_str(&format!(
            "{}. <a href=\"{}\">{}</a> [{}] — ⭐ {}\n",
            i + 1,
            escape_attr(&repo.url),
            escape_html(&repo.full_name),
            escape_html(&repo.language),
            escape_html(&repo.stars)
        ));
    }

    msg
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attr(s: &str) -> String {
    escape_html(s).replace('"', "&quot;")
}
