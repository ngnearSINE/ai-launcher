<script lang="ts">
  // A button for work that can take a moment: it spins in place until `run` is done (or while
  // `busy`) and ignores further clicks meanwhile. Quick work never shows the spinner.
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'

  let {
    run,
    children,
    icon,
    iconSize = 13,
    class: cls = 'btn sm',
    disabled = false,
    busy = false,
    title,
    label,
  }: {
    run: () => unknown
    children?: Snippet
    icon?: string
    iconSize?: number
    class?: string
    disabled?: boolean
    busy?: boolean
    title?: string
    /** Name for icon-only buttons. */
    label?: string
  } = $props()

  let working = $state(false)
  const on = $derived(busy || working)
  let shown = $state(false)
  $effect(() => {
    if (!on) {
      shown = false
      return
    }
    const timer = setTimeout(() => (shown = true), 120)
    return () => clearTimeout(timer)
  })

  async function click() {
    if (on) return
    working = true
    try {
      await run()
    } finally {
      working = false
    }
  }
</script>

<button class={cls} {title} aria-label={label} {disabled} aria-busy={on} onclick={click}>
  {#if shown}<span class="spinner" style:--size="{iconSize}px"></span>{:else if icon}<Icon name={icon} size={iconSize} />{/if}
  {@render children?.()}
</button>

<style>
  .spinner {
    width: var(--size);
    height: var(--size);
    flex: none;
    border: 2px solid color-mix(in srgb, currentColor 25%, transparent);
    border-top-color: currentColor;
    border-radius: 50%;
    animation: spin 800ms linear infinite;
  }
</style>
