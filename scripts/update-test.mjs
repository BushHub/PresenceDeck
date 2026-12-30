// Updates an old build to a new one, as on a user's computer.
//
//   node scripts/update-test.mjs prepare <folder>
//       Writes a throwaway signing key and the build settings of the two
//       test builds (old.json, new.json) into the folder. The test builds
//       look for updates on this computer instead of GitHub.
//
//   node scripts/update-test.mjs run <folder>
//       Installs the old build from <folder>/old and updates it to the one
//       in <folder>/new. First offers a damaged package and a package under
//       a false version number: both must be refused. Replaces the installed
//       app and its settings, so it only runs with CI set.
//
// The old build is version 0.0.1; the new one has the version of
// package.json. In <folder>/new the package lies next to its .sig file.

import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import { homedir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { manifest } from './release.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const PORT = 8765;
const ADDRESS = `http://localhost:${PORT}`;
const OLD_VERSION = '0.0.1';
const NEW_VERSION = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')).version;

const NOTES = {
  ru: '- Проверочная версия: так выглядит список изменений.\n- Вторая строка списка.',
  en: '- Test version: this is how the list of changes looks.\n- The second line of the list.',
};

/** What differs between the systems. */
const SYSTEM = {
  win32: {
    package: { end: '-setup.exe', targets: ['windows-x86_64', 'windows-x86_64-nsis'] },
    bundles: ['nsis'],
    data: () => join(process.env.APPDATA, 'PresenceDeck'),
    exe: () => join(process.env.LOCALAPPDATA, 'PresenceDeck', 'presencedeck.exe'),
    install: (file) => run(file, ['/S']),
    version() {
      const command = `(Get-Item '${this.exe()}').VersionInfo.ProductVersion`;
      return run('powershell', ['-NoProfile', '-Command', command]).trim();
    },
    stop: () => spawnSync('taskkill', ['/IM', 'presencedeck.exe', '/F', '/T']),
  },
  darwin: {
    package: { end: '.app.tar.gz', targets: ['darwin-aarch64-app', 'darwin-x86_64-app'] },
    bundles: ['app'],
    data: () => join(homedir(), 'Library/Application Support/PresenceDeck'),
    app: () => join(homedir(), 'Applications/PresenceDeck.app'),
    exe() {
      return join(this.app(), 'Contents/MacOS/presencedeck');
    },
    install(file) {
      mkdirSync(join(homedir(), 'Applications'), { recursive: true });
      rmSync(this.app(), { recursive: true, force: true });
      run('tar', ['-xzf', file, '-C', join(homedir(), 'Applications')]);
    },
    version() {
      const plist = join(this.app(), 'Contents/Info.plist');
      return run('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', plist]).trim();
    },
    stop: () => spawnSync('pkill', ['-x', 'presencedeck']),
  },
  linux: {
    package: { end: '.AppImage', targets: ['linux-x86_64-appimage'] },
    bundles: ['appimage'],
    data: () => join(process.env.XDG_CONFIG_HOME ?? join(homedir(), '.config'), 'PresenceDeck'),
    exe: () => join(homedir(), 'PresenceDeck-test.AppImage'),
    install(file) {
      copyFileSync(file, this.exe());
      chmodSync(this.exe(), 0o755);
      this.old = hash(file);
    },
    // An AppImage does not tell its version from outside.
    version() {
      return hash(this.exe()) === this.old ? OLD_VERSION : NEW_VERSION;
    },
    stop: () => spawnSync('pkill', ['-x', 'presencedeck']),
  },
}[process.platform];

function hash(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}

