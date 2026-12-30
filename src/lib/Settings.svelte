<!-- The settings screen: one section at a time, the sidebar picks it. -->
<script module lang="ts">
  export type Section = 'general' | 'discord' | 'updates' | 'data' | 'about';

  export const SECTIONS: readonly Section[] = ['general', 'discord', 'updates', 'data', 'about'];
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { displayName } from './account';
  import Avatar from './Avatar.svelte';
  import {
    checkDiscord,
    openDataFolder,
    openLink,
    resetAll,
    restartSetup,
    setPreferences,
    type Account,
    type DiscordStatus,
    type Language,
    type Preferences,
    type Probe,
    type Settings,
    type Updates,
  } from './core';
  import { t, type MessageKey } from './i18n';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import Switch from './Switch.svelte';
  import { THEMES as themes } from './theme';
  import UpdatesView from './UpdatesView.svelte';

  let {
    section,
    settings,
    account,
    discord,
    version,
    updates,
    onsettings,
  }: {
    section: Section;
    settings: Settings;
    /** The account Discord reports now, else the one of the last connection. */
    account: Account | null;
    discord: DiscordStatus;
    version: string;
    updates: Updates;
    onsettings: (settings: Settings) => void;
  } = $props();

  const REPO = 'https://github.com/BushHub/PresenceDeck';
  const LINKS: { key: MessageKey; value: string; url: string }[] = [
    { key: 'settings.about.source', value: 'BushHub/PresenceDeck', url: REPO },
    {
      key: 'settings.about.clientIdGuide',
      value: 'README',
      url: `${REPO}#readme`,
    },
    { key: 'settings.about.server', value: 'discord.gg/ebush', url: 'https://discord.gg/ebush' },
    { key: 'settings.about.news', value: 't.me/ebushnews', url: 'https://t.me/ebushnews' },
  ];
  const LANGUAGES: { value: Language; key: MessageKey }[] = [
    { value: 'system', key: 'settings.language.system' },
    { value: 'ru', key: 'settings.language.ru' },
    { value: 'en', key: 'settings.language.en' },
  ];

  const prefs = $derived(settings.preferences);
  let failure: string | null = $state(null);
  /** The «own app» choice before a valid Client ID is saved. */
  let ownApp = $state(false);
  // svelte-ignore state_referenced_locally
  let clientId = $state(settings.preferences.defaultClientId);
  let clientIdError: string | null = $state(null);
  let probe: Probe | null = $state(null);
  let checking = $state(false);
  let confirmReset = $state(false);
  const own = $derived(ownApp || prefs.defaultClientId !== '');

  async function save(change: Partial<Preferences>, autostart = settings.autostart): Promise<void> {
    failure = null;
    try {
      const next = await setPreferences({ ...prefs, ...change }, autostart);
      const relocalize = next.locale !== settings.locale;
      onsettings(next);
      // Every text of the page follows the language picked at start.
      if (relocalize) {
        location.reload();
      }
    } catch (error: unknown) {
      failure = String(error);
    }
  }

  async function saveClientId(): Promise<void> {
    const id = clientId.trim();
    if (id === prefs.defaultClientId) {
      clientIdError = null;
      return;
    }
    try {
      onsettings(await setPreferences({ ...prefs, defaultClientId: id }, settings.autostart));
      clientIdError = null;
    } catch (error: unknown) {
      clientIdError = String(error);
    }
  }

  function chooseShared(): void {
    ownApp = false;
    clientId = '';
    clientIdError = null;
    if (prefs.defaultClientId !== '') {
      void save({ defaultClientId: '' });
    }
  }

  async function check(): Promise<void> {
    if (checking) {
      return;
    }
    checking = true;
    try {
      probe = await checkDiscord();
    } catch (error: unknown) {
      failure = String(error);
    } finally {
      checking = false;
    }
  }

  async function reset(): Promise<void> {
    confirmReset = false;
    failure = null;
    try {
      await resetAll();
      // Everything starts over with the first-run wizard.
      location.reload();
    } catch (error: unknown) {
      failure = String(error);
    }
  }

  function run(action: () => Promise<void>): void {
    failure = null;
    action().catch((error: unknown) => {
      failure = String(error);
    });
  }

  onMount(() => {
    if (section === 'discord') {
      void check();
    }
  });

  // The check runs each time the Discord section opens.
  let lastSection: Section | null = null;
  $effect(() => {
    if (section === 'discord' && lastSection !== 'discord' && lastSection !== null) {
      void check();
    }
    lastSection = section;
  });

  type Tone = 'ok' | 'bad' | 'warn' | 'off';
  interface Row {
    tone: Tone;
    title: string;
    text?: string;
    value?: string;
  }

  /** The lines of the connection check. */
  const rows = $derived.by((): Row[] => {
    const state = probe?.state ?? null;
    const runs: Row =
      state === null
        ? { tone: 'off', title: t('settings.check.running'), value: t('settings.check.wait') }
        : state === 'notRunning'
          ? {
              tone: 'bad',
              title: t('settings.check.running'),
              text: t('settings.check.notRunning'),
              value: t('settings.check.no'),
            }
          : { tone: 'ok', title: t('settings.check.running'), value: t('settings.check.yes') };
    const answers: Row =
      state === 'found'
        ? { tone: 'ok', title: t('settings.check.answers'), value: 'PresenceDeck' }
        : state === 'noAnswer'
          ? {
              tone: 'bad',
              title: t('settings.check.answers'),
              text: t('settings.check.noAnswer'),
              value: t('settings.check.no'),
            }
          : { tone: 'off', title: t('settings.check.answers'), value: '—' };
    const rights: Row =
      state === 'accessDenied'
        ? {
            tone: 'bad',
            title: t('settings.check.rights'),
            text: t('settings.check.accessDenied'),
            value: t('settings.check.admin'),
          }
        : state === 'found'
          ? {
              tone: 'ok',
              title: t('settings.check.rights'),
              value: t('settings.check.same'),
            }
          : { tone: 'off', title: t('settings.check.rights'), value: '—' };
    const sharing: Row = {
      tone: 'warn',
      title: t('settings.check.sharing'),
      text: t('settings.check.sharingText'),
      value: t('settings.check.manual'),
    };
    return [runs, answers, rights, sharing];
  });

  const connected = $derived(discord.state === 'connected');
  /** The account the check found, else the one the app knows. */
  const shownAccount = $derived.by((): Account | null => {
    const found: Probe | null = probe;
    return (found !== null && found.state === 'found' ? found.account : null) ?? account;
  });
  const accountLine = $derived.by((): string => {
    if (checking && !connected) {
      return t('settings.check.checking');
    }
    if (connected || probe?.state === 'found') {
      return t('settings.discord.connected');
    }
    return shownAccount === null ? t('settings.discord.never') : t('settings.discord.away');
  });
