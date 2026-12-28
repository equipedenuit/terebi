#!/usr/bin/env node
// Copies Hachidori's popup renderer (render/, GPL-3.0-or-later, as Telly) and
// what it needs out of the prepared extension into static/hachidori/, so the
// Linux build, where WebKitGTK can't load the extension, draws its lookups
// with Hachidori's own popup (src/lib/player/HachidoriPopup.svelte).
//
//   npm run prepare:hachidori && node scripts/copy-hachidori-render.mjs
import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "src-tauri", "extensions", "hachidori");
const to = join(root, "static", "hachidori");
const FILES = [
  "vendor/languages/registry.js",
  "vendor/themes/index.json",
  "reader-options.js",
  "external-links.js",
  "language-text.js",
  "theme-host.js",
  "render/glossary.js",
  "render/popup.js",
  "render/reader.css",
  "render/ATTRIBUTION.md",
  "content.css",
  "icons.css",
  "LICENSE",
];
if (!existsSync(join(from, "manifest.json"))) {
  console.error("Hachidori isn't prepared: run npm run prepare:hachidori first.");
  process.exit(1);
}
rmSync(to, { recursive: true, force: true });
for (const file of FILES) {
  mkdirSync(dirname(join(to, file)), { recursive: true });
  cpSync(join(from, file), join(to, file));
}
console.log(`Hachidori's popup renderer is in ${to}`);
