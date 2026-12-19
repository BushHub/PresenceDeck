/**
 * Pictures of a Discord account from Discord's public CDN. The core only
 * passes ids and hashes it has checked; the links are built here.
 */
import type { Account } from './core';

const CDN = 'https://cdn.discordapp.com';

export function displayName(account: Account): string {
  return account.displayName ?? account.username;
}

/** Whether the avatar moves. It plays only while the card is hovered. */
export function animatedAvatar(account: Account): boolean {
  return account.avatar?.startsWith('a_') ?? false;
}

export function avatarUrl(account: Account, animated = false): string {
  if (account.avatar === null) {
    // Discord's default avatars, picked from the id for new usernames.
    const index = Number((BigInt(account.id) >> 22n) % 6n);
    return `${CDN}/embed/avatars/${index}.png`;
  }
  const extension = animated && animatedAvatar(account) ? 'gif' : 'png';
  return `${CDN}/avatars/${account.id}/${account.avatar}.${extension}?size=160`;
}

/** The frame around the avatar. Without `animated` Discord sends its first frame. */
export function decorationUrl(asset: string, animated = false): string {
  return `${CDN}/avatar-decoration-presets/${asset}.png?size=192&passthrough=${animated}`;
}

export function badgeUrl(tag: NonNullable<Account['tag']>): string | null {
  return tag.badge === null
    ? null
    : `${CDN}/guild-tag-badges/${tag.guildId}/${tag.badge}.png?size=32`;
}

const colors = new Map<string, Promise<string | null>>();

/**
 * The main color of a picture, for the card header when there is no banner,
 * as Discord does. Worked out once per picture.
 */
export function mainColor(url: string): Promise<string | null> {
  let color = colors.get(url);
  if (color === undefined) {
    color = readColor(url);
    colors.set(url, color);
  }
  return color;
}

const SIDE = 16;

function readColor(url: string): Promise<string | null> {
  return new Promise((resolve) => {
    const image = new Image();
    image.crossOrigin = 'anonymous';
    image.onerror = () => {
      resolve(null);
    };
    image.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = SIDE;
      canvas.height = SIDE;
      const context = canvas.getContext('2d');
      if (context === null) {
        resolve(null);
        return;
      }
      try {
        context.drawImage(image, 0, 0, SIDE, SIDE);
        resolve(dominant(context.getImageData(0, 0, SIDE, SIDE).data));
      } catch {
        // A picture from a host without CORS cannot be read.
        resolve(null);
      }
    };
    image.src = url;
  });
}

/** The average of the most common group of similar colors. */
export function dominant(pixels: Uint8ClampedArray): string | null {
  const groups = new Map<number, { count: number; r: number; g: number; b: number }>();
  let best: { count: number; r: number; g: number; b: number } | null = null;
  for (let i = 0; i + 3 < pixels.length; i += 4) {
    const [r = 0, g = 0, b = 0, a = 0] = pixels.subarray(i, i + 4);
    if (a < 128) {
      continue;
    }
    const key = ((r >> 5) << 6) | ((g >> 5) << 3) | (b >> 5);
    const group = groups.get(key) ?? { count: 0, r: 0, g: 0, b: 0 };
    group.count += 1;
    group.r += r;
    group.g += g;
    group.b += b;
    groups.set(key, group);
    if (best === null || group.count > best.count) {
      best = group;
    }
  }
  if (best === null) {
    return null;
  }
  const { count, r, g, b } = best;
  const mean = (sum: number): number => Math.round(sum / count);
  return `rgb(${mean(r)}, ${mean(g)}, ${mean(b)})`;
}
