import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const nsisDir = path.join(root, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
const debDir = path.join(root, 'src-tauri', 'target', 'release', 'bundle', 'deb');

const winOutDir = path.join(root, 'downloads', 'windows');
const linuxOutDir = path.join(root, 'downloads', 'ubuntu');
fs.mkdirSync(winOutDir, { recursive: true });
fs.mkdirSync(linuxOutDir, { recursive: true });

let copied = 0;

if (fs.existsSync(nsisDir)) {
  const exe = fs.readdirSync(nsisDir).find((f) => f.endsWith('.exe') && !f.includes('blockmap'));
  if (exe) {
    const dest = path.join(winOutDir, 'CrackIt-setup.exe');
    fs.copyFileSync(path.join(nsisDir, exe), dest);
    console.log(`Copied Windows installer -> ${path.relative(root, dest)}`);
    copied += 1;
  }
}

if (fs.existsSync(debDir)) {
  const deb = fs.readdirSync(debDir).find((f) => f.endsWith('.deb'));
  if (deb) {
    const dest = path.join(linuxOutDir, 'CrackIt-amd64.deb');
    fs.copyFileSync(path.join(debDir, deb), dest);
    console.log(`Copied Ubuntu package -> ${path.relative(root, dest)}`);
    copied += 1;
  }
}

if (copied === 0) {
  console.log('No built installers found yet. Run npm run tauri:build:win or npm run tauri:build:linux first.');
}
