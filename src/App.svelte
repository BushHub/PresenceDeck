<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    createProfile,
    deleteProfile,
    duplicateProfile,
    goLive,
    moveProfile,
    onAccount,
    onDeckState,
    onDiscordStatus,
    onSelectProfile,
    onSettings,
    onShowSection,
    onUpdates,
    revertLive,
    saveProfile,
    sendNow,
    setQuickDetails,
    stopLive,
    type Account,
    type AppState,
    type DeckState,
    type DiscordStatus,
    type Profile,
    type Settings,
    type Updates,
  } from './lib/core';
  import { displayName } from './lib/account';
  import Avatar from './lib/Avatar.svelte';
  import CardTab from './lib/CardTab.svelte';
  import { errorTexts } from './lib/errors';
  import FieldsTab from './lib/FieldsTab.svelte';
  import { t } from './lib/i18n';
  import Icon from './lib/Icon.svelte';
  import ImagePicker from './lib/ImagePicker.svelte';
  import Preview from './lib/Preview.svelte';
  import SettingsView, { SECTIONS as sections, type Section } from './lib/Settings.svelte';
  import TitleBar from './lib/TitleBar.svelte';
  import { clockNow as time } from './lib/ticker.svelte';
  import { clock } from './lib/time';

  let { app }: { app: AppState } = $props();

  const SELECTED_KEY = 'presencedeck.selected';
  /** Edits are saved this long after the last keystroke. */
  const SAVE_DELAY = 400;

  // svelte-ignore state_referenced_locally
  let deck: DeckState = $state(app.deck);
  // svelte-ignore state_referenced_locally
  let discord: DiscordStatus = $state(app.discord);
  let selectedId: string | null = $state(null);
  let draft: Profile | null = $state(null);
  let savedJson = '';
  let errors: Record<string, string> = $state({});
  let tab: 'fields' | 'card' = $state('fields');
  let picker: 'large' | 'small' | null = $state(null);
  let menuOpen = $state(false);
  let renaming = $state(false);
  let confirmDelete = $state(false);
  let failure: string | null = $state(null);
  // svelte-ignore state_referenced_locally
  let settings: Settings = $state(app.settings);
  let mode: 'profiles' | 'settings' = $state('profiles');
  let section: Section = $state('general');
  // svelte-ignore state_referenced_locally
  let updates: Updates = $state(app.updates);
  let saveTimer: ReturnType<typeof setTimeout> | undefined;

  const live = $derived(deck.live);
  const isLive = $derived(live !== null && live.id === selectedId);
  // svelte-ignore state_referenced_locally
  let savedAccount: Account | null = $state(app.account);
  /** The account Discord reports now, else the one of the last connection. */
  const account = $derived((discord.state === 'connected' ? discord.user : null) ?? savedAccount);
  /** The account as the preview shows it: hidden by a setting. */
  const previewAccount = $derived(settings.preferences.showAccount ? account : null);
  const tinted = $derived(settings.preferences.bannerFromAvatar);
  /** Details typed in the tray panel, shown in Discord instead of the profile's. */
  const quickDetails = $derived(isLive && live ? live.details : null);
  /** The draft as Discord shows it. */
  const shown = $derived.by((): Profile | null => {
    const profile = draft;
    if (profile === null || quickDetails === null) {
      return profile;
    }
    return { ...profile, activity: { ...profile.activity, details: quickDetails } };
  });

  /** Buttons always have two slots in the editor. */
  function normalize(profile: Profile): Profile {
    const copy = $state.snapshot(profile);
    while (copy.activity.buttons.length < 2) {
      copy.activity.buttons.push({ label: '', url: '' });
    }
    return copy;
  }

  function snapshot(profile: Profile): string {
    return JSON.stringify(profile);
  }

  function show(id: string | null): void {
    const profile = deck.profiles.find((p) => p.id === id) ?? deck.profiles[0] ?? null;
    selectedId = profile?.id ?? null;
    draft = profile ? normalize(profile) : null;
    savedJson = draft ? snapshot(draft) : '';
    errors = {};
    renaming = false;
    menuOpen = false;
    if (selectedId !== null) {
      localStorage.setItem(SELECTED_KEY, selectedId);
    }
  }

  async function select(id: string): Promise<void> {
    if (id === selectedId) {
      return;
    }
    await flush();
    show(id);
  }

  /** Saves the draft now if it has unsaved edits. */
  async function flush(): Promise<void> {
    clearTimeout(saveTimer);
    saveTimer = undefined;
    if (draft === null) {
      return;
    }
    const profile = $state.snapshot(draft);
    const json = snapshot(profile);
    if (json === savedJson) {
      return;
    }
    savedJson = json;
    try {
      const saved = await saveProfile(profile);
      deck = saved.state;
      if (draft.id === profile.id) {
        errors = errorTexts(saved.errors);
      }
    } catch (error: unknown) {
      fail(error);
    }
  }

  // Every edit of the draft is saved shortly after typing stops.
  $effect(() => {
    if (draft === null) {
      return;
    }
    const json = snapshot($state.snapshot(draft));
    if (json === savedJson) {
      return;
    }
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void flush(), SAVE_DELAY);
  });

  function fail(error: unknown): void {
    console.error(error);
    failure = String(error);
  }

  async function openSettings(): Promise<void> {
    menuOpen = false;
    await flush();
    mode = 'settings';
  }

  /** The tray asks for a section by its name. */
  async function showSection(name: string | null): Promise<void> {
    const found = sections.find((item) => item === name);
    if (found !== undefined) {
      section = found;
      await openSettings();
    }
  }

  const SECTION_ICONS = {
    general: 'general',
    discord: 'plug',
    updates: 'download',
    data: 'folder',
    about: 'info',
  } as const;

  async function run(action: () => Promise<void>): Promise<void> {
    failure = null;
    try {
      await action();
    } catch (error: unknown) {
      fail(error);
    }
  }

  const addProfile = (): Promise<void> =>
    run(async () => {
      await flush();
      const created = await createProfile();
      deck = created.state;
      show(created.id);
      tab = 'fields';
      await startRename();
    });

  const duplicate = (): Promise<void> =>
    run(async () => {
      if (selectedId === null) return;
      await flush();
      const created = await duplicateProfile(selectedId);
      deck = created.state;
      show(created.id);
    });

  const move = (step: number): Promise<void> =>
    run(async () => {
      if (selectedId === null) return;
      const index = deck.profiles.findIndex((p) => p.id === selectedId);
      deck = await moveProfile(selectedId, Math.max(0, index + step));
      menuOpen = false;
    });

  const remove = (): Promise<void> =>
    run(async () => {
      if (selectedId === null) return;
      clearTimeout(saveTimer);
      const index = deck.profiles.findIndex((p) => p.id === selectedId);
      deck = await deleteProfile(selectedId);
      confirmDelete = false;
      show(deck.profiles[Math.max(0, index - 1)]?.id ?? null);
    });

  const start = (): Promise<void> =>
    run(async () => {
      if (selectedId === null) return;
      await flush();
      const result = await goLive(selectedId);
      if (Array.isArray(result)) {
        errors = errorTexts(result);
        tab = 'fields';
      } else {
        deck = result;
        errors = {};
      }
    });

  const stop = (): Promise<void> =>
    run(async () => {
      deck = await stopLive();
    });

  const sendRightAway = (): Promise<void> =>
    run(async () => {
      await flush();
      await sendNow();
    });

  const dropQuickDetails = (): Promise<void> =>
    run(async () => {
      const result = await setQuickDetails(null);
      if (!Array.isArray(result)) {
        deck = result;
      }
    });

  const cancelEdits = (): Promise<void> =>
    run(async () => {
      clearTimeout(saveTimer);
      deck = await revertLive();
      show(selectedId);
    });

  onMount(() => {
    show(app.select ?? localStorage.getItem(SELECTED_KEY));
    void showSection(app.section);
    const listeners = [
      onDiscordStatus((status) => {
        discord = status;
      }),
      onAccount((next) => {
        savedAccount = next;
      }),
      // The tray panel and the tray menu switch profiles too.
      onDeckState((state) => {
        deck = state;
        if (!state.profiles.some((p) => p.id === selectedId)) {
          show(null);
        }
      }),
      onSelectProfile((id) => void select(id)),
      onSettings((next) => {
        settings = next;
      }),
      onUpdates((next) => {
        updates = next;
      }),
      onShowSection((name) => void showSection(name)),
    ];
    // Unsaved edits are saved before the window goes away.
    const beforeUnload = (): void => void flush();
    window.addEventListener('beforeunload', beforeUnload);
    return () => {
      window.removeEventListener('beforeunload', beforeUnload);
      for (const listener of listeners) {
        void listener.then((stopListening) => {
          stopListening();
        });
      }
    };
  });

  // The core reports whole seconds; the bar counts down by itself between them.
  const pendingUntil = $derived(
    discord.state === 'connected' && discord.pendingIn !== null
      ? Date.now() + discord.pendingIn * 1000
      : null,
  );
  const pendingLeft = $derived(
    pendingUntil === null ? null : Math.max(1, Math.round((pendingUntil - time.now) / 1000)),
  );

  /** Short status under the account in the sidebar. */
  const statusLine = $derived.by((): string => {
    switch (discord.state) {
      case 'off':
        return t('status.off');
      case 'waiting':
        return t('status.waiting');
      case 'connected':
        return discord.rejected ? t('status.rejected') : t('status.connected');
      case 'invalidClientId':
        return t('status.invalidClientId');
    }
  });

  /** A problem worth a line under the title, if any. */
  const notice = $derived.by((): string | null => {
    switch (discord.state) {
      case 'waiting':
        return discord.accessDenied
          ? t('discord.status.accessDenied')
          : t('discord.status.waiting', { seconds: discord.retryIn });
      case 'connected':
        return discord.rejected
          ? t('discord.status.rejected', { message: discord.rejected })
          : null;
      case 'invalidClientId':
        return t('discord.status.invalidClientId');
      default:
        return null;
    }
  });

  const tone = $derived(
    discord.state === 'connected' && !discord.rejected
      ? 'on'
      : discord.state === 'waiting'
        ? 'wait'
        : discord.state === 'off'
          ? 'off'
          : 'error',
  );

  async function startRename(): Promise<void> {
    menuOpen = false;
    renaming = true;
    await tick();
    document.getElementById('title-input')?.focus();
  }
