// Assemble notices from the exact inputs used for the Windows installer.
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, relative } from "node:path";

const run = (bin, args) =>
  execFileSync(bin, args, {
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
  }).trim();
const target = "x86_64-pc-windows-msvc";
const metadata = JSON.parse(
  run("cargo", [
    "metadata",
    "--locked",
    "--format-version",
    "1",
    "--filter-platform",
    target,
  ]),
);
const tree = run("cargo", [
  "tree",
  "--locked",
  "-p",
  "forever-theorycraft",
  "--target",
  target,
  "--edges",
  "normal",
  "--prefix",
  "none",
  "--format",
  "{p}",
]);
const selected = new Set(
  tree.split(/\r?\n/).map((line) => line.split(" ").slice(0, 2).join(" ")),
);
const entries = [];
function licensePaths(root) {
  function contents(dir) {
    return readdirSync(dir, { withFileTypes: true }).flatMap((f) => {
      const file = join(dir, f.name);
      return f.isDirectory() ? contents(file) : [file];
    });
  }
  return readdirSync(root, { withFileTypes: true })
    .filter((f) =>
      /^(?:licen[cs]es?|copying|unlicense|copyright|notice)(?:$|[.-])/i.test(
        f.name,
      ),
    )
    .flatMap((f) =>
      f.isDirectory() ? contents(join(root, f.name)) : [join(root, f.name)],
    );
}
function addPackage(title, root, source, paths) {
  if (!paths.length) throw Error("Missing license text for " + title);
  const notices = [...new Set(paths)]
    .sort()
    .map(
      (path) =>
        relative(root, path).split(/[\\/]/).at(-1) +
        "\n" +
        readFileSync(path, "utf8").trim(),
    );
  entries.push([title, source, ...notices].join("\n\n"));
}
const fallback = {
  "alloc-stdlib": "alloc-stdlib.txt",
  selectors: "MPL-2.0.txt",
  "webview2-com": "webview2-rs.txt",
  "webview2-com-macros": "webview2-rs.txt",
  "webview2-com-sys": "webview2-rs.txt",
};
for (const p of metadata.packages) {
  if (!p.source || !selected.has(p.name + " v" + p.version)) continue;
  const root = dirname(p.manifest_path);
  const paths = licensePaths(root);
  if (p.license_file) paths.push(join(root, p.license_file));
  if (!paths.length && fallback[p.name])
    paths.push(join("notices", fallback[p.name]));
  addPackage(
    p.name + " " + p.version + " (" + (p.license ?? "see text") + ")",
    root,
    "Unmodified source: https://crates.io/api/v1/crates/" +
      p.name +
      "/" +
      p.version +
      "/download",
    paths,
  );
}
for (const name of [
  "react",
  "react-dom",
  "scheduler",
  "@tauri-apps/api",
  "@fontsource/barlow",
  "@fontsource/crimson-text",
]) {
  const root = join("node_modules", name);
  const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  addPackage(
    name + " " + pkg.version,
    root,
    "https://www.npmjs.com/package/" + name + "/v/" + pkg.version,
    licensePaths(root),
  );
}
addPackage(
  "Microsoft WebView2 SDK loader 1.0.3800.47",
  "notices",
  "https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47",
  ["notices/WebView2-LICENSE.txt", "notices/WebView2-NOTICE.txt"],
);
entries.push(
  "The SQLite amalgamation is in the public domain. https://sqlite.org/copyright.html",
);
const observedPack = JSON.parse(readFileSync("data/packs/wowf-warlock-71139.json", "utf8"));
for (const source of observedPack.data.sources) {
  entries.push([source.rights.attribution, source.location, source.revision, source.rights.basis].join("\n"));
}
const dest = "src-tauri/resources";
mkdirSync(dest, { recursive: true });
const stdNotice = join(
  run("rustc", ["--print", "sysroot"]),
  "share",
  "doc",
  "rust",
  "COPYRIGHT-library.html",
);
if (!existsSync(stdNotice))
  throw Error(
    "Pinned Rust distribution is missing its standard library copyright record.",
  );
copyFileSync(stdNotice, join(dest, "Rust-standard-library.html"));
writeFileSync(
  join(dest, "THIRD-PARTY-NOTICES.txt"),
  [
    "Forever Theorycraft third-party notices. Rust standard library attributions accompany this file.",
    ...entries,
  ].join("\n\n" + "=".repeat(72) + "\n\n") + "\n",
);
console.log(
  "Prepared notices for the Windows bundle (" + entries.length + " entries).",
);
