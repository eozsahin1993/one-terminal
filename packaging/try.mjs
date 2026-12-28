// Installs the npm packages that pack.mjs made as a person would, and runs `one` from there.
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

const packages = new Map();
const folder = join(process.argv[2], "npm");
for (const file of fs.readdirSync(folder)) {
  const tarball = fs.readFileSync(join(folder, file));
  const about = JSON.parse(execFileSync("tar", ["-xzOf", join(folder, file), "package/package.json"]));
  packages.set(about.name, { about, tarball });
}
const main = [...packages.values()].find(({ about }) => about.bin).about;

const asked = [];
const registry = createServer((request, response) => {
  const path = decodeURIComponent(request.url.slice(1));
  asked.push(path);
  const [name, file] = path.split("/-/");
  const found = packages.get(name);
  if (!found) return response.writeHead(404).end("{}");
  if (file) return response.end(found.tarball);
  const { about, tarball } = found;
  const integrity = `sha512-${createHash("sha512").update(tarball).digest("base64")}`;
  const dist = { integrity, tarball: `http://127.0.0.1:${registry.address().port}/${name}/-/one.tgz` };
  response.setHeader("content-type", "application/json");
  response.end(
    JSON.stringify({
      name,
      "dist-tags": { latest: about.version },
      versions: { [about.version]: { ...about, dist } },
    }),
  );
});
await new Promise((ready) => registry.listen(0, "127.0.0.1", ready));

const temp = fs.mkdtempSync(join(tmpdir(), "one-try-"));
const home = join(temp, "home");
fs.mkdirSync(home);
const env = { PATH: process.env.PATH, HOME: home, HOMEBREW_PREFIX: join(temp, "homebrew") };
const run = (program, ...args) => promisify(execFile)(program, args, { env, cwd: home });
try {
  const prefix = join(temp, "npm");
  await run(
    "npm", "install", "--global", "--ignore-scripts", "--no-audit", "--no-fund", "--no-update-notifier",
    "--prefix", prefix, "--registry", `http://127.0.0.1:${registry.address().port}`, main.name,
  );
  const fits = `${main.name}-${process.platform}-${process.arch}`;
  const got = asked.filter((path) => path.includes("/-/")).map((path) => path.split("/-/")[0]);
  assert.deepEqual(got.sort(), [main.name, fits].sort(), "npm gets one program, not all");

  const one = join(prefix, "bin/one");
  assert.equal((await run(one, "--version")).stdout, `one ${main.version}\n`);
  // Only commands that change nothing: with a theme's name, `one theme` would reach the real Terminal.
  for (const command of ["status", "theme"]) {
    const { stdout } = await run(one, command);
    assert.notEqual(stdout, "");
    console.log(`$ one ${command}\n${stdout}`);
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
  console.log(`${main.name} ${main.version}: installed from the files, and it runs`);
} finally {
  registry.close();
  fs.rmSync(temp, { recursive: true });
}
