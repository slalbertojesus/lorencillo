const { invoke, convertFileSrc } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const player = $("player");
let mode = "song";
let request = 0;
let queue = [];

function el(tag, text, parent) {
  const node = document.createElement(tag);
  node.textContent = text;
  parent.append(node);
  return node;
}

function setMode(next) {
  mode = next;
  document.querySelectorAll("nav button").forEach((b) => b.classList.toggle("on", b.dataset.mode === mode));
  $("title").hidden = mode === "artist";
  $("title").required = mode !== "artist";
  $("title").placeholder = mode === "album" ? "Album title" : "Song title";
  $("live-label").hidden = mode !== "song";
}

function play(entry) {
  $("now").textContent = entry.title;
  document.querySelector("footer").hidden = false;
  player.src = convertFileSrc(entry.path);
  player.play();
  queue = queue.slice(queue.indexOf(entry));
}

player.addEventListener("ended", () => {
  queue.shift();
  if (queue.length) play(queue[0]);
});

function trackRow(release, track, list) {
  const row = el("div", "", $("results"));
  row.className = "row";
  const label = el("span", track.title, row);
  const quality = track.format === "Flac" ? "FLAC" : `MP3 ${track.format.Mp3.kbps}`;
  const secs = track.duration_secs;
  const length = secs ? ` · ${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}` : "";
  el("small", quality + length, label);
  const button = el("button", "Download", row);
  let entry;
  button.onclick = async () => {
    if (entry) {
      queue = list.filter(Boolean);
      play(entry);
      return;
    }
    button.disabled = true;
    button.textContent = "Saving…";
    try {
      const path = await invoke("download", { release, track });
      entry = { path, title: track.title };
      list[list.slot.get(track.file)] = entry;
      button.textContent = "Play";
    } catch (error) {
      button.textContent = "Retry";
      $("status").textContent = String(error);
    }
    button.disabled = false;
  };
}

function showAlbum(album) {
  $("results").replaceChildren();
  if (!album || !album.tracks.length) {
    $("status").textContent = "Nothing openly licensed matched at 320 kbps or better.";
    return;
  }
  $("status").textContent = `${album.release.artist} · ${album.tracks.length} track(s)`;
  el("h2", album.name, $("results"));
  const list = new Array(album.tracks.length);
  list.slot = new Map(album.tracks.map((t, i) => [t.file, i]));
  album.tracks.forEach((track) => trackRow(album.release, track, list));
}

function showReleases(albums) {
  $("results").replaceChildren();
  $("status").textContent = albums.length ? `${albums.length} release(s)` : "No releases matched.";
  for (const album of albums) {
    const row = el("div", "", $("results"));
    row.className = "row";
    el("span", album.name, row);
    el("button", "Open", row).onclick = () => run(() => invoke("tracks", { release: album.release }), showAlbum);
  }
}

// Only the newest request may update the screen.
async function run(work, show) {
  const mine = ++request;
  $("status").textContent = "Searching…";
  try {
    const result = await work();
    if (mine === request) show(result);
  } catch (error) {
    if (mine === request) $("status").textContent = String(error);
  }
}

document.querySelectorAll("nav button").forEach((b) => (b.onclick = () => setMode(b.dataset.mode)));

$("search").addEventListener("submit", (event) => {
  event.preventDefault();
  const artist = $("artist").value.trim();
  const title = $("title").value.trim();
  if (mode === "artist") run(() => invoke("artist", { artist }), showReleases);
  else if (mode === "album") run(() => invoke("album", { artist, title }), showAlbum);
  else run(() => invoke("song", { artist, title, live: $("live").checked }), showAlbum);
});

setMode("song");
