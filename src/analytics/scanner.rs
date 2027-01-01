//! Incremental read-only scanner for Antigravity SQLite databases
//! (`conversations/*.db`, `conversation_summaries.db`) and fallback `transcript.jsonl`
//! with `mtime`/`-wal` cache and event deduplication.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::readers::{read_conversation_db, read_summaries_db, read_transcript_jsonl};

/// File modification stamp covering both main file and optional SQLite `-wal` sidecar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    mtime_secs: u64,
    size: u64,
    wal_mtime_secs: u64,
    wal_size: u64,
}

impl FileStamp {
    fn read(path: &Path, check_wal: bool) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        let mtime_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let (wal_mtime_secs, wal_size) = if check_wal {
            let mut wal = path.as_os_str().to_os_string();
            wal.push("-wal");
            match std::fs::metadata(PathBuf::from(wal)) {
                Ok(wm) => (
                    wm.modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                    wm.len(),
                ),
                Err(_) => (0, 0),
            }
        } else {
            (0, 0)
        };
        Some(Self {
            mtime_secs,
            size: meta.len(),
            wal_mtime_secs,
            wal_size,
        })
    }
}

/// Conversation metadata extracted from `conversation_summaries.db`.
#[derive(Debug, Clone, Default)]
pub struct ConversationMeta {
    pub conversation_id: String,
    pub title: String,
    pub project_name: String,
    pub workspace_path: String,
    pub parent_conversation_id: Option<String>,
    pub last_modified_secs: Option<i64>,
}

/// Single deduplicated LLM usage event.
#[derive(Debug, Clone)]
pub struct UsageEvent {
    pub conversation_id: String,
    pub step_index: i64,
    pub timestamp_secs: i64,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub thought_tokens: u64,
    pub response_id: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ScannedConversation {
    pub conversation_id: String,
    pub parent_conversation_id: Option<String>,
    pub events: Vec<UsageEvent>,
}

/// Result of a full incremental scan across all configured roots.
#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub events: Vec<UsageEvent>,
    pub metadata: HashMap<String, ConversationMeta>,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub scanned_dbs: usize,
    pub scanned_transcripts: usize,
}

/// Stateful incremental scanner with `mtime`/`-wal` cache.
pub struct AnalyticsScanner {
    roots: Vec<PathBuf>,
    db_cache: HashMap<PathBuf, (FileStamp, ScannedConversation)>,
    transcript_cache: HashMap<PathBuf, (FileStamp, ScannedConversation)>,
    summary_cache: HashMap<PathBuf, (FileStamp, HashMap<String, ConversationMeta>)>,
}

impl AnalyticsScanner {
    /// Default scanner watching `~/.gemini/antigravity` and `~/.gemini/antigravity-cli`.
    pub fn new() -> Self {
        Self::with_roots(default_antigravity_roots())
    }

    /// Scanner with explicit root directories (useful for unit tests).
    pub fn with_roots(roots: Vec<PathBuf>) -> Self {
        Self {
            roots,
            db_cache: HashMap::new(),
            transcript_cache: HashMap::new(),
            summary_cache: HashMap::new(),
        }
    }

