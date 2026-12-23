//! Decides whether a file is the song we asked for, and whether it is good enough.

use serde::{Deserialize, Serialize};

/// Lowest MP3 bitrate accepted. Slightly under 320 to allow for rounding.
pub const MIN_MP3_KBPS: u32 = 315;
const MIN_NAME_SCORE: f64 = 0.85;
const MAX_DURATION_DRIFT_SECS: u32 = 5;
const VERSION_WORDS: &[&str] = &[
    "acoustic",
    "cover",
    "demo",
    "instrumental",
    "karaoke",
    "live",
    "remix",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Flac,
    Mp3 { kbps: u32 },
}

impl Format {
    pub fn good_enough(self) -> bool {
        match self {
            Format::Flac => true,
            Format::Mp3 { kbps } => kbps >= MIN_MP3_KBPS,
        }
    }

    /// Higher is preferred: 320 MP3 first, FLAC as the fallback.
    pub fn preference(self) -> u8 {
        match self {
            Format::Mp3 { .. } if self.good_enough() => 2,
            Format::Flac => 1,
            Format::Mp3 { .. } => 0,
        }
    }
}

/// Lowercases, drops punctuation and sorts words, so word order is ignored.
pub fn normalize(s: &str) -> String {
    let cleaned: String = s
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '’'))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let mut words: Vec<&str> = cleaned.split_whitespace().collect();
    words.sort_unstable();
    words.join(" ")
}

pub fn similarity(a: &str, b: &str) -> f64 {
    strsim::normalized_levenshtein(&normalize(a), &normalize(b))
}

fn numbers(s: &str) -> Vec<String> {
    normalize(s)
        .split(' ')
        .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

fn has_word(s: &str, word: &str) -> bool {
    normalize(s).split(' ').any(|w| w == word)
}

#[derive(Debug, Clone)]
pub struct Wanted<'a> {
    pub artist: &'a str,
    pub title: &'a str,
    pub duration_secs: Option<u32>,
}

/// Score from 0 to 1, or `None` if this is not the song that was asked for.
pub fn score(
    wanted: &Wanted,
    artist: &str,
    title: &str,
    duration_secs: Option<u32>,
) -> Option<f64> {
    // "Part 1" and "Part 2" differ by one character but are different songs.
    if numbers(wanted.title) != numbers(title) {
        return None;
    }
    if VERSION_WORDS
        .iter()
        .any(|w| has_word(title, w) && !has_word(wanted.title, w))
    {
        return None;
    }
    if let (Some(a), Some(b)) = (wanted.duration_secs, duration_secs) {
        if a.abs_diff(b) > MAX_DURATION_DRIFT_SECS {
            return None;
        }
    }
    let t = similarity(wanted.title, title);
    let a = similarity(wanted.artist, artist);
    (t >= MIN_NAME_SCORE && a >= MIN_NAME_SCORE).then_some(0.6 * t + 0.4 * a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(title: &str) -> Wanted<'_> {
        Wanted {
            artist: "Ambient Anonymous",
            title,
            duration_secs: None,
        }
    }

    fn matches(want: &str, found: &str) -> bool {
        score(&wanted(want), "Ambient Anonymous", found, None).is_some()
    }

    #[test]
    fn exact_match_scores_one() {
        let s = score(
            &wanted("The River Tigris"),
            "ambient anonymous",
            "The River Tigris",
            None,
        );
        assert_eq!(s, Some(1.0));
    }

    #[test]
    fn tolerates_punctuation_order_and_a_typo() {
        assert!(matches("Chester's Theme", "chesters theme"));
        assert!(matches("River Tigris, The", "The River Tigris"));
        assert!(matches("The Lighthose", "The Lighthouse"));
    }

    #[test]
    fn rejects_partial_titles_and_other_parts() {
        assert!(!matches("The River", "The River Tigris"));
        assert!(!matches("Rain Part 1", "Rain Part 2"));
    }

    #[test]
    fn rejects_other_versions_unless_asked() {
        assert!(!matches("Macclesfield Rain", "Macclesfield Rain (Remix)"));
        assert!(matches(
            "Macclesfield Rain Remix",
            "Macclesfield Rain (Remix)"
        ));
    }

    #[test]
    fn rejects_wrong_artist_and_wrong_length() {
        assert_eq!(
            score(
                &wanted("The Lighthouse"),
                "Someone Else",
                "The Lighthouse",
                None
            ),
            None
        );
        let timed = Wanted {
            duration_secs: Some(328),
            ..wanted("The Lighthouse")
        };
        assert!(score(&timed, "Ambient Anonymous", "The Lighthouse", Some(330)).is_some());
        assert_eq!(
            score(&timed, "Ambient Anonymous", "The Lighthouse", Some(200)),
            None
        );
    }

    #[test]
    fn quality_gate_and_preference() {
        assert!(Format::Mp3 { kbps: 320 }.good_enough());
        assert!(!Format::Mp3 { kbps: 192 }.good_enough());
        assert!(Format::Mp3 { kbps: 320 }.preference() > Format::Flac.preference());
        assert!(Format::Flac.preference() > Format::Mp3 { kbps: 192 }.preference());
    }
}
