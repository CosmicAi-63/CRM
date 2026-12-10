// Usage: node scripts/set-version.mjs 1.0.1
// Sets the same version in package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json.
import fs from 'node:fs';

const v = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(v || '')) {
  console.error('Usage: node scripts/set-version.mjs X.Y.Z');
  process.exit(1);
}
const json = (f, fn) => {
  const data = JSON.parse(fs.readFileSync(f, 'utf8'));
  fn(data);
  fs.writeFileSync(f, JSON.stringify(data, null, 2) + '\n');
};
json('package.json', (d) => (d.version = v));
json('src-tauri/tauri.conf.json', (d) => (d.version = v));
const cargo = 'src-tauri/Cargo.toml';
fs.writeFileSync(cargo, fs.readFileSync(cargo, 'utf8').replace(/^version = ".*"$/m, `version = "${v}"`));
console.log(`Version set to ${v}. Next: git commit -am "Release v${v}" && git tag v${v} && git push --follow-tags`);
