//! Localization (Thai default / English) for the Token Usage Dashboard and Actionable Insights.

use crate::theme::{get_dashboard_lang, set_dashboard_lang};

/// Supported display languages for the Dashboard UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardLang {
    Th,
    En,
}

impl Default for DashboardLang {
    fn default() -> Self {
        Self::Th
    }
}

impl DashboardLang {
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Self::En,
            _ => Self::Th,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Th => "th",
            Self::En => "en",
        }
    }

    /// Load the persisted language preference from `settings.json` (defaults to Thai).
    pub fn load_saved() -> Self {
        Self::from_code(&get_dashboard_lang())
    }

    /// Persist the selected language preference to `settings.json`.
    pub fn save(self) {
        set_dashboard_lang(self.as_code());
    }
}

/// Static text bundle for a single Dashboard language.
#[derive(Debug, Clone, Copy)]
pub struct DashboardStrings {
    // Header
    pub app_title: &'static str,
    pub subtitle_scanning: &'static str,
    pub subtitle_updated_prefix: &'static str,
    pub subtitle_default: &'static str,
    pub btn_export_csv: &'static str,
    pub btn_refresh: &'static str,
    pub btn_refreshing: &'static str,
    pub btn_privacy_on: &'static str,
    pub btn_privacy_off: &'static str,
    pub export_saved_prefix: &'static str,
    pub export_failed_prefix: &'static str,

    // Filters
    pub range_all_time: &'static str,
    pub range_30d: &'static str,
    pub range_7d: &'static str,
    pub range_today: &'static str,
    pub label_project: &'static str,
    pub all_projects: &'static str,
    pub label_model: &'static str,
    pub all_models: &'static str,
    pub btn_reset: &'static str,

    // Actionable Insights Card
    pub insights_title: &'static str,
    pub insights_subtitle: &'static str,
    pub insights_empty_ok: &'static str,
    pub insights_view_chat: &'static str,
    pub insights_badge_bloat: &'static str,
    pub insights_badge_cache: &'static str,
    pub insights_badge_spend: &'static str,
    pub insights_model_tag: &'static str,
    pub insights_project_tag: &'static str,

    // KPI Cards
    pub kpi_total_tokens: &'static str,
    pub kpi_uncached_input: &'static str,
    pub kpi_cache_read: &'static str,
    pub kpi_output_thinking: &'static str,
    pub kpi_model_calls: &'static str,
    pub kpi_est_api_value: &'static str,
    pub kpi_conversations_word: &'static str,
    pub kpi_exact_word: &'static str,
    pub kpi_of_total_tokens: &'static str,
    pub kpi_cache_hit_label: &'static str,
    pub kpi_out_short: &'static str,
    pub kpi_think_short: &'static str,
    pub kpi_avg_prefix: &'static str,
    pub kpi_per_call_suffix: &'static str,
    pub kpi_saved_prefix: &'static str,
    pub kpi_via_cache_suffix: &'static str,
    pub savings_banner_title: &'static str,
    pub savings_banner_saved: &'static str,
    pub savings_banner_lower_than: &'static str,

    // Charts & Composition Ring
    pub timeline_title: &'static str,
    pub timeline_subtitle: &'static str,
    pub timeline_daily: &'static str,
    pub timeline_monthly: &'static str,
    pub timeline_empty: &'static str,
    pub tooltip_total: &'static str,
    pub tooltip_calls: &'static str,
    pub series_cache_read: &'static str,
    pub series_uncached_input: &'static str,
    pub series_output: &'static str,
    pub series_thinking: &'static str,
    pub composition_title: &'static str,
    pub composition_subtitle: &'static str,
    pub ring_center_label: &'static str,