</script>

<div class="settings">
  {#if failure}
    <p class="notice"><Icon name="warning" size={16} />{failure}</p>
  {/if}

  {#if section === 'general'}
    <h1>{t('settings.general')}</h1>
    <section>
      <h2>{t('theme.title')}</h2>
      <div class="grid three" role="radiogroup" aria-label={t('theme.title')}>
        {#each themes as option (option)}
          <button
            type="button"
            class="opt col"
            role="radio"
            aria-checked={prefs.theme === option}
            onclick={() => void save({ theme: option })}
          >
            <span class="swatch" data-theme-swatch={option}></span>
            <span class="opt-title">{t(`theme.${option}`)}</span>
          </button>
        {/each}
      </div>
    </section>
    <section class="lines">
      <h2>{t('settings.startup')}</h2>
      <div class="line">
        <div class="txt">
          <label class="lab" for="language">{t('settings.language')}</label>
          <span class="help">{t('settings.languageHint')}</span>
        </div>
        <select
          id="language"
          class="in pick"
          value={prefs.language}
          onchange={(event) => void save({ language: event.currentTarget.value as Language })}
        >
          {#each LANGUAGES as language (language.value)}
            <option value={language.value}>{t(language.key)}</option>
          {/each}
        </select>
      </div>
      <div class="line">
        <div class="txt">
          <span class="lab">{t('settings.autostart')}</span>
          <span class="help">{t('settings.autostartHint')}</span>
        </div>
        <Switch
          checked={settings.autostart}
          label={t('settings.autostart')}
          onchange={(on) => void save({}, on)}
        />
      </div>
      <div class="line">
        <div class="txt">
          <span class="lab">{t('settings.restoreLive')}</span>
          <span class="help">{t('settings.restoreLiveHint')}</span>
        </div>
        <Switch
          checked={prefs.restoreLive}
          label={t('settings.restoreLive')}
          onchange={(on) => void save({ restoreLive: on })}
        />
      </div>
    </section>
    <p class="help">{t('settings.closeHint')}</p>
  {:else if section === 'discord'}
    <h1>Discord</h1>
    <div class="card">
      <Avatar account={shownAccount} fallback="D" size={56} />
      <div class="txt">
        <span class="who">
          {shownAccount === null ? 'Discord' : displayName(shownAccount)}
          {#if shownAccount?.tag}<span class="tag">{shownAccount.tag.text}</span>{/if}
        </span>
        <span class="help state">
          <span class="led" data-tone={connected || probe?.state === 'found' ? 'ok' : 'off'}></span>
          {shownAccount === null ? accountLine : `${shownAccount.username} · ${accountLine}`}
        </span>
      </div>
      <button type="button" class="b" disabled={checking} onclick={() => void check()}>
        <Icon name="refresh" size={16} />{t('settings.check.again')}
      </button>
    </div>
    <section class="lines">
      <h2>{t('settings.preview')}</h2>
      <div class="line">
        <div class="txt">
          <span class="lab">{t('settings.showAccount')}</span>
          <span class="help">{t('settings.showAccountHint')}</span>
        </div>
        <Switch
          checked={prefs.showAccount}
          label={t('settings.showAccount')}
          onchange={(on) => void save({ showAccount: on })}
        />
      </div>
      <div class="line">
        <div class="txt">
          <span class="lab">{t('settings.banner')}</span>
          <span class="help">{t('settings.bannerHint')}</span>
        </div>
        <Switch
          checked={prefs.bannerFromAvatar}
          disabled={!prefs.showAccount}
          label={t('settings.banner')}
          onchange={(on) => void save({ bannerFromAvatar: on })}
        />
      </div>
    </section>
    <section>
      <h2>{t('settings.app')}</h2>
      <div class="grid two" role="radiogroup" aria-label={t('settings.app')}>
        <button type="button" class="opt" role="radio" aria-checked={!own} onclick={chooseShared}>
          <span class="rd"></span>
          <span class="txt">
            <span class="opt-title">{t('settings.app.shared')}</span>
            <span class="help">{t('settings.app.sharedText')}</span>
          </span>
        </button>
        <button
          type="button"
          class="opt"
          role="radio"
          aria-checked={own}
          onclick={() => {
            ownApp = true;
          }}
        >
          <span class="rd"></span>
          <span class="txt">
            <span class="opt-title">{t('settings.app.own')}</span>
            <span class="help">{t('settings.app.ownText')}</span>
          </span>
        </button>
      </div>
      {#if own}
        <div class="field">
          <label class="lab" for="client-id">Client ID</label>
          <input
            id="client-id"
            class="in"
            class:bad={clientIdError !== null}
            inputmode="numeric"
            maxlength="20"
            placeholder="1349108241357307904"
            bind:value={clientId}
            onblur={() => void saveClientId()}
            onkeydown={(event) => {
              if (event.key === 'Enter') void saveClientId();
            }}
          />
          {#if clientIdError}
            <span class="err">{clientIdError}</span>
          {:else}
            <span class="help">{t('settings.app.ownHint')}</span>
          {/if}
        </div>
      {/if}
    </section>
    <section>
      <div class="row">
        <h2>{t('settings.check')}</h2>
        {#if checking}<span class="help">{t('settings.check.checking')}</span>{/if}
      </div>
      <div class="box">
        {#each rows as row (row.title)}
          <div class="chk">
            <span class="led" data-tone={row.tone}></span>
            <div class="txt">
              <span class="chk-title">{row.title}</span>
              {#if row.text}<span class="help">{row.text}</span>{/if}
            </div>
            {#if row.value}<span class="val">{row.value}</span>{/if}
          </div>
        {/each}
      </div>
    </section>
  {:else if section === 'updates'}
    <UpdatesView
      {updates}
      {version}
      preferences={prefs}
      releases={`${REPO}/releases/latest`}
      onsave={(change) => void save(change)}
      {run}
    />
  {:else if section === 'data'}
    <h1>{t('settings.data')}</h1>
    <section>
      <h2>{t('settings.data.folder')}</h2>
      <div class="row">
        <input
          class="in grow"
          readonly
          value={settings.dataDir}
          aria-label={t('settings.data.folder')}
        />
        <button type="button" class="b" onclick={() => run(openDataFolder)}>
          <Icon name="folder" size={16} />{t('settings.data.open')}
        </button>
      </div>
    </section>
    <div class="card danger-zone">
      <div class="txt">
        <span class="lab">{t('settings.reset')}</span>
        <span class="help">{t('settings.resetHint')}</span>
      </div>
      <button
        type="button"
        class="b danger"
        onclick={() => {
          confirmReset = true;
        }}
      >
        <Icon name="delete" size={16} />{t('settings.reset.action')}
      </button>
    </div>
  {:else}
    <h1>{t('settings.about')}</h1>
    <div class="about">
      <Logo size={48} />
      <div class="txt">
        <span class="big">PresenceDeck {version}</span>
        <span class="help">{t('settings.about.tagline')}</span>
      </div>
    </div>
    <div class="row">
      <button type="button" class="b" onclick={() => run(() => openLink(`${REPO}/releases`))}>
        <Icon name="open" size={16} />{t('settings.about.releases')}
      </button>
      <button
        type="button"
        class="b"
        onclick={() =>
          run(async () => {
            await restartSetup();
            location.reload();
          })}
      >
        <Icon name="refresh" size={16} />{t('settings.about.rerun')}
      </button>
    </div>
    <section>
      <h2>{t('settings.about.links')}</h2>
      {#each LINKS as link (link.url)}
        <button type="button" class="lnk" onclick={() => run(() => openLink(link.url))}>
          <span class="grow">{t(link.key)}</span>
          <span class="val">{link.value}</span>
          <Icon name="open" size={16} />
        </button>
      {/each}
    </section>
    <p class="help">{t('settings.about.rpc')}</p>
  {/if}
</div>

{#if confirmReset}
  <div
    class="scrim"
    role="presentation"
    onkeydown={(event) => {
      if (event.key === 'Escape') confirmReset = false;
    }}
  >
    <div class="confirm" role="alertdialog" aria-modal="true" aria-labelledby="reset-title">
      <h2 id="reset-title">{t('settings.reset.title')}</h2>
      <p class="help">{t('settings.resetHint')}</p>
      <div class="actions">
        <button
          type="button"
          class="b text"
          onclick={() => {
            confirmReset = false;
          }}
        >
          {t('action.cancel')}
        </button>
        <button type="button" class="b danger" onclick={() => void reset()}>
          {t('settings.reset.action')}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 24px;
    max-width: 660px;
  }

  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  section.lines {
    gap: 0;
  }

  h2 {
    margin: 0;
    font-size: 12px;
    font-weight: 700;
    color: var(--tx3);
  }

  .lines h2 {
    padding-bottom: 2px;
  }

  .grid {
    display: grid;
    gap: 10px;
  }

  .grid.three {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .grid.two {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .opt {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    padding: 12px 14px;
    border: 0;
    border-radius: 8px;
    background: var(--field);
    color: var(--tx);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      background-color 150ms var(--ease),
      box-shadow 150ms var(--ease);
  }

  .opt:hover {
    background: var(--hover);
  }

  .opt[aria-checked='true'] {
    background: var(--active);
    box-shadow: inset 0 0 0 2px var(--go);
  }

  .opt.col {
    flex-direction: column;
    gap: 10px;
    padding: 10px;
  }

  .opt-title {
    font-size: 15px;
    font-weight: 600;
  }

  .col .opt-title {
    font-size: 14px;
    font-weight: 500;
  }

  .swatch {
    display: block;
    width: 100%;
    height: 56px;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1px var(--line2);
  }

  [data-theme-swatch='system'] {
    background: linear-gradient(90deg, #1a1a1e 50%, #fbfbfc 50%);
  }

  [data-theme-swatch='dark'] {
    background: #1a1a1e;
  }

  [data-theme-swatch='light'] {
    background: #fbfbfc;
  }

  .rd {
    width: 20px;
    height: 20px;
    margin-top: 1px;
    flex: none;
    box-sizing: border-box;
    border-radius: 50%;
    border: 2px solid var(--tx3);
    transition: border 150ms var(--ease);
  }

  [aria-checked='true'] .rd {
    border: 6px solid var(--go);
    background: #ffffff;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 0;
    box-shadow: inset 0 -1px 0 var(--line);
  }

  .line:last-child {
    box-shadow: none;
  }

  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .lab {
    font-size: 15px;
    font-weight: 600;
    color: var(--tx);
  }

  .help {
    font-size: 13px;
    line-height: 18px;
  }

  .pick {
    width: 240px;
    flex: none;
  }

  .card {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 16px;
    border-radius: 8px;
    background: var(--raised);
  }

  .who {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 16px;
    font-weight: 700;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    height: 20px;
    padding: 0 6px;
    border-radius: 5px;
    background: var(--active);
    font-size: 12px;
    font-weight: 700;
  }

  .state {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .led {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--led-off);
  }

  .led[data-tone='ok'] {
    background: var(--led);
  }

  .led[data-tone='warn'] {
    background: var(--warn);
  }

  .led[data-tone='bad'] {
    background: var(--danger);
  }

  .box {
    border-radius: 8px;
    background: var(--raised);
  }

  .chk {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 14px;
    box-shadow: inset 0 -1px 0 var(--line);
  }

  .chk:last-child {
    box-shadow: none;
  }

  .chk .led {
    margin-top: 6px;
  }

  .chk-title {
    font-size: 15px;
    font-weight: 500;
  }

  .val {
    font-size: 13px;
    color: var(--tx3);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .row h2 {
    flex: 1;
  }

  .grow {
    flex: 1;
    min-width: 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 4px;
  }

  .field .in {
    max-width: 320px;
    font-variant-numeric: tabular-nums;
  }

  .danger-zone {
    background: transparent;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--danger) 45%, transparent);
  }

  .about {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .big {
    font-size: 18px;
    font-weight: 700;
  }

  .lnk {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 12px 14px;
    border: 0;
    border-radius: 8px;
    background: var(--raised);
    color: var(--tx);
    font: inherit;
    font-size: 15px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    transition: background-color 150ms var(--ease);
  }

  .lnk:hover {
    background: var(--active);
  }

  .notice {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    line-height: 18px;
    color: var(--danger);
  }

  /* The title bar stays usable over a dialog, as with the system frame. */
  .scrim {
    position: fixed;
    inset: var(--titlebar) 0 0;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--scrim);
  }

  .confirm {
    display: flex;
    flex-direction: column;
    gap: 12px;
    width: 420px;
    padding: 20px 20px 16px 24px;
    border-radius: 12px;
    background: var(--base);
    box-shadow: var(--shadow);
  }

  .confirm h2 {
    font-size: 18px;
    color: var(--tx);
  }

  .confirm p {
    margin: 0;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
</style>
