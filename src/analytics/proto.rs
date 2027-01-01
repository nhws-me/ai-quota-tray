//! Lightweight protobuf wire-format decoder for Antigravity SQLite blobs
//! (`steps.metadata`, `parent_references.data`) plus model enum & alias mapping.

/// Known Antigravity model enum IDs observed in `steps.metadata` (field 9.1 / field 11).
pub const KNOWN_MODEL_ENUMS: &[(u32, &str)] = &[
    (1427, "gemini-4-carbon-high"),
    (1437, "gemini-4-carbon-medium"),
    (1438, "gemini-4-carbon-low"),
    (1526, "gemini-4-hydrogen-medium"),
    (1527, "gemini-4-hydrogen-low"),
    (1530, "gemini-4-hydrogen-tiered-high"),
    (1531, "gemini-4-hydrogen-high"),
    (1532, "gemini-4-neon-high"),
    (1533, "gemini-4-neon-medium"),
    (1534, "gemini-4-neon-low"),
    (1556, "gemini-helium-high"),
    (1557, "gemini-helium-medium"),
    (1558, "gemini-helium-low"),
    (1681, "gemini-pro-orchestrator-argon"),
];

/// Parsed LLM token usage from a single `steps.metadata` protobuf blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepUsageRecord {
    pub model_enum: Option<u32>,
    pub model_name: String,
    pub timestamp_secs: Option<i64>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_write_tokens: u64,
    pub cache_read_tokens: u64,
    pub thought_tokens: u64,
    pub response_tokens: u64,
    pub response_id: Option<String>,
}

/// Parsed parent link from `parent_references.data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentReference {
    pub parent_conversation_id: String,
    pub parent_step_index: Option<u64>,
    pub reference_id: Option<String>,
}

/// Resolve an Antigravity protobuf model enum ID to a canonical model name.
pub fn resolve_model_enum(enum_id: u32) -> String {
    for &(id, name) in KNOWN_MODEL_ENUMS {
        if id == enum_id {
            return name.to_string();
        }
    }
    format!("model-{enum_id}")
}

/// Normalize raw model names / aliases (from `transcript.jsonl` or enum lookup)
/// into a consistent lowercase identifier.
pub fn normalize_model_alias(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "unknown".to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    let stripped = lower
        .strip_prefix("models/")
        .or_else(|| lower.strip_prefix("google/"))
        .or_else(|| lower.strip_prefix("anthropic/"))
        .or_else(|| lower.strip_prefix("openai/"))
        .unwrap_or(&lower);

    match stripped {
        "gemini-2.5-pro-preview" | "gemini-2.5-pro-exp" | "gemini-2.5-pro-latest" => {
            "gemini-2.5-pro".to_string()
        }
        "gemini-2.5-flash-preview" | "gemini-2.5-flash-latest" => "gemini-2.5-flash".to_string(),
        "claude-3-7-sonnet-latest" => "claude-3.7-sonnet".to_string(),
        "claude-3-5-sonnet-latest" => "claude-3.5-sonnet".to_string(),
        other if other.starts_with("claude-3-7-sonnet-") => "claude-3.7-sonnet".to_string(),
        other if other.starts_with("claude-3-5-sonnet-") => "claude-3.5-sonnet".to_string(),
        other if other.starts_with("claude-sonnet-4-") => "claude-sonnet-4".to_string(),
        other if other.starts_with("claude-opus-4-") => "claude-opus-4".to_string(),
        other if other.starts_with("claude-haiku-4-") => "claude-haiku-4".to_string(),
        other => other.to_string(),
    }
}