    // Breakdowns & Conversations Explorer
    pub by_project_title: &'static str,
    pub by_project_hint_clear: &'static str,
    pub by_project_hint_filter: &'static str,
    pub by_project_empty: &'static str,
    pub by_model_title: &'static str,
    pub by_model_empty: &'static str,
    pub models_count_unit: &'static str,
    pub cache_short: &'static str,
    pub explorer_title: &'static str,
    pub explorer_shown_suffix: &'static str,
    pub explorer_sort: &'static str,
    pub sort_tokens: &'static str,
    pub sort_cost: &'static str,
    pub sort_date: &'static str,
    pub search_hint: &'static str,
    pub explorer_empty: &'static str,
    pub col_conversation: &'static str,
    pub col_project: &'static str,
    pub col_model: &'static str,
    pub col_tokens: &'static str,
    pub col_cache_pct: &'static str,
    pub col_est_cost: &'static str,
    pub hover_last_active: &'static str,
    pub explorer_limit_prefix: &'static str,
    pub explorer_limit_middle: &'static str,
    pub explorer_limit_suffix: &'static str,

    // Disclaimer
    pub disclaimer: &'static str,
}

const TH_STRINGS: DashboardStrings = DashboardStrings {
    app_title: "แดชบอร์ดการใช้ Token",
    subtitle_scanning: "กำลังสแกนบันทึก Antigravity ในเครื่อง...",
    subtitle_updated_prefix: "วิเคราะห์แบบอ่านอย่างเดียวในเครื่อง · อัปเดต",
    subtitle_default: "วิเคราะห์การใช้ Token และ Cache ของ Antigravity ในเครื่อง (อ่านอย่างเดียว)",
    btn_export_csv: "ส่งออก CSV",
    btn_refresh: "รีเฟรช",
    btn_refreshing: "กำลังโหลด...",
    btn_privacy_on: "โหมดส่วนตัว: เปิด",
    btn_privacy_off: "โหมดส่วนตัว: ปิด",
    export_saved_prefix: "บันทึก CSV แล้วที่",
    export_failed_prefix: "ส่งออกไม่สำเร็จ:",

    range_all_time: "ทั้งหมด",
    range_30d: "30 วัน",
    range_7d: "7 วัน",
    range_today: "วันนี้",
    label_project: "โปรเจ็กต์",
    all_projects: "ทุกโปรเจ็กต์",
    label_model: "โมเดล",
    all_models: "ทุกโมเดล",
    btn_reset: "ล้างตัวกรอง",

    insights_title: "คำแนะนำประหยัด Token",
    insights_subtitle: "วิเคราะห์จากข้อมูลการใช้งานจริงในตัวกรองปัจจุบัน",
    insights_empty_ok: "การใช้งานคุ้มค่าดีอยู่แล้ว ไม่พบแชทบวมหรือจุดเสี่ยงด้าน Cache ในช่วงนี้",
    insights_view_chat: "ดูแชท ↗",
    insights_badge_bloat: "แชทบวม",
    insights_badge_cache: "Cache ต่ำ",
    insights_badge_spend: "กินงบสูงสุด",
    insights_model_tag: "โมเดล",
    insights_project_tag: "โปรเจ็กต์",

    kpi_total_tokens: "Token รวมทั้งหมด",
    kpi_uncached_input: "Input (ไม่ผ่าน Cache)",
    kpi_cache_read: "อ่านจาก Cache",
    kpi_output_thinking: "Output + Thinking",
    kpi_model_calls: "จำนวนเรียกโมเดล",
    kpi_est_api_value: "มูลค่า API โดยประมาณ",
    kpi_conversations_word: "แชท",
    kpi_exact_word: "Token เต็ม",
    kpi_of_total_tokens: "ของ Token รวม",
    kpi_cache_hit_label: "Cache hit",
    kpi_out_short: "Out",
    kpi_think_short: "Think",
    kpi_avg_prefix: "เฉลี่ย",
    kpi_per_call_suffix: "tokens / ครั้ง",
    kpi_saved_prefix: "ประหยัด",
    kpi_via_cache_suffix: "จาก Cache",
    savings_banner_title: "ประหยัดจาก Prompt Caching",
    savings_banner_saved: "ประหยัดได้",
    savings_banner_lower_than: "ต่ำกว่าต้นทุน API แบบไม่ใช้ Cache ที่",

    timeline_title: "กราฟการใช้งานตามเวลา",
    timeline_subtitle: "ปริมาณ Token แบบแท่งซ้อน · ชี้เมาส์ที่แท่งเพื่อดูรายละเอียด",
    timeline_daily: "รายวัน",
    timeline_monthly: "รายเดือน",
    timeline_empty: "ไม่พบข้อมูลการใช้ Token ตามตัวกรองที่เลือก",
    tooltip_total: "รวม",
    tooltip_calls: "ครั้ง",
    series_cache_read: "Cache Read",
    series_uncached_input: "Uncached Input",
    series_output: "Output",
    series_thinking: "Thinking",
    composition_title: "สัดส่วน Token",
    composition_subtitle: "วงแหวน Cache-Hit และสัดส่วนแต่ละประเภท",
    ring_center_label: "CACHE HIT",

    by_project_title: "การใช้งานตามโปรเจ็กต์",
    by_project_hint_clear: "คลิกแถวที่เลือกเพื่อยกเลิก",
    by_project_hint_filter: "คลิกแถวเพื่อกรอง",
    by_project_empty: "ไม่พบข้อมูลโปรเจ็กต์ในช่วงนี้",
    by_model_title: "การใช้งานตามโมเดล",
    by_model_empty: "ไม่พบข้อมูลโมเดลในช่วงนี้",
    models_count_unit: "โมเดล",
    cache_short: "Cache",
    explorer_title: "รายการแชททั้งหมด",
    explorer_shown_suffix: "รายการ",
    explorer_sort: "เรียงตาม",
    sort_tokens: "Tokens",
    sort_cost: "มูลค่า $",
    sort_date: "ล่าสุด",
    search_hint: "ค้นหาชื่อแชท, โปรเจ็กต์, โมเดล...",
    explorer_empty: "ไม่พบแชทที่ตรงกับตัวกรองปัจจุบัน",
    col_conversation: "ชื่อแชท",
    col_project: "โปรเจ็กต์",
    col_model: "โมเดล",
    col_tokens: "Tokens",
    col_cache_pct: "Cache%",
    col_est_cost: "มูลค่า $",
    hover_last_active: "ใช้งานล่าสุด:",
    explorer_limit_prefix: "แสดง 60 จาก",
    explorer_limit_middle: "แชท ใช้ช่องค้นหาหรือส่งออก CSV เพื่อดูทั้งหมด",
    explorer_limit_suffix: "",

    disclaimer: "หมายเหตุ: มูลค่าเงินเป็นการประมาณการเทียบเรท API สาธารณะเท่านั้น ค่าใช้จ่ายจริงตามแพ็กเกจสมาชิกอาจแตกต่างออกไป",
};

