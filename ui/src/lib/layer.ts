// Things that open over the window — dialogs, the edit panel, the palette, menus and popovers —
// stack here. Only the top one hears Esc and keeps Tab inside, and closing it gives the focus
// back to where it was. Use as an action on the layer's element: `use:layer={close}`.
const stack: HTMLElement[] = []

const FOCUSABLE = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex="0"]'

export function layer(node: HTMLElement, onclose: () => void) {
  let close = onclose
  const before = document.activeElement as HTMLElement | null
  stack.push(node)
  // After the content is in place: the field marked `autofocus`, else the layer itself.
  queueMicrotask(() => {
    if (stack.includes(node) && !node.contains(document.activeElement)) (node.querySelector<HTMLElement>('[autofocus]') ?? node).focus({ preventScroll: true })
  })

  function key(e: KeyboardEvent) {
    if (stack[stack.length - 1] !== node || e.isComposing) return
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopImmediatePropagation()
      close()
    } else if (e.key === 'Tab') {
      const all = [...node.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((x) => x.offsetParent !== null)
      const at = document.activeElement
      const [first, last] = [all[0], all[all.length - 1]]
      if (!first) e.preventDefault()
      else if (!node.contains(at) || at === (e.shiftKey ? first : last) || (e.shiftKey && at === node)) {
        e.preventDefault()
        ;(e.shiftKey ? last : first).focus()
      }
    }
  }
  // Capture, so the window's own shortcuts never see a key the layer used.
  addEventListener('keydown', key, true)

  return {
    update: (f: () => void) => {
      close = f
    },
    destroy() {
      removeEventListener('keydown', key, true)
      const i = stack.indexOf(node)
      if (i >= 0) stack.splice(i, 1)
      const at = document.activeElement
      if (before?.isConnected && (!at || at === document.body || node.contains(at))) before.focus({ preventScroll: true })
    },
  }
}
