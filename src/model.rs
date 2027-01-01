//! What the screens show on top of the kit's models, and the text formats video sites use.

pub use crate::models::{Comment, Person, Video};
use serde::{Deserialize, Serialize};

/// A comment with its replies.
#[derive(Clone, Debug, Default)]
pub struct Thread {
    pub comment: Comment,
    pub replies: Vec<Comment>,
    /// How many replies the site says there are; `replies` can be shorter.
    pub reply_count: u64,
    pub pinned: bool,
}

/// What the watch screen shows beyond the video itself.
#[derive(Clone, Debug, Default)]
pub struct Details {
    pub video: Video,
    /// Counts as the site writes them, such as "12K". Empty when unknown.
    pub likes: String,
    pub followers: String,
    pub comment_count: String,
    pub up_next: Batch<Video>,
    /// Where the comments come from.
    pub comments: Option<Token>,
}

/// A channel's page.
#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub person: Person,
    pub banner: String,
    pub followers: String,
    pub video_count: String,
    pub videos: Batch<Video>,
    pub playlists: Vec<Playlist>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub owner: String,
    pub videos: Vec<Video>,
}

/// Where the next part of a list comes from.
#[derive(Clone, Debug)]
pub enum Token {
    /// The sample list of this name, from this position.
    Sample(String, usize),
    /// A continuation a live page gave, and which of the site's calls takes it.
    Live { call: String, token: String },
}

/// Part of a list, and how to get what follows.
#[derive(Clone, Debug)]
pub struct Batch<T> {
    pub items: Vec<T>,
    pub next: Option<Token>,
}

impl<T> Default for Batch<T> {
    fn default() -> Self {
        Batch {
            items: Vec::new(),
            next: None,
        }
    }
}

/// "1:02:03" or "12:34" in seconds.
pub fn seconds(clock: &str) -> Option<u32> {
    let mut total = 0u32;
    let mut parts = 0;
    for part in clock.trim().split(':') {
        total = total.checked_mul(60)?.checked_add(part.parse().ok()?)?;
        parts += 1;
    }
    (2..=3).contains(&parts).then_some(total)
}

/// Seconds as "1:02:03" or "2:05".
pub fn clock(seconds: u32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The number at the start of "1.2M views" or "3,410 subscribers"; zero if there is none.
pub fn amount(text: &str) -> u64 {
    let number: String = text
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | 'K' | 'M' | 'B'))
        .filter(|c| *c != ',')
        .collect();
    let (digits, scale) = match number.chars().last() {
        Some('K') => (&number[..number.len() - 1], 1e3),
        Some('M') => (&number[..number.len() - 1], 1e6),
        Some('B') => (&number[..number.len() - 1], 1e9),
        _ => (number.as_str(), 1.0),
    };
    digits.parse::<f64>().map_or(0, |n| (n * scale) as u64)
}

/// The age in seconds that "3 days ago" or "Streamed 2 weeks ago" means; unknown is oldest.
pub fn age(text: &str) -> u64 {
    let mut words = text.split_whitespace();
    let count = words.by_ref().find_map(|word| word.parse::<u64>().ok());
    let (Some(count), Some(unit)) = (count, words.next()) else {
        return u64::MAX;
    };
    let unit = match unit.trim_end_matches('s') {
        "second" => 1,
        "minute" => 60,
        "hour" => 3600,
        "day" => 86_400,
        "week" => 604_800,
        "month" => 2_592_000,
        "year" => 31_536_000,
        _ => return u64::MAX,
    };
    count.saturating_mul(unit)
}

/// 48213 as "48.2K".
pub fn short(n: u64) -> String {
    let (value, unit) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (n as f64 / 1e3, "K"),
        _ => (n as f64 / 1e6, "M"),
    };
    if value >= 100.0 {
        format!("{value:.0}{unit}")
    } else {
        let text = format!("{value:.1}");
        format!("{}{unit}", text.strip_suffix(".0").unwrap_or(&text))
    }
}

/// The parts that say something, joined by a middle dot.
pub fn dotted<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("  \u{b7}  ")
}

/// What tells one channel from another: its address, or its name where there is none.
pub fn channel_key(person: &Person) -> &str {
    if person.handle.is_empty() {
        &person.name
    } else {
        &person.handle
    }
}
