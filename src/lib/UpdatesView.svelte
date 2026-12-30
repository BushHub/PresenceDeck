<!-- The Updates section of the settings: the state of the updater and its switches. -->
<script lang="ts">
  import {
    cancelUpdate,
    checkUpdates,
    installUpdate,
    openLink,
    snoozeUpdate,
    type Preferences,
    type Updates,
  } from './core';
  import { getLocale, t } from './i18n';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import Switch from './Switch.svelte';

  let {
    updates,
    version,
    preferences,
    releases,
    onsave,
    run,
  }: {
    updates: Updates;
    /** The version of this copy. */
    version: string;
    preferences: Preferences;
    /** The releases page. */
    releases: string;
    onsave: (change: Partial<Preferences>) => void;
    run: (action: () => Promise<void>) => void;
  } = $props();

  const next = $derived(updates.version ?? '');
  const manual = $derived(updates.method === 'manual');

  /** «Checked today at 14:20.» */
  const checked = $derived.by((): string => {
    if (updates.checkedAt === null) {
      return '';
    }
    const at = new Date(updates.checkedAt);
    const time = at.toLocaleTimeString(getLocale(), { hour: '2-digit', minute: '2-digit' });
    if (at.toDateString() === new Date().toDateString()) {
      return t('updates.checkedToday', { time });
    }
    const date = at.toLocaleDateString(getLocale(), { day: 'numeric', month: 'long' });
    return t('updates.checkedAt', { date, time });
  });

  function megabytes(bytes: number): string {
    return (bytes / 1_000_000).toLocaleString(getLocale(), {
      minimumFractionDigits: 1,
      maximumFractionDigits: 1,
    });
  }

  const progress = $derived.by((): { text: string; share: number | null } | null => {
    if (updates.state !== 'downloading') {
      return null;
    }
    const received = megabytes(updates.received);
    const text =
      updates.total === null
        ? t('updates.progressUnknown', { received })
        : t('updates.progress', { received, total: megabytes(updates.total) });
    return {
      text: `${text} ${updates.restart ? t('updates.thenRestart') : t('updates.thenWait')}`,
      share: updates.total ? Math.min(100, (updates.received / updates.total) * 100) : null,
    };
  });

  const failure = $derived.by((): string => {
    if (updates.state !== 'failed') {
      return '';
    }
    const reason = t(`updates.reason.${updates.reason}`);
    const again = updates.step === 'check' && preferences.checkUpdates;
    return again ? `${reason} ${t('updates.againInHour')}` : reason;
  });

  /** «Try again» repeats the step that failed. */
  function retry(): void {
    run(updates.state === 'failed' && updates.step !== 'check' ? installUpdate : checkUpdates);
  }
</script>

<h1>{t('settings.updates')}</h1>

