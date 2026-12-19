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

export type ActivityKind = 'playing' | 'listening' | 'watching' | 'competing';
export type StatusDisplay = 'name' | 'details' | 'state';

export interface ActivityImage {
  /** Asset key of the app, a library key such as `k_game`, or a link. */
  image: string;
  text: string;
  url: string;
}

export interface ActivityButton {
  label: string;
  url: string;
}

/** Activity fields as the core keeps them in a profile. */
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
  party: { id: string; size: number | null; max: number | null };
  buttons: ActivityButton[];
}

/** What the time line shows. Times are in milliseconds. */
export type Timer =
  | { mode: 'off' }
  | { mode: 'sinceOn' }
  | { mode: 'sinceLaunch' }
  | { mode: 'since'; start: number }
  | { mode: 'countdown'; minutes: number }
  | { mode: 'range'; minutes: number };

export type TimerMode = Timer['mode'];

export interface Profile {
  id: string;
  title: string;
  /** Own Discord app. Empty uses the shared PresenceDeck app. */
  clientId: string;
  activity: Activity;
  timer: Timer;
}

export interface DeckState {
  profiles: Profile[];
  /** The profile on air and when it went on air. */
  live: { id: string; on: number } | null;
  /** When PresenceDeck started. */
  launched: number;
}

/** Snapshot of the core state that the window shows. */
export interface AppState {
  version: string;
  locale: Locale;
  discord: DiscordStatus;
  /** Client ID of the shared PresenceDeck app. */
  sharedClientId: string;
  deck: DeckState;
  frame: Frame;
}

/** How the window frame looks. */
export interface Frame {
  /** The page draws minimize, maximize and close (not on macOS). */
  controls: boolean;
  /** Windows 11 Mica shows through the title bar and the sidebar. */
  mica: boolean;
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
  | { kind: 'tooMany'; max: number }
  | { kind: 'range'; min: number; max: number }
  | { kind: 'future' };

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

export function createProfile(): Promise<{ state: DeckState; id: string }> {
  return invoke('create_profile');
}

export function duplicateProfile(id: string): Promise<{ state: DeckState; id: string }> {
  return invoke('duplicate_profile', { id });
}

export function deleteProfile(id: string): Promise<DeckState> {
  return invoke('delete_profile', { id });
}

export function moveProfile(id: string, index: number): Promise<DeckState> {
  return invoke('move_profile', { id, index });
}

/** Saves a profile, even with errors, and returns them. */
export function saveProfile(profile: Profile): Promise<{ state: DeckState; errors: FieldError[] }> {
  return invoke('save_profile', { profile });
}

/** Puts a profile on air. Returns the fields that keep it back, if any. */
export async function goLive(id: string): Promise<DeckState | FieldError[]> {
  try {
    return await invoke<DeckState>('go_live', { id });
  } catch (error: unknown) {
    if (Array.isArray(error)) {
      return error as FieldError[];
    }
    throw error;
  }
}

export function stopLive(): Promise<DeckState> {
  return invoke('stop_live');
}

/** Sends waiting edits without waiting for the 15 second limit. */
export function sendNow(): Promise<void> {
  return invoke('send_now');
}

/** Drops waiting edits and brings back what Discord shows. */
export function revertLive(): Promise<DeckState> {
  return invoke('revert_live');
}

export function onDiscordStatus(handler: (status: DiscordStatus) => void): Promise<UnlistenFn> {
  return listen<DiscordStatus>(DISCORD_STATUS_EVENT, (event) => {
    handler(event.payload);
  });
}
