# The Morning Dispatch. — Global News & Tech Intelligence (Rust)

A Swiss Broadsheet digital newspaper & tech intelligence engine written in **Rust (`axum` + `tokio` + `reqwest` + `quick-xml`)**.

🌐 **Live Website:** `https://kindcora.github.io/morning-dispatch/` *(auto-updated every 30 minutes via GitHub Actions running the Rust aggregator)*

## Highlights
- **World Wire:** BBC World, The Guardian, Al Jazeera, NYT World.
- **Global Tech Desk:** The Verge, Ars Technica, TechCrunch, Lobsters, MIT Technology Review.
- **Hacker News Ranking:** Top front-page stories with vote intensity meters & direct discussion links.
- **Open-Source Trending:** Daily trending GitHub repositories (`All`, `Rust`, `Python`, `TypeScript`, `Go`).
- **Hot Topic Radar:** Automatic multi-source keyword clustering across ~90 live dispatches.
- **Bilingual & Dual-Edition:** English primary (`[ EN | VI ]`) + Swiss Broadsheet `Paper` & `Terminal` modes.
- **Telegram Ready:** One-click HTML digest dispatch via Telegram Bot API.

## Run Locally (Axum Server)
```bash
cargo run --release
# Open http://127.0.0.1:3030
```

## Export Static Edition (Used by GitHub Pages CI)
```bash
cargo run --release -- --export-static dist
```
