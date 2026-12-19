<!-- First run: steps on the left, the user's card on the right. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { displayName } from './lib/account';
  import Avatar from './lib/Avatar.svelte';
  import {
    checkDiscord,
    finishSetup,
    openLink,
    setPreferences,
    type Account,
    type AppState,
    type Language,
    type Preferences,
    type Probe,
    type Settings,
  } from './lib/core';
  import { t, type MessageKey } from './lib/i18n';
  import Icon from './lib/Icon.svelte';
  import Logo from './lib/Logo.svelte';
  import Preview from './lib/Preview.svelte';
  import Switch from './lib/Switch.svelte';
  import { THEMES as themes } from './lib/theme';
  import TitleBar from './lib/TitleBar.svelte';

  let { app, onfinish }: { app: AppState; onfinish: () => void } = $props();

  type Step = 'welcome' | 'discord' | 'mode' | 'own' | 'done';

  /** Discord is looked for this often while its step is open. */
  const POLL = 3000;
  const PORTAL = 'https://discord.com/developers/applications';
  const LANGUAGES: { value: Language; key: MessageKey }[] = [
    { value: 'system', key: 'settings.language.system' },
    { value: 'ru', key: 'settings.language.ru' },
    { value: 'en', key: 'settings.language.en' },
  ];
  const SAMPLES = ['k_code', 'k_game', 'b_music', 'b_coffee', 'c_study', 'c_sleep'];

  // svelte-ignore state_referenced_locally
  let settings: Settings = $state(app.settings);
  const prefs = $derived(settings.preferences);
  // The page reloads after a language change: it comes back to this step.
  let step = $state<Step>('welcome');
  // svelte-ignore state_referenced_locally
  let own = $state(app.settings.preferences.defaultClientId !== '');
  // svelte-ignore state_referenced_locally
  let clientId = $state(app.settings.preferences.defaultClientId);
  let probe = $state<Probe | null>(null);
  // svelte-ignore state_referenced_locally
  let account: Account | null = $state(
    app.discord.state === 'connected' ? (app.discord.user ?? app.account) : null,
  );
  let showNow = $state(true);
  let autostart = $state(true);
  let busy = $state(false);
  let failure: string | null = $state(null);
  let pasteHint = $state(false);

  const steps = $derived<Step[]>(
    own ? ['welcome', 'discord', 'mode', 'own', 'done'] : ['welcome', 'discord', 'mode', 'done'],
  );
  const index = $derived(Math.max(0, steps.indexOf(step)));
  const found = $derived(account !== null || probe?.state === 'found');
  const validId = $derived(/^\d{17,20}$/.test(clientId.trim()));
  const profile = $derived(app.deck.profiles[0] ?? null);
  const shownAccount = $derived(index >= 1 && prefs.showAccount ? account : null);

  const STEP_TITLES: Record<Step, MessageKey> = {
    welcome: 'wizard.step.welcome',
    discord: 'wizard.step.discord',
    mode: 'wizard.step.mode',
    own: 'wizard.step.own',
    done: 'wizard.step.done',
  };

  const caption = $derived.by((): string => {
    switch (step) {
      case 'welcome':
        return t('wizard.caption.welcome');
      case 'discord':
        return found ? t('wizard.caption.found') : t('wizard.caption.missing');
      case 'mode':
        return t('wizard.caption.mode');
      case 'own':
        return t('wizard.caption.own');
      case 'done':
        return t('wizard.caption.done');
    }
  });

  async function save(change: Partial<Preferences>): Promise<void> {
    failure = null;
    try {
      const next = await setPreferences({ ...prefs, ...change }, settings.autostart);
      const relocalize = next.locale !== settings.locale;
      settings = next;
      if (relocalize) {
        location.reload();
      }
    } catch (error: unknown) {
      failure = String(error);
    }
  }

  async function look(): Promise<void> {
    try {
      const result = await checkDiscord();
      probe = result;
      if (result.state === 'found' && result.account) {
        account = result.account;
      }
    } catch (error: unknown) {
      console.error(error);
    }
  }

  // While the Discord step is open and Discord is not there, look again
  // every few seconds; nothing runs on the other steps.
  $effect(() => {
    if (step !== 'discord' || found) {
      return;
    }
    void look();
    const timer = setInterval(() => void look(), POLL);
    return () => {
      clearInterval(timer);
    };
  });

  async function paste(): Promise<void> {
    pasteHint = false;
    try {
      const text = (await navigator.clipboard.readText()).trim();
      if (/^\d{17,20}$/.test(text)) {
        clientId = text;
        return;
      }
    } catch {
      // Reading the clipboard can be refused: typing or Ctrl+V still works.
    }
    pasteHint = true;
    document.getElementById('wizard-id')?.focus();
  }

  function go(by: number): void {
    failure = null;
    step = steps[Math.min(steps.length - 1, Math.max(0, index + by))] ?? 'welcome';
  }

  async function finish(): Promise<void> {
    if (busy) {
      return;
    }
    busy = true;
    failure = null;
    try {
      await finishSetup(own ? clientId : '', autostart, showNow);
      onfinish();
    } catch (error: unknown) {
      failure = String(error);
      busy = false;
    }
  }

  function next(): void {
    if (step === 'done') {
      void finish();
    } else {
      go(1);
    }
  }

  const nextLabel = $derived(
    step === 'discord' && !found
      ? t('wizard.skip')
      : step === 'done'
        ? t('wizard.start')
        : t('wizard.next'),
  );
  const nextBlocked = $derived(step === 'own' && !validId);

  onMount(() => {
    const keys = (event: KeyboardEvent): void => {
      if (event.key === 'Enter' && event.target instanceof HTMLElement) {
        if (event.target.tagName === 'BUTTON' || nextBlocked) {
          return;
        }
        next();
      }
    };
    window.addEventListener('keydown', keys);
    return () => {
      window.removeEventListener('keydown', keys);
    };
  });
