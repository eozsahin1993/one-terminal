// The commands that people are told to type, word for word, so that the tests run those. They are in
// README.md, or before the first release in docs/release.md, which has what goes there.
import { readFileSync } from "node:fs";

const texts = ["README.md", "docs/release.md"].map((file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8"));

/** The one command there that matches. */
export function command(pattern) {
  for (const text of texts) {
    const blocks = [...text.matchAll(/```sh\n([\s\S]*?)```/g)].flatMap(([, block]) => block.split("\n"));
    const inline = [...text.matchAll(/`([^`\n]+)`/g)].map(([, code]) => code);
    const found = new Set([...blocks, ...inline].filter((each) => pattern.test(each)));
    if (found.size > 1) throw new Error(`the README has more than one ${pattern}: ${[...found].join(", ")}`);
    if (found.size) return [...found][0];
  }
  throw new Error(`the README doesn't say ${pattern}`);
}
