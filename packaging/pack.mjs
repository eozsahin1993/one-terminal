// Makes all that a release publishes, from programs that are built already. Publishes nothing.
//
//   node packaging/pack.mjs <built> <out> [<tag>]
//
// <built> has a folder for each target in targets.json (without a tag, some will do), with the
// program `one` in it, and Rust's own notices, COPYRIGHT-library.html. <out> gets:
//   npm/     one package per target with the program, and the one that people install
//   github/  one archive per target, for the formula and install.sh, SHA256SUMS, and install.sh
//   brew/    the formula
//
// With a tag it also checks that this may be published. Runs on macOS: it uses its tar.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import * as fs from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const [built, out, tag] = process.argv.slice(2);
if (!built || !out) stop("usage: node packaging/pack.mjs <built> <out> [<tag>]");
if (fs.existsSync(out)) stop(`${out} is there already`);

const all = JSON.parse(fs.readFileSync(join(root, "packaging/targets.json"), "utf8"));
// To try the packages, the program for one system is enough. A release needs all.
const targets = tag ? all : all.filter(({ target }) => fs.existsSync(join(built, target)));
if (!targets.length) stop(`no program in ${built} for a target of packaging/targets.json`);
// The version, the owner and the license are all in Cargo.toml, and only there.
const cargo = JSON.parse(
  run("cargo", ["metadata", "--no-deps", "--locked", "--format-version", "1"], root),
).packages[0];
const { version, description, repository, license } = cargo;
const [owner, project] = new URL(repository).pathname.slice(1).split("/");
const npmName = `@${owner}/${project}`.toLowerCase();

if (tag) {
  if (tag !== `v${version}`) stop(`the tag is ${tag}, but Cargo.toml says ${version}`);
  if (!/^\d+\.\d+\.\d+$/.test(version)) stop(`${version} is only to try: everyone would get it`);
  if (owner === "OWNER") stop("Cargo.toml still has OWNER in `repository`");
  if (fs.readFileSync(join(root, "README.md"), "utf8").includes("OWNER")) stop("README.md still has OWNER in it");
  if (!license || !fs.existsSync(join(root, "LICENSE"))) {
    stop("no license yet: it needs `license` in Cargo.toml, and the file LICENSE");
  }
}

// Homebrew's Rust has only a page of 4 KB there, without the notices. Rustup's has them all, 2.6 MB.
for (const { target } of targets) {
  const { size } = fs.statSync(join(built, target, "COPYRIGHT-library.html"));
  if (size > 1_000_000) continue;
  const short = `Rust's notices for ${target} are only ${size} bytes: build with rustup's Rust`;
  if (tag) stop(short);
  console.error(`pack: not to publish. ${short}`);
}

const work = join(out, "work");
for (const folder of ["npm", "github", "brew"]) fs.mkdirSync(join(out, folder), { recursive: true });

const archives = targets.map(({ target, os, cpu }) => {
  const name = `${npmName}-${os}-${cpu}`;
  const folder = join(work, target);
  fs.mkdirSync(folder, { recursive: true });
  fs.copyFileSync(join(built, target, "one"), join(folder, "one"));
  // GitHub's artifacts lose this.
  fs.chmodSync(join(folder, "one"), 0o755);
  notices(join(built, target, "COPYRIGHT-library.html"), folder);

  const archive = `${project}-${version}-${target}.tar.gz`;
  const nobody = ["--uid", "0", "--gid", "0", "--uname", "", "--gname", ""];
  run("tar", ["--no-mac-metadata", ...nobody, "-czf", resolve(out, "github", archive), "."], folder);

  fs.writeFileSync(join(folder, "README.md"), `The program of ${npmName} for ${os} ${cpu}. Install that one.\n`);
  npmPack(folder, { name, os: [os], cpu: [cpu], files: ["one", "LICENSES"], preferUnplugged: true });
  const sha256 = createHash("sha256").update(fs.readFileSync(join(out, "github", archive))).digest("hex");
  return { name, os, cpu, archive, sha256 };
});
fs.writeFileSync(
  join(out, "github/SHA256SUMS"),
  archives.map(({ sha256, archive }) => `${sha256}  ${archive}\n`).join(""),
);