<div class="card" aria-live="polite">
  {#if updates.state === 'failed'}
    <div class="row">
      <span class="led"></span>
      <div class="txt">
        <span class="title">{t(`updates.failed.${updates.step}`)}</span>
        <span class="help">{failure}</span>
      </div>
      {#if updates.reason === 'other'}
        <button type="button" class="b text" onclick={() => run(() => openLink(releases))}>
          {t('updates.releasePage')}
        </button>
      {/if}
      <button type="button" class="b" onclick={retry}>
        <Icon name="refresh" size={16} />{t('updates.retry')}
      </button>
    </div>
  {:else if updates.state === 'available'}
    <div class="row">
      <Logo size={40} />
      <div class="txt">
        <span class="title">{t('updates.available', { version: next })}</span>
        <span class="help meta">
          {t('updates.yours', { version })}
          {#if updates.ready}
            <span class="ok"><Icon name="shield" size={14} />{t('updates.verified')}</span>
          {/if}
        </span>
      </div>
    </div>
    {#if updates.notes.length > 0}
      <div class="notes">
        <span class="lab">{t('updates.notes')}</span>
        <ul>
          {#each updates.notes as note, index (index)}
            <li>{note}</li>
          {/each}
        </ul>
      </div>
    {/if}
    <div class="row actions">
      {#if manual}
        <button type="button" class="b go" onclick={() => run(() => openLink(releases))}>
          {t('updates.releasePage')}
        </button>
      {:else}
        <button type="button" class="b go" onclick={() => run(installUpdate)}>
          {t('updates.install')}
        </button>
      {/if}
      {#if updates.remind}
        <button type="button" class="b text" onclick={() => run(snoozeUpdate)}>
          {t('updates.later')}
        </button>
      {/if}
      <span class="help hint">
        {manual
          ? t('updates.manualHint')
          : updates.method === 'package'
            ? t('updates.packageHint')
            : t('updates.installHint')}
      </span>
    </div>
  {:else if progress !== null}
    <div class="row">
      <Logo size={40} />
      <div class="txt">
        <span class="title">{t('updates.downloading', { version: next })}</span>
        <span class="help num">{progress.text}</span>
      </div>
      <button type="button" class="b text" onclick={() => run(cancelUpdate)}>
        {t('action.cancel')}
      </button>
    </div>
    <div
      class="bar"
      role="progressbar"
      aria-label={t('updates.downloading', { version: next })}
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={progress.share === null ? undefined : Math.round(progress.share)}
    >
      <i style:width="{progress.share ?? 0}%"></i>
    </div>
  {:else if updates.state === 'installing'}
    <div class="row">
      <Logo size={40} />
      <div class="txt">
        <span class="title">{t('updates.installing', { version: next })}</span>
        <span class="help">{t('updates.installingText')}</span>
      </div>
    </div>
  {:else}
    <div class="row">
      <Logo size={40} />
      <div class="txt">
        <span class="title">{t('updates.current', { version })}</span>
        <span class="help">
          {#if updates.state === 'checking'}
            {t('updates.checking')}
          {:else if updates.state === 'latest'}
            {t('updates.latest')} {checked}
          {:else}
            {t('updates.idle')}
          {/if}
        </span>
      </div>
      <button
        type="button"
        class="b"
        disabled={updates.state === 'checking'}
        onclick={() => run(checkUpdates)}
      >
        <Icon name="refresh" size={16} />{t('updates.check')}
      </button>
    </div>
  {/if}
</div>

<div>
  <div class="line">
    <div class="txt">
      <span class="lab">{t('updates.auto')}</span>
      <span class="help">{t('updates.autoHint')}</span>
    </div>
    <Switch
      checked={preferences.checkUpdates}
      label={t('updates.auto')}
      onchange={(on) => onsave({ checkUpdates: on })}
    />
  </div>
  {#if updates.method === 'direct'}
    <div class="line">
      <div class="txt">
        <span class="lab">{t('updates.prefetch')}</span>
        <span class="help">{t('updates.prefetchHint')}</span>
      </div>
      <Switch
        checked={preferences.prefetchUpdates}
        label={t('updates.prefetch')}
        onchange={(on) => onsave({ prefetchUpdates: on })}
      />
    </div>
  {/if}
</div>
<p class="help">{t('updates.signed')}</p>

<style>
  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 16px;
    border-radius: 8px;
    background: var(--raised);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .actions {
    gap: 8px;
  }

  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .title {
    font-size: 16px;
    font-weight: 700;
  }

  .lab {
    font-size: 15px;
    font-weight: 600;
  }

  .help {
    margin: 0;
    font-size: 13px;
    line-height: 18px;
  }

  .hint {
    flex: 1;
    text-align: right;
  }

  .meta,
  .ok {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ok {
    gap: 4px;
    color: var(--ok);
  }

  .num {
    font-variant-numeric: tabular-nums;
  }

  .notes {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .notes .lab {
    font-size: 14px;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 200px;
    margin: 0;
    padding-left: 18px;
    overflow-y: auto;
    font-size: 14px;
    line-height: 20px;
    color: var(--tx2);
  }

  .led {
    width: 10px;
    height: 10px;
    margin: 0 4px;
    flex: none;
    border-radius: 50%;
    background: var(--warn);
  }

  .bar {
    height: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: var(--field);
  }

  .bar i {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: var(--led);
    transition: width 150ms linear;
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
</style>
