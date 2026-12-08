import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);

if (process.platform === 'win32') {
  const script = path.join(__dirname, 'setup-windows.ps1');
  const psArgs = ['-ExecutionPolicy', 'Bypass', '-File', script];
  if (args.includes('--build')) psArgs.push('-Build');
  else if (args.includes('--dev') || args.includes('--run')) psArgs.push('-Run');

  const res = spawnSync('powershell.exe', psArgs, { stdio: 'inherit' });
  process.exit(res.status ?? 1);
} else if (process.platform === 'linux') {
  const script = path.join(__dirname, 'setup-linux.sh');
  const res = spawnSync('bash', [script, ...args], { stdio: 'inherit' });
  process.exit(res.status ?? 1);
} else {
  console.error(`Unsupported setup platform: ${process.platform}. Use Windows or Linux Ubuntu.`);
  process.exit(1);
}
