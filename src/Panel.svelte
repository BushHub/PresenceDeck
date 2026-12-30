<!--
  The tray panel: what is on air, the on/off switch, details for right now,
  the profiles and a way into the main window. It only shows the core state.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import {
    closePanel,
    goLive,
    onDeckState,
    onDiscordStatus,
    onUpdates,
    openUpdates,
    openWindow,
    panelReady,
    quit,
    setQuickDetails,
    toggleLive,
    type AppState,
    type DeckState,
    type DiscordStatus,
    type FieldError,
    type Updates,
  } from './lib/core';
  import { errorTexts } from './lib/errors';
  import { t, type MessageKey } from './lib/i18n';
  import Icon from './lib/Icon.svelte';
  import { previewUrl } from './lib/library';
  import Switch from './lib/Switch.svelte';
  import { clockNow as time } from './lib/ticker.svelte';
  import { timeLine } from './lib/timeline';

  let { app }: { app: AppState } = $props();

  /** Discord takes 2 to 128 characters of details. */
  const DETAILS_MAX = 128;

  // svelte-ignore state_referenced_locally
  let deck: DeckState = $state(app.deck);
  // svelte-ignore state_referenced_locally
  let discord: DiscordStatus = $state(app.discord);
  // svelte-ignore state_referenced_locally
  let updates: Updates = $state(app.updates);
  /** A profile that could not go on air because of its errors. */
  let broken: string | null = $state(null);
  let quick = $state('');
  let editing = $state(false);
  let quickError: string | null = $state(null);
  let failure: string | null = $state(null);
  let root: HTMLElement | undefined = $state();

  const live = $derived(deck.live);
  const current = $derived(deck.profiles.find((p) => p.id === live?.id) ?? null);
  const resume = $derived(deck.profiles.find((p) => p.id === deck.resume) ?? null);
  const shownDetails = $derived(live?.details ?? current?.activity.details ?? '');
  const brokenTitle = $derived(deck.profiles.find((p) => p.id === broken)?.title ?? '');

  // The field follows what Discord shows, except while the user types.
  $effect(() => {
    if (!editing) {
      quick = shownDetails;
    }
  });

  const tone = $derived.by((): 'on' | 'wait' | 'error' | 'off' => {
    if (live === null) {
      return 'off';
    }
    switch (discord.state) {
      case 'connected':
        return discord.rejected ? 'error' : 'on';
      case 'waiting':
        return 'wait';
      case 'invalidClientId':
        return 'error';
      case 'off':
        return 'off';
    }
  });

  const statusText = $derived.by((): string => {
    if (live === null || current === null) {
      return t('panel.hidden');
    }
    switch (discord.state) {
      case 'waiting':
        return discord.accessDenied ? t('panel.accessDenied') : t('status.waiting');
      case 'connected':
        return discord.rejected
          ? t('status.rejected')
          : t('panel.onAir', { title: title(current.title) });
      case 'invalidClientId':
        return t('status.invalidClientId');
      case 'off':
        return t('panel.hidden');
    }
  });

  const appName = $derived(
    current === null
      ? ''
      : current.activity.name.trim() ||
          (current.clientId.trim() ? t('preview.ownApp') : 'PresenceDeck'),
  );

  const timeText = $derived.by((): string | null => {
    if (current === null || live === null) {
      return null;
    }
    const line = timeLine(current, live.on, deck.launched, time.now);
    if (line === null) {
      return null;
    }
    if (line.game) {
      return t('preview.elapsed', { time: line.text });
    }
    return line.share === null ? line.text : `${line.text} / ${line.total}`;
  });

  function title(text: string): string {
    return text.trim() || t('profile.untitled');
  }

  async function run(action: () => Promise<void>): Promise<void> {
    failure = null;
    try {
      await action();
    } catch (error: unknown) {
      console.error(error);
      failure = String(error);
    }
  }

  /** Applies a result of the core, or keeps the errors that refused it. */
  function apply(result: DeckState | FieldError[], id: string | null): boolean {
    if (Array.isArray(result)) {
      broken = id;
      return false;
    }
    deck = result;
    broken = null;
    return true;
  }

  const toggle = (): Promise<void> =>
    run(async () => {
      const id = deck.resume;
      apply(await toggleLive(), id);
    });

  const pick = (id: string): Promise<void> =>
    run(async () => {
      if (live?.id === id) {
        return;
      }
      apply(await goLive(id), id);
    });

  const sendQuick = (text: string | null): Promise<void> =>
    run(async () => {
      quickError = null;
      const result = await setQuickDetails(text);
      if (Array.isArray(result)) {
        const texts = errorTexts(result);
        quickError = texts['details'] ?? Object.values(texts)[0] ?? null;
        return;
      }
      deck = result;
      if (text === null) {
        quick = shownDetails;
      }
    });

  function onKey(event: KeyboardEvent): void {
    if (event.key !== 'Escape') {
      return;
    }
    // The first Escape drops what was typed, the next one closes the panel.
    if (editing && quick !== shownDetails) {
      quick = shownDetails;
      quickError = null;
      return;
    }
    void closePanel();
  }

  onMount(() => {
    const listeners = [
      onDiscordStatus((status) => {
        discord = status;
      }),
      onDeckState((state) => {
        deck = state;
      }),
      onUpdates((next) => {
        updates = next;
      }),
    ];
    // The core places the panel by its height, so it reports it now, while
    // the panel is still hidden and paints nothing, and then every change.
    const report = (): void => {
      if (root) {
        void panelReady(Math.ceil(root.getBoundingClientRect().height));
      }
    };
    const observer = new ResizeObserver(report);
    if (root) {
      observer.observe(root);
    }
    report();
    return () => {
      observer.disconnect();
      for (const listener of listeners) {
        void listener.then((stopListening) => {
          stopListening();
        });
      }
    };
  });
