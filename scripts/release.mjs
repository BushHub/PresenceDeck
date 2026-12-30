// Release data for the updater and for the release page.
//
//   node scripts/release.mjs notes
//       Prints the changes of the version in package.json from CHANGELOG.md
//       and CHANGELOG.en.md. Fails if either has no section for it.
//
//   node scripts/release.mjs manifest <folder>
//       Writes <folder>/latest.json for the packages in the folder. Checks
//       the signature of every package against the key built into the app
//       first, so a release signed with another key never goes out.

import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const DOWNLOADS = 'https://github.com/BushHub/PresenceDeck/releases/download';

/** Package names, and the updater targets each one serves. */
const PACKAGES = [
  { end: '-setup.exe', targets: ['windows-x86_64', 'windows-x86_64-nsis'] },
  {
    end: '.app.tar.gz',
    targets: ['darwin-aarch64', 'darwin-aarch64-app', 'darwin-x86_64', 'darwin-x86_64-app'],
  },
  { end: '.AppImage', targets: ['linux-x86_64', 'linux-x86_64-appimage'] },
  { end: '.deb', targets: ['linux-x86_64-deb'] },
  { end: '.rpm', targets: ['linux-x86_64-rpm'] },
];

function readJson(path) {
  return JSON.parse(readFileSync(join(ROOT, path), 'utf8'));
}

/** The list under `## <version>`, up to the next version. */
export function section(text, version) {
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex(
    (line) => line.split(' ').slice(0, 2).join(' ') === `## ${version}`,
  );
  if (start < 0) {
    return '';
  }
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line.startsWith('## '));
  return rest
    .slice(0, end < 0 ? undefined : end)
    .join('\n')
    .trim();
}

function changes(version) {
  const result = {};
  for (const [locale, file] of [
    ['ru', 'CHANGELOG.md'],
    ['en', 'CHANGELOG.en.md'],
  ]) {
    result[locale] = section(readFileSync(join(ROOT, file), 'utf8'), version);
    if (result[locale] === '') {
      throw new Error(`${file} has no changes for ${version}`);
    }
  }
  return result;
}

function minisignLines(encoded) {
  return Buffer.from(encoded.trim(), 'base64').toString('utf8').split('\n');
}

/**
 * Checks a package against its minisign signature, as the updater does.
 * Returns an error text, or null if the signature is right.
 */
export function signatureProblem(data, signature, pubkey, version) {
  const key = Buffer.from(minisignLines(pubkey)[1] ?? '', 'base64');
  const [, signed, comment = '', global = ''] = minisignLines(signature);
  const body = Buffer.from(signed ?? '', 'base64');
  if (key.length !== 42 || body.length !== 74) {
    return 'the key or the signature does not parse';
  }
  if (!key.subarray(2, 10).equals(body.subarray(2, 10))) {
    return 'signed with another key than the one built into the app';
  }
  const publicKey = createPublicKey({
    key: { kty: 'OKP', crv: 'Ed25519', x: key.subarray(10).toString('base64url') },
    format: 'jwk',
  });
  const sign = body.subarray(10);
  const hash = createHash('blake2b512').update(data).digest();
  if (!verify(null, hash, publicKey, sign)) {
    return 'the package does not match its signature';
  }
  const trusted = comment.replace(/^trusted comment: /, '');
  const covered = Buffer.concat([sign, Buffer.from(trusted)]);
  if (!verify(null, covered, publicKey, Buffer.from(global, 'base64'))) {
    return 'the signed comment was changed';
  }
  if (!trusted.split('\t').includes(`version:${version}`)) {
    return `not signed for version ${version}`;
  }
  return null;
}

/** The release data the app reads. `url` gives the address of a package. */
export function manifest({ folder, version, pubkey, notes, url, needed = PACKAGES }) {
  const files = readdirSync(folder);
  const platforms = {};
  for (const { end, targets } of needed) {
    const name = files.find((file) => file.endsWith(end));
    if (name === undefined || !files.includes(`${name}.sig`)) {
      throw new Error(`no signed package *${end} in ${folder}`);
    }
    const signature = readFileSync(join(folder, `${name}.sig`), 'utf8').trim();
    const problem = signatureProblem(readFileSync(join(folder, name)), signature, pubkey, version);
    if (problem !== null) {
      throw new Error(`${name}: ${problem}`);
    }
    for (const target of targets) {
      platforms[target] = { url: url(name), signature };
    }
  }
  return {
    version,
    notes: notes.en,
    changes: notes,
    pub_date: new Date().toISOString(),
    platforms,
  };
}

function main([command, folder]) {
  const { version } = readJson('package.json');
  if (command === 'notes') {
    const { ru, en } = changes(version);
    console.log(`${ru}\n\n---\n\n${en}`);
  } else if (command === 'manifest' && folder !== undefined) {
    const data = manifest({
      folder,
      version,
      pubkey: readJson('src-tauri/tauri.conf.json').plugins.updater.pubkey,
      notes: changes(version),
      url: (name) => `${DOWNLOADS}/v${version}/${encodeURIComponent(name)}`,
    });
    writeFileSync(join(folder, 'latest.json'), JSON.stringify(data, null, 2));
    console.log(`latest.json: ${version}, ${Object.keys(data.platforms).join(', ')}`);
  } else {
    throw new Error('usage: release.mjs notes | manifest <folder>');
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2));
}
