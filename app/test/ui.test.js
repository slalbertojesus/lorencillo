// Runs the real interface against a fake backend.
const test = require("node:test");
const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");
const { JSDOM } = require("jsdom");

const ui = (file) => fs.readFileSync(path.join(__dirname, "..", "ui", file), "utf8");
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

const release = { id: "item", title: "Title", artist: "Artist" };
const track = { file: "a.mp3", title: "First", format: { Mp3: { kbps: 320 } }, duration_secs: 65 };

function open(backend) {
  const { window } = new JSDOM(ui("index.html"), { runScripts: "outside-only" });
  const calls = [];
  window.__TAURI__ = {
    core: {
      invoke: async (command, args) => {
        calls.push([command, args]);
        return backend[command](args);
      },
      convertFileSrc: (file) => `asset://${file}`,
    },
  };
  window.HTMLMediaElement.prototype.play = async () => {};
  window.eval(ui("app.js"));
  const $ = (selector) => window.document.querySelector(selector);
  const search = async (mode, artist, title = "") => {
    $(`[data-mode=${mode}]`).click();
    $("#artist").value = artist;
    $("#title").value = title;
    $("#search").requestSubmit();
    await settle();
  };
  return { $, calls, search };
}

test("artist mode hides the title field and lists releases", async () => {
  const app = open({ artist: () => [{ release, name: "Title", tracks: [] }] });
  await app.search("artist", " Artist ");
  assert.strictEqual(app.$("#title").hidden, true);
  assert.deepStrictEqual({ ...app.calls[0][1] }, { artist: "Artist" });
  assert.strictEqual(app.$("#status").textContent, "1 release(s)");
  assert.strictEqual(app.$(".row span").textContent, "Title");
});

test("a track is downloaded once, then played", async () => {
  const app = open({
    song: () => ({ release, name: "Title", tracks: [track] }),
    download: () => "/music/a.mp3",
  });
  await app.search("song", "Artist", "First");
  assert.strictEqual(app.$(".row small").textContent, "MP3 320 · 1:05");
  const button = app.$(".row button");
  button.click();
  await settle();
  assert.strictEqual(button.textContent, "Play");
  button.click();
  assert.strictEqual(app.$("#player").src, "asset:///music/a.mp3");
  assert.strictEqual(app.$("footer").hidden, false);
  assert.strictEqual(app.calls.filter(([c]) => c === "download").length, 1);
});

test("nothing found is explained", async () => {
  const app = open({ album: () => null });
  await app.search("album", "Artist", "Missing");
  assert.match(app.$("#status").textContent, /Nothing openly licensed/);
});

test("a failed download can be retried", async () => {
  const app = open({
    song: () => ({ release, name: "Title", tracks: [track] }),
    download: () => {
      throw "offline";
    },
  });
  await app.search("song", "Artist", "First");
  app.$(".row button").click();
  await settle();
  assert.strictEqual(app.$(".row button").textContent, "Retry");
  assert.strictEqual(app.$("#status").textContent, "offline");
});