</script>

<div class="window">
  <TitleBar frame={app.frame} />
  <div class="body">
    <section class="panel" aria-label={t('wizard.title')}>
      <ol class="steps">
        {#each steps as item, n (item)}
          <li class:now={n === index} class:past={n < index}>
            <span class="num">
              {#if n < index}<Icon name="checkmark" size={14} />{:else}{n + 1}{/if}
            </span>
            {t(STEP_TITLES[item])}
          </li>
        {/each}
      </ol>

      <div class="content">
        {#if step === 'welcome'}
          <div class="hero">
            <Logo size={56} />
            <h1>{t('wizard.welcome.title')}</h1>
            <p class="lead">{t('wizard.welcome.text')}</p>
          </div>
          <div class="group">
            <label class="lab" for="wizard-language">{t('settings.language')}</label>
            <select
              id="wizard-language"
              class="in"
              value={prefs.language}
              onchange={(event) => void save({ language: event.currentTarget.value as Language })}
            >
              {#each LANGUAGES as language (language.value)}
                <option value={language.value}>{t(language.key)}</option>
              {/each}
            </select>
          </div>
          <div class="group">
            <span class="lab">{t('theme.title')}</span>
            <div class="themes" role="radiogroup" aria-label={t('theme.title')}>
              {#each themes as option (option)}
                <button
                  type="button"
                  class="opt col"
                  role="radio"
                  aria-checked={prefs.theme === option}
                  onclick={() => void save({ theme: option })}
                >
                  <span class="swatch" data-theme-swatch={option}></span>
                  <span>{t(`theme.${option}`)}</span>
                </button>
              {/each}
            </div>
          </div>
        {:else if step === 'discord'}
          <div class="head">
            <h1>{t('wizard.discord.title')}</h1>
            <p class="help">{t('wizard.discord.text')}</p>
          </div>
          {#if found && account}
            <div class="card">
              <Avatar {account} fallback="D" size={64} />
              <div class="who">
                <span class="name">{displayName(account)}</span>
                <span class="handle">
                  {account.username}
                  {#if account.tag}<span class="tag">{account.tag.text}</span>{/if}
                </span>
              </div>
              <span class="ok"><Icon name="check" size={24} /></span>
            </div>
            <p class="help note"><span class="led on"></span>{t('wizard.discord.found')}</p>
          {:else if found}
            <div class="card">
              <span class="led on"></span>
              <span class="name grow">{t('wizard.discord.foundNoUser')}</span>
            </div>
          {:else}
            <div class="card">
              <span class="led wait"></span>
              <div class="who">
                <span class="name">{t('wizard.discord.looking')}</span>
                <span class="help">{t('wizard.discord.poll')}</span>
              </div>
              <button type="button" class="b" onclick={() => void look()}>
                <Icon name="refresh" size={16} />{t('wizard.discord.again')}
              </button>
            </div>
            <ol class="tips">
              <li class:bad={probe?.state === 'notRunning'}>{t('wizard.discord.tip1')}</li>
              <li class:bad={probe?.state === 'accessDenied'}>{t('wizard.discord.tip2')}</li>
              <li>{t('wizard.discord.tip3')}</li>
            </ol>
          {/if}
        {:else if step === 'mode'}
          <div class="head">
            <h1>{t('wizard.mode.title')}</h1>
            <p class="help">{t('wizard.mode.text')}</p>
          </div>
          <div class="options" role="radiogroup" aria-label={t('wizard.mode.title')}>
            <button
              type="button"
              class="opt"
              role="radio"
              aria-checked={!own}
              onclick={() => {
                own = false;
              }}
            >
              <span class="rd"></span>
              <span class="txt">
                <span class="opt-title">
                  {t('wizard.mode.shared')}<span class="rec">{t('wizard.recommended')}</span>
                </span>
                <span class="help">{t('wizard.mode.sharedText')}</span>
                <span class="samples" aria-hidden="true">
                  {#each SAMPLES as sample (sample)}
                    <span style:background-image="url('/library/{sample}.svg')"></span>
                  {/each}
                </span>
              </span>
            </button>
            <button
              type="button"
              class="opt"
              role="radio"
              aria-checked={own}
              onclick={() => {
                own = true;
              }}
            >
              <span class="rd"></span>
              <span class="txt">
                <span class="opt-title">{t('wizard.mode.own')}</span>
                <span class="help">{t('wizard.mode.ownText')}</span>
              </span>
            </button>
          </div>
        {:else if step === 'own'}
          <div class="head">
            <h1>{t('wizard.own.title')}</h1>
            <p class="help">{t('wizard.own.text')}</p>
          </div>
          <ol class="howto">
            <li>
              <span class="num">1</span>
              <div class="txt">
                <span class="lab">{t('wizard.own.portal')}</span>
                <span class="help">{t('wizard.own.portalText')}</span>
                <span>
                  <button type="button" class="b" onclick={() => void openLink(PORTAL)}>
                    <Icon name="open" size={16} />{t('wizard.own.openPortal')}
                  </button>
                </span>
              </div>
            </li>
            <li>
              <span class="num" class:done={validId}>
                {#if validId}<Icon name="checkmark" size={14} />{:else}2{/if}
              </span>
              <div class="txt">
                <label class="lab" for="wizard-id">{t('wizard.own.copy')}</label>
                <span class="help">{t('wizard.own.copyText')}</span>
                <div class="row">
                  <input
                    id="wizard-id"
                    class="in"
                    class:bad={clientId.trim() !== '' && !validId}
                    inputmode="numeric"
                    maxlength="20"
                    placeholder={t('wizard.own.placeholder')}
                    bind:value={clientId}
                  />
                  <button type="button" class="b" onclick={() => void paste()}>
                    {t('wizard.own.paste')}
                  </button>
                </div>
                {#if clientId.trim() !== '' && !validId}
                  <span class="err">{t('error.clientId')}</span>
                {:else if pasteHint}
                  <span class="help">{t('wizard.own.pasteHint')}</span>
                {/if}
              </div>
            </li>
            <li>
              <span class="num">3</span>
              <div class="txt">
                <span class="lab">{t('wizard.own.images')}</span>
                <span class="help">{t('wizard.own.imagesText')}</span>
              </div>
            </li>
          </ol>
        {:else}
          <div class="head">
            <h1>{t('wizard.done.title')}</h1>
            <p class="help">
              {t('wizard.done.text', { title: profile?.title ?? '' })}
            </p>
          </div>
          <div class="lines">
            <div class="line">
              <div class="txt">
                <span class="lab">{t('wizard.done.showNow')}</span>
                <span class="help">{t('wizard.done.showNowText')}</span>
              </div>
              <Switch
                checked={showNow}
                label={t('wizard.done.showNow')}
                onchange={(on) => {
                  showNow = on;
                }}
              />
            </div>
            <div class="line">
              <div class="txt">
                <span class="lab">{t('settings.autostart')}</span>
                <span class="help">{t('wizard.done.autostartText')}</span>
              </div>
              <Switch
                checked={autostart}
                label={t('settings.autostart')}
                onchange={(on) => {
                  autostart = on;
                }}
              />
            </div>
          </div>
          <p class="help">{t('wizard.done.tray')}</p>
        {/if}
        {#if failure}
          <p class="err">{failure}</p>
        {/if}
      </div>

      <div class="foot">
        <span class="count">{t('wizard.count', { n: index + 1, total: steps.length })}</span>
        {#if index > 0}
          <button type="button" class="b text" onclick={() => go(-1)}>{t('wizard.back')}</button>
        {/if}
        <button
          type="button"
          class="b"
          class:go={!(step === 'discord' && !found)}
          disabled={nextBlocked || busy}
          onclick={next}
        >
          {nextLabel}
        </button>
      </div>
    </section>

    <div class="stage">
      {#if profile}
        <div class="card-wrap">
          <Preview
            {profile}
            account={shownAccount}
            tinted={prefs.bannerFromAvatar}
            on={null}
            launched={app.deck.launched}
          />
        </div>
      {/if}
      <p class="caption">{caption}</p>
    </div>
  </div>
</div>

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

  .panel {
    display: flex;
    flex-direction: column;
    width: 520px;
    flex: none;
    background: var(--base);
  }

  .steps {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    margin: 0;
    padding: 20px 40px 0;
    list-style: none;
  }

  .steps li {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    font-weight: 500;
    color: var(--tx3);
  }

  .steps li.now {
    font-weight: 600;
    color: var(--tx);
  }

  .num {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 50%;
    background: var(--field);
    color: var(--tx3);
    font-size: 12px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .now .num {
    background: var(--tx);
    color: var(--base);
  }

  .past .num,
  .num.done {
    background: var(--go);
    color: var(--go-tx);
  }

  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 28px 40px;
  }

  .hero {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  .hero h1 {
    font-size: 22px;
  }

  .lead {
    margin: 0;
    font-size: 15px;
    line-height: 21px;
    color: var(--tx2);
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .head .help {
    margin: 0;
    font-size: 14px;
    line-height: 20px;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .themes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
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
    font-size: 14px;
    font-weight: 500;
  }

  .swatch {
    display: block;
    width: 100%;
    height: 44px;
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

  .options {
    display: flex;
    flex-direction: column;
    gap: 8px;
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

  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .opt-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 15px;
    font-weight: 600;
  }

  .rec {
    font-size: 12px;
    font-weight: 600;
    color: var(--led);
  }

  :global(:root[data-theme='light']) .rec {
    color: #15805a;
  }

  .samples {
    display: flex;
    gap: 6px;
    margin-top: 2px;
  }

  .samples span {
    width: 36px;
    height: 36px;
    border-radius: 6px;
    background-size: cover;
  }

  .card {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 16px;
    border-radius: 10px;
    background: var(--raised);
  }

  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .name {
    font-size: 18px;
    font-weight: 700;
  }

  .grow {
    flex: 1;
    font-size: 16px;
  }

  .handle {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    color: var(--tx2);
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
    color: var(--tx);
  }

  .ok {
    line-height: 0;
    color: var(--led);
  }

  .led {
    width: 10px;
    height: 10px;
    flex: none;
    border-radius: 50%;
  }

  .led.on {
    background: var(--led);
  }

  .led.wait {
    background: var(--warn);
    animation: pulse 1.6s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .led.wait {
      animation: none;
    }
  }

  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }

  .note .led {
    width: 8px;
    height: 8px;
  }

  .tips {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
    counter-reset: tip;
  }

  .tips li {
    display: flex;
    gap: 10px;
    font-size: 14px;
    line-height: 20px;
    color: var(--tx2);
    counter-increment: tip;
  }

  .tips li::before {
    content: counter(tip);
    display: flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 50%;
    background: var(--field);
    font-size: 12px;
    font-weight: 700;
  }

  .tips li.bad {
    color: var(--tx);
  }

  .tips li.bad::before {
    background: var(--warn);
    color: #1a1a1e;
  }

  .howto {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .howto li {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .row .in {
    font-variant-numeric: tabular-nums;
  }

  .lines {
    display: flex;
    flex-direction: column;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 0;
    box-shadow: inset 0 -1px 0 var(--line);
  }

  .line:last-child {
    box-shadow: none;
  }

  .line .txt {
    gap: 2px;
  }

  .err {
    margin: 0;
  }

  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 40px;
    background: var(--side);
  }

  .count {
    flex: 1;
    font-size: 13px;
    color: var(--tx3);
    font-variant-numeric: tabular-nums;
  }

  .stage {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    padding: 24px;
    background: var(--side);
  }

  .card-wrap {
    width: 320px;
  }

  .caption {
    max-width: 320px;
    margin: 0;
    font-size: 14px;
    line-height: 20px;
    color: var(--tx3);
    text-align: center;
  }
</style>
