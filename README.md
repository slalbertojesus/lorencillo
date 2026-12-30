<p align="center">
  <img src="assets/banner.svg" alt="lorencillo" width="880">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/rust-2021-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust 2021">
  <img src="https://img.shields.io/badge/license-MIT-ffffff?style=flat-square&labelColor=000000" alt="MIT license">
  <img src="https://img.shields.io/badge/status-early-000000?style=flat-square" alt="Early development">
</p>

**lorencillo** finds openly licensed and artist-permitted music and downloads it in
320 kbps MP3 or FLAC. Ask for an artist, an album, or a single song, then download
and play it. It is written in Rust, with a black and white app for Windows and
Android and a command line tool.

> [!NOTE]
> lorencillo is early. The app plays the tracks you download from a search, but it
> has no local library or playlists yet. See the [roadmap](#roadmap).

## Screenshots

<p align="center">
  <img src="docs/screenshots/song.png" alt="Windows app: a downloaded song playing" width="880">
</p>

| Album | Artist | Android |
|:---:|:---:|:---:|
| <img src="docs/screenshots/album.png" alt="Windows app: tracks of an album" width="340"> | <img src="docs/screenshots/artist.png" alt="Windows app: releases by an artist" width="340"> | <img src="docs/screenshots/android.png" alt="Android app: start screen, in an emulator" width="160"> |

## Features

- **Artist, album or song.** A song search saves only that track, not its whole album.
- **A real quality bar.** MP3 below about 320 kbps is skipped. 320 MP3 is preferred, FLAC is the fallback.
- **Careful matching.** Typos and word order are forgiven. Wrong parts, remixes and covers are not.
- **Tidy files.** Saved as `Artist/Album/track`. Finished files are not downloaded twice.
- **Built-in player.** Downloaded tracks play in the app, one after another.
- **Black and white** app and terminal output. The terminal honors `NO_COLOR`.

## Install

You build lorencillo from source. You need [Rust](https://rustup.rs) 1.82 or newer.

Command line tool:

```sh
cargo install --git https://github.com/slalbertojesus/lorencillo
```

Windows app, which also needs [Node.js](https://nodejs.org) 22 and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/):

```sh
git clone https://github.com/slalbertojesus/lorencillo
cd lorencillo/app
npm ci
npm run tauri build
```

The installer is written to `app/src-tauri/target/release/bundle/nsis/`.

## Command line usage

```sh
lorencillo artist "Ambient Anonymous"
lorencillo album  "Ambient Anonymous" "The Lighthouse" --download
lorencillo song   "The Ambient Visitor" "Interamnia" --download
```

```text
 The Ambient Visitor  Complex Silence 24 [Complex_Silence_24]
  MP3 320    15:16  Interamnia
  saved C:\Users\you\Music\lorencillo\The Ambient Visitor\Complex Silence 24\02_Interamnia.mp3
```

| Option | What it does |
|---|---|
| `--download` | Save the files. Without it, matches are only listed. |
| `--out <dir>` | Choose where to save. Default: `Music/lorencillo` in your home folder. |
| `--live` | Let a song search use live recordings. |

## Where the music comes from

The only source so far is the [Internet Archive](https://archive.org), limited to two collections:

| Collection | What is in it |
|---|---|
| [`netlabels`](https://archive.org/details/netlabels) | Releases from online labels, many under Creative Commons |
| [`etree`](https://archive.org/details/etree) | The Live Music Archive: concerts by bands that allow taping and sharing |

Items marked stream-only or restricted are never downloaded. A Creative Commons tag
on an upload elsewhere on the Archive is not enough to include it, since anyone can add one.

Do not expect chart music here. Each release has its own license, so read it before
you share or reuse a file.

## How matching works

1. Find the artist's releases.
2. Keep, for each track, the best file that passes the quality bar.
3. Compare names after lowercasing, removing punctuation and sorting words.
4. Reject different track numbers ("Part 1" and "Part 2") and versions you did not ask for.

Bitrate comes from the Archive's metadata, or is estimated from size and length.
The audio itself is not analyzed, so a low quality file re-encoded at 320 will pass.

## Roadmap

- [x] Matcher and Internet Archive source
- [ ] Local library and playlists
- [ ] Type anything: MusicBrainz search that tells songs, albums and artists apart
- [x] Windows and Android app in black and white, with playback
- [ ] Streaming while downloading over BitTorrent
- [ ] Sync with a Subsonic or Navidrome server

lorencillo does not search for or download pirated music, and pull requests adding
that will not be merged.

## Development

On Windows, from PowerShell at the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\test.ps1    # all checks and tests
powershell -ExecutionPolicy Bypass -File scripts\build.ps1   # tests, then the .exe files in dist\
```

The individual checks are `cargo test`, `cargo clippy --all-targets`, and `npm test` in `app/`.

| File | Job |
|---|---|
| `src/matcher.rs` | Is this the right song, and is it good enough? |
| `src/archive.rs` | Internet Archive search, metadata and downloads |
| `src/main.rs` | Command line interface |
| `app/ui/` | The app's interface |
| `app/src-tauri/` | The app's Rust side |

## The name

Lorencillo was the nickname of Laurens de Graaf, the pirate who raided Veracruz in 1683.

## License

[MIT](LICENSE) covers the code, not the music you download with it.
