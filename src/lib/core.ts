import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Locale } from './i18n';
import type { Theme } from './theme';

/** The Discord account of a connection, as Discord reports it to any app. */
export interface Account {
  id: string;
  username: string;
  displayName: string | null;
  /** Avatar hash; `a_` in front marks an animated one. */
  avatar: string | null;
  /** Asset of the avatar decoration. */
  decoration: string | null;
  /** The server tag next to the name. */
  tag: { guildId: string; text: string; badge: string | null } | null;
}

/** Discord connection state as reported by the core. */
export type DiscordStatus =
  | { state: 'off' }
  | { state: 'waiting'; retryIn: number; accessDenied: boolean }
  | {
      state: 'connected';
      user: Account | null;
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
  /**
   * The profile on air and when it went on air. `details` are the ones typed
   * in the tray panel, shown in Discord instead of the profile's.
   */
  live: { id: string; on: number; details: string | null } | null;
  /** The profile the on/off switch puts on air. */
  resume: string | null;
  /** When PresenceDeck started. */
  launched: number;
}

/** Snapshot of the core state that the window shows. */
export interface AppState {
  version: string;
  locale: Locale;
  discord: DiscordStatus;
  /** The Discord account of the last connection, kept while Discord is away. */
  account: Account | null;
  /** Client ID of the shared PresenceDeck app. */
  sharedClientId: string;
  deck: DeckState;
  /** The profile the window should open with, if the tray asked for one. */
  select: string | null;
  /** The settings section the window should open with, if the tray asked. */
  section: string | null;
  updates: Updates;
  frame: Frame;
  /** The interface theme setting. */
  theme: Theme;
  settings: Settings;
  /** The first-run wizard shows instead of the editor. */
  firstRun: boolean;
}

/** The interface language setting. */
export type Language = 'system' | 'ru' | 'en';

/** What the settings screen changes. */
export interface Preferences {
  theme: Theme;
  language: Language;
  /** Put the profile that was on air back on air when the app starts. */
  restoreLive: boolean;
  /** Show the Discord avatar and name in the preview. */
  showAccount: boolean;
  /** Color the preview header after the avatar. */
  bannerFromAvatar: boolean;
  /** Client ID new profiles get. Empty uses the shared app. */
  defaultClientId: string;
  /** Look for a new version after the start and once a day. */
  checkUpdates: boolean;
  /** Download a new version by itself and install it at the next start. */
  prefetchUpdates: boolean;
}

/** What the updater does now. */
export type UpdatePhase =
  | { state: 'idle' }
  | { state: 'checking' }
  | { state: 'latest' }
  | { state: 'available' }
  | {
      state: 'downloading';
      received: number;
      total: number | null;
      /** Installs and restarts right after; otherwise waits for the next start. */
      restart: boolean;
    }
  | { state: 'installing' }
  | {
      state: 'failed';
      step: 'check' | 'download' | 'install';
      reason: 'offline' | 'noRelease' | 'noPackage' | 'signature' | 'denied' | 'other';
    };

export type Updates = UpdatePhase & {
  /** Replaces itself, asks for the system password, or only tells. */
  method: 'direct' | 'package' | 'manual';
  /** The newer version, if one is known. */
  version: string | null;
  /** Its changes, one per line. */
  notes: string[];
  /** Downloaded, and its signature is right. */
  ready: boolean;
  /** When GitHub last answered, in milliseconds. */
  checkedAt: number | null;
  /** Remind of the new version outside the settings. */
  remind: boolean;
};

/** What the settings screen shows. */
export interface Settings {
  preferences: Preferences;
  /** Starts with the system, as the system has it now. */
  autostart: boolean;
  /** The language the interface shows. */
  locale: Locale;
  /** Folder of the profiles and settings. */
  dataDir: string;
}

/** Whether Discord runs and answers. */
export type Probe =
  | { state: 'found'; account: Account | null }
  | { state: 'notRunning' }
  | { state: 'accessDenied' }
  | { state: 'noAnswer' };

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
const ACCOUNT_EVENT = 'discord-account';
const DECK_EVENT = 'deck-state';
const SELECT_EVENT = 'select-profile';
const THEME_EVENT = 'theme';
const SETTINGS_EVENT = 'settings';
const UPDATES_EVENT = 'updates';
const SECTION_EVENT = 'show-section';

/** Returns the result, or the field errors the core refused it with. */
async function orErrors<T>(call: Promise<T>): Promise<T | FieldError[]> {
  try {
    return await call;
  } catch (error: unknown) {
    if (Array.isArray(error)) {
      return error as FieldError[];
    }
    throw error;
  }
}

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
export function goLive(id: string): Promise<DeckState | FieldError[]> {
  return orErrors(invoke<DeckState>('go_live', { id }));
}