</script>

<svelte:window
  onclick={() => {
    menuOpen = false;
  }}
/>

<div class="window">
  <TitleBar frame={app.frame} />
  <div class="body">
    <nav aria-label={t('nav.label')}>
      {#if mode === 'settings'}
        <button
          type="button"
          class="nav back"
          onclick={() => {
            mode = 'profiles';
          }}
        >
          <Icon name="back" size={18} />{t('nav.profiles')}
        </button>
        <div class="grp">{t('settings.title')}</div>
        <div class="list">
          {#each sections as item (item)}
            <button
              type="button"
              class="nav"
              class:on={item === section}
              aria-current={item === section ? 'page' : undefined}
              onclick={() => {
                section = item;
              }}
            >
              <Icon name={SECTION_ICONS[item]} />
              <span class="name">{t(`settings.${item}`)}</span>
              {#if item === 'discord'}
                <span class="dot" data-tone={tone}></span>
              {:else if item === 'updates' && updates.remind}
                <span class="dot" data-tone="news" role="img" aria-label={t('updates.new')}></span>
              {/if}
            </button>
          {/each}
        </div>
      {:else}
        <div class="grp">{t('nav.profiles')}</div>
        <div class="list">
          {#each deck.profiles as profile (profile.id)}
            <button
              type="button"
              class="nav"
              class:on={profile.id === selectedId}
              aria-current={profile.id === selectedId ? 'page' : undefined}
              onclick={() => void select(profile.id)}
            >
              <span class="name">
                {(profile.id === selectedId ? draft?.title : profile.title)?.trim() ||
                  t('profile.untitled')}
              </span>
              {#if live?.id === profile.id}
                <span class="dot" data-tone={tone} aria-label={t('live.onAir')}></span>
              {/if}
            </button>
          {/each}
          <button type="button" class="nav add" onclick={() => void addProfile()}>
            <Icon name="add" size={18} />{t('nav.newProfile')}
          </button>
        </div>
      {/if}
      <div class="account">
        <div class="avatar">
          <Avatar {account} fallback="D" size={32} />
          <i data-tone={tone}></i>
        </div>
        <div class="who">
          <span class="user">{account === null ? 'Discord' : displayName(account)}</span>
          <span class="state">{statusLine}</span>
        </div>
        <button
          type="button"
          class="gear"
          class:on={mode === 'settings'}
          aria-label={t('settings.title')}
          aria-pressed={mode === 'settings'}
          title={t('settings.title')}
          onclick={() => {
            if (mode === 'settings') {
              mode = 'profiles';
            } else {
              void openSettings();
            }
          }}
        >
          <Icon name="settings" />
          {#if updates.remind && mode !== 'settings'}
            <span class="dot" data-tone="news" role="img" aria-label={t('updates.new')}></span>
          {/if}
        </button>
      </div>
    </nav>

    <main>
      {#if mode === 'settings'}
        <div class="scroll settings-scroll">
          <SettingsView
            {section}
            {settings}
            {account}
            {discord}
            version={app.version}
            {updates}
            onsettings={(next) => {
              settings = next;
            }}
          />
        </div>
      {:else if draft !== null}
        <div class="head">
          <div class="title-row">
            {#if renaming}
              <input
                id="title-input"
                class="in title-input"
                class:bad={errors['title'] !== undefined}
                aria-label={t('field.title')}
                maxlength="60"
                bind:value={draft.title}
                onkeydown={(event) => {
                  if (event.key === 'Enter' || event.key === 'Escape') {
                    renaming = false;
                  }
                }}
                onblur={() => {
                  renaming = false;
                }}
              />
            {:else}
              <h1>
                <button
                  type="button"
                  class="title"
                  title={t('action.rename')}
                  onclick={startRename}
                >
                  {draft.title.trim() || t('profile.untitled')}
                </button>
              </h1>
            {/if}
            {#if isLive && live}
              <span class="onair">
                <span class="dot" data-tone={tone}></span>{t('live.onAir')}
                <span class="num">{clock(time.now - live.on)}</span>
              </span>
              <button type="button" class="b" onclick={() => void stop()}>
                <Icon name="stop" size={18} />{t('action.stop')}
              </button>
            {:else}
              <button type="button" class="b go" onclick={() => void start()}>
                <Icon name="play" size={18} />{live ? t('action.switch') : t('action.start')}
              </button>
            {/if}
            <div class="menu-wrap">
              <button
                type="button"
                class="b icon"
                aria-label={t('action.more')}
                aria-haspopup="menu"
                aria-expanded={menuOpen}
                onclick={(event) => {
                  event.stopPropagation();
                  menuOpen = !menuOpen;
                }}
              >
                <Icon name="more" />
              </button>
              {#if menuOpen}
                <div class="menu" role="menu">
                  <button type="button" role="menuitem" onclick={startRename}>
                    <Icon name="edit" size={18} />{t('action.rename')}
                  </button>
                  <button type="button" role="menuitem" onclick={() => void duplicate()}>
                    <Icon name="copy" size={18} />{t('action.duplicate')}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    disabled={deck.profiles[0]?.id === selectedId}
                    onclick={() => void move(-1)}
                  >
                    <Icon name="up" size={18} />{t('action.moveUp')}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    disabled={deck.profiles.at(-1)?.id === selectedId}
                    onclick={() => void move(1)}
                  >
                    <span class="down"><Icon name="up" size={18} /></span>{t('action.moveDown')}
                  </button>
                  <div class="hr"></div>
                  <button
                    type="button"
                    role="menuitem"
                    class="danger"
                    disabled={deck.profiles.length < 2}
                    onclick={() => {
                      menuOpen = false;
                      confirmDelete = true;
                    }}
                  >
                    <Icon name="delete" size={18} />{t('action.delete')}
                  </button>
                </div>
              {/if}
            </div>
          </div>
          {#if errors['title']}
            <span class="err">{t('field.title')}: {errors['title']}</span>
          {/if}
          {#if isLive && notice}
            <p class="notice"><Icon name="warning" size={16} />{notice}</p>
          {/if}
          {#if failure}
            <p class="notice bad"><Icon name="warning" size={16} />{failure}</p>
          {/if}
          <div class="tabs" role="tablist">
            <button
              type="button"
              role="tab"
              class="tab"
              aria-selected={tab === 'fields'}
              onclick={() => {
                tab = 'fields';
              }}
            >
              {t('tab.fields')}
            </button>
            <button
              type="button"
              role="tab"
              class="tab"
              aria-selected={tab === 'card'}
              onclick={() => {
                tab = 'card';
              }}
            >
              {t('tab.card')}
            </button>
          </div>
        </div>

        <div class="scroll">
          {#if tab === 'fields'}
            <div class="fields">
              <div class="form">
                <FieldsTab
                  bind:profile={draft}
                  {errors}
                  onimage={(small) => {
                    picker = small ? 'small' : 'large';
                  }}
                />
              </div>
              <div class="side">
                <span class="lab">{isLive ? t('preview.nowInDiscord') : t('preview.title')}</span>
                <Preview
                  profile={shown ?? draft}
                  account={previewAccount}
                  {tinted}
                  on={isLive && live ? live.on : null}
                  launched={deck.launched}
                />
                {#if !isLive}
                  <span class="help">{t('preview.offAirHint')}</span>
                {:else if quickDetails !== null}
                  <span class="help">{t('preview.quickDetails')}</span>
                  <button
                    type="button"
                    class="b text quick"
                    onclick={() => void dropQuickDetails()}
                  >
                    {t('action.profileDetails')}
                  </button>
                {/if}
              </div>
            </div>
          {:else}
            <CardTab
              bind:profile={draft}
              {errors}
              account={previewAccount}
              {tinted}
              on={isLive && live ? live.on : null}
              launched={deck.launched}
              onimage={(small) => {
                picker = small ? 'small' : 'large';
              }}
            />
          {/if}
        </div>

        {#if isLive && pendingLeft !== null}
          <div class="bar" role="status">
            <span class="grow">
              {t('pending.text')}
              <span class="num">{t('pending.seconds', { seconds: pendingLeft })}</span>
            </span>
            <button type="button" class="b text" onclick={() => void cancelEdits()}>
              {t('action.cancel')}
            </button>
            <button type="button" class="b go" onclick={() => void sendRightAway()}>
              <Icon name="send" size={18} />{t('action.sendNow')}
            </button>
          </div>
        {/if}
      {:else}
        <div class="empty">
          <p>{t('profile.none')}</p>
          <button type="button" class="b go" onclick={() => void addProfile()}>
            <Icon name="add" size={18} />{t('nav.newProfile')}
          </button>
        </div>
      {/if}
    </main>
  </div>
</div>

{#if picker !== null && draft !== null}
  {@const which = picker}
  <ImagePicker
    small={which === 'small'}
    image={draft.activity[which]}
    sharedApp={draft.clientId.trim() === ''}
    oncancel={() => {
      picker = null;
    }}
    onpick={(image, text) => {
      if (draft) {
        draft.activity[which] = { ...draft.activity[which], image, text };
      }
      picker = null;
    }}
  />
{/if}

{#if confirmDelete && draft !== null}
  <div
    class="scrim"
    role="presentation"
    onkeydown={(event) => {
      if (event.key === 'Escape') confirmDelete = false;
    }}
  >
    <div class="confirm" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title">
      <h2 id="confirm-title">
        {t('delete.title', { title: draft.title.trim() || t('profile.untitled') })}
      </h2>
      <p class="help">{isLive ? t('delete.textLive') : t('delete.text')}</p>
      <div class="actions">
        <button
          type="button"
          class="b text"
          onclick={() => {
            confirmDelete = false;
          }}
        >
          {t('action.cancel')}
        </button>
        <button type="button" class="b danger" onclick={() => void remove()}>
          {t('action.delete')}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  nav {
    display: flex;
    flex-direction: column;
    width: 236px;
    flex: none;
    padding: 4px 12px 12px;
    background: var(--chrome);
  }

  .grp {
    padding: 14px 10px 6px;
    font-size: 12px;
    font-weight: 700;
    color: var(--tx3);
  }

  .list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
  }

  .nav {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx2);
    font: inherit;
    font-size: 15px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    transition:
      background-color 150ms var(--ease),
      color 150ms var(--ease);
  }

  .nav:hover {
    background: var(--hover);
    color: var(--tx);
  }

  .nav.on {
    background: var(--active);
    color: var(--tx);
  }

  .nav.add {
    color: var(--tx3);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dot {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--led-off);
  }

  .dot[data-tone='on'],
  .avatar i[data-tone='on'] {
    background: var(--led);
  }

  .dot[data-tone='wait'],
  .avatar i[data-tone='wait'] {
    background: var(--warn);
  }

  .dot[data-tone='error'],
  .avatar i[data-tone='error'] {
    background: var(--danger);
  }

  .dot[data-tone='news'] {
    background: var(--news);
  }

  .account {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
    padding: 6px 6px 6px 8px;
    border-radius: 8px;
    background: var(--base);
  }

  .avatar {
    position: relative;
    width: 32px;
    height: 32px;
    flex: none;
  }

  .avatar i {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--led-off);
    box-shadow: 0 0 0 3px var(--base);
  }

  .gear .dot {
    position: absolute;
    top: 4px;
    right: 4px;
    box-shadow: 0 0 0 2px var(--base);
  }

  .gear {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    flex: none;
    margin-left: auto;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx3);
    cursor: pointer;
    transition:
      background-color 150ms var(--ease),
      color 150ms var(--ease);
  }

  .gear:hover,
  .gear.on {
    background: var(--hover);
    color: var(--tx);
  }

  .gear.on {
    background: var(--active);
  }

  .nav.back {
    margin-top: 8px;
    color: var(--tx3);
  }

  .settings-scroll {
    padding: 28px 40px 40px;
  }

  .who {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .user {
    font-size: 14px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .state {
    font-size: 12px;
    color: var(--tx3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  main {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--base);
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 22px 40px 0;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 36px;
  }

  h1 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  .title {
    max-width: 100%;
    padding: 2px 6px;
    margin-left: -6px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font: inherit;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: text;
  }

  .title:hover {
    background: var(--hover);
  }

  .title-input {
    flex: 1;
    height: 36px;
    font-size: 18px;
    font-weight: 700;
  }

  .onair {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    color: var(--tx2);
  }

  .num {
    color: var(--tx);
    font-variant-numeric: tabular-nums;
  }

  .menu-wrap {
    position: relative;
  }

  .menu {
    position: absolute;
    right: 0;
    top: 40px;
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 220px;
    padding: 6px;
    border-radius: 8px;
    background: var(--raised);
    box-shadow: var(--shadow);
    animation: pop 150ms var(--ease);
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }

  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx);
    font: inherit;
    font-size: 14px;
    text-align: left;
    cursor: pointer;
  }

  .menu button:hover:not(:disabled) {
    background: var(--hover);
  }

  .menu button:disabled {
    color: var(--tx3);
    cursor: default;
  }

  .menu .danger:not(:disabled) {
    color: var(--danger);
  }

  .menu .hr {
    margin: 4px 0;
  }

  .down {
    line-height: 0;
    transform: rotate(180deg);
  }

  .notice {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    line-height: 18px;
    color: var(--warn);
  }

  .notice.bad {
    color: var(--danger);
  }

  .tabs {
    display: flex;
    gap: 24px;
    box-shadow: inset 0 -1px 0 var(--line);
  }

  .tab {
    height: 36px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--tx3);
    font: inherit;
    font-size: 15px;
    font-weight: 500;
    cursor: pointer;
  }

  .tab[aria-selected='true'] {
    color: var(--tx);
    font-weight: 600;
    box-shadow: inset 0 -2px 0 var(--tx);
  }

  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 18px 40px 0;
  }

  .fields {
    display: flex;
    gap: 40px;
    align-items: flex-start;
  }

  .form {
    flex: 1;
    min-width: 0;
  }

  .side {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 300px;
    flex: none;
  }

  .side .quick {
    align-self: flex-start;
    margin-left: -10px;
  }

  .bar {
    position: absolute;
    left: 40px;
    right: 40px;
    bottom: 20px;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 52px;
    padding: 0 10px 0 16px;
    border-radius: 8px;
    background: var(--bar);
    box-shadow: var(--shadow);
    font-size: 15px;
    font-weight: 500;
    animation: rise 180ms var(--ease);
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }

  .grow {
    flex: 1;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--tx2);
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
    margin: 0;
    font-size: 18px;
    font-weight: 700;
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

  @media (max-width: 1080px) {
    .fields {
      flex-direction: column-reverse;
    }

    .side {
      position: static;
    }
  }
</style>
