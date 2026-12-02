const { createRequire } = require('node:module');
const fs = require('node:fs/promises');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const fromWeb = createRequire(path.join(root, 'apps/web/package.json'));
const fromNext = createRequire(fromWeb.resolve('next/package.json'));
const sharp = fromNext('sharp');

async function main() {
  const branding = path.join(root, 'assets/branding');
  const cover = path.join(branding, 'github-cover.svg');
  await sharp(cover).png().toFile(path.join(branding, 'github-cover.png'));
  await sharp(cover).resize(1280, 640).png().toFile(path.join(branding, 'social-preview.png'));
  await fs.access(path.join(root, 'docs/images/usb-routing.svg'));
  console.log('Rendered documentation cover and social preview from repository SVG.');
}

main().catch((error) => { console.error(error); process.exitCode = 1; });