/** Turns the activity off, or puts the last profile back on air. */
export function toggleLive(): Promise<DeckState | FieldError[]> {
  return orErrors(invoke<DeckState>('toggle_live'));
}

/**
 * Shows other details in Discord without changing the profile on air.
 * `null` brings back the profile's own details.
 */
export function setQuickDetails(text: string | null): Promise<DeckState | FieldError[]> {
  return orErrors(invoke<DeckState>('set_quick_details', { text }));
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

/** Places the tray panel next to the tray icon and shows it. */
export function panelReady(height: number): Promise<void> {
  return invoke('panel_ready', { height });
}

export function closePanel(): Promise<void> {
  return invoke('close_panel');
}

/** Opens the main window, with a profile selected if one is given. */
export function openWindow(profile: string | null = null): Promise<void> {
  return invoke('open_window', { profile });
}

/** Saves the settings; every window follows the new theme. */
export function setPreferences(preferences: Preferences, autostart: boolean): Promise<Settings> {
  return invoke('set_preferences', { preferences, autostart });
}

/** Tells whether Discord runs and whose it is, without showing anything. */
export function checkDiscord(): Promise<Probe> {
  return invoke('check_discord');
}

/** Opens the folder of the profiles and settings. */
export function openDataFolder(): Promise<void> {
  return invoke('open_data_folder');
}

/** Opens an https page in the browser. */
export function openLink(url: string): Promise<void> {
  return invoke('open_link', { url });
}

/**
 * Ends the first run: the app for new profiles (empty for the shared one),
 * start with the system and, if asked, the first profile on air.
 */
export function finishSetup(
  clientId: string,
  autostart: boolean,
  showNow: boolean,
): Promise<DeckState> {
  return invoke('finish_setup', { clientId, autostart, showNow });
}

/** The first-run wizard shows again when the window loads. */
export function restartSetup(): Promise<void> {
  return invoke('restart_setup');
}

/** Deletes every profile and setting and starts over. */
export function resetAll(): Promise<Settings> {
  return invoke('reset_all');
}

export function quit(): Promise<void> {
  return invoke('quit');
}

/** Changes of the profiles made in another window or in the tray menu. */
export function onDeckState(handler: (state: DeckState) => void): Promise<UnlistenFn> {
  return listen<DeckState>(DECK_EVENT, (event) => {
    handler(event.payload);
  });
}

/** A connection reported another Discord account. */
export function onAccount(handler: (account: Account) => void): Promise<UnlistenFn> {
  return listen<Account>(ACCOUNT_EVENT, (event) => {
    handler(event.payload);
  });
}

/** The theme setting changed in some window. */
export function onTheme(handler: (theme: Theme) => void): Promise<UnlistenFn> {
  return listen<Theme>(THEME_EVENT, (event) => {
    handler(event.payload);
  });
}

/** The settings changed. */
export function onSettings(handler: (settings: Settings) => void): Promise<UnlistenFn> {
  return listen<Settings>(SETTINGS_EVENT, (event) => {
    handler(event.payload);
  });
}

/** Looks for a new version. The result comes with {@link onUpdates}. */
export function checkUpdates(): Promise<void> {
  return invoke('check_updates');
}

/** Downloads the new version if needed, installs it and restarts the app. */
export function installUpdate(): Promise<void> {
  return invoke('install_update');
}

export function cancelUpdate(): Promise<void> {
  return invoke('cancel_update');
}

/** No reminders of the new version until the next start. */
export function snoozeUpdate(): Promise<void> {
  return invoke('snooze_update');
}

/** Opens the main window on the update settings and closes the tray panel. */
export function openUpdates(): Promise<void> {
  return invoke('open_updates');
}

export function onUpdates(handler: (updates: Updates) => void): Promise<UnlistenFn> {
  return listen<Updates>(UPDATES_EVENT, (event) => {
    handler(event.payload);
  });
}

/** The tray asks the window to show a settings section. */
export function onShowSection(handler: (section: string) => void): Promise<UnlistenFn> {
  return listen<string>(SECTION_EVENT, (event) => {
    handler(event.payload);
  });
}

/** The tray asks the window to show a profile. */
export function onSelectProfile(handler: (id: string) => void): Promise<UnlistenFn> {
  return listen<string>(SELECT_EVENT, (event) => {
    handler(event.payload);
  });
}

export function onDiscordStatus(handler: (status: DiscordStatus) => void): Promise<UnlistenFn> {
  return listen<DiscordStatus>(DISCORD_STATUS_EVENT, (event) => {
    handler(event.payload);
  });
}
