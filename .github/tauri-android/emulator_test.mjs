// Opens the Tauri Android app on an emulated phone and checks it like a player would (tauri-android-emulator.yml runs it).
//   node emulator_test.mjs <debug x86_64 apk> <folder for screenshots and logs>
// It goes through the pages upright and sideways, leaves the app and comes back, kills the page like Android does when
// memory is low, starts the pretend game (FakeEngine.kt) and lets that crash too. Needs adb and an emulator thats on.
// It cant check: a real match, Dolphin or Emissary, speed, heat or mobile data.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const [apk, out] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const APP = "net.brawlonline.tauri";
const PORT = 9333;
const version = JSON.parse(readFileSync(new URL("../../android.lock", import.meta.url), "utf8")).appVersion;

const results = [];
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const adb = (...args) => execFileSync("adb", args, { encoding: "utf8", maxBuffer: 1 << 28, timeout: 300_000 });
const shell = (command) => {
  try {
    return adb("shell", command).trim();
  } catch (err) {
    return String(err.stdout ?? "").trim();
  }
};
const pid = (name = APP) => shell(`pidof ${name}`);
const open = (...extra) => shell(["am start -n", `${APP}/.MainActivity`, "-a android.intent.action.MAIN", ...extra].join(" "));
const picture = (name) => {
  try {
    writeFileSync(path.join(out, `${name}.png`), execFileSync("adb", ["exec-out", "screencap", "-p"], { maxBuffer: 1 << 28 }));
  } catch (err) {
    console.log(`no picture of ${name}: ${err.message}`);
  }
};

async function until(what, seconds, ask) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const answer = await Promise.resolve().then(ask).catch(() => null);
    if (answer) return answer;
    if (Date.now() > end) throw new Error(`waited ${seconds} s for ${what}`);
    await sleep(1000);
  }
}

async function check(name, run) {
  const from = Date.now();
  let error = "";
  try {
    await run();
  } catch (err) {
    error = err.message;
    picture(`failed-${name.replace(/[^a-z0-9]+/gi, "-")}`);
  }
  results.push({ name, error });
  console.log(`${error ? "FAIL" : "ok  "} ${name} (${Math.round((Date.now() - from) / 1000)} s)${error ? `: ${error}` : ""}`);
}

/** The apps page, over the web views own debugging line (debug builds have it on). */
class Page {
  errors = [];
  #calls = new Map();
  #last = 0;

  static async connect() {
    const mine = pid();
    if (!mine) throw new Error("the app is not running");
    adb("forward", `tcp:${PORT}`, `localabstract:webview_devtools_remote_${mine}`);
    const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
    const target = targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl && !/^(about|chrome)/.test(t.url));
    if (!target) return null;
    const page = new Page();
    page.socket = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((done, fail) => {
      page.socket.onopen = done;
      page.socket.onerror = () => fail(new Error("no line to the page"));
    });
    page.socket.onmessage = ({ data }) => page.#hear(JSON.parse(data));
    await page.call("Runtime.enable");
    return page;
  }

  #hear({ id, result, error, method, params }) {
    if (id) {
      const call = this.#calls.get(id);
      this.#calls.delete(id);
      if (error) call?.fail(new Error(error.message));
      else call?.done(result);
    } else if (method === "Runtime.exceptionThrown") {
      const { text, exception } = params.exceptionDetails;
      this.errors.push((exception?.description ?? text).slice(0, 300));
    }
  }

  call(method, params = {}) {
    return new Promise((done, fail) => {
      const id = ++this.#last;
      const timer = setTimeout(() => fail(new Error(`the page did not answer ${method}`)), 20_000);
      const end = (then) => (value) => (clearTimeout(timer), then(value));
      this.#calls.set(id, { done: end(done), fail: end(fail) });
      this.socket.send(JSON.stringify({ id, method, params }));
    });
  }

  async ask(expression) {
    const { result, exceptionDetails } = await this.call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  text() {
    return this.ask(`(document.getElementById("app")?.innerText ?? "").replace(/\\s+/g, " ").trim()`);
  }
}

/** The page once it shows something. */
const shown = (seconds) =>
  until("the page", seconds, async () => {
    const page = await Page.connect();
    if (page && (await page.text()).length > 20) return page;
    page?.socket.close();
    return null;
  });

function crashes() {
  const log = adb("logcat", "-b", "crash,main,system", "-d", "-v", "brief");
  const lines = log.split("\n");
  return lines.filter(
    (line, i) =>
      (/FATAL EXCEPTION/.test(line) && lines.slice(i, i + 3).some((l) => l.includes(APP))) ||
      (/>>> net\.brawlonline\.tauri(:\w+)? <<</.test(line)) ||
      line.includes(`ANR in ${APP}`),
  );
}

