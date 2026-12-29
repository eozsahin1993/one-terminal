// Runs the install.sh that pack.mjs made as a person would, from a stand-in for GitHub.
//
//   node packaging/try-install.mjs <out>
//
// Each time with a throwaway home. Two things of the script are stand-ins: its `curl` has the real one
// ask a server on this machine instead of GitHub, and Homebrew's folders are others, as this machine
// may have a `one` in the real ones.
import assert from "node:assert/strict";
import { execFileSync, spawnSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import * as fs from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { command } from "./readme.mjs";

const github = join(process.argv[2], "github");
const temp = fs.realpathSync(fs.mkdtempSync(join(tmpdir(), "one-install-")));
const brew = join(temp, "homebrew/bin");
const real = "/opt/homebrew/bin /usr/local/bin";
const released = fs.readFileSync(join(github, "install.sh"), "utf8");
assert.ok(released.includes(real));
const script = released.replace(real, `'${brew}'`);
const [archive] = fs.readdirSync(github).filter((name) => name.endsWith(".tar.gz"));
const [, version] = archive.match(/^one-terminal-(\d.*)-(?:aarch64|x86_64)-/);
const repository = script.match(/^repository=(.*)$/m)[1];
const chip = process.arch === "arm64" ? "aarch64" : "x86_64";
const program = (number) => `one-terminal-${number}-${chip}-apple-darwin.tar.gz`;

const write = (file, text, mode = 0o644) => {
  fs.mkdirSync(join(file, ".."), { recursive: true });
  fs.writeFileSync(file, text, { mode });
};

/** What GitHub has: this release, an older one, one with a file that was changed on its way. */
const files = new Map();
const release = (number, file, sums) => {
  files.set(`v${number}/${program(number)}`, file);
  files.set(`v${number}/SHA256SUMS`, sums);
};
release(version, fs.readFileSync(join(github, program(version))), fs.readFileSync(join(github, "SHA256SUMS")));
const old = (number) => {
  const folder = join(temp, number);
  write(join(folder, "one"), `#!/bin/sh\necho one ${number}\n`, 0o755);
  write(join(folder, "LICENSES/old"), "");
  return execFileSync("tar", ["-czf", "-", "-C", folder, "."]);
};
const sum = (file) => createHash("sha256").update(file).digest("hex");
release("0.0.1", old("0.0.1"), "");
files.set("v0.0.1/SHA256SUMS", `${sum(files.get(`v0.0.1/${program("0.0.1")}`))}  ${program("0.0.1")}\n`);
release("0.0.2", old("0.0.2"), `${"0".repeat(64)}  ${program("0.0.2")}\n`);
// One to try before a first release, as docs/release.md has it
release("0.0.3-rc.1", old("0.0.3-rc.1"), "");
files.set("v0.0.3-rc.1/SHA256SUMS", `${sum(files.get(`v0.0.3-rc.1/${program("0.0.3-rc.1")}`))}  ${program("0.0.3-rc.1")}\n`);

/** The version that GitHub shows as the latest. */
let latest = version;
const path = new URL(repository).pathname;
const asked = [];
const server = createServer((request, response) => {
  asked.push(request.url);
  if (request.url === `${path}/releases/latest/download/install.sh`) {
    return response.end(script.replace(`:-${version}}`, `:-${latest}}`));
  }
  // GitHub sends people on to another address too.
  if (request.url.startsWith(`${path}/releases/download/`)) {
    const file = request.url.slice(`${path}/releases/download/`.length);
    return files.has(file) ? response.writeHead(302, { location: `/files/${file}` }).end() : response.writeHead(404).end();
  }
  response.end(files.get(request.url.replace("/files/", "")));
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));

const curl = `#!/bin/bash
args=()
for arg; do
  arg=\${arg/#https:\\/\\/github.com/http://127.0.0.1:${server.address().port}}
  [[ $arg == =https ]] && arg="=http"
  args+=("$arg")
done
exec /usr/bin/curl "\${args[@]}"
`;

let homes = 0;
/** A new Mac. `run` pipes the script into a shell, as `curl ... | sh` does. */
function machine() {
  const root = join(temp, `machine-${homes++}`);
  const home = join(root, "home dir");
  write(join(home, ".zshrc"), "# mine\n");
  write(join(root, "bin/curl"), curl, 0o755);
  const one = join(home, ".local/bin/one");
  const run = (args = [], { text = script, shell = "/bin/sh", first = "" } = {}) =>
    new Promise((done) => {
      const PATH = `${first}${join(root, "bin")}:/usr/bin:/bin:/usr/sbin:/sbin`;
      const child = spawn(shell, ["-s", "--", ...args], { env: { HOME: home, PATH, SHELL: "/bin/zsh", TMPDIR: root }, cwd: home });
      let said = "";
      child.stdout.on("data", (data) => (said += data));
      child.stderr.on("data", (data) => (said += data));
      child.on("close", (code) => done({ code, said }));
      child.stdin.on("error", () => {});
      child.stdin.end(text);
    });
  /** A line of the README, typed into the shell of a Mac. */
  const type = (line) =>
    new Promise((done) => {
      const env = { HOME: home, PATH: `${join(root, "bin")}:/usr/bin:/bin:/usr/sbin:/sbin`, SHELL: "/bin/zsh", TMPDIR: root };
      // `one` looks for Homebrew there, and asks nobody without a terminal.
      const child = spawn("/bin/zsh", ["-f", "-c", line], { env: { ...env, HOMEBREW_PREFIX: join(temp, "none") }, cwd: home });
      let said = "";
      child.stdout.on("data", (data) => (said += data));
      child.stderr.on("data", (data) => (said += data));
      child.on("close", (code) => done({ code, said }));
      child.stdin.end();
    });
  const has = () => fs.readdirSync(home, { recursive: true }).map(String).sort();
  const says = () => spawnSync(one, ["--version"], { encoding: "utf8" }).stdout;
  const left = () => fs.readdirSync(root).filter((name) => name.startsWith("tmp."));
  return { root, home, one, run, type, has, says, left };
}

try {
  for (const shell of ["/bin/sh", "/bin/dash", "/bin/bash"]) {
    const mac = machine();
    const { code, said } = await mac.run([], { shell });
    assert.equal(code, 0, said);
    assert.equal(mac.says(), `one ${version}\n`);
    assert.match(said, /Add this line to ~\/\.zshrc/);
    assert.ok(said.endsWith("\nNext: ~/.local/bin/one init\n"), said);
    assert.equal(fs.readFileSync(join(mac.home, ".zshrc"), "utf8"), "# mine\n");
    const installed = join(mac.home, ".local/share/one/installed");
    for (const file of ["LICENSE", "themes/LICENSES.md", "defaults/LICENSES.md", "rust/COPYRIGHT-library.html.gz"]) {
      assert.ok(fs.existsSync(join(installed, "LICENSES", file)), file);
    }
    assert.deepEqual(mac.left(), []);
    if (shell === "/bin/sh") console.log(`$ curl ... | sh\n${said}`);
  }

  {
    // An older version, then again without one: that updates. It can go back too.
    const mac = machine();
    assert.equal((await mac.run(["v0.0.1"])).code, 0);
    assert.equal(mac.says(), "one 0.0.1\n");
    const first = `${join(mac.home, ".local/bin")}:`;
    const { code, said } = await mac.run([], { first });
    assert.equal(code, 0, said);
    assert.equal(mac.says(), `one ${version}\n`);
    assert.ok(said.endsWith("\nNext: one init\n") && !said.includes("Add this"), said);
    assert.ok(!fs.existsSync(join(mac.home, ".local/share/one/installed/LICENSES/old")));
    // Its own folder, by other names
    fs.symlinkSync(join(mac.home, ".local/bin"), join(mac.root, "link"));
    for (const name of [`${join(mac.home, ".local/bin")}/`, join(mac.root, "link")]) {
      assert.equal((await mac.run([], { first: `${name}:` })).code, 0, name);
    }
    assert.equal((await mac.run(["0.0.3-rc.1"])).code, 0);
    assert.equal(mac.says(), "one 0.0.3-rc.1\n");
    assert.equal((await mac.run(["0.0.1"])).code, 0);
    assert.equal(mac.says(), "one 0.0.1\n");

    // What fails leaves the one that is there.
    const before = mac.has();
    for (const [args, why] of [
      [["0.0.2"], /isn't what its checksum says/],
      [["9.9.9"], /couldn't get/],
      [["../1"], /a version is written like/],
    ]) {
      const { code, said } = await mac.run(args);
      assert.equal(code, 1, said);
      assert.match(said, why);
      assert.match(said, /Nothing was changed/);
    }
    assert.deepEqual(mac.has(), before);
    assert.equal(mac.says(), "one 0.0.1\n");
    assert.deepEqual(mac.left(), []);
  }

  {
    // As the README says it: install, the same line again to update, and remove.
    const mac = machine();
    const before = mac.has();
    // `one init` stops before it needs them. If it ever doesn't, these aren't the real ones, which don't go by HOME.
    for (const name of ["defaults", "open", "osascript"]) write(join(mac.root, "bin", name), "#!/bin/sh\nexit 9\n", 0o755);
    const line = command(/^curl .*install\.sh/);
    latest = "0.0.1";
    const { code, said } = await mac.type(line);
    assert.equal(code, 0, said);
    assert.equal(mac.says(), "one 0.0.1\n");
    latest = version;
    assert.match((await mac.type(line)).said, /Next: ~\/\.local\/bin\/one init\n.*Homebrew isn't here/s);
    assert.equal(mac.says(), `one ${version}\n`);
    const removed = await mac.type(command(/^rm .*\.local\/bin\/one/));
    assert.equal(removed.code, 0, removed.said);
    assert.deepEqual(mac.has().filter((file) => !before.includes(file) && /installed|bin\/one/.test(file)), []);
    assert.equal((await mac.run()).code, 0);
  }

  // One that didn't come from here
  for (const [target, why] of [
    ["../lib/node_modules/@x/one-terminal/one.js", `from npm, at .*: ${command(/^npm install -g .*@latest$/)}\n`],
    ["../Cellar/one-terminal/0.1.0/bin/one", `from Homebrew, at .*: ${command(/^brew .*upgrade/)}\n`],
    ["mine", /another program called one/],
  ]) {
    for (const own of [true, false]) {
      const mac = machine();
      const folder = own ? join(mac.home, ".local/bin") : join(mac.root, "other/bin");
      write(join(folder, target), "#!/bin/sh\n", 0o755);
      fs.mkdirSync(folder, { recursive: true });
      fs.symlinkSync(target, join(folder, "one"));
      const before = mac.has();
      const { code, said } = await mac.run([], { first: own ? "" : `${folder}:` });
      assert.equal(code, 1, said);
      assert.match(said, new RegExp(why));
      assert.deepEqual(mac.has(), before);
    }
  }
  {
    // Homebrew that isn't on the PATH yet
    write(join(brew, "../Cellar/one"), "#!/bin/sh\n", 0o755);
    fs.mkdirSync(brew);
    fs.symlinkSync("../Cellar/one", join(brew, "one"));
    const mac = machine();
    assert.match((await mac.run()).said, /from Homebrew/);
    assert.ok(!fs.existsSync(mac.one));
    fs.rmSync(brew, { recursive: true });
  }
  {
    const mac = machine();
    write(mac.one, "#!/bin/sh\necho mine\n", 0o755);
    assert.match((await mac.run()).said, /another program called one/);
    assert.equal(mac.says(), "mine\n");
    // A folder, or a file that can't be read, where there was one of ours before
    write(join(mac.home, ".local/share/one/installed/sums"), `${sum("x")}\n`);
    fs.chmodSync(mac.one, 0o000);
    assert.match((await mac.run()).said, /another program called one/);
    fs.rmSync(mac.one);
    fs.mkdirSync(mac.one);
    assert.match((await mac.run()).said, /another program called one/);
    assert.deepEqual(fs.readdirSync(mac.one), []);
  }

  {
    // The chip, also in a shell that runs as an Intel program
    for (const [silicon, wanted] of [["1", "aarch64"], ["0", "x86_64"]]) {
      const mac = machine();
      write(join(mac.root, "bin/uname"), "#!/bin/sh\n[ $1 = -m ] && echo x86_64 || echo Darwin\n", 0o755);
      write(join(mac.root, "bin/sysctl"), `#!/bin/sh\necho ${silicon}\n`, 0o755);
      asked.length = 0;
      await mac.run();
      assert.equal(basename(asked[0]), `one-terminal-${version}-${wanted}-apple-darwin.tar.gz`);
    }
  }

  {
    // Cut off anywhere: at each line, and at each letter of the last ones
    const mac = machine();
    const before = mac.has();
    asked.length = 0;
    const whole = script.trimEnd().length;
    const cuts = new Set([...script.matchAll(/\n/g)].map(({ index }) => index).filter((index) => index < whole));
    for (let at = whole - 60; at < whole; at++) cuts.add(at);
    const each = [...cuts];
    while (each.length) await Promise.all(each.splice(0, 8).map((at) => mac.run([], { text: script.slice(0, at) })));
    assert.deepEqual(asked, []);
    assert.deepEqual(mac.has(), before);
  }
  console.log("install.sh: installs, updates, and stops where it should");
} finally {
  server.close();
  fs.rmSync(temp, { recursive: true });
}