const EN_STRINGS: DashboardStrings = DashboardStrings {
    app_title: "Token Usage Dashboard",
    subtitle_scanning: "Scanning local Antigravity logs...",
    subtitle_updated_prefix: "Local read-only analytics · Updated",
    subtitle_default: "Local read-only Antigravity token & cache analytics",
    btn_export_csv: "Export CSV",
    btn_refresh: "Refresh",
    btn_refreshing: "Refreshing...",
    btn_privacy_on: "Privacy: ON",
    btn_privacy_off: "Privacy: OFF",
    export_saved_prefix: "Saved CSV to",
    export_failed_prefix: "Export failed:",

    range_all_time: "All Time",
    range_30d: "Last 30d",
    range_7d: "Last 7d",
    range_today: "Today",
    label_project: "Project",
    all_projects: "All Projects",
    label_model: "Model",
    all_models: "All Models",
    btn_reset: "Reset",

    insights_title: "Actionable Insights",
    insights_subtitle: "Derived from real usage under the current filters",
    insights_empty_ok: "Usage looks efficient — no bloated chats or low cache-hit risks found.",
    insights_view_chat: "View chat ↗",
    insights_badge_bloat: "Bloated",
    insights_badge_cache: "Low Cache",
    insights_badge_spend: "Top Spend",
    insights_model_tag: "Model",
    insights_project_tag: "Project",

    kpi_total_tokens: "Total Tokens",
    kpi_uncached_input: "Uncached Input",
    kpi_cache_read: "Cache Read",
    kpi_output_thinking: "Output + Thinking",
    kpi_model_calls: "Model Calls",
    kpi_est_api_value: "Est. API Value",
    kpi_conversations_word: "conversations",
    kpi_exact_word: "exact",
    kpi_of_total_tokens: "of total tokens",
    kpi_cache_hit_label: "Cache hit",
    kpi_out_short: "Out",
    kpi_think_short: "Think",
    kpi_avg_prefix: "Avg",
    kpi_per_call_suffix: "tokens / call",
    kpi_saved_prefix: "Saved",
    kpi_via_cache_suffix: "via cache",
    savings_banner_title: "Saved by Prompt Caching",
    savings_banner_saved: "saved",
    savings_banner_lower_than: "lower than uncached API cost of",

    timeline_title: "Usage Timeline",
    timeline_subtitle: "Stacked token volume over time · Hover bars for details",
    timeline_daily: "Daily",
    timeline_monthly: "Monthly",
    timeline_empty: "No token usage recorded for the selected filters",
    tooltip_total: "Total",
    tooltip_calls: "calls",
    series_cache_read: "Cache Read",
    series_uncached_input: "Uncached Input",
    series_output: "Output",
    series_thinking: "Thinking",
    composition_title: "Token Composition",
    composition_subtitle: "Orbital Cache-Hit Ring & token share",
    ring_center_label: "CACHE HIT",

    by_project_title: "Usage by Project",
    by_project_hint_clear: "Click active to clear",
    by_project_hint_filter: "Click row to filter",
    by_project_empty: "No project usage in this range.",
    by_model_title: "Usage by Model",
    by_model_empty: "No model usage in this range.",
    models_count_unit: "models",
    cache_short: "Cache",
    explorer_title: "Conversations Explorer",
    explorer_shown_suffix: "shown",
    explorer_sort: "Sort",
    sort_tokens: "Tokens",
    sort_cost: "Est. $",
    sort_date: "Date",
    search_hint: "Search chat, project, model...",
    explorer_empty: "No conversations match the current filter.",
    col_conversation: "Conversation",
    col_project: "Project",
    col_model: "Model",
    col_tokens: "Tokens",
    col_cache_pct: "Cache%",
    col_est_cost: "Est. $",
    hover_last_active: "Last active:",
    explorer_limit_prefix: "Showing top 60 of",
    explorer_limit_middle: "conversations. Use Search or Export CSV for all rows.",
    explorer_limit_suffix: "",

    disclaimer: "Note: Cost figures are estimated API-equivalent values based on public token rates; actual subscription billing may differ.",
};

