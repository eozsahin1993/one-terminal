// Installs the npm packages that pack.mjs made with the README's commands, runs `one` from there, updates and removes it.
//
//   node packaging/try.mjs <out>
//
// All in a throwaway folder, with a throwaway home and a stand-in for npm's registry on this
// machine: nothing is asked of the real one. Install scripts are off.
import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import * as fs from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { command } from "./readme.mjs";

const temp = fs.mkdtempSync(join(tmpdir(), "one-try-"));
/** By name, and then by version: this one, and the same as an older one. */
const packages = new Map();
const OLD = "0.0.1";
const folder = join(process.argv[2], "npm");
const read = (file) => {
  const about = JSON.parse(execFileSync("tar", ["-xzOf", file, "package/package.json"]));
  if (!packages.has(about.name)) packages.set(about.name, new Map());
  packages.get(about.name).set(about.version, { about, tarball: fs.readFileSync(file) });
  return about;
};
for (const file of fs.readdirSync(folder)) {
  const about = read(join(folder, file));
  const work = join(temp, "old", file);
  fs.mkdirSync(work, { recursive: true });
  execFileSync("tar", ["-xzf", join(folder, file), "-C", work]);
  const needs = Object.keys(about.optionalDependencies ?? {}).map((name) => [name, OLD]);
  const old = { ...about, version: OLD, ...(needs.length && { optionalDependencies: Object.fromEntries(needs) }) };
  fs.writeFileSync(join(work, "package/package.json"), JSON.stringify(old));
  execFileSync("tar", ["-czf", `${work}.tgz`, "-C", work, "package"]);
  read(`${work}.tgz`);
}
const all = [...packages.values()].flatMap((versions) => [...versions.values()]).map(({ about }) => about);
const main = all.find(({ bin, version }) => bin && version !== OLD);
let latest = main.version;

const asked = [];
const registry = createServer((request, response) => {
  const path = decodeURIComponent(request.url.slice(1));
  asked.push(path);
  const [name, file] = path.split("/-/");
  const found = packages.get(name);
  if (!found) return response.writeHead(404).end("{}");
  if (file) return response.end(found.get(file.replace(/\.tgz$/, "")).tarball);
  const versions = [...found.values()].map(({ about, tarball }) => {
    const integrity = `sha512-${createHash("sha512").update(tarball).digest("base64")}`;
    const address = `http://127.0.0.1:${registry.address().port}/${name}/-/${about.version}.tgz`;
    return [about.version, { ...about, dist: { integrity, tarball: address } }];
  });
  response.setHeader("content-type", "application/json");
  response.end(
    JSON.stringify({
      name,
      "dist-tags": { latest },
      versions: Object.fromEntries(versions),
    }),
  );
});
await new Promise((ready) => registry.listen(0, "127.0.0.1", ready));

const home = join(temp, "home");
fs.mkdirSync(home);
const prefix = join(temp, "npm");
const env = { PATH: process.env.PATH, HOME: home, HOMEBREW_PREFIX: join(temp, "homebrew") };
// npm's settings, so that its commands can be those of the README, word for word
fs.writeFileSync(
  join(home, ".npmrc"),
  `prefix=${prefix}\nregistry=http://127.0.0.1:${registry.address().port}\nignore-scripts=true\naudit=false\nfund=false\nupdate-notifier=false\n`,
);
const run = (program, ...args) => promisify(execFile)(program, args, { env, cwd: home });
const type = (line) => run("/bin/sh", "-c", line);
const install = command(/^npm install -g .*one-terminal$/);
const update = command(/^npm install -g .*@latest$/);
try {
  await type(install);
  const fits = `${main.name}-${process.platform}-${process.arch}`;
  const got = asked.filter((path) => path.includes("/-/")).map((path) => path.split("/-/")[0]);
  assert.deepEqual(got.sort(), [main.name, fits].sort(), "npm gets one program, not all");

  const one = join(prefix, "bin/one");
  assert.equal((await run(one, "--version")).stdout, `one ${main.version}\n`);
  // Only commands that change nothing: with a theme's name, `one theme` would reach the real Terminal.
  for (const asks of ["status", "theme"]) {
    const { stdout } = await run(one, asks);
    assert.notEqual(stdout, "");
    console.log(`$ one ${asks}\n${stdout}`);
  }
  // What the program says about itself has to come through the launcher.
  await assert.rejects(run(one, "nonsense"), { code: 2 });
  const modules = join(prefix, "lib/node_modules", main.name);
  const [program] = fs.globSync(`${modules}/**/${fits}/one`);
  for (const file of ["LICENSE", "themes/LICENSES.md", "defaults/LICENSES.md", "rust/COPYRIGHT-library.html.gz"]) {
    assert.ok(fs.existsSync(join(program, "../LICENSES", file)), file);
  }
  fs.rmSync(join(program, ".."), { recursive: true });
  await assert.rejects(run(one, "status"), { code: 1, stderr: /isn't installed/ });

  // Remove it, get an older one, and update that. The program in both is the same, so ask npm which it is.
  const remove = command(/^npm uninstall -g /);
  await type(remove);
  assert.ok(!fs.existsSync(one) && !fs.existsSync(modules));
  const has = () => [main.name, fits].map((name) => {
    const [file] = fs.globSync(`${prefix}/lib/node_modules/**/${name}/package.json`);
    return JSON.parse(fs.readFileSync(file, "utf8")).version;
  });
  latest = OLD;
  await type(install);
  assert.deepEqual(has(), [OLD, OLD]);
  latest = main.version;
  await type(update);
  assert.deepEqual(has(), [latest, latest]);
  assert.equal((await run(one, "--version")).stdout, `one ${main.version}\n`);
  console.log(`${main.name} ${main.version}: installed from the files, and it runs`);
} finally {
  registry.close();
  fs.rmSync(temp, { recursive: true });
}
