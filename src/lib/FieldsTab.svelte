<!-- Editor mode «Поля»: every field of the profile as a form. -->
<script lang="ts">
  import type { ActivityKind, Profile, StatusDisplay, TimerMode } from './core';
  import Field from './Field.svelte';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { previewUrl } from './library';
  import { fromLocalInput, toLocalInput } from './time';

  let {
    profile = $bindable(),
    errors,
    onimage,
  }: {
    profile: Profile;
    errors: Record<string, string>;
    /** Opens the picker for the large or the small image. */
    onimage: (small: boolean) => void;
  } = $props();

  const KINDS: ActivityKind[] = ['playing', 'listening', 'watching', 'competing'];
  const DISPLAYS: StatusDisplay[] = ['name', 'details', 'state'];
  const TIMERS: TimerMode[] = ['off', 'sinceOn', 'sinceLaunch', 'since', 'countdown', 'range'];

  let more = $state(false);
  const activity = $derived(profile.activity);
  const large = $derived(previewUrl(activity.large.image));
  const small = $derived(previewUrl(activity.small.image));

  function setTimer(mode: TimerMode): void {
    const old = profile.timer;
    const minutes = 'minutes' in old ? old.minutes : 10;
    switch (mode) {
      case 'since':
        profile.timer = { mode, start: Date.now() };
        break;
      case 'countdown':
      case 'range':
        profile.timer = { mode, minutes };
        break;
      default:
        profile.timer = { mode };
    }
  }

  /** A whole number from a number input, or null when it is empty. */
  function whole(value: string): number | null {
    const number = Number.parseInt(value, 10);
    return Number.isNaN(number) ? null : Math.max(0, number);
  }

  const anyMoreError = $derived(
    Object.keys(errors).some(
      (field) =>
        field.endsWith('Url') ||
        field.endsWith('.url') ||
        field.endsWith('.text') ||
        field.startsWith('party') ||
        field === 'clientId',
    ),
  );
  $effect(() => {
    if (anyMoreError) {
      more = true;
    }
  });
</script>

