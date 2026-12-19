<!-- The «Индикатор» switch: a keycap knob and a light that turns green. -->
<script lang="ts">
  let {
    checked,
    label,
    disabled = false,
    onchange,
  }: {
    checked: boolean;
    label: string;
    disabled?: boolean;
    onchange: (checked: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  class="sw"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => {
    onchange(!checked);
  }}
>
  <i></i><b></b>
</button>

<style>
  .sw {
    position: relative;
    flex: none;
    width: 44px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 12px;
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--line2);
    cursor: pointer;
  }

  .sw:disabled {
    opacity: 0.5;
    cursor: default;
  }

  b {
    position: absolute;
    top: 10px;
    left: 8px;
    width: 12px;
    height: 4px;
    border-radius: 2px;
    background: var(--led-off);
    transition:
      background-color 180ms var(--ease),
      box-shadow 180ms var(--ease);
  }

  i {
    position: absolute;
    z-index: 1;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--cap);
    box-shadow:
      0 1px 0 var(--cap-side),
      0 1px 3px rgba(0, 0, 0, 0.25);
    transition: transform 200ms var(--ease);
  }

  .sw[aria-checked='true'] b {
    background: var(--led);
    box-shadow: 0 0 8px var(--led);
  }

  .sw[aria-checked='true'] i {
    transform: translateX(20px);
  }
</style>