    /// Perform an incremental read-only scan across all roots.
    pub fn scan(&mut self) -> ScanResult {
        let mut result = ScanResult::default();
        let mut seen_summary_paths = HashSet::new();
        let mut seen_db_paths = HashSet::new();
        let mut seen_transcript_paths = HashSet::new();

        // 1. Load conversation_summaries.db from each root.
        for root in &self.roots {
            let sum_path = root.join("conversation_summaries.db");
            if let Some(stamp) = FileStamp::read(&sum_path, true) {
                seen_summary_paths.insert(sum_path.clone());
                let map = match self.summary_cache.get(&sum_path) {
                    Some((cached_stamp, cached)) if *cached_stamp == stamp => {
                        result.cache_hits += 1;
                        cached.clone()
                    }
                    _ => {
                        result.cache_misses += 1;
                        let fresh = read_summaries_db(&sum_path);
                        self.summary_cache.insert(sum_path, (stamp, fresh.clone()));
                        fresh
                    }
                };
                for (cid, meta) in map {
                    result.metadata.entry(cid).or_insert(meta);
                }
            }
        }

        // 2. Scan conversations/*.db across all roots.
        let mut conv_by_id: HashMap<String, ScannedConversation> = HashMap::new();
        for root in &self.roots {
            let conv_dir = root.join("conversations");
            let Ok(entries) = std::fs::read_dir(&conv_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("db") {
                    continue;
                }
                let Some(stamp) = FileStamp::read(&path, true) else {
                    continue;
                };
                seen_db_paths.insert(path.clone());
                result.scanned_dbs += 1;

                let scanned = match self.db_cache.get(&path) {
                    Some((cached_stamp, cached)) if *cached_stamp == stamp => {
                        result.cache_hits += 1;
                        cached.clone()
                    }
                    _ => {
                        result.cache_misses += 1;
                        let fresh = read_conversation_db(&path, stamp.mtime_secs as i64);
                        self.db_cache.insert(path, (stamp, fresh.clone()));
                        fresh
                    }
                };

                merge_conversation(&mut conv_by_id, scanned);
            }
        }

        // 3. Fallback: scan brain/*/.system_generated/logs/transcript.jsonl (or brain/*/transcript.jsonl)
        // only for conversations without SQLite events.
        for root in &self.roots {
            let brain_dir = root.join("brain");
            let Ok(entries) = std::fs::read_dir(&brain_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let cid_dir = entry.path();
                if !cid_dir.is_dir() {
                    continue;
                }
                let Some(cid) = cid_dir.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let already_has_events = conv_by_id
                    .get(cid)
                    .map(|c| !c.events.is_empty())
                    .unwrap_or(false);
                if already_has_events {
                    continue;
                }

                let candidate_a = cid_dir
                    .join(".system_generated")
                    .join("logs")
                    .join("transcript.jsonl");
                let candidate_b = cid_dir.join("transcript.jsonl");
                let transcript_path = if candidate_a.exists() {
                    candidate_a
                } else if candidate_b.exists() {
                    candidate_b
                } else {
                    continue;
                };

                let Some(stamp) = FileStamp::read(&transcript_path, false) else {
                    continue;
                };
                seen_transcript_paths.insert(transcript_path.clone());
                result.scanned_transcripts += 1;

                let scanned = match self.transcript_cache.get(&transcript_path) {
                    Some((cached_stamp, cached)) if *cached_stamp == stamp => {
                        result.cache_hits += 1;
                        cached.clone()
                    }
                    _ => {
                        result.cache_misses += 1;
                        let fresh =
                            read_transcript_jsonl(&transcript_path, cid, stamp.mtime_secs as i64);
                        self.transcript_cache
                            .insert(transcript_path, (stamp, fresh.clone()));
                        fresh
                    }
                };
                merge_conversation(&mut conv_by_id, scanned);
            }
        }

        // Prune cache entries for deleted files.
        self.summary_cache
            .retain(|k, _| seen_summary_paths.contains(k));
        self.db_cache.retain(|k, _| seen_db_paths.contains(k));
        self.transcript_cache
            .retain(|k, _| seen_transcript_paths.contains(k));

        // 4. Fill missing parent_conversation_id from parent_references and inherit project names.
        for (cid, conv) in &conv_by_id {
            let entry = result
                .metadata
                .entry(cid.clone())
                .or_insert_with(|| ConversationMeta {
                    conversation_id: cid.clone(),
                    ..Default::default()
                });
            if entry.parent_conversation_id.is_none() {
                entry.parent_conversation_id = conv.parent_conversation_id.clone();
            }
        }
        inherit_parent_projects(&mut result.metadata);

        // 5. Flatten and deduplicate events by response_id (or conversation_id + step_index).
        let mut seen_response_ids: HashSet<String> = HashSet::new();
        let mut seen_step_keys: HashSet<(String, i64)> = HashSet::new();
        for conv in conv_by_id.into_values() {
            for ev in conv.events {
                if let Some(ref rid) = ev.response_id {
                    if !seen_response_ids.insert(rid.clone()) {
                        continue;
                    }
                } else if !seen_step_keys.insert((ev.conversation_id.clone(), ev.step_index)) {
                    continue;
                }
                result.events.push(ev);
            }
        }

        result
    }
}

impl Default for AnalyticsScanner {
    fn default() -> Self {
        Self::new()
    }
}

pub fn default_antigravity_roots() -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    match home {
        Some(h) => vec![
            h.join(".gemini").join("antigravity"),
            h.join(".gemini").join("antigravity-cli"),
        ],
        None => Vec::new(),
    }
}

fn merge_conversation(
    map: &mut HashMap<String, ScannedConversation>,
    incoming: ScannedConversation,
) {
    let replace = match map.get(&incoming.conversation_id) {
        None => true,
        Some(existing) => incoming.events.len() > existing.events.len(),
    };
    if replace {
        map.insert(incoming.conversation_id.clone(), incoming);
    }
}

fn inherit_parent_projects(metadata: &mut HashMap<String, ConversationMeta>) {
    let snapshot: HashMap<String, (String, String, Option<String>)> = metadata
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                (
                    v.project_name.clone(),
                    v.workspace_path.clone(),
                    v.parent_conversation_id.clone(),
                ),
            )
        })
        .collect();

    for meta in metadata.values_mut() {
        if !meta.project_name.is_empty() {
            continue;
        }
        let mut cursor = meta.parent_conversation_id.clone();
        let mut hops = 0;
        while let Some(pid) = cursor {
            hops += 1;
            if hops > 8 {
                break;
            }
            if let Some((proj, path, next_parent)) = snapshot.get(&pid) {
                if !proj.is_empty() {
                    meta.project_name = proj.clone();
                    meta.workspace_path = path.clone();
                    break;
                }
                cursor = next_parent.clone();
            } else {
                break;
            }
        }
    }
}
