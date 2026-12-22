// Instance actions shared by the sidebar, the detail pane, the command palette, the quick
// panel, the floating launcher and the menus. Every user-facing command ends up here.
import { emitTo, listen } from '@tauri-apps/api/event'
import { api } from './api'
import { t } from './i18n.svelte'
import { keysOf } from './keymap.svelte'
import { pageOf } from './pages'
import { confirmBox, dialogs, dismissToast, goPage, installationOf, instanceById, openMenu, run, settings, toast, ui, type MenuItem } from './state.svelte'
import type { Instance } from './types'

/** A second click this soon after the first is the same launch, not another one. */
const RELAUNCH_MS = 3000

/** Starts the instance and spins its status ring until the process shows up. */
export async function start(id: string) {
  if (Date.now() - (ui.launching[id] ?? 0) < RELAUNCH_MS) return
  ui.launching[id] = Date.now()
  if ((await run(api.launch(id))) === undefined) delete ui.launching[id]
}

/** Runs the app again even while it is running (some apps open another window for that). */
export async function launch(inst: Instance) {
  if (inst.running) await run(api.launch(inst.id))
  else await start(inst.id)
}

export async function restart(inst: Instance) {
  if (ui.restarting[inst.id]) return
  ui.restarting[inst.id] = Date.now()
  if ((await run(api.restart(inst.id))) === undefined) delete ui.restarting[inst.id]
}

/** Reads usage again (one instance, or all). Says when, if the service is holding us off. */
export async function refreshUsage(id?: string) {
  const until = await run(api.refreshUsage(id))
  if (until) toast(t('서비스가 요청을 잠시 막았어요. {n}분 뒤에 다시 읽어요', { n: Math.max(1, Math.ceil((Date.parse(until) - Date.now()) / 60_000)) }), 'warn')
}

/** Brings a running instance's window forward; says so when no window could be reached. */
export async function bringForward(inst: Instance) {
  if ((await run(api.focus(inst.id))) === false) toast(t('{name} 창을 앞으로 가져오지 못했어요', { name: inst.alias }), 'error')
}

/** The one primary action: bring it forward when running, start it otherwise. An instance whose
 *  app is gone shows its page, which says so. */
export function primary(inst: Instance) {
  if (!inst.running && !installationOf(inst)?.present) return reveal(inst)
  if (inst.running) bringForward(inst)
  else launch(inst)
}

export async function quitInstance(inst: Instance) {
  if (settings().confirmQuitInstance) {
    // The strip is too small for a dialog and the quick panel closes as soon as it is used.
    if (ui.label !== 'main') return inMain('quit', inst.id, () => {})
    const r = await confirmBox({
      title: t('{name} 강제 종료', { name: inst.alias }),
      message: t('이 인스턴스의 모든 프로세스를 끝냅니다. 저장하지 않은 작업은 사라질 수 있어요.'),
      confirm: t('강제 종료'),
      danger: true,
    })
    if (!r.ok) return
  }
  await run(api.quit(inst.id))
}

// Deletes wait a few seconds so they can be undone (toast button or Ctrl+Z); the instance is
// hidden meanwhile. Nothing is removed if the launcher quits inside that window.
const UNDO_MS = 6000
let pending: { id: string; timer: ReturnType<typeof setTimeout> } | null = null

function commitPending() {
  if (!pending) return
  const { id, timer } = pending
  clearTimeout(timer)
  pending = null
  void finishDelete(id)
}

async function finishDelete(id: string) {
  const data = deleteData.get(id) ?? false
  deleteData.delete(id)
  await run(api.deleteInstance(id, data))
  ui.pendingDelete = ui.pendingDelete.filter((x) => x !== id)
}
const deleteData = new Map<string, boolean>()

export async function deleteInstance(inst: Instance) {
  const managed = inst.profile.kind === 'dir'
  const r = await confirmBox({
    title: t('{name} 삭제', { name: inst.alias }),
    message: managed
      ? t('런처에서 이 인스턴스를 뺍니다. 프로필 폴더(로그인·기록)를 함께 지울지 고를 수 있어요.')
      : t('런처에서 이 인스턴스를 뺍니다. 앱의 기본 데이터 폴더는 건드리지 않아요.'),
    confirm: t('삭제'),
    danger: true,
    checkbox: managed
      ? { label: settings().deleteMovesToTrash ? t('프로필 폴더도 휴지통으로 보내기') : t('프로필 폴더도 영구 삭제'), value: settings().deleteProfileByDefault }
      : undefined,
  })
  if (!r.ok) return
  commitPending()
  deleteData.set(inst.id, r.checked)
  ui.pendingDelete = [...ui.pendingDelete, inst.id]
  if (ui.drawer === inst.id) ui.drawer = null
  if (ui.selected === inst.id) ui.selected = null
  pending = { id: inst.id, timer: setTimeout(commitPending, UNDO_MS) }
  toast(t('{name} 삭제했어요', { name: inst.alias }), 'info', { action: { label: t('되돌리기'), run: undoDelete }, duration: UNDO_MS })
}

/** Ctrl+Z / the toast's button. Returns whether there was something to undo. */
export function undoDelete(): boolean {
  if (!pending) return false
  const { id, timer } = pending
  clearTimeout(timer)
  pending = null
  deleteData.delete(id)
  ui.pendingDelete = ui.pendingDelete.filter((x) => x !== id)
  ui.selected = id
  dismissToast()
  return true
}

export function toggleFavorite(inst: Instance) {
  run(api.updateInstance(inst.id, { favorite: !inst.favorite }), inst.favorite ? t('고정을 풀었어요') : t('위에 고정했어요'))
}

