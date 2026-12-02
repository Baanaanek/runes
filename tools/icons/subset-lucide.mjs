// Builds assets/fonts/Lucide-Runes.ttf: the Lucide icon font reduced to the
// glyphs that src/icons.rs maps. Run `npm install` once, then `npm run build`
// after adding or changing an icon in the table in src/icons.rs.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import subsetFont from 'subset-font';

const require = createRequire(import.meta.url);
const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');
const lucide = path.dirname(require.resolve('lucide-static/package.json'));
const codepoints = JSON.parse(fs.readFileSync(path.join(lucide, 'font', 'codepoints.json'), 'utf8'));

const source = fs.readFileSync(path.join(root, 'src', 'icons.rs'), 'utf8');
const row = /^\s+(\w+) => "([a-z0-9-]+)", '\\u\{([0-9a-f]+)\}';\r?$/gm;
const chars = [];
let problems = 0;
for (const [, variant, name, hex] of source.matchAll(row)) {
  const expected = codepoints[name];
  if (expected === undefined) {
    console.error(`${variant}: Lucide has no icon "${name}"`);
    problems++;
  } else if (expected !== parseInt(hex, 16)) {
    console.error(`${variant}: "${name}" is U+${expected.toString(16)} in Lucide, not U+${hex}`);
    problems++;
  }
  chars.push(String.fromCodePoint(parseInt(hex, 16)));
}
if (problems > 0 || chars.length === 0) {
  console.error(chars.length === 0 ? 'No icon table found in src/icons.rs' : 'Fix the table first.');
  process.exit(1);
}

// Lucide's ligature table (GSUB) maps icon names to glyphs. Runes addresses
// icons by codepoint, and harfbuzz rejects that table, so it is dropped.
function withoutTables(font, drop) {
  const count = font.readUInt16BE(4);
  const records = [];
  for (let i = 0; i < count; i++) {
    const at = 12 + i * 16;
    const tag = font.toString('latin1', at, at + 4);
    if (!drop.includes(tag)) {
      records.push({
        tag,
        checksum: font.readUInt32BE(at + 4),
        data: font.subarray(font.readUInt32BE(at + 8), font.readUInt32BE(at + 8) + font.readUInt32BE(at + 12)),
      });
    }
  }
  const header = Buffer.alloc(12 + records.length * 16);
  font.copy(header, 0, 0, 4);
  header.writeUInt16BE(records.length, 4);
  let power = 1;
  let log = 0;
  while (power * 2 <= records.length) {
    power *= 2;
    log++;
  }
  header.writeUInt16BE(power * 16, 6);
  header.writeUInt16BE(log, 8);
  header.writeUInt16BE(records.length * 16 - power * 16, 10);
  const parts = [header];
  let offset = header.length;
  records.forEach((record, i) => {
    const at = 12 + i * 16;
    header.write(record.tag, at, 'latin1');
    header.writeUInt32BE(record.checksum, at + 4);
    header.writeUInt32BE(offset, at + 8);
    header.writeUInt32BE(record.data.length, at + 12);
    const padded = Buffer.alloc((record.data.length + 3) & ~3);
    record.data.copy(padded);
    parts.push(padded);
    offset += padded.length;
  });
  return Buffer.concat(parts);
}

const font = withoutTables(fs.readFileSync(path.join(lucide, 'font', 'lucide.ttf')), ['GSUB', 'GPOS']);
const subset = await subsetFont(font, [...new Set(chars)].join(''), {
  targetFormat: 'truetype',
  noLayoutClosure: true,
});
const out = path.join(root, 'assets', 'fonts', 'Lucide-Runes.ttf');
fs.writeFileSync(out, subset);
fs.copyFileSync(path.join(lucide, 'LICENSE'), path.join(root, 'assets', 'fonts', 'Lucide-LICENSE.txt'));
console.log(`${new Set(chars).size} icons, ${subset.length} bytes -> ${path.relative(root, out)}`);