/// Return the static localized string bundle for `lang`.
pub fn strings(lang: DashboardLang) -> &'static DashboardStrings {
    match lang {
        DashboardLang::Th => &TH_STRINGS,
        DashboardLang::En => &EN_STRINGS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_lang_defaults_to_thai_and_parses_codes() {
        assert_eq!(DashboardLang::default(), DashboardLang::Th);
        assert_eq!(DashboardLang::from_code("th"), DashboardLang::Th);
        assert_eq!(DashboardLang::from_code("TH"), DashboardLang::Th);
        assert_eq!(DashboardLang::from_code("en"), DashboardLang::En);
        assert_eq!(DashboardLang::from_code(" EN "), DashboardLang::En);
        assert_eq!(DashboardLang::from_code("unknown"), DashboardLang::Th);
        assert_eq!(DashboardLang::Th.as_code(), "th");
        assert_eq!(DashboardLang::En.as_code(), "en");
    }

    #[test]
    fn both_languages_provide_non_empty_core_labels() {
        for lang in [DashboardLang::Th, DashboardLang::En] {
            let t = strings(lang);
            assert!(!t.app_title.is_empty());
            assert!(!t.insights_title.is_empty());
            assert!(!t.insights_empty_ok.is_empty());
            assert!(!t.insights_view_chat.is_empty());
            assert!(!t.disclaimer.is_empty());
        }
        assert_ne!(strings(DashboardLang::Th).app_title, strings(DashboardLang::En).app_title);
    }
}
