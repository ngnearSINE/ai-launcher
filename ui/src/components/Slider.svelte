<script lang="ts">
  // A range with its value beside it. The number follows the thumb while dragging; the setting
  // is saved once, on release.
  import { rowLabel } from './rowLabel'

  let {
    value,
    min,
    max,
    onchange,
    format = String,
    disabled = false,
  }: { value: number; min: number; max: number; onchange: (v: number) => void; format?: (v: number) => string; disabled?: boolean } = $props()

  const label = rowLabel()
  let moving = $state<number | null>(null)
</script>

<span class="slider" class:off={disabled}>
  <input
    type="range"
    {min}
    {max}
    {value}
    {disabled}
    aria-label={label?.()}
    aria-valuetext={format(moving ?? value)}
    oninput={(e) => (moving = +e.currentTarget.value)}
    onchange={(e) => {
      onchange(+e.currentTarget.value)
      moving = null
    }}
  />
  <span class="num">{format(moving ?? value)}</span>
</span>

<style>
  .slider {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .off {
    opacity: 0.45;
  }
  input {
    width: 180px;
    accent-color: var(--accent);
  }
  .num {
    min-width: 40px;
    text-align: right;
    font-size: var(--fs-12);
    color: var(--text-2);
    white-space: nowrap;
  }
</style>
