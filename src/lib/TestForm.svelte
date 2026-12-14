<!--
  Temporary form to check the Discord core before the editor exists.
  The editor with profiles and live preview replaces it in the next stage.
-->
<script lang="ts">
  import {
    applyActivity,
    stopActivity,
    type ActivityButton,
    type ActivityImage,
    type ActivityKind,
    type ActivityRequest,
    type StatusDisplay,
  } from './core';
  import { errorTexts } from './errors';
  import { t } from './i18n';
  import type { Snippet } from 'svelte';

  type TimerMode = 'none' | 'elapsed' | 'countdown' | 'range';

  interface Form {
    clientId: string;
    kind: ActivityKind;
    statusDisplay: StatusDisplay;
    name: string;
    details: string;
    detailsUrl: string;
    state: string;
    stateUrl: string;
    large: ActivityImage;
    small: ActivityImage;
    timer: TimerMode;
    minutes: string;
    partyId: string;
    partySize: string;
    partyMax: string;
    buttons: [ActivityButton, ActivityButton];
  }

  const STORAGE_KEY = 'presencedeck.checkForm';
  const KINDS: ActivityKind[] = ['playing', 'listening', 'watching', 'competing'];
  const DISPLAYS: StatusDisplay[] = ['name', 'details', 'state'];
  const TIMERS: TimerMode[] = ['none', 'elapsed', 'countdown', 'range'];

  let { sharedClientId, status }: { sharedClientId: string; status: Snippet } = $props();

  function emptyForm(): Form {
    const image = (): ActivityImage => ({ image: '', text: '', url: '' });
    const button = (): ActivityButton => ({ label: '', url: '' });
    return {
      clientId: '',
      kind: 'playing',
      statusDisplay: 'name',
      name: '',
      details: '',
      detailsUrl: '',
      state: '',
      stateUrl: '',
      large: image(),
      small: image(),
      timer: 'none',
      minutes: '10',
      partyId: '',
      partySize: '',
      partyMax: '',
      buttons: [button(), button()],
    };
  }

  // The window is destroyed on close, so the form keeps its values here.
  function loadForm(): Form {
    try {
      const saved = localStorage.getItem(STORAGE_KEY);
      if (saved) {
        return { ...emptyForm(), ...(JSON.parse(saved) as Partial<Form>) };
      }
    } catch {
      // A broken saved form starts empty.
    }
    return emptyForm();
  }

  let form: Form = $state(loadForm());
  let errors: Record<string, string> = $state({});
  let busy = $state(false);

  const clientId = $derived(form.clientId.trim() || sharedClientId);

  $effect(() => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(form));
  });

  /** Whole number or empty. Anything else is a local error. */
  function count(text: string, field: string, local: Record<string, string>): number | null {
    const trimmed = text.trim();
    if (trimmed === '') {
      return null;
    }
    if (!/^\d+$/.test(trimmed)) {
      local[field] = t('error.positive');
      return null;
    }
    return Number(trimmed);
  }

  function timestamps(local: Record<string, string>): { start: number | null; end: number | null } {
    const now = Date.now();
    const minutes = count(form.minutes, 'minutes', local) ?? 0;
    const end = now + minutes * 60_000;
    switch (form.timer) {
      case 'none':
        return { start: null, end: null };
      case 'elapsed':
        return { start: now, end: null };
      case 'countdown':
        return { start: null, end };
      case 'range':
        return { start: now, end };
    }
  }

  async function apply(): Promise<void> {
    const local: Record<string, string> = {};
    const request: ActivityRequest = {
      clientId,
      activity: {
        kind: form.kind,
        statusDisplay: form.statusDisplay,
        name: form.name,
        details: form.details,
        detailsUrl: form.detailsUrl,
        state: form.state,
        stateUrl: form.stateUrl,
        large: { ...form.large },
        small: { ...form.small },
        timestamps: timestamps(local),
        party: {
          id: form.partyId,
          size: count(form.partySize, 'party.size', local),
          max: count(form.partyMax, 'party.max', local),
        },
        buttons: form.buttons.map((button) => ({ ...button })),
      },
    };
    if (Object.keys(local).length > 0) {
      errors = local;
      return;
    }
    busy = true;
    try {
      errors = errorTexts(await applyActivity(request));
    } finally {
      busy = false;
    }
  }

  async function stop(): Promise<void> {
    errors = {};
    await stopActivity();
  }

  const SHOWN = new Set([
    'clientId',
    'name',
    'details',
    'detailsUrl',
    'state',
    'stateUrl',
    'large.image',
    'large.text',
    'large.url',
    'small.image',
    'small.text',
    'small.url',
    'minutes',
    'party.id',
    'party.size',
    'party.max',
    'buttons.0.label',
    'buttons.0.url',
    'buttons.1.label',
    'buttons.1.url',
  ]);
  const otherErrors = $derived(Object.entries(errors).filter(([field]) => !SHOWN.has(field)));
</script>