</script>

<svelte:window onkeydown={onKey} />

<section class="panel" aria-label="PresenceDeck" bind:this={root}>
  <header>
    <svg class="logo" viewBox="12 12 232 232" width="20" height="20" aria-hidden="true">
      <rect x="24" y="40" width="208" height="196" rx="56" class="led" data-tone={tone} />
      <rect
        x="24"
        y="16"
        width="208"
        height="164"
        rx="56"
        fill="#2A2833"
        stroke="#3B3946"
        stroke-width="8"
      />
      <rect x="58" y="40" width="110" height="110" rx="28" fill="#F4F3F7" />
      <circle cx="168" cy="146" r="40" fill="#2A2833" />
      <circle cx="168" cy="146" r="27" class="led" data-tone={tone} />
    </svg>
    <div class="who">
      <span class="app">PresenceDeck</span>
      <span class="status"><i data-tone={tone}></i>{statusText}</span>
    </div>
    <Switch
      checked={live !== null}
      label={t('panel.show')}
      disabled={deck.profiles.length === 0}
      onchange={() => void toggle()}
    />
  </header>

  <div class="now">
    {#if live !== null && current !== null}
      <span class="verb">{t(`preview.kind.${current.activity.kind}` as MessageKey)}</span>
      <div class="card">
        {#if current.activity.large.image.trim()}
          {@const url = previewUrl(current.activity.large.image)}
          {#if url !== null}
            <span class="img" style:background-image="url('{url}')"></span>
          {:else}
            <span class="img empty"><Icon name="image" size={22} /></span>
          {/if}
        {/if}
        <div class="lines">
          <span class="name">{appName}</span>
          {#if shownDetails.trim()}<span>{shownDetails}</span>{/if}
          {#if current.activity.state.trim()}
            <span class="dim">{current.activity.state}</span>
          {/if}
          {#if timeText !== null}<span class="time">{timeText}</span>{/if}
        </div>
      </div>
    {:else}
      <span class="off-title">{t('panel.hiddenTitle')}</span>
      {#if resume !== null}
        <span class="help">{t('panel.hiddenText', { title: title(resume.title) })}</span>
      {/if}
    {/if}
  </div>

  {#if broken !== null}
    <div class="alert" role="alert">
      <Icon name="warning" size={16} />
      <span>{t('panel.broken', { title: title(brokenTitle) })}</span>
      <button type="button" class="b text" onclick={() => void openWindow(broken)}>
        {t('panel.fix')}
      </button>
    </div>
  {/if}
  {#if failure !== null}
    <p class="alert" role="alert"><Icon name="warning" size={16} />{failure}</p>
  {/if}

  <div class="quick">
    <label for="quick-details">{t('panel.quickLabel')}</label>
    <div class="box">
      <input
        id="quick-details"
        class="in"
        class:bad={quickError !== null}
        maxlength={DETAILS_MAX}
        disabled={live === null}
        bind:value={quick}
        onfocus={() => {
          editing = true;
        }}
        onblur={() => {
          editing = false;
        }}
        onkeydown={(event) => {
          if (event.key === 'Enter') {
            void sendQuick(quick);
          }
        }}
      />
      {#if live !== null && live.details !== null}
        <button
          type="button"
          class="reset"
          title={t('action.profileDetails')}
          aria-label={t('action.profileDetails')}
          onclick={() => void sendQuick(null)}
        >
          <Icon name="dismiss" size={16} />
        </button>
      {:else}
        <span class="cnt">{DETAILS_MAX - quick.length}</span>
      {/if}
    </div>
    {#if quickError !== null}
      <span class="err">{quickError}</span>
    {:else}
      <span class="help">{live === null ? t('panel.quickOff') : t('panel.quickHelp')}</span>
    {/if}
  </div>

  <div class="hr"></div>

  <div class="profiles" role="radiogroup" aria-label={t('nav.profiles')}>
    <span class="grp">{t('nav.profiles')}</span>
    <div class="list">
      {#each deck.profiles as profile (profile.id)}
        {@const url = previewUrl(profile.activity.large.image)}
        <button
          type="button"
          class="row"
          class:on={live?.id === profile.id}
          role="radio"
          aria-checked={live?.id === profile.id}
          onclick={() => void pick(profile.id)}
        >
          {#if url !== null}
            <span class="thumb" style:background-image="url('{url}')"></span>
          {:else}
            <span class="thumb empty"><Icon name="image" size={14} /></span>
          {/if}
          <span class="grow">{title(profile.title)}</span>
          {#if live?.id === profile.id}<Icon name="checkmark" size={18} />{/if}
        </button>
      {/each}
    </div>
  </div>

  <div class="hr"></div>

  <div class="actions">
    {#if updates.remind && updates.version !== null}
      <button type="button" class="row" onclick={() => void openUpdates()}>
        <Icon name="download" size={18} />
        <span class="grow">{t('tray.update', { version: updates.version })}</span>
        <span class="news"></span>
      </button>
    {/if}
    <button type="button" class="row" onclick={() => void openWindow()}>
      <Icon name="open" size={18} /><span class="grow">{t('tray.open')}</span>
    </button>
    <button type="button" class="row" onclick={() => void quit()}>
      <Icon name="quit" size={18} /><span class="grow">{t('panel.quit')}</span>
    </button>
  </div>
</section>

<style>
  :global(html),
  :global(body) {
    background: var(--raised);
  }

  :global(#app) {
    height: auto;
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 12px 8px;
    font-size: 14px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 4px;
  }

  .logo {
    flex: none;
  }

  .led {
    fill: var(--led-off);
    transition: fill 180ms var(--ease);
  }

  .who {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .app {
    font-size: 15px;
    font-weight: 700;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    color: var(--tx2);
    font-size: 12px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .status i {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--led-off);
    transition: background-color 180ms var(--ease);
  }

  .status i[data-tone='on'] {
    background: var(--led);
  }

  .status i[data-tone='wait'] {
    background: var(--warn);
  }

  .status i[data-tone='error'] {
    background: var(--danger);
  }

  .led[data-tone='on'] {
    fill: var(--led);
  }

  .led[data-tone='wait'] {
    fill: var(--warn);
  }

  .led[data-tone='error'] {
    fill: var(--danger);
  }

  .now {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: 8px;
    background: var(--base);
  }

  .verb {
    color: var(--tx2);
    font-size: 12px;
    font-weight: 600;
  }

  .card {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .img {
    flex: none;
    width: 52px;
    height: 52px;
    border-radius: 8px;
    background-position: center;
    background-size: cover;
  }

  .img.empty,
  .thumb.empty {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--btn);
    color: var(--tx3);
  }

  .lines {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    font-size: 13px;
    line-height: 18px;
  }

  .lines span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .name {
    font-size: 14px;
    font-weight: 700;
  }

  .dim {
    color: var(--tx2);
  }

  .time {
    color: var(--tx3);
    font-variant-numeric: tabular-nums;
  }

  .off-title {
    padding-top: 4px;
    font-weight: 600;
  }

  .now .help {
    padding-bottom: 4px;
  }

  .help,
  .err {
    font-size: 12px;
    line-height: 16px;
  }

  .alert {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    padding: 0 4px;
    color: var(--warn);
    font-size: 12px;
    line-height: 16px;
  }

  .alert span {
    flex: 1;
  }

  .alert .b {
    height: 28px;
    font-size: 12px;
  }

  .quick {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0 4px;
  }

  label {
    font-size: 13px;
    font-weight: 600;
  }

  .box {
    position: relative;
    display: flex;
    align-items: center;
  }

  .box .in {
    height: 36px;
    padding: 0 44px 0 10px;
    font-size: 14px;
  }

  .box .in:disabled {
    opacity: 0.6;
  }

  .cnt {
    position: absolute;
    right: 10px;
    color: var(--tx3);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .reset {
    position: absolute;
    right: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx3);
    cursor: pointer;
    transition:
      background-color 150ms var(--ease),
      color 150ms var(--ease);
  }

  .reset:hover {
    background: var(--hover);
    color: var(--tx);
  }

  .hr {
    margin: 0 4px;
  }

  .profiles,
  .actions {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 228px;
    overflow-y: auto;
  }

  .grp {
    padding: 4px 8px;
    color: var(--tx3);
    font-size: 12px;
    font-weight: 700;
  }

  .row {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 36px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx2);
    font: inherit;
    font-size: 14px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    transition:
      background-color 150ms var(--ease),
      color 150ms var(--ease);
  }

  .row:hover {
    background: var(--hover);
    color: var(--tx);
  }

  .row.on {
    color: var(--tx);
  }

  .news {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--news);
  }

  .grow {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .thumb {
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background-position: center;
    background-size: cover;
  }
</style>