{#snippet thumb(url: string | null, set: boolean, round: boolean)}
  {#if url !== null}
    <span class="thumb" class:round style:background-image="url('{url}')"></span>
  {:else}
    <span class="thumb empty" class:round class:set>
      <Icon name="image" size={round ? 16 : 22} />
    </span>
  {/if}
{/snippet}

<div class="form">
  <div class="grid2">
    <div class="field">
      <label class="lab" for="f-kind">{t('field.kind')}</label>
      <select id="f-kind" class="in" bind:value={profile.activity.kind}>
        {#each KINDS as kind (kind)}
          <option value={kind}>{t(`kind.${kind}`)}</option>
        {/each}
      </select>
    </div>
    <div class="field">
      <label class="lab" for="f-display">{t('field.statusDisplay')}</label>
      <select id="f-display" class="in" bind:value={profile.activity.statusDisplay}>
        {#each DISPLAYS as display (display)}
          <option value={display}>{t(`statusDisplay.${display}`)}</option>
        {/each}
      </select>
    </div>
  </div>

  <Field
    label={t('field.name')}
    max={128}
    placeholder={profile.clientId.trim() ? '' : 'PresenceDeck'}
    help={t('help.name')}
    error={errors['name']}
    bind:value={profile.activity.name}
  />
  <div class="grid2">
    <Field
      label={t('field.details')}
      max={128}
      error={errors['details']}
      bind:value={profile.activity.details}
    />
    <Field
      label={t('field.state')}
      max={128}
      error={errors['state']}
      bind:value={profile.activity.state}
    />
  </div>

  <div class="hr"></div>

  <div class="group">
    <span class="lab">{t('section.images')}</span>
    <div class="images">
      <div class="image">
        {@render thumb(large, activity.large.image.trim() !== '', false)}
        <button
          type="button"
          class="b go"
          onclick={() => {
            onimage(false);
          }}
        >
          {t('action.changeLarge')}
        </button>
        {#if activity.large.image.trim()}
          <button
            type="button"
            class="b text"
            onclick={() => {
              profile.activity.large = { image: '', text: '', url: '' };
            }}
          >
            {t('action.remove')}
          </button>
        {/if}
      </div>
      <div class="image">
        {@render thumb(small, activity.small.image.trim() !== '', true)}
        <button
          type="button"
          class="b"
          onclick={() => {
            onimage(true);
          }}
        >
          {t('action.changeSmall')}
        </button>
        {#if activity.small.image.trim()}
          <button
            type="button"
            class="b text"
            onclick={() => {
              profile.activity.small = { image: '', text: '', url: '' };
            }}
          >
            {t('action.remove')}
          </button>
        {/if}
      </div>
    </div>
    {#if errors['large.image'] ?? errors['small.image']}
      <span class="err">{errors['large.image'] ?? errors['small.image']}</span>
    {/if}
  </div>

  <div class="hr"></div>

  <div class="grid2 timer">
    <div class="field">
      <label class="lab" for="f-timer">{t('field.timer')}</label>
      <select
        id="f-timer"
        class="in"
        value={profile.timer.mode}
        onchange={(event) => {
          setTimer(event.currentTarget.value as TimerMode);
        }}
      >
        {#each TIMERS as mode (mode)}
          <option value={mode}>{t(`timer.${mode}`)}</option>
        {/each}
      </select>
      {#if profile.timer.mode === 'range' && activity.kind !== 'listening' && activity.kind !== 'watching'}
        <span class="help">{t('help.rangeBar')}</span>
      {/if}
    </div>
    {#if profile.timer.mode === 'countdown' || profile.timer.mode === 'range'}
      {@const timer = profile.timer}
      <div class="field">
        <label class="lab" for="f-minutes">{t('field.timerMinutes')}</label>
        <input
          id="f-minutes"
          class="in"
          class:bad={errors['timer.minutes'] !== undefined}
          type="number"
          min="1"
          max="10080"
          value={timer.minutes}
          oninput={(event) => {
            profile.timer = { mode: timer.mode, minutes: whole(event.currentTarget.value) ?? 0 };
          }}
        />
        {#if errors['timer.minutes']}<span class="err">{errors['timer.minutes']}</span>{/if}
      </div>
    {:else if profile.timer.mode === 'since'}
      {@const timer = profile.timer}
      <div class="field">
        <label class="lab" for="f-start">{t('field.timerStart')}</label>
        <input
          id="f-start"
          class="in"
          class:bad={errors['timer.start'] !== undefined}
          type="datetime-local"
          value={toLocalInput(timer.start)}
          oninput={(event) => {
            const start = fromLocalInput(event.currentTarget.value);
            if (start !== null) {
              profile.timer = { mode: 'since', start };
            }
          }}
        />
        {#if errors['timer.start']}<span class="err">{errors['timer.start']}</span>{/if}
      </div>
    {/if}
  </div>

  <div class="hr"></div>

  <div class="group">
    <span class="lab">{t('section.buttons')}</span>
    <span class="help">{t('help.buttons')}</span>
    {#each profile.activity.buttons as button, i (i)}
      <div class="grid2 button">
        <Field
          label={t('field.buttonLabel', { n: i + 1 })}
          max={32}
          error={errors[`buttons.${i}.label`]}
          bind:value={button.label}
        />
        <Field
          label={t('field.buttonUrl', { n: i + 1 })}
          type="url"
          placeholder="https://"
          error={errors[`buttons.${i}.url`]}
          bind:value={button.url}
        />
      </div>
    {/each}
  </div>

  <div class="hr"></div>

  <button
    type="button"
    class="more"
    aria-expanded={more}
    onclick={() => {
      more = !more;
    }}
  >
    <span class="chev" class:open={more}><Icon name="chevron" size={18} /></span>
    <span class="grow">
      <span class="lab">{t('section.more')}</span>
      <span class="help">{t('help.more')}</span>
    </span>
  </button>

  {#if more}
    <div class="group">
      <span class="sub">{t('section.links')}</span>
      <div class="grid2">
        <Field
          label={t('field.detailsUrl')}
          type="url"
          placeholder="https://"
          error={errors['detailsUrl']}
          bind:value={profile.activity.detailsUrl}
        />
        <Field
          label={t('field.stateUrl')}
          type="url"
          placeholder="https://"
          error={errors['stateUrl']}
          bind:value={profile.activity.stateUrl}
        />
        <Field
          label={t('field.largeUrl')}
          type="url"
          placeholder="https://"
          error={errors['large.url']}
          bind:value={profile.activity.large.url}
        />
        <Field
          label={t('field.smallUrl')}
          type="url"
          placeholder="https://"
          error={errors['small.url']}
          bind:value={profile.activity.small.url}
        />
        <Field
          label={t('field.largeText')}
          max={128}
          error={errors['large.text']}
          bind:value={profile.activity.large.text}
        />
        <Field
          label={t('field.smallText')}
          max={128}
          error={errors['small.text']}
          bind:value={profile.activity.small.text}
        />
      </div>
    </div>

    <div class="group">
      <span class="sub">{t('section.party')}</span>
      <span class="help">{t('help.party')}</span>
      <div class="grid3">
        <div class="field">
          <label class="lab" for="f-size">{t('field.partySize')}</label>
          <input
            id="f-size"
            class="in"
            class:bad={errors['party.size'] !== undefined}
            type="number"
            min="1"
            value={activity.party.size ?? ''}
            oninput={(event) => {
              profile.activity.party.size = whole(event.currentTarget.value);
            }}
          />
          {#if errors['party.size']}<span class="err">{errors['party.size']}</span>{/if}
        </div>
        <div class="field">
          <label class="lab" for="f-max">{t('field.partyMax')}</label>
          <input
            id="f-max"
            class="in"
            class:bad={errors['party.max'] !== undefined}
            type="number"
            min="1"
            value={activity.party.max ?? ''}
            oninput={(event) => {
              profile.activity.party.max = whole(event.currentTarget.value);
            }}
          />
          {#if errors['party.max']}<span class="err">{errors['party.max']}</span>{/if}
        </div>
        <Field
          label={t('field.partyId')}
          max={128}
          error={errors['party.id']}
          bind:value={profile.activity.party.id}
        />
      </div>
    </div>

    <div class="group">
      <span class="sub">{t('section.app')}</span>
      <Field
        label={t('field.clientId')}
        placeholder={t('help.sharedApp')}
        help={t('help.clientId')}
        error={errors['clientId']}
        bind:value={profile.clientId}
      />
    </div>
  {/if}
</div>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-bottom: 96px;
  }

  .field,
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .group {
    gap: 10px;
  }

  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }

  .grid2.timer {
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
  }

  .grid3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }

  .images {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }

  .image {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .thumb {
    display: block;
    flex: none;
    width: 48px;
    height: 48px;
    border-radius: 8px;
    background: center / contain no-repeat;
  }

  .thumb.round {
    width: 32px;
    height: 32px;
    margin: 0 8px;
    border-radius: 50%;
  }

  .thumb.empty {
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: inset 0 0 0 1px var(--line2);
    color: var(--tx3);
  }

  .thumb.empty.set {
    background: var(--field);
    box-shadow: none;
  }

  .more {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--tx2);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .chev {
    line-height: 0;
    transform: rotate(-90deg);
    transition: transform 150ms var(--ease);
  }

  .chev.open {
    transform: none;
  }

  .grow {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .sub {
    font-size: 12px;
    font-weight: 700;
    color: var(--tx3);
  }
</style>
