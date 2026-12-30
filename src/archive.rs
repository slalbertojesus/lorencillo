//! Internet Archive source, limited to netlabel releases and the Live Music Archive.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::matcher::{self, Format, Wanted};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Netlabel releases and the Live Music Archive. A `licenseurl` on its own is not
/// trusted, because any uploader can set it on work that is not theirs.
const LICENSED: &str = "(collection:netlabels OR collection:etree)";
/// Most releases a song search will open before giving up.
const MAX_ITEMS_PER_SONG: usize = 25;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub id: String,
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub item: String,
    pub file: String,
    pub title: String,
    pub artist: String,
    pub duration_secs: Option<u32>,
    pub size: Option<u64>,
    pub format: Format,
}

pub struct Archive {
    agent: ureq::Agent,
}

impl Default for Archive {
    fn default() -> Self {
        Self::new()
    }
}

impl Archive {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .user_agent(concat!("lorencillo/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(60))
            .build();
        Self { agent }
    }

    /// Releases credited to this artist, most downloaded first.
    pub fn releases(&self, artist: &str) -> Result<Vec<Release>> {
        let query = format!(
            "creator:(\"{}\") AND mediatype:(audio OR etree) AND {LICENSED}",
            artist.replace(['\\', '"'], " ")
        );
        let body: Value = self
            .agent
            .get("https://archive.org/advancedsearch.php")
            .query("q", &query)
            .query("fl[]", "identifier")
            .query("fl[]", "title")
            .query("fl[]", "creator")
            .query("sort[]", "downloads desc")
            .query("rows", "100")
            .query("output", "json")
            .call()?
            .into_json()?;
        let docs = body["response"]["docs"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(docs
            .iter()
            .filter_map(|d| {
                Some(Release {
                    id: text(&d["identifier"])?,
                    title: text(&d["title"])?,
                    artist: text(&d["creator"])?,
                })
            })
            .filter(|r| matcher::similarity(&r.artist, artist) >= 0.85)
            .collect())
    }

    /// The best file for each track of a release that meets the quality bar.
    pub fn tracks(&self, release: &Release) -> Result<Vec<Track>> {
        let body: Value = self
            .agent
            .get(&format!(
                "https://archive.org/metadata/{}",
                encode(&release.id)
            ))
            .call()?
            .into_json()?;
        Ok(parse_tracks(release, &body))
    }

    /// The release whose title is closest to `title`.
    pub fn album(&self, artist: &str, title: &str) -> Result<Option<Release>> {
        Ok(self
            .releases(artist)?
            .into_iter()
            .map(|r| {
                (
                    matcher::similarity(&album_name(&r.title, &r.artist), title),
                    r,
                )
            })
            .filter(|(s, _)| *s >= 0.8)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, r)| r))
    }

    /// One track only, taken from whichever of the artist's releases has it.
    pub fn song(&self, wanted: &Wanted, allow_live: bool) -> Result<Option<(Release, Track)>> {
        let mut best: Option<(f64, Release, Track)> = None;
        for release in self
            .releases(wanted.artist)?
            .into_iter()
            .take(MAX_ITEMS_PER_SONG)
        {
            let tracks = match self.tracks_unless_live(&release, allow_live) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("skipping {}: {e}", release.id);
                    continue;
                }
            };
            for t in tracks {
                if let Some(s) = matcher::score(wanted, &t.artist, &t.title, t.duration_secs) {
                    if best.as_ref().is_none_or(|b| s > b.0) {
                        best = Some((s, release.clone(), t));
                    }
                }
            }
            if best.as_ref().is_some_and(|b| b.0 > 0.99) {
                break;
            }
        }
        Ok(best.map(|(_, r, t)| (r, t)))
    }

    fn tracks_unless_live(&self, release: &Release, allow_live: bool) -> Result<Vec<Track>> {
        let body: Value = self
            .agent
            .get(&format!(
                "https://archive.org/metadata/{}",
                encode(&release.id)
            ))
            .call()?
            .into_json()?;
        if !allow_live && in_collection(&body, "etree") {
            return Ok(Vec::new());
        }
        Ok(parse_tracks(release, &body))
    }

    /// Saves a track into `dir`. Returns the path; an existing complete file is kept.
    pub fn download(&self, track: &Track, dir: &Path) -> Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let base = track.file.rsplit('/').next().unwrap_or(&track.file);
        let path = dir.join(safe_name(base));
        let complete =
            |p: &Path| fs::metadata(p).is_ok_and(|m| track.size.is_none_or(|s| s == m.len()));
        if complete(&path) {
            return Ok(path);
        }
        let url = format!(
            "https://archive.org/download/{}/{}",
            encode(&track.item),
            encode(&track.file)
        );
        let part = path.with_extension("part");
        let mut reader = self.agent.get(&url).call()?.into_reader();
        io::copy(&mut reader, &mut fs::File::create(&part)?)?;
        if !complete(&part) {
            fs::remove_file(&part)?;
            return Err(format!("incomplete download of {}", track.file).into());
        }
        fs::rename(&part, &path)?;
        Ok(path)
    }
}

