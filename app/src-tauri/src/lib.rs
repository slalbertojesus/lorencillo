use std::path::PathBuf;

use lorencillo::archive::{album_name, release_dir, Archive, Release, Result, Track};
use lorencillo::matcher::Wanted;
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
struct Album {
    release: Release,
    name: String,
    tracks: Vec<Track>,
}

/// Runs blocking network and disk work away from the interface thread.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::result::Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || work().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

fn named(release: Release, tracks: Vec<Track>) -> Album {
    let name = album_name(&release.title, &release.artist);
    Album {
        release,
        name,
        tracks,
    }
}

#[tauri::command]
async fn artist(artist: String) -> std::result::Result<Vec<Album>, String> {
    background(move || {
        let releases = Archive::new().releases(&artist)?;
        Ok(releases.into_iter().map(|r| named(r, Vec::new())).collect())
    })
    .await
}

#[tauri::command]
async fn tracks(release: Release) -> std::result::Result<Album, String> {
    background(move || {
        let tracks = Archive::new().tracks(&release)?;
        Ok(named(release, tracks))
    })
    .await
}

#[tauri::command]
async fn album(artist: String, title: String) -> std::result::Result<Option<Album>, String> {
    background(move || {
        let archive = Archive::new();
        let Some(release) = archive.album(&artist, &title)? else {
            return Ok(None);
        };
        let tracks = archive.tracks(&release)?;
        Ok(Some(named(release, tracks)))
    })
    .await
}

#[tauri::command]
async fn song(
    artist: String,
    title: String,
    live: bool,
) -> std::result::Result<Option<Album>, String> {
    background(move || {
        let wanted = Wanted {
            artist: &artist,
            title: &title,
            duration_secs: None,
        };
        let found = Archive::new().song(&wanted, live)?;
        Ok(found.map(|(release, track)| named(release, vec![track])))
    })
    .await
}

#[tauri::command]
async fn download(
    app: AppHandle,
    release: Release,
    track: Track,
) -> std::result::Result<PathBuf, String> {
    // On Android this is the app's own Music folder, which needs no permission.
    let root = app
        .path()
        .audio_dir()
        .map_err(|e| e.to_string())?
        .join("lorencillo");
    background(move || Archive::new().download(&track, &release_dir(&root, &release))).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            artist, tracks, album, song, download
        ])
        .run(tauri::generate_context!())
        .expect("failed to start lorencillo");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn albums_are_named_without_the_label_or_artist() {
        let release = Release {
            id: "item".into(),
            title: "[x01] Artist - Title".into(),
            artist: "Artist".into(),
        };
        assert_eq!(named(release, Vec::new()).name, "Title");
    }
}
