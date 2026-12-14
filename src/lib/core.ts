import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Locale } from './i18n';

/** Discord connection state as reported by the core. */
export type DiscordStatus =
  | { state: 'off' }
  | { state: 'waiting'; retryIn: number; accessDenied: boolean }
  | {
      state: 'connected';
      user: string | null;
      pendingIn: number | null;
      rejected: string | null;
    }
  | { state: 'invalidClientId' };

/** Snapshot of the core state that the window shows. */
export interface AppState {
  version: string;
  locale: Locale;
  discord: DiscordStatus;
  /** Client ID of the shared PresenceDeck app. */
  sharedClientId: string;
}

export type ActivityKind = 'playing' | 'listening' | 'watching' | 'competing';
export type StatusDisplay = 'name' | 'details' | 'state';

export interface ActivityImage {
  image: string;
  text: string;
  url: string;
}

export interface ActivityButton {
  label: string;
  url: string;
}

/** Activity fields as the core expects them. Times are in milliseconds. */
export interface Activity {
  kind: ActivityKind;
  statusDisplay: StatusDisplay;
  name: string;
  details: string;
  detailsUrl: string;
  state: string;
  stateUrl: string;
  large: ActivityImage;
  small: ActivityImage;
  timestamps: { start: number | null; end: number | null };
  party: { id: string; size: number | null; max: number | null };
  buttons: ActivityButton[];
}

export interface ActivityRequest {
  clientId: string;
  activity: Activity;
}

/** Why the core refused a field. */
export type Problem =
  | { kind: 'length'; min: number; max: number }
  | { kind: 'url' }
  | { kind: 'clientId' }
  | { kind: 'needs'; field: string }
  | { kind: 'order' }
  | { kind: 'timestamp' }
  | { kind: 'positive' }
  | { kind: 'tooMany'; max: number };

/** A problem with one field. `field` is a path such as `buttons.1.url`. */
export interface FieldError {
  field: string;
  problem: Problem;
}

const DISCORD_STATUS_EVENT = 'discord-status';

export function getAppState(): Promise<AppState> {
  return invoke<AppState>('app_state');
}

/** Closes the window. The core keeps running in the tray. */
export function hideToTray(): Promise<void> {
  return invoke('hide_to_tray');
}

/** Sends the activity to the core. Returns the fields it refused, if any. */
export async function applyActivity(request: ActivityRequest): Promise<FieldError[]> {
  try {
    await invoke('apply_activity', { request });
    return [];
  } catch (error: unknown) {
    if (Array.isArray(error)) {
      return error as FieldError[];
    }
    throw error;
  }
}

/** Removes the activity from Discord. */
export function stopActivity(): Promise<void> {
  return invoke('stop_activity');
}

export function onDiscordStatus(handler: (status: DiscordStatus) => void): Promise<UnlistenFn> {
  return listen<DiscordStatus>(DISCORD_STATUS_EVENT, (event) => {
    handler(event.payload);
  });
}
