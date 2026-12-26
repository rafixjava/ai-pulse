# 📡 AI Pulse

A tracker for AI progress, government AI policy and model releases, with attention to Bangladesh. Written in Rust.

The guiding rule: every published record links to a source, unverified items stay hidden as drafts, and charts count real records rather than estimated scores.

## Status
Early development.

**Working now**
- Home page with real published-record counts, and `/health`
- SQLite schema with full-text search tables
- Seed loader that adds sourced entries as **drafts only** and never changes approved ones
- Security headers, gzip compression, request tracing

**Not built yet:** public sector, policy and model pages, search, charts and the admin review screen. On a fresh database the home page shows zero published entries, because seeded entries start as drafts.

## Coverage
Healthcare, education, software, robotics, finance, agriculture, science and defence.

## Stack
Axum · Tokio · Askama · SQLx + SQLite (FTS5) · Argon2id

## Run locally
Needs a recent stable Rust toolchain (edition 2024).
```bash
cp .env.example .env
cargo run      # http://127.0.0.1:3000
cargo test
```

| Variable | Default | Purpose |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:3000` | Server address |
| `DATABASE_URL` | `sqlite://data/ai-pulse.db?mode=rwc` | Database file |
| `ADMIN_PASSWORD_HASH` | unset | Argon2id hash for the future admin login |
| `COOKIE_SECURE` | `false` | Set `true` behind HTTPS |