/// Where a release belongs under the download folder: `root/Artist/Album`.
pub fn release_dir(root: &Path, release: &Release) -> PathBuf {
    root.join(safe_name(&release.artist))
        .join(safe_name(&album_name(&release.title, &release.artist)))
}

/// Archive fields are sometimes a string and sometimes a list of strings.
fn text(v: &Value) -> Option<String> {
    v.as_str()
        .or_else(|| v.as_array()?.first()?.as_str())
        .map(str::to_owned)
}

fn in_collection(body: &Value, name: &str) -> bool {
    match &body["metadata"]["collection"] {
        Value::String(s) => s == name,
        Value::Array(a) => a.iter().any(|v| v.as_str() == Some(name)),
        _ => false,
    }
}

/// Accepts "328.93", "46:18" and "1:02:03".
pub fn parse_length(s: &str) -> Option<u32> {
    let mut total = 0.0;
    for part in s.split(':') {
        total = total * 60.0 + part.trim().parse::<f64>().ok()?;
    }
    (total > 0.0).then(|| total.round() as u32)
}

/// Strips "[label]" tags and a leading "Artist -" from a release title.
pub fn album_name(title: &str, artist: &str) -> String {
    let mut depth = 0u32;
    let plain: String = title
        .chars()
        .filter(|&c| match c {
            '[' => {
                depth += 1;
                false
            }
            ']' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect();
    let plain = plain.trim();
    let rest = plain
        .get(..artist.len())
        .filter(|head| head.eq_ignore_ascii_case(artist))
        .map(|_| plain[artist.len()..].trim_start_matches([' ', '-', '–', ':']));
    rest.filter(|r| !r.is_empty()).unwrap_or(plain).to_owned()
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

/// "music/01_Ceres.flac" becomes "Ceres".
fn title_from_file(file: &str) -> String {
    let name = stem(file.rsplit('/').next().unwrap_or(file));
    let digits = name.len() - name.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &name[digits..];
    let trimmed = rest.trim_start_matches([' ', '_', '.', '-']);
    let numbered = digits > 0 && digits <= 3 && trimmed.len() < rest.len() && !trimmed.is_empty();
    if numbered { trimmed } else { name }.replace('_', " ")
}

fn parse_tracks(release: &Release, body: &Value) -> Vec<Track> {
    if !in_collection(body, "netlabels") && !in_collection(body, "etree") {
        return Vec::new();
    }
    // Stream-only and restricted items do not permit downloading.
    if in_collection(body, "stream_only") || body["metadata"]["access-restricted-item"] == "true" {
        return Vec::new();
    }
    let Some(files) = body["files"].as_array() else {
        return Vec::new();
    };
    // Tags live on some copies of a track and not others, so share them by file stem.
    let mut tags: BTreeMap<&str, (Option<String>, Option<u32>)> = BTreeMap::new();
    for f in files {
        let Some(name) = f["name"].as_str() else {
            continue;
        };
        let entry = tags.entry(stem(name)).or_default();
        entry.0 = entry.0.take().or_else(|| text(&f["title"]));
        entry.1 = entry
            .1
            .or_else(|| f["length"].as_str().and_then(parse_length));
    }

    let mut best: BTreeMap<&str, Track> = BTreeMap::new();
    for f in files {
        let (Some(name), Some(kind)) = (f["name"].as_str(), f["format"].as_str()) else {
            continue;
        };
        if f["private"] == "true" {
            continue;
        }
        let size = f["size"].as_str().and_then(|s| s.parse::<u64>().ok());
        let duration = f["length"].as_str().and_then(parse_length);
        let lower = name.to_ascii_lowercase();
        let format = if lower.ends_with(".flac") && kind.contains("Flac") {
            Format::Flac
        } else if lower.ends_with(".mp3") && kind.contains("MP3") {
            let reported = f["bitrate"].as_str().and_then(|b| b.parse::<f64>().ok());
            let computed = size
                .zip(duration)
                .map(|(s, d)| s as f64 * 8.0 / f64::from(d) / 1000.0);
            let Some(kbps) = reported.or(computed) else {
                continue;
            };
            Format::Mp3 {
                kbps: kbps.round() as u32,
            }
        } else {
            continue;
        };
        if !format.good_enough() {
            continue;
        }
        let key = stem(name);
        if best
            .get(key)
            .is_some_and(|t| t.format.preference() >= format.preference())
        {
            continue;
        }
        let (title, length) = tags.get(key).cloned().unwrap_or_default();
        best.insert(
            key,
            Track {
                item: release.id.clone(),
                file: name.to_owned(),
                title: title.unwrap_or_else(|| title_from_file(name)),
                artist: text(&f["artist"]).unwrap_or_else(|| release.artist.clone()),
                duration_secs: duration.or(length),
                size,
                format,
            },
        );
    }
    best.into_values().collect()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Makes remote text safe to use as one file or folder name, including on Windows.
pub fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let cleaned = cleaned.trim_matches([' ', '.']);
    if cleaned.is_empty() {
        "unknown".into()
    } else {
        cleaned.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release() -> Release {
        Release {
            id: "item".into(),
            title: "T".into(),
            artist: "A".into(),
        }
    }

    #[test]
    fn lengths() {
        assert_eq!(parse_length("328.93"), Some(329));
        assert_eq!(parse_length("46:18"), Some(2778));
        assert_eq!(parse_length("1:02:03"), Some(3723));
        assert_eq!(parse_length("n/a"), None);
    }

    #[test]
    fn picks_one_good_file_per_track() {
        let body = json!({"metadata": {"collection": "netlabels"}, "files": [
            {"name": "01_Ceres.flac", "format": "Flac", "length": "100"},
            {"name": "01_Ceres.mp3", "format": "VBR MP3", "bitrate": "320", "title": "Ceres"},
            {"name": "02_Low.mp3", "format": "VBR MP3", "bitrate": "192"},
            {"name": "03_Sized.mp3", "format": "VBR MP3", "length": "100", "size": "4000000"},
            {"name": "04_Only.flac", "format": "Flac"},
        ]});
        let tracks = parse_tracks(&release(), &body);
        let got: Vec<_> = tracks
            .iter()
            .map(|t| (t.title.as_str(), t.format))
            .collect();
        assert_eq!(
            got,
            [
                ("Ceres", Format::Mp3 { kbps: 320 }),
                ("Sized", Format::Mp3 { kbps: 320 }),
                ("Only", Format::Flac),
            ]
        );
    }

    #[test]
    fn stream_only_items_yield_nothing() {
        let body = json!({"metadata": {"collection": ["etree", "stream_only"]},
            "files": [{"name": "a.flac", "format": "Flac"}]});
        assert!(parse_tracks(&release(), &body).is_empty());
    }

    #[test]
    fn a_self_declared_license_is_not_enough() {
        let body = json!({"metadata": {"collection": "opensource_audio",
            "licenseurl": "http://creativecommons.org/licenses/by/3.0/"},
            "files": [{"name": "a.flac", "format": "Flac"}]});
        assert!(parse_tracks(&release(), &body).is_empty());
    }

    #[test]
    fn cleans_titles_and_names() {
        assert_eq!(
            album_name(
                "[FNet012] Ambient Anonymous - The Lighthouse",
                "Ambient Anonymous"
            ),
            "The Lighthouse"
        );
        assert_eq!(
            album_name(
                "The Ambient Visitor- Complex Silence 24 [treetrunk 220]",
                "The Ambient Visitor"
            ),
            "Complex Silence 24"
        );
        assert_eq!(safe_name("../..\\x?.mp3"), "_.._x_.mp3");
        assert_eq!(safe_name(".."), "unknown");
    }

    #[test]
    fn releases_are_filed_by_artist_and_album() {
        let release = Release {
            id: "item".into(),
            title: "[x01] Some/One - What?".into(),
            artist: "Some/One".into(),
        };
        assert_eq!(
            release_dir(Path::new("root"), &release),
            Path::new("root").join("Some_One").join("What_")
        );
    }

    #[test]
    fn a_complete_file_is_not_downloaded_again() {
        let dir = std::env::temp_dir().join(format!("lorencillo-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.mp3"), b"1234").unwrap();
        let track = Track {
            item: "item".into(),
            file: "disc/a.mp3".into(),
            title: "A".into(),
            artist: "A".into(),
            duration_secs: None,
            size: Some(4),
            format: Format::Mp3 { kbps: 320 },
        };
        // The item does not exist, so this only succeeds without touching the network.
        let path = Archive::new().download(&track, &dir).unwrap();
        assert_eq!(path, dir.join("a.mp3"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn urls_are_percent_encoded() {
        assert_eq!(encode("a b/c#d.mp3"), "a%20b/c%23d.mp3");
    }
}
