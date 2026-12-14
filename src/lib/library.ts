import { t, type MessageKey } from './i18n';

/**
 * The built-in picture library. Every picture exists in three styles with
 * the same keys. The shared PresenceDeck app on the Developer Portal holds
 * them as assets named `<style>_<key>`, such as `k_game`.
 */
export const STYLES = ['k', 'b', 'c'] as const;
export type LibraryStyle = (typeof STYLES)[number];

export const KEYS = [
  'game',
  'stream',
  'music',
  'headphones',
  'movie',
  'read',
  'code',
  'bug',
  'launch',
  'work',
  'meeting',
  'write',
  'study',
  'focus',
  'idea',
  'busy',
  'mail',
  'chat',
  'call',
  'art',
  'photo',
  'chess',
  'dice',
  'gym',
  'run',
  'bike',
  'sport',
  'cook',
  'food',
  'coffee',
  'home',
  'travel',
  'drive',
  'pet',
  'plant',
  'tools',
  'shopping',
  'party',
  'birthday',
  'gift',
  'love',
  'win',
  'fire',
  'sick',
  'sleep',
  'afk',
  'clock',
  'sun',
  'snow',
] as const;
export type LibraryKey = (typeof KEYS)[number];

export const CATEGORIES = {
  all: KEYS,
  work: [
    'code',
    'bug',
    'launch',
    'work',
    'meeting',
    'write',
    'study',
    'focus',
    'idea',
    'busy',
    'mail',
  ],
  media: [
    'game',
    'stream',
    'music',
    'headphones',
    'movie',
    'read',
    'photo',
    'art',
    'chess',
    'dice',
  ],
  hobby: ['gym', 'run', 'bike', 'sport', 'cook', 'plant', 'tools'],
  home: ['food', 'coffee', 'home', 'travel', 'drive', 'pet', 'shopping', 'chat', 'call'],
  mood: [
    'party',
    'birthday',
    'gift',
    'love',
    'win',
    'fire',
    'sick',
    'sleep',
    'afk',
    'clock',
    'sun',
    'snow',
  ],
} as const satisfies Record<string, readonly LibraryKey[]>;
export type Category = keyof typeof CATEGORIES;

/** Where an image of a profile comes from. */
export type ImageSource =
  | { kind: 'none' }
  | { kind: 'library'; style: LibraryStyle; key: LibraryKey }
  | { kind: 'url'; url: string }
  | { kind: 'asset'; key: string };

const ASSET = /^([kbc])_([a-z]+)$/;

export function isLibraryKey(key: string): key is LibraryKey {
  return (KEYS as readonly string[]).includes(key);
}

export function classify(image: string): ImageSource {
  const value = image.trim();
  if (value === '') {
    return { kind: 'none' };
  }
  if (/^https?:\/\//i.test(value)) {
    return { kind: 'url', url: value };
  }
  const match = ASSET.exec(value);
  const style = match?.[1];
  const key = match?.[2];
  if (style !== undefined && key !== undefined && isLibraryKey(key)) {
    return { kind: 'library', style: style as LibraryStyle, key };
  }
  return { kind: 'asset', key: value };
}

export function assetName(style: LibraryStyle, key: LibraryKey): string {
  return `${style}_${key}`;
}

/** The picture file bundled with the window. */
export function libraryUrl(style: LibraryStyle, key: LibraryKey): string {
  return `/library/${assetName(style, key)}.svg`;
}

export function libraryLabel(key: LibraryKey): string {
  return t(`lib.${key}` as MessageKey);
}

/** A picture the window can show for an image value, if any. */
export function previewUrl(image: string): string | null {
  const source = classify(image);
  switch (source.kind) {
    case 'library':
      return libraryUrl(source.style, source.key);
    case 'url':
      return source.url;
    default:
      return null;
  }
}
