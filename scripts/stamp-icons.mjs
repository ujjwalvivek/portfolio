// Adds the icon sheet's hash to its address in the built pages and scripts (/icons.svg?v=<hash>#id).
// The sheet is cached for a week, here and at Cloudflare's edge; a changed sheet has to be a new address or the new icons stay blank.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";

const v = createHash("sha256").update(readFileSync("public/icons.svg")).digest("hex").slice(0, 8);
let files = 0;
for (const f of readdirSync("public", { recursive: true })) {
  if (!/\.(html|js)$/.test(f)) continue;
  const path = `public/${f}`, src = readFileSync(path, "utf8");
  const out = src.replace(/\/icons\.svg(?=[#"'`])/g, `/icons.svg?v=${v}`);
  if (out !== src) { writeFileSync(path, out); files++; }
}
if (!files) throw new Error("stamp-icons: no page refers to /icons.svg");
console.log(`icons.svg?v=${v} in ${files} files`);
