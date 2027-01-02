//! Unit tests for `src/analytics/` (proto parser, pricing, scanner cache & dedup, aggregation).

use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::Connection;

use super::insights::{compute_insights, count_bloated_today, BloatReason};
use super::pricing::calculate_step_cost;
use super::proto::{
    display_model_name, normalize_model_alias, parse_parent_reference, parse_step_metadata,
    resolve_model_enum,
};
use super::readers::parse_workspace_uris;
use super::scanner::{AnalyticsScanner, ConversationMeta, UsageEvent};
use super::{
    AnalyticsDataset, AnalyticsFilter, BreakdownRow, ConversationSummaryRow, TimeRange,
    TokenTotals, SECONDS_PER_DAY,
};

fn push_varint(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn push_varint_field(out: &mut Vec<u8>, field_num: u64, val: u64) {
    push_varint(out, (field_num << 3) | 0);
    push_varint(out, val);
}

fn push_bytes_field(out: &mut Vec<u8>, field_num: u64, data: &[u8]) {
    push_varint(out, (field_num << 3) | 2);
    push_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

#[allow(clippy::too_many_arguments)]
fn encode_step_metadata(
    ts_secs: i64,
    model_enum: u32,
    input: u64,
    output: u64,
    cache_write: u64,
    cache_read: u64,
    thought: u64,
    response: u64,
    response_id: Option<&str>,
) -> Vec<u8> {
    let mut ts = Vec::new();
    push_varint_field(&mut ts, 1, ts_secs as u64);

    let mut usage = Vec::new();
    if model_enum > 0 {
        push_varint_field(&mut usage, 1, model_enum as u64);
    }
    push_varint_field(&mut usage, 2, input);
    push_varint_field(&mut usage, 3, output);
    if cache_write > 0 {
        push_varint_field(&mut usage, 4, cache_write);
    }
    if cache_read > 0 {
        push_varint_field(&mut usage, 5, cache_read);
    }
    if let Some(rid) = response_id {
        push_bytes_field(&mut usage, 7, rid.as_bytes());
    }
    if thought > 0 {
        push_varint_field(&mut usage, 9, thought);
    }
    if response > 0 {
        push_varint_field(&mut usage, 10, response);
    }

    let mut root = Vec::new();
    push_bytes_field(&mut root, 1, &ts);
    push_bytes_field(&mut root, 9, &usage);
    if model_enum > 0 {
        push_varint_field(&mut root, 11, model_enum as u64);
    }
    root
}

fn approx_eq(a: f64, b: f64) {
    assert!(
        (a - b).abs() < 1e-9,
        "expected {a} to approximately equal {b}"
    );
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agy_analytics_test_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("conversations")).unwrap();
    std::fs::create_dir_all(dir.join("brain")).unwrap();
    dir
}

#[test]
fn proto_parses_step_metadata_and_parent_ref() {
    let blob = encode_step_metadata(
        1_798_820_763,
        1533,
        8_806,
        359,
        120,
        19_145,
        114,
        245,
        Some("vtM3a9DsA9Cl694P6NbtiQY"),
    );

    let rec = parse_step_metadata(&blob).expect("should decode usage");
    assert_eq!(rec.timestamp_secs, Some(1_798_820_763));
    assert_eq!(rec.model_enum, Some(1533));
    assert_eq!(rec.model_name, "gemini-4-neon-medium");
    assert_eq!(rec.input_tokens, 8_806);
    assert_eq!(rec.output_tokens, 359);
    assert_eq!(rec.cache_write_tokens, 120);
    assert_eq!(rec.cache_read_tokens, 19_145);
    assert_eq!(rec.thought_tokens, 114);
    assert_eq!(rec.response_tokens, 245);
    assert_eq!(rec.response_id.as_deref(), Some("vtM3a9DsA9Cl694P6NbtiQY"));

    // Step without usage returns None
    let mut ts = Vec::new();
    push_varint_field(&mut ts, 1, 1_798_820_763);
    let mut no_usage = Vec::new();
    push_bytes_field(&mut no_usage, 1, &ts);
    assert!(parse_step_metadata(&no_usage).is_none());

    // Parent reference
    let mut pref = Vec::new();
    push_bytes_field(&mut pref, 1, b"52f5c1de-e5e0-476a-b95f-9586a0bcaf67");
    push_varint_field(&mut pref, 2, 58);
    push_bytes_field(&mut pref, 6, b"ae6bf0a1-b782-493a-826b-ea7132e28fb1");
    let parsed_pref = parse_parent_reference(&pref).expect("should decode parent ref");
    assert_eq!(
        parsed_pref.parent_conversation_id,
        "52f5c1de-e5e0-476a-b95f-9586a0bcaf67"
    );
    assert_eq!(parsed_pref.parent_step_index, Some(58));
}

#[test]
fn proto_resolves_known_enums_and_normalizes_aliases() {
    assert_eq!(resolve_model_enum(1557), "gemini-helium-medium");
    assert_eq!(resolve_model_enum(9999), "model-9999");
    assert_eq!(
        normalize_model_alias("models/Gemini-2.5-Pro-Latest"),
        "gemini-2.5-pro"
    );
    assert_eq!(
        normalize_model_alias("anthropic/claude-sonnet-4-20250514"),
        "claude-sonnet-4"
    );
    assert_eq!(
        display_model_name("gemini-4-neon-medium"),
        "Gemini Neon (Medium)"
    );
}

#[test]
fn pricing_handles_standard_long_context_and_cache_savings() {
    // Standard <=200K Gemini Pro tier: $1.25/M in, $10.00/M out, $0.125/M cache read
    let std_cost = calculate_step_cost("gemini-4-neon-medium", 100_000, 10_000, 80_000, 0);
    assert!(!std_cost.is_long_context);
    approx_eq(std_cost.estimated_cost_usd, 0.235);
    approx_eq(std_cost.cache_savings_usd, 0.090);

    // >200K prompt (50K + 160K = 210K): $2.50/M in, $15.00/M out, $0.25/M cache read
    let long_cost = calculate_step_cost("gemini-4-neon-high", 50_000, 10_000, 160_000, 0);
    assert!(long_cost.is_long_context);
    approx_eq(long_cost.estimated_cost_usd, 0.315);
    approx_eq(long_cost.cache_savings_usd, 0.360);

    // Claude Sonnet with cache write
    let sonnet = calculate_step_cost("claude-sonnet-4-20250514", 10_000, 5_000, 100_000, 20_000);
    assert!(!sonnet.is_long_context);
    approx_eq(sonnet.estimated_cost_usd, 0.210);
    approx_eq(sonnet.cache_savings_usd, 0.270);
}

#[test]
fn scanner_caches_by_mtime_wal_deduplicates_and_falls_back_to_transcript() {
    let root = temp_root("cache_dedup");
    let db_path = root.join("conversations").join("conv-1.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute(
        "CREATE TABLE steps (idx INTEGER PRIMARY KEY, metadata BLOB)",
        [],
    )
    .unwrap();
    conn.execute(
        "CREATE TABLE parent_references (idx INTEGER PRIMARY KEY, data BLOB)",
        [],
    )
    .unwrap();

    let blob1 = encode_step_metadata(
        1_798_820_763,
        1533,
        1_000,
        200,
        0,
        5_000,
        50,
        150,
        Some("resp-A"),
    );
    let blob_dup = encode_step_metadata(
        1_798_820_764,
        1533,
        1_000,
        200,
        0,
        5_000,
        50,
        150,
        Some("resp-A"),
    );
    conn.execute("INSERT INTO steps VALUES (1, ?1)", [&blob1])
        .unwrap();
    conn.execute("INSERT INTO steps VALUES (2, ?1)", [&blob_dup])
        .unwrap();
    drop(conn);

    // Fallback transcript for conv-2 (no .db file)
    let tdir = root
        .join("brain")
        .join("conv-2")
        .join(".system_generated")
        .join("logs");
    std::fs::create_dir_all(&tdir).unwrap();
    std::fs::write(
        tdir.join("transcript.jsonl"),
        r#"{"step_index":1,"model":"gemini-helium-medium","input_tokens":500,"output_tokens":100,"cache_read_tokens":2000,"created_at":"2026-12-20T10:00:00Z"}"#,
    )
    .unwrap();

    let mut scanner = AnalyticsScanner::with_roots(vec![root.clone()]);
    let first = scanner.scan();
    assert_eq!(first.cache_misses, 2);
    assert_eq!(first.cache_hits, 0);
    assert_eq!(first.events.len(), 2);

    let second = scanner.scan();
    assert_eq!(second.cache_hits, 2);
    assert_eq!(second.cache_misses, 0);
    assert_eq!(second.events.len(), 2);

    // Writing -wal sidecar invalidates conv-1.db cache
    std::fs::write(
        root.join("conversations").join("conv-1.db-wal"),
        b"wal-bytes",
    )
    .unwrap();
    let third = scanner.scan();
    assert_eq!(third.cache_misses, 1);
    assert_eq!(third.cache_hits, 1);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn parses_workspace_uris_and_builds_filtered_reports() {
    let (proj, path) =
        parse_workspace_uris(r#"["file:///c%3A/Users/kitti/Downloads/GItHub/Ai%20Quota%20Tray"]"#);
    assert_eq!(proj, "Ai Quota Tray");
    assert_eq!(path, "c:/Users/kitti/Downloads/GItHub/Ai Quota Tray");

    let now = 1_798_820_763;
    let mut metadata = HashMap::new();
    metadata.insert(
        "c1".to_string(),
        ConversationMeta {
            conversation_id: "c1".to_string(),
            title: "Tray App".to_string(),
            project_name: "ai-quota-tray".to_string(),
            ..Default::default()
        },
    );
    metadata.insert(
        "c2".to_string(),
        ConversationMeta {
            conversation_id: "c2".to_string(),
            title: "Old Chat".to_string(),
            project_name: "dhamma-player".to_string(),
            ..Default::default()
        },
    );

    let ds = AnalyticsDataset {
        metadata,
        events: vec![
            UsageEvent {
                conversation_id: "c1".to_string(),
                step_index: 1,
                timestamp_secs: now - 60,
                model: "gemini-4-neon-medium".to_string(),
                input_tokens: 10_000,
                output_tokens: 1_000,
                cache_read_tokens: 90_000,
                cache_write_tokens: 0,
                thought_tokens: 400,
                response_id: Some("r1".to_string()),
            },
            UsageEvent {
                conversation_id: "c2".to_string(),
                step_index: 1,
                timestamp_secs: now - 10 * SECONDS_PER_DAY,
                model: "gemini-helium-medium".to_string(),
                input_tokens: 5_000,
                output_tokens: 500,
                cache_read_tokens: 15_000,
                cache_write_tokens: 0,
                thought_tokens: 100,
                response_id: Some("r2".to_string()),
            },
        ],
    };

    let all = ds.build_report(&AnalyticsFilter::default(), now);
    assert_eq!(all.totals.request_count, 2);
    assert_eq!(all.today.request_count, 1);
    assert!((all.today.cache_hit_pct - 90.0).abs() < 1e-6);

    let last7 = ds.build_report(
        &AnalyticsFilter {
            range: TimeRange::Last7Days,
            project: None,
            model: None,
        },
        now,
    );
    assert_eq!(last7.totals.request_count, 1);
    assert_eq!(last7.conversations[0].project, "ai-quota-tray");

    let by_proj = ds.build_report(
        &AnalyticsFilter {
            range: TimeRange::AllTime,
            project: Some("dhamma-player".to_string()),
            model: None,
        },
        now,
    );
    assert_eq!(by_proj.totals.request_count, 1);
    assert_eq!(by_proj.by_model[0].key, "gemini-helium-medium");
}

#[test]
fn insights_detects_bloated_chats_low_cache_and_top_spend() {
    let conv_row = |id: &str, title: &str, input: u64, cache_read: u64, reqs: u64, cost: f64| {
        ConversationSummaryRow {
            conversation_id: id.to_string(),
            title: title.to_string(),
            project: "proj-a".to_string(),
            primary_model: "Gemini Neon (Medium)".to_string(),
            last_activity_secs: 1_798_820_763,
            totals: TokenTotals {
                input_tokens: input,
                output_tokens: 1_000,
                cache_read_tokens: cache_read,
                cache_write_tokens: 0,
                thought_tokens: 0,
                request_count: reqs,
                estimated_cost_usd: cost,
                cache_savings_usd: 0.0,
            },
        }
    };

    let convs = vec![
        conv_row("c1", "Normal A", 10_000, 10_000, 5, 0.10),
        conv_row("c2", "Normal B", 10_000, 10_000, 5, 0.10),
        conv_row("c3", "Normal C", 10_000, 10_000, 5, 0.10),
        // Total = 201k vs avg ~65.5k (>= 2.5x) and 45 requests (>= 40) -> Both
        conv_row("c-huge", "Huge Debug Session", 100_000, 100_000, 45, 0.70),
    ];

    let totals = TokenTotals {
        input_tokens: 200_000,
        output_tokens: 4_000,
        cache_read_tokens: 50_000, // 20% cache hit (< 60%)
        cache_write_tokens: 0,
        thought_tokens: 0,
        request_count: 60,
        estimated_cost_usd: 1.00,
        cache_savings_usd: 0.05,
    };

    let by_model = vec![
        BreakdownRow {
            key: "gemini-4-neon-medium".to_string(),
            label: "Gemini Neon (Medium)".to_string(),
            totals: TokenTotals {
                input_tokens: 200_000,
                cache_read_tokens: 50_000,
                estimated_cost_usd: 0.80,
                ..Default::default()
            },
            conversation_count: 3,
        },
        BreakdownRow {
            key: "gemini-helium-medium".to_string(),
            label: "Gemini Helium (Medium)".to_string(),
            totals: TokenTotals {
                estimated_cost_usd: 0.20,
                ..Default::default()
            },
            conversation_count: 1,
        },
    ];

    let by_project = vec![
        BreakdownRow {
            key: "ai-quota-tray".to_string(),
            label: "ai-quota-tray".to_string(),
            totals: TokenTotals {
                estimated_cost_usd: 0.65,
                ..Default::default()
            },
            conversation_count: 3,
        },
        BreakdownRow {
            key: "other".to_string(),
            label: "other".to_string(),
            totals: TokenTotals {
                estimated_cost_usd: 0.35,
                ..Default::default()
            },
            conversation_count: 1,
        },
    ];

    let ins = compute_insights(&totals, &convs, &by_model, &by_project);
    assert_eq!(ins.bloated_count, 1);
    assert_eq!(ins.bloated_conversations[0].conversation_id, "c-huge");
    assert_eq!(ins.bloated_conversations[0].title, "Huge Debug Session");
    assert_eq!(ins.bloated_conversations[0].reason, BloatReason::Both);

    let cache = ins.low_cache_hit.expect("should flag low cache hit");
    assert!((cache.cache_hit_pct - 20.0).abs() < 1e-6);
    assert!(cache.missed_savings_usd > 0.0);

    let top_m = ins.top_model.expect("should have top model");
    assert_eq!(top_m.key, "gemini-4-neon-medium");
    assert!((top_m.share_pct - 80.0).abs() < 1e-6);

    let top_p = ins.top_project.expect("should have top project");
    assert_eq!(top_p.key, "ai-quota-tray");
    assert!((top_p.share_pct - 65.0).abs() < 1e-6);

    assert_eq!(count_bloated_today(&convs, ins.avg_conversation_tokens), 1);
    assert_eq!(count_bloated_today(&convs[..2], 20_000), 0);
}
