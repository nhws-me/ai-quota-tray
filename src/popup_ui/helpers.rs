//! Fonts, work-area detection, color parsing, and Thai reset time formatting for the popup UI.

use std::sync::Arc;

use chrono::{DateTime, Datelike, Local, Weekday};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};

const FONT_REGULAR_NAME: &str = "ibm_plex_sans_thai_regular";
const FONT_BOLD_NAME: &str = "ibm_plex_sans_thai_bold";
const FONT_BOLD_FAMILY: &str = "thai_bold";

const FONT_REGULAR_BYTES: &[u8] = include_bytes!("../../fonts/IBMPlexSansThai-Regular.ttf");
const FONT_BOLD_BYTES: &[u8] = include_bytes!("../../fonts/IBMPlexSansThai-Bold.ttf");

/// Install bundled IBM Plex Sans Thai fonts so Thai text renders crisply without missing glyphs.
pub fn install_thai_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        FONT_REGULAR_NAME.to_owned(),
        Arc::new(FontData::from_static(FONT_REGULAR_BYTES)),
    );
    fonts.font_data.insert(
        FONT_BOLD_NAME.to_owned(),
        Arc::new(FontData::from_static(FONT_BOLD_BYTES)),
    );

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, FONT_REGULAR_NAME.to_owned());
    }

    let mut bold_chain = vec![FONT_BOLD_NAME.to_owned(), FONT_REGULAR_NAME.to_owned()];
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        for fallback in prop {
            if fallback != FONT_REGULAR_NAME && fallback != FONT_BOLD_NAME {
                bold_chain.push(fallback.clone());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name(FONT_BOLD_FAMILY.into()), bold_chain);

    ctx.set_fonts(fonts);
}

pub(super) fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD_FAMILY.into()))
}

pub(super) fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Return `(left, top, right, bottom)` of the primary monitor work area (excluding Taskbar).
pub fn get_work_area() -> (i32, i32, i32, i32) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                (&mut rect as *mut RECT).cast(),
                0,
            )
        };
        if ok != 0 {
            return (rect.left, rect.top, rect.right, rect.bottom);
        }
    }
    (0, 0, 1920, 1032)
}

pub(crate) fn parse_hex_color(hex: &str) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    match h.len() {
        6 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok();
            let g = u8::from_str_radix(&h[2..4], 16).ok();
            let b = u8::from_str_radix(&h[4..6], 16).ok();
            match (r, g, b) {
                (Some(r), Some(g), Some(b)) => Color32::from_rgb(r, g, b),
                _ => Color32::GRAY,
            }
        }
        8 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok();
            let g = u8::from_str_radix(&h[2..4], 16).ok();
            let b = u8::from_str_radix(&h[4..6], 16).ok();
            let a = u8::from_str_radix(&h[6..8], 16).ok();
            match (r, g, b, a) {
                (Some(r), Some(g), Some(b), Some(a)) => Color32::from_rgba_unmultiplied(r, g, b, a),
                _ => Color32::GRAY,
            }
        }
        _ => Color32::GRAY,
    }
}

pub(crate) fn format_reset_thai(iso_str: Option<&str>) -> String {
    format_reset_thai_at(iso_str, Local::now())
}

fn thai_weekday_short(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "จ.",
        Weekday::Tue => "อ.",
        Weekday::Wed => "พ.",
        Weekday::Thu => "พฤ.",
        Weekday::Fri => "ศ.",
        Weekday::Sat => "ส.",
        Weekday::Sun => "อา.",
    }
}

pub(crate) fn format_reset_thai_at(iso_str: Option<&str>, now: DateTime<Local>) -> String {
    let raw = match iso_str {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return String::new(),
    };
    let parsed = match DateTime::parse_from_rfc3339(raw) {
        Ok(dt) => dt,
        Err(_) => return format!("รีเซ็ต: {raw}"),
    };
    let local_dt = parsed.with_timezone(&Local);
    let total_sec = (local_dt - now).num_seconds();

    let clock = if local_dt.date_naive() != now.date_naive() {
        format!(
            "{} {}",
            thai_weekday_short(local_dt.weekday()),
            local_dt.format("%H:%M")
        )
    } else {
        local_dt.format("%H:%M").to_string()
    };

    if total_sec <= 0 {
        return format!("กำลังรีเซ็ต ({clock})");
    }

    let days = total_sec / 86_400;
    let hours = (total_sec % 86_400) / 3_600;
    let minutes = (total_sec % 3_600) / 60;

    let dur = if days > 0 {
        if hours > 0 {
            format!("{days}d {hours}h")
        } else {
            format!("{days}d")
        }
    } else if hours > 0 {
        if minutes > 0 {
            format!("{hours}h {minutes}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{minutes}m")
    };

    format!("รีเซ็ตอีก {dur} ({clock})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;

    #[test]
    fn parse_hex_color_valid_and_invalid() {
        assert_eq!(parse_hex_color("#1C1C1F"), Color32::from_rgb(0x1C, 0x1C, 0x1F));
        assert_eq!(parse_hex_color("4ADE80"), Color32::from_rgb(0x4A, 0xDE, 0x80));
        assert_eq!(
            parse_hex_color("#11223380"),
            Color32::from_rgba_unmultiplied(0x11, 0x22, 0x33, 0x80)
        );
        assert_eq!(parse_hex_color("bad"), Color32::GRAY);
        assert_eq!(parse_hex_color("#ZZZZZZ"), Color32::GRAY);
    }

    #[test]
    fn format_reset_thai_empty_and_invalid() {
        assert_eq!(format_reset_thai(None), "");
        assert_eq!(format_reset_thai(Some("  ")), "");
        assert_eq!(format_reset_thai(Some("not-iso")), "รีเซ็ต: not-iso");
    }

    #[test]
    fn format_reset_thai_past_and_future_durations() {
        let now = Local::now();

        let past = (now - ChronoDuration::minutes(2)).to_rfc3339();
        let past_text = format_reset_thai_at(Some(&past), now);
        assert!(past_text.starts_with("กำลังรีเซ็ต ("), "got: {past_text}");

        let in_mins = (now + ChronoDuration::minutes(25)).to_rfc3339();
        let min_text = format_reset_thai_at(Some(&in_mins), now);
        assert!(min_text.contains("รีเซ็ตอีก 25m ("), "got: {min_text}");

        let in_hours = (now + ChronoDuration::hours(2) + ChronoDuration::minutes(15)).to_rfc3339();
        let hr_text = format_reset_thai_at(Some(&in_hours), now);
        assert!(hr_text.contains("รีเซ็ตอีก 2h 15m ("), "got: {hr_text}");

        let in_days = (now + ChronoDuration::days(3) + ChronoDuration::hours(4)).to_rfc3339();
        let day_text = format_reset_thai_at(Some(&in_days), now);
        assert!(day_text.contains("รีเซ็ตอีก 3d 4h ("), "got: {day_text}");
    }
}
