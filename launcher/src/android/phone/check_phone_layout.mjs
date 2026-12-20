// check_phone_layout.mjs - reports each of upstream's CSS module classes that the phone layout (this folder) names and
// upstream no longer has (README.md beside this file). A rename upstream makes no build or type error: the phone rule
// just stops applying, or a PageSlot shows nothing. This finds it before a release.
//
//   node src/android/phone/check_phone_layout.mjs        (in launcher/; exits 1 when a class is missing)
//
// The names are the Android bundle's ("<file>__<class>", or "<folder>_<file>__<class>" for a file name two modules
// share: webpack.config.android.ts). Read from phone.css's selectors and the wrappers' quoted strings, comments left out.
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

// Upstream's classes as the Android bundle names them: the same rule as webpack.config.android.ts.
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
console.log(
  missing.length === 0
    ? `phone layout: all ${used.size} of upstream's classes it names are there`
    : `phone layout: ${missing.length} of the ${used.size} classes it names are gone upstream`,
);
process.exit(missing.length === 0 ? 0 : 1);
