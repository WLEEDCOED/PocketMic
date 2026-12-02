const { createRequire } = require("node:module");
const fs = require("node:fs/promises");
const path = require("node:path");

const root = path.resolve(__dirname, "..");
const fromWeb = createRequire(path.join(root, "apps/web/package.json"));
const fromNext = createRequire(fromWeb.resolve("next/package.json"));
const sharp = fromNext("sharp");

async function main() {
  const source = path.join(root, "assets/branding/pocketmic.svg");
  const icons = path.join(root, "apps/desktop/src-tauri/icons");
  await fs.mkdir(icons, { recursive: true });
  const sizes = [16, 32, 48, 128, 256];
  const png = await Promise.all(sizes.map((size) => sharp(source, { density: 300 }).resize(size, size).ensureAlpha().png().toBuffer()));
  for (const size of [32, 128]) await fs.writeFile(path.join(icons, size + "x" + size + ".png"), png[sizes.indexOf(size)]);
  const header = Buffer.alloc(6 + 16 * sizes.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  let offset = header.length;
  for (const [i, size] of sizes.entries()) {
    const index = 6 + 16 * i;
    header[index] = header[index + 1] = size % 256;
    header.writeUInt16LE(1, index + 4);
    header.writeUInt16LE(32, index + 6);
    header.writeUInt32LE(png[i].length, index + 8);
    header.writeUInt32LE(offset, index + 12);
    offset += png[i].length;
  }
  const ico = Buffer.concat([header, ...png]);
  await fs.writeFile(path.join(icons, "icon.ico"), ico);
  await fs.writeFile(path.join(root, "apps/web/public/favicon.ico"), ico);
  await sharp(path.join(root, "assets/branding/social-preview.svg")).png().toFile(path.join(root, "assets/branding/social-preview.png"));
}
main().catch((error) => { console.error(error); process.exitCode = 1; });
