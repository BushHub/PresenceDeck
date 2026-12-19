<!-- Editor mode «Карточка»: click a part of the card, edit it on the right. -->
<script lang="ts">
  import type { Account, Profile } from './core';
  import Field from './Field.svelte';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { previewUrl } from './library';
  import Preview, { type Part } from './Preview.svelte';

  let {
    profile = $bindable(),
    errors,
    account,
    tinted,
    on,
    launched,
    onimage,
  }: {
    profile: Profile;
    errors: Record<string, string>;
    account: Account | null;
    tinted: boolean;
    on: number | null;
    launched: number;
    onimage: (small: boolean) => void;
  } = $props();

  let part: Part = $state('details');
</script>

{#snippet imagePart(small: boolean)}
  {@const which = small ? 'small' : 'large'}
  {@const image = profile.activity[which]}
  {@const url = previewUrl(image.image)}
  <h3>{small ? t('field.smallImageShort') : t('field.largeImageShort')}</h3>
  <div class="pick">
    {#if url !== null}
      <span class="thumb" class:round={small} style:background-image="url('{url}')"></span>
    {:else}
      <span class="thumb empty" class:round={small}><Icon name="image" size={22} /></span>
    {/if}
    <div class="col">
      <button
        type="button"
        class="b go"
        onclick={() => {
          onimage(small);
        }}
      >
        {t('action.choosePicture')}
      </button>
      {#if image.image.trim()}
        <button
          type="button"
          class="b text"
          onclick={() => {
            profile.activity[which] = { image: '', text: '', url: '' };
          }}
        >
          {t('action.remove')}
        </button>
      {/if}
    </div>
  </div>
  {#if errors[`${which}.image`]}<span class="err">{errors[`${which}.image`]}</span>{/if}
  <Field
    label={t('field.hover')}
    max={128}
    error={errors[`${which}.text`]}
    bind:value={profile.activity[which].text}
  />
  <Field
    label={t('field.clickUrl')}
    type="url"
    placeholder="https://"
    error={errors[`${which}.url`]}
    bind:value={profile.activity[which].url}
  />
{/snippet}

<div class="card-mode">
  <div class="stage">
    <Preview
      {profile}
      {account}
      {tinted}
      {on}
      {launched}
      big
      selected={part}
      onpick={(picked) => {
        part = picked;
      }}
    />
    <span class="help">{t('card.hint')}</span>
  </div>

  <div class="inspector">
    {#if part === 'image'}
      {@render imagePart(false)}
    {:else if part === 'small'}
      {@render imagePart(true)}
    {:else if part === 'name'}
      <h3>{t('field.name')}</h3>
      <Field
        label={t('field.text')}
        max={128}
        placeholder={profile.clientId.trim() ? '' : 'PresenceDeck'}
        help={t('help.name')}
        error={errors['name']}
        bind:value={profile.activity.name}
      />
    {:else if part === 'details'}
      <h3>{t('field.details')}</h3>
      <Field
        label={t('field.text')}
        max={128}
        help={t('help.details')}
        error={errors['details']}
        bind:value={profile.activity.details}
      />
      <Field
        label={t('field.clickUrl')}
        type="url"
        placeholder="https://"
        error={errors['detailsUrl']}
        bind:value={profile.activity.detailsUrl}
      />
    {:else if part === 'state'}
      <h3>{t('field.state')}</h3>
      <Field
        label={t('field.text')}
        max={128}
        help={t('help.state')}
        error={errors['state']}
        bind:value={profile.activity.state}
      />
      <Field
        label={t('field.clickUrl')}
        type="url"
        placeholder="https://"
        error={errors['stateUrl']}
        bind:value={profile.activity.stateUrl}
      />
    {:else}
      <h3>{t('section.buttons')}</h3>
      <span class="help">{t('help.buttons')}</span>
      {#each profile.activity.buttons as button, i (i)}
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
      {/each}
    {/if}
  </div>
</div>

<style>
  .card-mode {
    display: flex;
    gap: 32px;
    min-height: 100%;
    padding-bottom: 96px;
  }

  .stage {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 32px 16px;
    border-radius: 12px;
    background: var(--side);
  }

  .inspector {
    width: 300px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  h3 {
    margin: 0;
    font-size: 16px;
    font-weight: 700;
  }

  .pick {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .col {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }

  .thumb {
    display: block;
    flex: none;
    width: 72px;
    height: 72px;
    border-radius: 8px;
    background: center / contain no-repeat;
  }

  .thumb.round {
    border-radius: 50%;
  }

  .thumb.empty {
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: inset 0 0 0 1px var(--line2);
    color: var(--tx3);
  }
</style>