/// Friendly human-readable label for UI display.
pub fn display_model_name(canonical: &str) -> String {
    match canonical {
        "gemini-4-neon-high" => "Gemini Neon (High)".to_string(),
        "gemini-4-neon-medium" => "Gemini Neon (Medium)".to_string(),
        "gemini-4-neon-low" => "Gemini Neon (Low)".to_string(),
        "gemini-4-carbon-high" => "Gemini Carbon (High)".to_string(),
        "gemini-4-carbon-medium" => "Gemini Carbon (Medium)".to_string(),
        "gemini-4-carbon-low" => "Gemini Carbon (Low)".to_string(),
        "gemini-4-hydrogen-tiered-high" => "Gemini Hydrogen (Tiered High)".to_string(),
        "gemini-4-hydrogen-high" => "Gemini Hydrogen (High)".to_string(),
        "gemini-4-hydrogen-medium" => "Gemini Hydrogen (Medium)".to_string(),
        "gemini-4-hydrogen-low" => "Gemini Hydrogen (Low)".to_string(),
        "gemini-helium-high" => "Gemini Helium (High)".to_string(),
        "gemini-helium-medium" => "Gemini Helium (Medium)".to_string(),
        "gemini-helium-low" => "Gemini Helium (Low)".to_string(),
        "gemini-pro-orchestrator-argon" => "Gemini Orchestrator (Argon)".to_string(),
        other => other.to_string(),
    }
}

fn decode_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;
    while *pos < buf.len() {
        let byte = buf[*pos];
        *pos += 1;
        if shift >= 64 {
            return None;
        }
        result |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(result);
        }
        shift += 7;
    }
    None
}

fn read_bytes<'a>(buf: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let len = decode_varint(buf, pos)? as usize;
    let end = pos.checked_add(len)?;
    if end > buf.len() {
        return None;
    }
    let slice = &buf[*pos..end];
    *pos = end;
    Some(slice)
}

fn skip_field(buf: &[u8], pos: &mut usize, wire_type: u8) -> Option<()> {
    match wire_type {
        0 => {
            decode_varint(buf, pos)?;
            Some(())
        }
        1 => {
            *pos = pos.checked_add(8)?;
            (*pos <= buf.len()).then_some(())
        }
        2 => {
            read_bytes(buf, pos)?;
            Some(())
        }
        5 => {
            *pos = pos.checked_add(4)?;
            (*pos <= buf.len()).then_some(())
        }
        _ => None,
    }
}

