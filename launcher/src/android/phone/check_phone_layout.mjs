// check_phone_layout.mjs - reports each of upstream's CSS module classes that the phone layout (this folder) names and
// upstream no longer has (README.md beside this file). A rename upstream makes no build or type error: the phone rule
// just stops applying, or a PageSlot shows nothing. This finds it before a release.
//
//   node src/android/phone/check_phone_layout.mjs            (in launcher/; exits 1 when it reports something)
//   node src/android/phone/check_phone_layout.mjs --stamp    (after bringing the copies below up to date)
//
// It reports too each part of upstream's that a wrapper has its own version of and upstream has changed since: the
// wrapper's "copy-of: <file> <name> <hash>" lines. The phone goes on with the older one until someone brings it over.
//
// The names are the phone bundles' ("<file>__<class>", or "<folder>_<file>__<class>" for a file name two modules
// share: .erb/configs/phone_layout.ts). Read from phone.css's selectors and the wrappers' quoted strings, comments left out.
import crypto from "crypto";
import fs from "fs";
import path from "path";
import { fileURLToPath } from "url";

const here = path.dirname(fileURLToPath(import.meta.url));
const src = path.resolve(here, "../..");

function walk(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== "node_modules") {
        walk(full, out);
      }
    } else {
      out.push(full);
    }
  }
  return out;
}

const stripComments = (text) => text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
const MODULE = /\.module\.s?css$/;

// Upstream's classes as the Android bundle names them: the same rule as .erb/configs/phone_layout.ts.
const modules = walk(src).filter((f) => MODULE.test(f));
const counts = new Map();
for (const f of modules) {
  const base = path.basename(f).replace(MODULE, "");
  counts.set(base, (counts.get(base) ?? 0) + 1);
}
const known = new Map(); // "<stable>__<class>" -> the module file
const files = new Map(); // "<stable>" -> the module file
for (const f of modules) {
  const base = path.basename(f).replace(MODULE, "");
  const stable = counts.get(base) > 1 ? `${path.basename(path.dirname(f))}_${base}` : base;
  files.set(stable, f);
  // Each ".name" outside comments: selectors' classes (a value such as 0.5em has no letter after the dot).
  for (const m of stripComments(fs.readFileSync(f, "utf8")).matchAll(/\.(-?[A-Za-z_][\w-]*)/g)) {
    known.set(`${stable}__${m[1]}`, f);
  }
}

// The names the phone layout uses: in its CSS, any ".<a>__<b>" selector; in its TS/TSX, any quoted "<a>__<b>".
const NAME = "[a-z][a-z0-9_]*?__[A-Za-z_][\\w-]*";
const used = new Map(); // name -> [file:line]
for (const f of walk(here)) {
  const css = f.endsWith(".css");
  if (!css && !/\.tsx?$/.test(f)) {
    continue;
  }
  const re = css ? new RegExp(`\\.(${NAME})`, "g") : new RegExp(`["'\`](${NAME})["'\`]`, "g");
  stripComments(fs.readFileSync(f, "utf8"))
    .split("\n")
    .forEach((line, i) => {
      for (const m of line.matchAll(re)) {
        const at = `${path.relative(src, f)}:${i + 1}`;
        used.set(m[1], [...(used.get(m[1]) ?? []), at]);
      }
    });
}

const missing = [...used.keys()].filter((name) => !known.has(name)).sort();
for (const name of missing) {
  const stable = name.slice(0, name.indexOf("__"));
  const where = files.has(stable)
    ? `not in ${path.relative(src, files.get(stable))}`
    : `no CSS module is named "${stable}" any more`;
  console.log(`${name} (${used.get(name).join(", ")}): ${where}`);
}

// Upstream's declaration of that name: from its line to the line that closes it.
function partOf(file, name) {
  const full = path.join(src, file);
  if (!fs.existsSync(full)) {
    return null;
  }
  const lines = fs.readFileSync(full, "utf8").split("\n");
  const start = lines.findIndex((l) => new RegExp(`^(export )?(const|function) ${name}\\b`).test(l));
  const length = start < 0 ? -1 : lines.slice(start).findIndex((l) => /^\}?\)?;?$/.test(l) && l !== "");
  return length < 0 ? null : lines.slice(start, start + length + 1).join("\n");
}

const stamp = process.argv.includes("--stamp");
let copies = 0;
let stale = 0;
for (const f of walk(here).filter((file) => /\.tsx?$/.test(file))) {
  const text = fs.readFileSync(f, "utf8");
  const next = text.replace(/^\/\/ copy-of: (\S+) (\S+) (\S+)$/gm, (line, file, name, was) => {
    copies++;
    const part = partOf(file, name);
    const now = part === null ? null : crypto.createHash("sha256").update(part).digest("hex").slice(0, 8);
    if (now !== null && (stamp || now === was)) {
      return `// copy-of: ${file} ${name} ${now}`;
    }
    stale++;
    console.log(
      `${path.relative(src, f)}: upstream's ${name} (${file}) ${
        now === null ? "is gone" : "changed"
      } since it was copied`,
    );
    return line;
  });
  if (stamp && next !== text) {
    fs.writeFileSync(f, next);
  }
}

if (missing.length > 0 || stale > 0) {
  console.log(
    `phone layout: ${missing.length} of the ${used.size} classes it names are gone upstream, ${stale} of its ${copies} copied parts are out of date`,
  );
  process.exit(1);
}
console.log(
  `phone layout: all ${used.size} of upstream's classes it names are there, its ${copies} copied parts up to date`,
);