/** Dialogs live in the main window; other windows ask it to open them. */
function inMain(kind: string, payload: unknown, here: () => void) {
  if (ui.label === 'main') return here()
  emitTo('main', 'ui-action', { kind, payload })
  api.showWindow('main')
  if (ui.label === 'quick') api.hideWindow('quick')
}

export function edit(inst: Instance) {
  inMain('edit', inst.id, () => (ui.drawer = inst.id))
}

/** Shows the instance in the main pane (from the quick panel / float too). */
export function reveal(inst: Instance) {
  inMain('select', inst.id, () => {
    goPage('instances')
    ui.selected = inst.id
  })
}

export async function copyText(text: string, done: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast(done, 'ok')
  } catch {
    toast(t('복사하지 못했어요'), 'error')
  }
}

/** Shows or hides the instance on the floating strip (the main window can always bring it back). */
export function setHiddenInFloat(inst: Instance, hidden: boolean) {
  run(api.updateInstance(inst.id, { advanced: { ...inst.advanced, hiddenInFloat: hidden } }), hidden ? t('플로팅에서 숨겼어요') : t('플로팅에 다시 표시해요'))
}

/** Right-click / ⋯ menu for an instance. `compact` drops the editing entries (quick/float). */
export function instanceMenu(e: MouseEvent, inst: Instance, compact = false) {
  e.preventDefault()
  openMenu(e, instanceMenuItems(inst, compact))
}

/** The instance menu's items: full in the main window, `compact` on the quick panel / float. */
export function instanceMenuItems(inst: Instance, compact = false): MenuItem[] {
  const install = installationOf(inst)
  const items: MenuItem[] = [
    inst.running
      ? { label: t('앞으로 가져오기'), icon: 'focus', hint: keysOf('launch'), action: () => bringForward(inst) }
      : { label: t('실행'), icon: 'play', hint: keysOf('launch'), action: () => launch(inst), disabled: !install?.present },
    { label: t('창 닫기'), icon: 'x', disabled: !inst.running, action: () => run(api.closeWindows(inst.id)) },
    { label: t('다시 시작'), icon: 'refresh', disabled: !inst.running, action: () => restart(inst) },
    { label: t('강제 종료'), icon: 'power', danger: true, disabled: !inst.running, action: () => quitInstance(inst) },
    { sep: true },
  ]
  if (!compact) {
    items.push(
      { label: t('편집…'), icon: 'sliders', hint: keysOf('edit'), action: () => edit(inst) },
      { label: inst.favorite ? t('고정 해제') : t('위에 고정'), icon: 'pin', hint: keysOf('pin'), action: () => toggleFavorite(inst) },
      {
        label: inst.advanced.hiddenInFloat ? t('플로팅에 다시 표시') : t('플로팅에서 숨기기'),
        icon: inst.advanced.hiddenInFloat ? 'eye' : 'eye-off',
        action: () => setHiddenInFloat(inst, !inst.advanced.hiddenInFloat),
      },
      { label: t('복제'), icon: 'copy', action: () => run(api.duplicateInstance(inst.id), t('복제했어요')) },
      { sep: true },
    )
  } else {
    items.push({ label: t('자세히 보기'), icon: 'app', action: () => reveal(inst) })
  }
  if (inst.usageKind) items.push({ label: t('사용량 새로고침'), icon: 'refresh', action: () => refreshUsage(inst.id) })
  items.push({ label: t('프로필 폴더 열기'), icon: 'folder', action: () => run(api.openProfile(inst.id)) })
  if (!compact) {
    if (inst.profileDir) items.push({ label: t('프로필 경로 복사'), icon: 'copy', action: () => copyText(inst.profileDir!, t('경로를 복사했어요')) })
    items.push(
      { label: t('바탕화면에 바로가기'), icon: 'external', action: () => run(api.createShortcut(inst.id, 'desktop'), t('바탕화면에 만들었어요')) },
      {
        label: ui.snap?.os === 'linux' ? t('앱 메뉴에 추가') : t('시작 메뉴에 추가'),
        icon: 'pin',
        action: () => run(api.createShortcut(inst.id, 'startMenu'), t('추가했어요. 시작 메뉴에서 작업 표시줄에 고정할 수 있어요')),
      },
      { sep: true },
      { label: t('삭제…'), icon: 'trash', danger: true, hint: keysOf('delete'), action: () => deleteInstance(inst) },
    )
  } else {
    items.push({ sep: true }, { label: t('편집…'), icon: 'sliders', action: () => edit(inst) })
  }
  return items
}

export function newInstance(installationId?: string) {
  inMain('new', installationId ?? null, () => (dialogs.newInstance = installationId ?? true))
}

export function addApp() {
  inMain('addApp', null, () => (dialogs.addApp = true))
}

export function openHelp() {
  inMain('help', null, () => (ui.help = true))
}

/** Opens the main window at a settings page (any window may ask). */
export function openSettings(page = 'general') {
  inMain('settings', page, () => goPage(pageOf(page)))
}

export function launchBestClaude() {
  run(api.launchBestClaude())
}

/** Main window: react to requests from the quick panel / floating launcher. */
export function listenUiActions() {
  return listen<{ kind: string; payload: unknown }>('ui-action', (e) => {
    const { kind, payload } = e.payload
    if (kind === 'edit') ui.drawer = String(payload)
    if (kind === 'new') dialogs.newInstance = (payload as string | null) ?? true
    if (kind === 'select') {
      goPage('instances')
      ui.selected = String(payload)
    }
    if (kind === 'settings') goPage(pageOf(payload as string))
    if (kind === 'help') ui.help = true
    if (kind === 'addApp') dialogs.addApp = true
    if (kind === 'error') toast(String(payload), 'error', { duration: 6000 })
    if (kind === 'quit') {
      const inst = instanceById(String(payload))
      if (inst) quitInstance(inst)
    }
  })
}