/// Parse `google.protobuf.Timestamp` (field 1 = `seconds`).
fn parse_timestamp_secs(buf: &[u8]) -> Option<i64> {
    let mut pos = 0;
    while pos < buf.len() {
        let tag = decode_varint(buf, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = (tag & 0x07) as u8;
        if field_num == 1 && wire_type == 0 {
            return Some(decode_varint(buf, &mut pos)? as i64);
        }
        skip_field(buf, &mut pos, wire_type)?;
    }
    None
}

/// Parse `steps.metadata` protobuf blob and extract token usage if present.
///
/// Verified wire layout:
/// - field 1 (msg): `created_at` (`google.protobuf.Timestamp`)
/// - field 9 (msg): `model_usage`
///   - 1 (varint): model enum ID
///   - 2 (varint): `input_tokens` (uncached input)
///   - 3 (varint): `output_tokens` (total output)
///   - 4 (varint): `cache_write_tokens` (optional)
///   - 5 (varint): `cache_read_tokens`
///   - 7 (string): `response_id`
///   - 9 (varint): `thought_tokens`
///   - 10 (varint): `response_tokens`
/// - field 11 (varint): fallback `generator_model` enum ID
pub fn parse_step_metadata(blob: &[u8]) -> Option<StepUsageRecord> {
    let mut pos = 0;
    let mut created_at: Option<i64> = None;
    let mut usage_bytes: Option<&[u8]> = None;
    let mut fallback_model_enum: Option<u32> = None;

    while pos < blob.len() {
        let tag = decode_varint(blob, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = (tag & 0x07) as u8;
        match (field_num, wire_type) {
            (1, 2) => {
                let raw = read_bytes(blob, &mut pos)?;
                if created_at.is_none() {
                    created_at = parse_timestamp_secs(raw);
                }
            }
            (9, 2) => {
                usage_bytes = Some(read_bytes(blob, &mut pos)?);
            }
            (11, 0) => {
                let val = decode_varint(blob, &mut pos)?;
                if val > 0 {
                    fallback_model_enum = Some(val as u32);
                }
            }
            _ => skip_field(blob, &mut pos, wire_type)?,
        }
    }

    let ubuf = usage_bytes?;
    let mut upos = 0;
    let mut model_enum: Option<u32> = None;
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut cache_write_tokens = 0u64;
    let mut cache_read_tokens = 0u64;
    let mut thought_tokens = 0u64;
    let mut response_tokens = 0u64;
    let mut response_id: Option<String> = None;

    while upos < ubuf.len() {
        let tag = decode_varint(ubuf, &mut upos)?;
        let field_num = tag >> 3;
        let wire_type = (tag & 0x07) as u8;
        match (field_num, wire_type) {
            (1, 0) => {
                let val = decode_varint(ubuf, &mut upos)?;
                if val > 0 {
                    model_enum = Some(val as u32);
                }
            }
            (2, 0) => input_tokens = decode_varint(ubuf, &mut upos)?,
            (3, 0) => output_tokens = decode_varint(ubuf, &mut upos)?,
            (4, 0) => cache_write_tokens = decode_varint(ubuf, &mut upos)?,
            (5, 0) => cache_read_tokens = decode_varint(ubuf, &mut upos)?,
            (7, 2) => {
                let raw = read_bytes(ubuf, &mut upos)?;
                if let Ok(s) = std::str::from_utf8(raw) {
                    if !s.is_empty() {
                        response_id = Some(s.to_string());
                    }
                }
            }
            (9, 0) => thought_tokens = decode_varint(ubuf, &mut upos)?,
            (10, 0) => response_tokens = decode_varint(ubuf, &mut upos)?,
            _ => skip_field(ubuf, &mut upos, wire_type)?,
        }
    }

    if input_tokens == 0 && output_tokens == 0 && cache_read_tokens == 0 && cache_write_tokens == 0
    {
        return None;
    }

    let resolved_enum = model_enum.or(fallback_model_enum);
    let model_name = match resolved_enum {
        Some(id) => normalize_model_alias(&resolve_model_enum(id)),
        None => "unknown".to_string(),
    };

    Some(StepUsageRecord {
        model_enum: resolved_enum,
        model_name,
        timestamp_secs: created_at,
        input_tokens,
        output_tokens,
        cache_write_tokens,
        cache_read_tokens,
        thought_tokens,
        response_tokens,
        response_id,
    })
}

/// Parse `parent_references.data` protobuf blob.
///
/// Verified wire layout:
/// - field 1 (string): `parent_conversation_id`
/// - field 2 (varint): `parent_step_index`
/// - field 6 (string): `reference_id`
pub fn parse_parent_reference(blob: &[u8]) -> Option<ParentReference> {
    let mut pos = 0;
    let mut parent_id: Option<String> = None;
    let mut parent_step_index: Option<u64> = None;
    let mut reference_id: Option<String> = None;

    while pos < blob.len() {
        let tag = decode_varint(blob, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = (tag & 0x07) as u8;
        match (field_num, wire_type) {
            (1, 2) => {
                let raw = read_bytes(blob, &mut pos)?;
                if let Ok(s) = std::str::from_utf8(raw) {
                    if !s.is_empty() {
                        parent_id = Some(s.to_string());
                    }
                }
            }
            (2, 0) => parent_step_index = Some(decode_varint(blob, &mut pos)?),
            (6, 2) => {
                let raw = read_bytes(blob, &mut pos)?;
                if let Ok(s) = std::str::from_utf8(raw) {
                    if !s.is_empty() {
                        reference_id = Some(s.to_string());
                    }
                }
            }
            _ => skip_field(blob, &mut pos, wire_type)?,
        }
    }

    Some(ParentReference {
        parent_conversation_id: parent_id?,
        parent_step_index,
        reference_id,
    })
}