{#snippet error(field: string)}
  {#if errors[field]}
    <span class="error">{errors[field]}</span>
  {/if}
{/snippet}

<form
  onsubmit={(event) => {
    event.preventDefault();
    void apply();
  }}
>
  <fieldset>
    <legend>{t('test.section.app')}</legend>
    <label class="wide">
      <span>{t('field.clientId')}</span>
      <input bind:value={form.clientId} placeholder={sharedClientId} inputmode="numeric" />
      {@render error('clientId')}
    </label>
    <label>
      <span>{t('field.kind')}</span>
      <select bind:value={form.kind}>
        {#each KINDS as kind (kind)}
          <option value={kind}>{t(`kind.${kind}`)}</option>
        {/each}
      </select>
    </label>
    <label>
      <span>{t('field.statusDisplay')}</span>
      <select bind:value={form.statusDisplay}>
        {#each DISPLAYS as display (display)}
          <option value={display}>{t(`statusDisplay.${display}`)}</option>
        {/each}
      </select>
    </label>
    <label class="wide">
      <span>{t('field.name')}</span>
      <input bind:value={form.name} />
      {@render error('name')}
    </label>
  </fieldset>

  <fieldset>
    <legend>{t('test.section.text')}</legend>
    <label>
      <span>{t('field.details')}</span>
      <input bind:value={form.details} />
      {@render error('details')}
    </label>
    <label>
      <span>{t('field.detailsUrl')}</span>
      <input bind:value={form.detailsUrl} type="url" />
      {@render error('detailsUrl')}
    </label>
    <label>
      <span>{t('field.state')}</span>
      <input bind:value={form.state} />
      {@render error('state')}
    </label>
    <label>
      <span>{t('field.stateUrl')}</span>
      <input bind:value={form.stateUrl} type="url" />
      {@render error('stateUrl')}
    </label>
  </fieldset>

  <fieldset>
    <legend>{t('test.section.images')}</legend>
    <label class="wide">
      <span>{t('field.largeImage')}</span>
      <input bind:value={form.large.image} />
      {@render error('large.image')}
    </label>
    <label>
      <span>{t('field.largeText')}</span>
      <input bind:value={form.large.text} />
      {@render error('large.text')}
    </label>
    <label>
      <span>{t('field.largeUrl')}</span>
      <input bind:value={form.large.url} type="url" />
      {@render error('large.url')}
    </label>
    <label class="wide">
      <span>{t('field.smallImage')}</span>
      <input bind:value={form.small.image} />
      {@render error('small.image')}
    </label>
    <label>
      <span>{t('field.smallText')}</span>
      <input bind:value={form.small.text} />
      {@render error('small.text')}
    </label>
    <label>
      <span>{t('field.smallUrl')}</span>
      <input bind:value={form.small.url} type="url" />
      {@render error('small.url')}
    </label>
  </fieldset>

  <fieldset>
    <legend>{t('test.section.timer')}</legend>
    <label>
      <span>{t('field.timer')}</span>
      <select bind:value={form.timer}>
        {#each TIMERS as mode (mode)}
          <option value={mode}>{t(`timer.${mode}`)}</option>
        {/each}
      </select>
    </label>
    <label>
      <span>{t('field.minutes')}</span>
      <input
        bind:value={form.minutes}
        inputmode="numeric"
        disabled={form.timer === 'none' || form.timer === 'elapsed'}
      />
      {@render error('minutes')}
    </label>
  </fieldset>

  <fieldset>
    <legend>{t('test.section.party')}</legend>
    <label class="wide">
      <span>{t('field.partyId')}</span>
      <input bind:value={form.partyId} />
      {@render error('party.id')}
    </label>
    <label>
      <span>{t('field.partySize')}</span>
      <input bind:value={form.partySize} inputmode="numeric" />
      {@render error('party.size')}
    </label>
    <label>
      <span>{t('field.partyMax')}</span>
      <input bind:value={form.partyMax} inputmode="numeric" />
      {@render error('party.max')}
    </label>
  </fieldset>

  <fieldset>
    <legend>{t('test.section.buttons')}</legend>
    {#each form.buttons as button, i (i)}
      <label>
        <span>{t('field.buttonLabel', { n: i + 1 })}</span>
        <input bind:value={button.label} />
        {@render error(`buttons.${i}.label`)}
      </label>
      <label>
        <span>{t('field.buttonUrl', { n: i + 1 })}</span>
        <input bind:value={button.url} type="url" />
        {@render error(`buttons.${i}.url`)}
      </label>
    {/each}
  </fieldset>

  {#if otherErrors.length > 0}
    <div class="other">
      <strong>{t('test.otherErrors')}</strong>
      {#each otherErrors as [field, text] (field)}
        <span class="error">{field}: {text}</span>
      {/each}
    </div>
  {/if}

  <!-- Stays at the bottom of the window, so the result of Apply is in view. -->
  <div class="bar">
    {@render status()}
    <div class="actions">
      <button type="submit" class="primary" disabled={busy}>{t('action.apply')}</button>
      <button type="button" class="secondary" onclick={() => void stop()}>
        {t('action.stop')}
      </button>
    </div>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  fieldset {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px 16px;
    margin: 0;
    padding: 14px 16px 16px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  legend {
    padding: 0 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-muted);
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    font-size: 13px;
  }

  label.wide {
    grid-column: 1 / -1;
  }

  input,
  select {
    width: 100%;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: 14px;
    user-select: text;
    transition: border-color 150ms ease;
  }

  input:focus,
  select:focus {
    outline: none;
    border-color: var(--accent);
  }

  input:disabled {
    opacity: 0.5;
  }

  .error {
    color: var(--danger);
    font-size: 12px;
  }

  .other {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
  }

  .bar {
    position: sticky;
    bottom: 0;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    box-shadow: 0 -8px 24px var(--bg);
  }

  .actions {
    display: flex;
    flex: none;
    gap: 10px;
    margin-left: auto;
  }

  button {
    padding: 9px 16px;
    border-radius: 8px;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    transition:
      background-color 150ms ease,
      border-color 150ms ease;
  }

  button.primary {
    border: none;
    background: var(--accent);
    color: var(--on-accent);
  }

  button.primary:hover {
    background: var(--accent-hover);
  }

  button.primary:disabled {
    opacity: 0.6;
    cursor: default;
  }

  button.secondary {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text);
  }

  button.secondary:hover {
    border-color: var(--text-muted);
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
