#!/usr/bin/env node
// Runs the ready-built program for this system. npm has put it beside this package: it installs
// only the one of the optional packages that fits.
const { spawn } = require("node:child_process");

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

const one = spawn(program, process.argv.slice(2), { stdio: "inherit" });
// Stopping this stops the program, which cleans up first: this waits for it, and ends the same way.
const signals = ["SIGHUP", "SIGINT", "SIGQUIT", "SIGTERM"];
for (const signal of signals) process.on(signal, () => one.kill(signal));
one.on("error", (error) => {
  console.error(`one: ${error.message}`);
  process.exit(1);
});
one.on("exit", (code, signal) => {
  if (!signal) process.exit(code);
  for (const each of signals) process.removeAllListeners(each);
  process.kill(process.pid, signal);
});
