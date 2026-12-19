#!/usr/bin/env node
// Lanza My Guitar Home como proceso independiente de la terminal.
// Uso:
//   node scripts/app.mjs                 # compila (debug standalone) y lanza
//   node scripts/app.mjs --no-build      # lanza el binario ya compilado
//   node scripts/app.mjs --install-desktop  # además crea acceso directo en Linux
import { spawn, spawnSync } from 'node:child_process';
import { closeSync, existsSync, mkdirSync, openSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const flags = new Set(process.argv.slice(2));
const shouldBuild = !flags.has('--no-build');
const installDesktop = flags.has('--install-desktop');

const env = { ...process.env };
const cargoBin = path.join(homedir(), '.cargo', 'bin');
if (existsSync(cargoBin)) {
  env.PATH = `${cargoBin}${path.delimiter}${env.PATH ?? ''}`;
}

if (shouldBuild) {
  const npmCmd = process.platform === 'win32' ? 'npm.cmd' : 'npm';
  const res = spawnSync(
    npmCmd,
    ['run', 'tauri', 'build', '--', '--debug', '--no-bundle'],
    { cwd: root, stdio: 'inherit', env },
  );
  if (res.error) {
    console.error(`No se pudo ejecutar la compilación: ${res.error.message}`);
    process.exit(1);
  }
  if (res.status !== 0) process.exit(res.status ?? 1);
}

const exeName = process.platform === 'win32' ? 'my-guitar-home.exe' : 'my-guitar-home';
const bin = path.join(root, 'target', 'debug', exeName);
if (!existsSync(bin)) {
  console.error(`No se encontró el ejecutable ${bin}. Ejecuta el comando sin --no-build.`);
  process.exit(1);
}

if (installDesktop) {
  if (process.platform !== 'linux') {
    console.log('El acceso directo de escritorio solo se instala en Linux.');
  } else {
    const appsDir = path.join(homedir(), '.local', 'share', 'applications');
    mkdirSync(appsDir, { recursive: true });
    const icon = path.join(root, 'src-tauri', 'icons', '128x128.png');
    const desktop = [
      '[Desktop Entry]',
      'Type=Application',
      'Version=1.0',
      'Name=My Guitar Home',
      'Comment=Aprende tabs y toca encima',
      `Exec="${bin}"`,
      `Path=${root}`,
      `Icon=${icon}`,
      'Terminal=false',
      'Categories=AudioVideo;Audio;Music;',
      'StartupNotify=true',
      '',
    ].join('\n');
    const target = path.join(appsDir, 'my-guitar-home.desktop');
    writeFileSync(target, desktop, { mode: 0o644 });
    spawnSync('update-desktop-database', [appsDir], { stdio: 'ignore' });
    console.log(`Acceso directo creado: ${target}`);
    console.log('Ya puedes abrir My Guitar Home desde el lanzador de aplicaciones sin usar la terminal.');
  }
}

const logPath = path.join(tmpdir(), 'my-guitar-home.log');
const logFd = openSync(logPath, 'a');
const child = spawn(bin, [], {
  cwd: root,
  detached: true,
  stdio: ['ignore', logFd, logFd],
  env,
});
closeSync(logFd);
child.unref();

if (child.pid) {
  console.log(`My Guitar Home iniciada (PID ${child.pid}). Ya puedes cerrar o minimizar esta terminal.`);
  console.log(`Registro de la sesión: ${logPath}`);
} else {
  console.error('No se pudo iniciar My Guitar Home.');
  process.exit(1);
}