const install = fs
  .readFileSync(join(root, "packaging/install.sh"), "utf8")
  .replaceAll("REPOSITORY", repository)
  .replaceAll("NPM_NAME", npmName)
  .replaceAll("VERSION", version);
fs.writeFileSync(join(out, "github/install.sh"), install);

const main = join(work, "main");
fs.mkdirSync(main);
fs.copyFileSync(join(root, "packaging/one.js"), join(main, "one.js"));
fs.copyFileSync(join(root, "README.md"), join(main, "README.md"));
ownLicense(main);
npmPack(main, {
  name: npmName,
  bin: { one: "one.js" },
  files: ["one.js"],
  engines: { node: ">=18" },
  optionalDependencies: Object.fromEntries(archives.map(({ name }) => [name, version])),
});

fs.writeFileSync(join(out, "brew", `${project}.rb`), formula());
fs.rmSync(work, { recursive: true });

function npmPack(folder, more) {
  const about = {
    version,
    description,
    license: license ?? "UNLICENSED",
    homepage: repository,
    repository: { type: "git", url: `git+${repository}.git` },
  };
  const { name, ...rest } = more;
  fs.writeFileSync(join(folder, "package.json"), JSON.stringify({ name, ...about, ...rest }, null, 2));
  run("npm", ["pack", "--silent", "--pack-destination", resolve(out, "npm")], folder);
}

/** Whose work is in the program: the themes, the default settings, and Rust's own library. */
function notices(rust, folder) {
  const licenses = join(folder, "LICENSES");
  fs.mkdirSync(join(licenses, "themes"), { recursive: true });
  for (const file of fs.readdirSync(join(root, "themes")).filter((file) => file.startsWith("LICENSE"))) {
    fs.copyFileSync(join(root, "themes", file), join(licenses, "themes", file));
  }
  fs.mkdirSync(join(licenses, "defaults"));
  fs.copyFileSync(join(root, "defaults/share/LICENSES.md"), join(licenses, "defaults/LICENSES.md"));
  fs.mkdirSync(join(licenses, "rust"));
  // 2.6 MB of text, three times the program.
  fs.writeFileSync(join(licenses, "rust", `${basename(rust)}.gz`), gzipSync(fs.readFileSync(rust), { level: 9 }));
  ownLicense(folder);
}

function ownLicense(folder) {
  if (fs.existsSync(join(root, "LICENSE"))) fs.copyFileSync(join(root, "LICENSE"), join(folder, "LICENSE"));
}

function formula() {
  const name = project.split("-").map((word) => word[0].toUpperCase() + word.slice(1)).join("");
  const systems = [...new Set(archives.map(({ os }) => os))].map((os) => {
    const cpus = archives.filter((archive) => archive.os === os).map(
      ({ cpu, archive, sha256 }) => `    on_${{ arm64: "arm", x64: "intel" }[cpu]} do
      url "${repository}/releases/download/v${version}/${archive}"
      sha256 "${sha256}"
    end
`,
    );
    return `  on_${{ darwin: "macos", linux: "linux" }[os]} do\n${cpus.join("\n")}  end\n`;
  });
  return `# Made by packaging/pack.mjs of ${project}: a change here is lost at the next release.
class ${name} < Formula
  desc "${description}"
  homepage "${repository}"
  license ${license ? `"${license}"` : ":cannot_represent"}

${systems.join("\n")}
  def install
    bin.install "one"
    prefix.install "LICENSES"
  end

  test do
    assert_equal "one #{version}\\n", shell_output("#{bin}/one --version")
  end
end
`;
}

function run(program, args, cwd) {
  return execFileSync(program, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
}

function stop(why) {
  console.error(`pack: ${why}`);
  process.exit(1);
}
