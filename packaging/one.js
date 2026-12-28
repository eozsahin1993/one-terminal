#!/usr/bin/env node
// Runs the ready-built program for this system. npm has put it beside this package: it installs
// only the one of the optional packages that fits.
const { spawnSync } = require("node:child_process");
const { constants } = require("node:os");

const name = `${require("./package.json").name}-${process.platform}-${process.arch}`;
let program;
try {
  program = require.resolve(`${name}/one`);
} catch {
  console.error(
    `one: ${name} isn't installed. Either there is no one for this system yet, ` +
      "or npm was told to leave out optional packages (--omit=optional)",
  );
  process.exit(1);
}

const { status, signal, error } = spawnSync(program, process.argv.slice(2), { stdio: "inherit" });
if (error) {
  console.error(`one: ${error.message}`);
  process.exit(1);
}
// Stopped by a signal, such as Ctrl-C: what a shell would say then.
process.exit(signal ? 128 + constants.signals[signal] : status);
