// A setting row names the control inside it for screen readers (Row sets it, the controls read it).
import { getContext, setContext } from 'svelte'

const KEY = 'row-label'
export const setRowLabel = (label: () => string) => setContext(KEY, label)
export const rowLabel = () => getContext<(() => string) | undefined>(KEY)