const PAGES = ["play", "other-games", "spectate", "replays", "leaderboard", "rulesets", "skins", "wii"].map((p) => `/main/${p}`);
PAGES.push("/settings/game", "/settings/appearance", "/settings/help");

let page;
const rotate = (turn) => shell(`settings put system accelerometer_rotation 0; settings put system user_rotation ${turn}`);

async function everyPage(way) {
  const bad = [];
  for (const where of PAGES) {
    page.errors.length = 0;
    await page.ask(`void (location.hash = ${JSON.stringify(`#${where}`)})`);
    await sleep(2500);
    const text = await page.text();
    const over = await page.ask("document.documentElement.scrollWidth - innerWidth");
    if (text.length < 20) bad.push(`${where} is blank`);
    if (text.includes("Uh oh... Something went wrong!")) bad.push(`${where} shows the error page`);
    if (over > 2) bad.push(`${where} is ${over} px too wide`);
    bad.push(...new Set(page.errors.map((error) => `${where}: ${error}`)));
    picture(`${way}${where.replace(/\//g, "-")}`);
  }
  if (bad.length) throw new Error(bad.join("\n      "));
}

shell("settings put global window_animation_scale 0; settings put global transition_animation_scale 0");
rotate(0);
adb("logcat", "-G", "16M");
adb("logcat", "-c");

await check("installs", () => {
  const said = adb("install", "-r", "-g", apk);
  if (!said.includes("Success")) throw new Error(said);
});
await check("opens", async () => {
  open();
  page = await shown(180);
  await sleep(5000);
  picture("opened");
});
if (page) {
  await check(`says it is ${version}`, async () => {
    const all = await page.ask("document.documentElement.textContent");
    if (!all.includes(version)) throw new Error("the version is not on the page");
  });
  await check("pages, upright", () => everyPage("upright"));
  await check("pages, sideways", async () => {
    rotate(1);
    await sleep(4000);
    page.socket.close();
    page = await shown(60);
    const wide = await until("sideways", 20, () => page.ask("innerWidth > innerHeight"));
    if (!wide) throw new Error("the page did not turn");
    await everyPage("sideways");
  });
  rotate(0);
  await sleep(3000);
  await check("left and opened again", async () => {
    const before = pid();
    shell("input keyevent KEYCODE_HOME");
    await sleep(15_000);
    if (pid() !== before) throw new Error("the app ended in the background");
    open();
    page.socket.close();
    page = await shown(60);
    picture("back-again");
  });
  await check("page killed like when memory is low", async () => {
    const before = pid();
    page.call("Page.crash").catch(() => {});
    await until("PageRecovery", 30, () => adb("logcat", "-d", "-s", "BrawlOnline").includes("PageRecovery:"));
    await sleep(3000);
    page.socket.close();
    page = await shown(90);
    if (pid() !== before) throw new Error("the whole app restarted");
    picture("page-made-again");
  });
  await check("no crashes or freezes so far", () => {
    const found = crashes();
    if (found.length) throw new Error(found.slice(0, 5).join("\n      "));
  });
  await check("a pretend game starts and stops", async () => {
    const before = pid();
    open("--es fakeEngine run");
    await until("the game", 60, () => pid(`${APP}:game`));
    await sleep(4000);
    picture("game");
    if (!pid(`${APP}:game`)) throw new Error("the game ended by itself");
    open("--es fakeEngine stop");
    await until("the game to end", 60, () => !pid(`${APP}:game`));
    if (pid() !== before) throw new Error("the launcher did not stay open");
  });
  await check("the app lives when the game crashes", async () => {
    const before = pid();
    open("--es fakeEngine crash");
    await sleep(15_000);
    if (pid() !== before) throw new Error("the launcher went with it");
    open();
    page.socket.close();
    page = await shown(60);
    picture("after-the-game-crashed");
  });
  await check("closed and opened again", async () => {
    page.socket.close();
    shell(`am force-stop ${APP}`);
    await sleep(2000);
    open();
    page = await shown(120);
    page.socket.close();
  });
}

writeFileSync(path.join(out, "logcat.txt"), adb("logcat", "-d", "-b", "crash,main,system"));
const failed = results.filter((r) => r.error);
const table = ["| Check | Result |", "|---|---|", ...results.map((r) => `| ${r.name} | ${r.error ? `**failed:** ${r.error.replace(/\n\s*/g, "<br>").replace(/\|/g, "\\|")}` : "ok"} |`)];
writeFileSync(path.join(out, "summary.md"), `### Brawl Online ${version} on an emulated phone\n\n${table.join("\n")}\n`);
console.log(failed.length ? `${failed.length} of ${results.length} checks failed` : `all ${results.length} checks passed`);
process.exit(failed.length || !page ? 1 : 0);