function run(program, args) {
  const result = spawnSync(program, args, { encoding: 'utf8' });
  if (result.error || result.status !== 0) {
    throw new Error(`${program} failed: ${result.error ?? result.stderr}`);
  }
  return result.stdout;
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function until(what, seconds, test) {
  for (let left = seconds * 4; left > 0; left -= 1) {
    if (test()) {
      return;
    }
    await sleep(250);
  }
  throw new Error(`waited ${seconds} s: ${what}`);
}

function prepare(folder) {
  mkdirSync(folder, { recursive: true });
  const key = join(folder, 'test.key');
  const cli = join(ROOT, 'node_modules/@tauri-apps/cli/tauri.js');
  run(process.execPath, [cli, 'signer', 'generate', '--ci', '--force', '-p', '', '-w', key]);
  const config = {
    bundle: { createUpdaterArtifacts: true, targets: SYSTEM.bundles },
    plugins: {
      updater: {
        pubkey: readFileSync(`${key}.pub`, 'utf8').trim(),
        endpoints: [`${ADDRESS}/latest.json`],
        dangerousInsecureTransportProtocol: true,
      },
    },
  };
  writeFileSync(join(folder, 'new.json'), JSON.stringify(config));
  writeFileSync(join(folder, 'old.json'), JSON.stringify({ ...config, version: OLD_VERSION }));
}

/** Release data for the package in <folder>/new. */
function release(folder) {
  const config = JSON.parse(readFileSync(join(folder, 'new.json'), 'utf8'));
  return manifest({
    folder: join(folder, 'new'),
    version: NEW_VERSION,
    pubkey: config.plugins.updater.pubkey,
    notes: NOTES,
    url: (name) => `${ADDRESS}/${encodeURIComponent(name)}`,
    needed: [SYSTEM.package],
  });
}

async function runTest(folder) {
  if (!process.env.CI) {
    throw new Error('this replaces the installed app and its settings; set CI to run it anyway');
  }
  const find = (part) => {
    const name = readdirSync(join(folder, part)).find((file) => file.endsWith(SYSTEM.package.end));
    return join(folder, part, name ?? `*${SYSTEM.package.end}`);
  };
  const good = release(folder);
  writeFileSync(join(folder, 'new', 'latest.json'), JSON.stringify(good, null, 2));
  const packageFile = find('new');
  const content = readFileSync(packageFile);
  const damaged = Buffer.from(content);
  damaged[damaged.length >> 1] ^= 0xff;

  // What the server gives out now, and how many packages it gave.
  let served = { release: good, content };
  let sent = 0;
  const server = createServer((request, response) => {
    if (request.url === '/latest.json') {
      response.end(JSON.stringify(served.release));
    } else if (decodeURIComponent(request.url) === `/${basename(packageFile)}`) {
      response.setHeader('content-length', served.content.length);
      response.end(served.content, () => {
        sent += 1;
      });
    } else {
      response.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(PORT, 'localhost', done));

  const data = SYSTEM.data();
  const settings = () => JSON.parse(readFileSync(join(data, 'settings.json'), 'utf8'));
  const waiting = join(data, 'updates', 'release.json');
  const start = () => {
    spawn(SYSTEM.exe(), ['--minimized'], { stdio: 'inherit', detached: true }).unref();
  };
  const stop = async () => {
    SYSTEM.stop();
    await sleep(1500);
  };
  const expectVersion = (version) => {
    const installed = SYSTEM.version();
    if (installed !== version) {
      throw new Error(`version ${installed} is installed instead of ${version}`);
    }
  };

  try {
    await stop();
    rmSync(data, { recursive: true, force: true });
    mkdirSync(data, { recursive: true });
    const wanted = { setupDone: true, prefetchUpdates: true };
    writeFileSync(join(data, 'settings.json'), JSON.stringify(wanted));
    SYSTEM.install(find('old'));
    expectVersion(OLD_VERSION);

    for (const [title, offer] of [
      ['a damaged package', { release: good, content: damaged }],
      ['a false version number', { release: { ...good, version: '99.0.0' }, content }],
    ]) {
      served = offer;
      sent = 0;
      start();
      await until(`${title} is downloaded`, 60, () => sent > 0);
      await sleep(3000);
      if (existsSync(waiting)) {
        throw new Error(`${title} was accepted`);
      }
      await stop();
      expectVersion(OLD_VERSION);
      console.log(`ok: ${title} is refused`);
    }

    served = { release: good, content };
    start();
    await until('the update is downloaded', 60, () => existsSync(waiting));
    await stop();
    expectVersion(OLD_VERSION);
    const profiles = settings().profileOrder;
    console.log('ok: the update is downloaded in advance');

    start();
    await until('the new version starts', 90, () => {
      try {
        const last = settings().lastUpdate;
        return last?.to === NEW_VERSION && last.done === true;
      } catch {
        // The app is writing the file.
        return false;
      }
    });
    expectVersion(NEW_VERSION);
    if (existsSync(waiting)) {
      throw new Error('the downloaded package is still there');
    }
    if (profiles.length === 0 || profiles.join() !== settings().profileOrder.join()) {
      throw new Error('the profiles changed');
    }
    console.log(`ok: ${OLD_VERSION} updated itself to ${NEW_VERSION} and started again`);
  } finally {
    await stop();
    server.close();
  }
}

const [command, folder] = process.argv.slice(2);
if (command === 'prepare' && folder) {
  prepare(resolve(folder));
} else if (command === 'run' && folder) {
  await runTest(resolve(folder));
} else {
  throw new Error('usage: update-test.mjs prepare <folder> | run <folder>');
}
