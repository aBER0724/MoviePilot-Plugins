#![allow(dead_code)]
//! Bilingual localization module (Simplified Chinese default + English).
//! Persisted in local Storage (`__mp_locale__`).

use nsh_core::storage::Storage;

pub const STORAGE_LOCALE_KEY: &str = "__mp_locale__";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locale {
    Zh,
    En,
}

impl Locale {
    pub fn as_str(self) -> &'static str {
        match self {
            Locale::Zh => "zh",
            Locale::En => "en",
        }
    }

    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en-gb" => Locale::En,
            _ => Locale::Zh,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Locale::Zh => "中文",
            Locale::En => "English",
        }
    }
}

pub fn load_locale() -> Locale {
    Storage::get_item(STORAGE_LOCALE_KEY)
        .map(|v| Locale::from_str(&v))
        .unwrap_or(Locale::Zh)
}

pub fn save_locale(locale: Locale) {
    let _ = Storage::set_item(STORAGE_LOCALE_KEY, locale.as_str());
}

/// Selects localized copy between Simplified Chinese and English.
#[inline]
pub const fn tr(locale: Locale, zh: &'static str, en: &'static str) -> &'static str {
    match locale {
        Locale::Zh => zh,
        Locale::En => en,
    }
}

pub fn weekday_short(locale: Locale, weekday_1_to_7: i64) -> &'static str {
    match locale {
        Locale::Zh => match weekday_1_to_7 {
            1 => "一",
            2 => "二",
            3 => "三",
            4 => "四",
            5 => "五",
            6 => "六",
            _ => "日",
        },
        Locale::En => match weekday_1_to_7 {
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            6 => "Sat",
            _ => "Sun",
        },
    }
}

pub fn weekday_label(locale: Locale, weekday_1_to_7: i64) -> &'static str {
    match locale {
        Locale::Zh => match weekday_1_to_7 {
            1 => "周一",
            2 => "周二",
            3 => "周三",
            4 => "周四",
            5 => "周五",
            6 => "周六",
            _ => "周日",
        },
        Locale::En => match weekday_1_to_7 {
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            6 => "Sat",
            _ => "Sun",
        },
    }
}

pub fn format_month_label(locale: Locale, year: i64, month: i64) -> String {
    match locale {
        Locale::Zh => format!("{year}年{month}月"),
        Locale::En => {
            let m = match month {
                1 => "Jan",
                2 => "Feb",
                3 => "Mar",
                4 => "Apr",
                5 => "May",
                6 => "Jun",
                7 => "Jul",
                8 => "Aug",
                9 => "Sep",
                10 => "Oct",
                11 => "Nov",
                12 => "Dec",
                _ => "",
            };
            format!("{m} {year}")
        }
    }
}

pub fn format_short_month_day(locale: Locale, month: i64, day: i64) -> String {
    match locale {
        Locale::Zh => format!("{month}月{day}日"),
        Locale::En => {
            let m = match month {
                1 => "Jan",
                2 => "Feb",
                3 => "Mar",
                4 => "Apr",
                5 => "May",
                6 => "Jun",
                7 => "Jul",
                8 => "Aug",
                9 => "Sep",
                10 => "Oct",
                11 => "Nov",
                12 => "Dec",
                _ => "",
            };
            format!("{m} {day}")
        }
    }
}

pub fn localize_media_type(locale: Locale, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    match locale {
        Locale::Zh => match trimmed.to_ascii_lowercase().as_str() {
            "movie" | "film" => String::from("电影"),
            "tv" | "series" | "show" | "tvshow" => String::from("剧集"),
            "episode" => String::from("分集"),
            "电视剧" => String::from("剧集"),
            _ => trimmed.to_string(),
        },
        Locale::En => match trimmed {
            "电影" | "Movie" | "movie" => String::from("Movie"),
            "电视剧" | "剧集" | "Series" | "series" | "tv" | "TV" => String::from("Series"),
            "分集" | "Episode" | "episode" => String::from("Episode"),
            "全部" => String::from("All"),
            _ => trimmed.to_string(),
        },
    }
}

pub fn localize_sub_state(locale: Locale, raw: &str) -> String {
    let trimmed = raw.trim();
    match locale {
        Locale::Zh => match trimmed {
            "R" => String::from("订阅中"),
            "N" => String::from("新建"),
            "S" => String::from("暂停"),
            "P" => String::from("待定"),
            "" => String::from("追更中"),
            other => other.to_string(),
        },
        Locale::En => match trimmed {
            "R" | "订阅中" | "追更中" | "" => String::from("Active"),
            "N" | "新建" => String::from("New"),
            "S" | "暂停" => String::from("Paused"),
            "P" | "待定" => String::from("Pending"),
            "已入库" => String::from("In Library"),
            other => other.to_string(),
        },
    }
}

pub fn localize_category_title(locale: Locale, key: &str) -> &'static str {
    match key {
        "all" => tr(locale, "流行趋势", "Trending"),
        "movie" => tr(locale, "热门电影", "Popular Movies"),
        "tv" => tr(locale, "热门剧集", "Popular Series"),
        "showing" => tr(locale, "正在热映", "Now Playing"),
        _ => tr(locale, "热门影视", "Discover"),
    }
}

pub fn localize_error_fallback(locale: Locale, err: &str) -> String {
    let trimmed = err.trim();
    if trimmed.is_empty() {
        return tr(locale, "请求失败，请稍后重试", "Request failed, please try again").to_string();
    }
    trimmed.to_string()
}
