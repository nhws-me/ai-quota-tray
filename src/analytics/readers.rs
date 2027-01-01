//! Low-level read-only readers for Antigravity SQLite databases
//! (`conversation_summaries.db`, `conversations/*.db`) and fallback `transcript.jsonl`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::Duration;

use chrono::DateTime;
use rusqlite::{Connection, OpenFlags};

use super::proto::{normalize_model_alias, parse_parent_reference, parse_step_metadata};
use super::scanner::{ConversationMeta, ScannedConversation, UsageEvent};

pub(crate) fn open_readonly_sqlite(path: &Path) -> Option<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags).ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(200));
    Some(conn)
}

pub(crate) fn read_summaries_db(path: &Path) -> HashMap<String, ConversationMeta> {
    let mut out = HashMap::new();
    let Some(conn) = open_readonly_sqlite(path) else {
        return out;
    };

    let sql = "SELECT conversation_id, title, workspace_uris, last_modified_time, parent_conversation_id FROM conversation_summaries";
    if let Ok(mut stmt) = conn.prepare(sql) {
        let rows = stmt.query_map([], |row| {
            let cid: String = row.get(0)?;
            let title: String = row.get::<_, Option<String>>(1)?.unwrap_or_default();
            let uris: String = row.get::<_, Option<String>>(2)?.unwrap_or_default();
            let modified: String = row.get::<_, Option<String>>(3)?.unwrap_or_default();
            let parent: String = row.get::<_, Option<String>>(4)?.unwrap_or_default();
            Ok((cid, title, uris, modified, parent))
        });
        if let Ok(rows) = rows {
            for (cid, title, uris, modified, parent) in rows.flatten() {
                let (project_name, workspace_path) = parse_workspace_uris(&uris);
                let parent_id = if parent.trim().is_empty() {
                    None
                } else {
                    Some(parent)
                };
                out.insert(
                    cid.clone(),
                    ConversationMeta {
                        conversation_id: cid,
                        title,
                        project_name,
                        workspace_path,
                        parent_conversation_id: parent_id,
                        last_modified_secs: parse_datetime_secs(&modified),
                    },
                );
            }
        }
    }

    if let Ok(mut stmt) =
        conn.prepare("SELECT conversation_id, parent_id FROM conversation_parents")
    {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        {
            for (cid, pid) in rows.flatten() {
                if pid.is_empty() {
                    continue;
                }
                let entry = out.entry(cid.clone()).or_insert_with(|| ConversationMeta {
                    conversation_id: cid,
                    ..Default::default()
                });
                if entry.parent_conversation_id.is_none() {
                    entry.parent_conversation_id = Some(pid);
                }
            }
        }
    }

    out
}

pub(crate) fn read_conversation_db(path: &Path, fallback_ts: i64) -> ScannedConversation {
    let cid = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    let mut result = ScannedConversation {
        conversation_id: cid.clone(),
        parent_conversation_id: None,
        events: Vec::new(),
    };

    let Some(conn) = open_readonly_sqlite(path) else {
        return result;
    };

    if let Ok(mut stmt) =
        conn.prepare("SELECT idx, metadata FROM steps WHERE metadata IS NOT NULL ORDER BY idx")
    {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?)))
        {
            for (idx, blob) in rows.flatten() {
                if let Some(rec) = parse_step_metadata(&blob) {
                    result.events.push(UsageEvent {
                        conversation_id: cid.clone(),
                        step_index: idx,
                        timestamp_secs: rec.timestamp_secs.unwrap_or(fallback_ts),
                        model: rec.model_name,
                        input_tokens: rec.input_tokens,
                        output_tokens: rec.output_tokens,
                        cache_read_tokens: rec.cache_read_tokens,
                        cache_write_tokens: rec.cache_write_tokens,
                        thought_tokens: rec.thought_tokens,
                        response_id: rec.response_id,
                    });
                }
            }
        }
    }

    if let Ok(mut stmt) =
        conn.prepare("SELECT data FROM parent_references WHERE data IS NOT NULL LIMIT 1")
    {
        if let Ok(mut rows) = stmt.query([]) {
            if let Ok(Some(row)) = rows.next() {
                if let Ok(blob) = row.get::<_, Vec<u8>>(0) {
                    if let Some(pref) = parse_parent_reference(&blob) {
                        result.parent_conversation_id = Some(pref.parent_conversation_id);
                    }
                }
            }
        }
    }

    result
}

pub(crate) fn read_transcript_jsonl(
    path: &Path,
    cid: &str,
    fallback_ts: i64,
) -> ScannedConversation {
    let mut result = ScannedConversation {
        conversation_id: cid.to_string(),
        parent_conversation_id: None,
        events: Vec::new(),
    };
    let Ok(file) = File::open(path) else {
        return result;
    };
    let reader = BufReader::new(file);
    for (line_idx, line) in reader.lines().enumerate() {
        let Ok(line) = line else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let input = val.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
        let output = val
            .get("output_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let cache_read = val
            .get("cache_read_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let cache_write = val
            .get("cache_write_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if input == 0 && output == 0 && cache_read == 0 && cache_write == 0 {
            continue;
        }
        let step_index = val
            .get("step_index")
            .and_then(|v| v.as_i64())
            .unwrap_or(line_idx as i64);
        let model = val
            .get("model")
            .and_then(|v| v.as_str())
            .map(normalize_model_alias)
            .unwrap_or_else(|| "unknown".to_string());
        let ts = val
            .get("created_at")
            .and_then(|v| v.as_str())
            .and_then(parse_datetime_secs)
            .unwrap_or(fallback_ts);
        let response_id = val
            .get("response_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        result.events.push(UsageEvent {
            conversation_id: cid.to_string(),
            step_index,
            timestamp_secs: ts,
            model,
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: cache_read,
            cache_write_tokens: cache_write,
            thought_tokens: 0,
            response_id,
        });
    }
    result
}

/// Extract `(project_name, decoded_path)` from `workspace_uris` JSON array.
pub fn parse_workspace_uris(raw: &str) -> (String, String) {
    let first_uri = serde_json::from_str::<Vec<String>>(raw)
        .ok()
        .and_then(|v| v.into_iter().next())
        .unwrap_or_default();
    if first_uri.is_empty() {
        return (String::new(), String::new());
    }
    let decoded = percent_decode(&first_uri);
    let trimmed = decoded
        .strip_prefix("file:///")
        .or_else(|| decoded.strip_prefix("file://"))
        .unwrap_or(&decoded)
        .trim_end_matches(['/', '\\']);
    let project = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_string();
    (project, trimmed.to_string())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn parse_datetime_secs(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.timestamp());
    }
    let normalized = trimmed.replacen(' ', "T", 1);
    DateTime::parse_from_rfc3339(&normalized)
        .ok()
        .map(|dt| dt.timestamp())
}
