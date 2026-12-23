use std::env;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

use lorencillo::archive::{album_name, safe_name, Archive, Release, Result, Track};
use lorencillo::matcher::{Format, Wanted};

const USAGE: &str = "usage:
  lorencillo artist <artist>
  lorencillo album  <artist> <album> [--download]
  lorencillo song   <artist> <title> [--download] [--live]

options:
  --download    save the files (otherwise only show them)
  --out <dir>   where to save (default: Music/lorencillo in your home folder)
  --live        let a song search use live recordings";

// Black and white only: bold, dim and inverse, so it suits light and dark terminals.
const BOLD: &str = "1";
const DIM: &str = "2";
const INVERSE: &str = "7";

fn paint(style: &str, text: &str) -> String {
    // The old Windows console prints escape codes literally, so require a modern one.
    let capable = !cfg!(windows) || env::var_os("WT_SESSION").is_some();
    if capable && env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal() {
        format!("\x1b[{style}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

fn heading(release: &Release) {
    let title = album_name(&release.title, &release.artist);
    println!(
        "{} {} {}",
        paint(INVERSE, &format!(" {} ", release.artist)),
        paint(BOLD, &title),
        paint(DIM, &format!("[{}]", release.id))
    );
}

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<bool> {
    let (mut words, mut download, mut live, mut out) = (Vec::new(), false, false, None);
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--download" => download = true,
            "--live" => live = true,
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a folder")?)),
            _ => words.push(a),
        }
    }
    let out = out.unwrap_or_else(|| {
        let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));
        home.map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("Music")
            .join("lorencillo")
    });
    let archive = Archive::new();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();

    match words.as_slice() {
        ["artist", artist] => {
            let releases = archive.releases(artist)?;
            for r in &releases {
                let title = paint(BOLD, &album_name(&r.title, &r.artist));
                println!("{title}  {}", paint(DIM, &format!("[{}]", r.id)));
            }
            println!("{} releases", releases.len());
            Ok(!releases.is_empty())
        }
        ["album", artist, title] => {
            let Some(release) = archive.album(artist, title)? else {
                println!("No openly licensed album matched.");
                return Ok(false);
            };
            let tracks = archive.tracks(&release)?;
            heading(&release);
            for t in &tracks {
                show(t);
                if download {
                    save(&archive, &release, t, &out)?;
                }
            }
            println!("{} tracks at 320 kbps or better", tracks.len());
            Ok(!tracks.is_empty())
        }
        ["song", artist, title] => {
            let wanted = Wanted {
                artist,
                title,
                duration_secs: None,
            };
            let Some((release, track)) = archive.song(&wanted, live)? else {
                println!("No openly licensed track matched at 320 kbps or better.");
                return Ok(false);
            };
            heading(&release);
            show(&track);
            if download {
                save(&archive, &release, &track, &out)?;
            }
            Ok(true)
        }
        _ => {
            println!("{USAGE}");
            Ok(false)
        }
    }
}

fn show(t: &Track) {
    let quality = match t.format {
        Format::Flac => "FLAC".to_owned(),
        Format::Mp3 { kbps } => format!("MP3 {kbps}"),
    };
    let length = t
        .duration_secs
        .map_or_else(|| "?".into(), |s| format!("{}:{:02}", s / 60, s % 60));
    let details = paint(DIM, &format!("{quality:<8} {length:>7}"));
    println!("  {details}  {}", t.title);
}

fn save(archive: &Archive, release: &Release, track: &Track, out: &std::path::Path) -> Result<()> {
    let dir = out
        .join(safe_name(&release.artist))
        .join(safe_name(&album_name(&release.title, &release.artist)));
    let path = archive.download(track, &dir)?;
    println!("  {}", paint(DIM, &format!("saved {}", path.display())));
    Ok(())
}
