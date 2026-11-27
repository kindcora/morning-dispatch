# Morning Briefing — UI/UX Pro Max Design System (MASTER)

## 1. Visual Direction & Product Profile
- **Product Archetype:** News/Media Aggregator + Developer Intelligence Dashboard (`products.csv` #66 & #81)
- **Primary Aesthetic:** **Swiss Editorial Modernism + Bento Box Grid + OLED Dark Mode** (with full high-contrast Light Mode parity)
- **Density & Motion Dials:** Density `7/10` (scannable information density with clear 4/8px rhythm), Motion `5/10` (snappy 150–220ms `cubic-bezier(0.22, 1, 0.36, 1)` transitions, full `prefers-reduced-motion` support)

## 2. Typography System (Tri-Stack)
- **Display & Headings (`--font-heading`):** `Plus Jakarta Sans` (600, 700, 800) — crisp geometric authority, `letter-spacing: -0.025em`, `text-wrap: balance`.
- **Editorial Body (`--font-sans`):** `Inter` (400, 500, 600) — `16px` (`1rem`) root scale, `1.55–1.65` line-height for effortless scanning across Vietnamese & English headlines.
- **Telemetry, Clocks & Code (`--font-mono`):** `JetBrains Mono` (500, 600) — `font-variant-numeric: tabular-nums` on clocks, HN scores, comment counts, and GitHub star metrics to prevent layout jitter.

## 3. Semantic Color Tokens (WCAG 2.2 AA Verified >= 4.5:1)
| Semantic Role | Dark Mode (Default) | Light Mode | Usage |
|---|---|---|---|
| `--bg-canvas` | `#070B14` | `#F4F6FA` | Page background |
| `--bg-surface` | `#0F1624` | `#FFFFFF` | Primary cards & panels |
| `--bg-elevated` | `#162033` | `#F8FAFC` | Hover states, subtle chips, inputs |
| `--border-subtle` | `#1E2B42` | `#E2E8F0` | 1px structural hairline dividers |
| `--text-primary` | `#F1F5F9` | `#0F172A` | Headlines & primary controls (>13:1) |
| `--text-secondary` | `#94A3B8` | `#475569` | Summaries & metadata (>=5.5:1) |
| `--accent-primary` | `#38BDF8` | `#0284C7` | Primary interactive focus & active tabs |
| `--cat-world` | `#34D399` | `#047857` | World News category badge & accents |
| `--cat-hn` | `#FB923C` | `#C2410C` | Hacker News category badge & scores |
| `--cat-tech` | `#60A5FA` | `#1D4ED8` | Tech RSS category badge & accents |
| `--cat-gh` | `#C084FC` | `#6D28D9` | GitHub Trending repo & language pills |

## 4. Iconography & Accessibility Standards
- **Zero Structural Emojis:** 100% inline vector SVG icons (`24x24` viewBox, `1.75` uniform stroke width, round caps/joins).
- **Contextual ARIA:** Decorative icons carry `aria-hidden="true"`; icon controls expose `aria-label` and `aria-pressed`; category switcher implements `role="tablist"` / `role="tab"` / `aria-selected`.
- **Keyboard & Focus:** Skip-to-content link, `/` shortcut to search, `R` shortcut to refresh, full focus-trapped modal (`Escape` to dismiss, focus restored to opener), and `>=44px` interactive hit targets on mobile.
