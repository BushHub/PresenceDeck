<!-- A labelled text input with the characters left inside and the error below. -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    label,
    value = $bindable(),
    max = null,
    error,
    help,
    placeholder = '',
    type = 'text',
    after,
  }: {
    label: string;
    value: string;
    /** Shows the characters left when set. */
    max?: number | null;
    error?: string | undefined;
    help?: string | undefined;
    placeholder?: string;
    type?: 'text' | 'url';
    /** Extra content right of the input, such as a button. */
    after?: Snippet;
  } = $props();

  const id = $props.id();
  const left = $derived(max === null ? null : max - value.trim().length);
</script>

<div class="field">
  <label class="lab" for={id}>{label}</label>
  <div class="row">
    <div class="box">
      <input
        {id}
        class="in"
        class:bad={error !== undefined}
        class:counted={left !== null}
        {type}
        spellcheck="false"
        autocomplete="off"
        {placeholder}
        aria-invalid={error !== undefined}
        aria-describedby={error !== undefined || help !== undefined ? `${id}-note` : undefined}
        bind:value
      />
      {#if left !== null}
        <span class="cnt" class:over={left < 0}>{left}</span>
      {/if}
    </div>
    {@render after?.()}
  </div>
  {#if error !== undefined}
    <span class="err" id="{id}-note">{error}</span>
  {:else if help !== undefined}
    <span class="help" id="{id}-note">{help}</span>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .box {
    position: relative;
    flex: 1;
    display: flex;
    align-items: center;
    min-width: 0;
  }

  .counted {
    padding-right: 52px;
  }

  .cnt {
    position: absolute;
    right: 12px;
    font-size: 12px;
    color: var(--tx3);
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }

  .cnt.over {
    color: var(--danger);
  }
</style>
