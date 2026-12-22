<script lang="ts">
  import { start } from '../lib/actions'
  import { api } from '../lib/api'
  import { t } from '../lib/i18n.svelte'
  import { dialogs, goPage, run, ui } from '../lib/state.svelte'
  import Modal from './Modal.svelte'
  import Icon from './Icon.svelte'
  import { AsyncButton, ColorPick, Switch } from './controls'

  const installs = $derived((ui.snap?.installations ?? []).filter((i) => i.present && !i.hidden))
  let installationId = $state('')
  $effect(() => {
    // The app asked for, or the one just added from here (AddAppDialog).
    if (typeof dialogs.newInstance === 'string') installationId = dialogs.newInstance
    else if (!installationId && installs.length) installationId = installs[0].id
  })
  const install = $derived(installs.find((i) => i.id === installationId))
  const count = $derived((ui.snap?.instances ?? []).filter((i) => i.installationId === installationId).length)
  const defaultFree = $derived(!(ui.snap?.instances ?? []).some((i) => i.installationId === installationId && i.profile.kind === 'default'))

  let alias = $state('')
  let color = $state(ui.snap?.nextColor ?? '#0A84FF')
  let groupId = $state<string>('')
  let useDefault = $state(false)
  let launchNow = $state(true)
  let busy = $state(false)
  const placeholder = $derived(install ? (count ? `${install.name} ${count + 1}` : install.name) : '')

  function close() {
    dialogs.newInstance = false
  }
  async function create() {
    if (!install || busy) return
    busy = true
    const id = await run(
      api.createInstance({
        installationId,
        alias: alias.trim() || placeholder,
        color,
        groupId: groupId || null,
        useDefault: useDefault && defaultFree,
      }),
    )
    busy = false
    if (!id) return
    close()
    goPage('instances')
    ui.selected = id
    if (launchNow) start(id)
  }
</script>

<Modal title={t('새 인스턴스')} width={520} onclose={close}>
  <div class="field">
    <span class="lb">{t('앱')}</span>
    <div class="apps">
      {#each installs as i (i.id)}
        <button class="app" class:on={i.id === installationId} aria-pressed={i.id === installationId} onclick={() => (dialogs.newInstance = i.id)}>
          {#if ui.icons[i.id]}<img src={ui.icons[i.id]} alt="" />{:else}<span class="tile" style:background={i.brand.color}>{i.brand.letter}</span>{/if}
          <span class="truncate">{i.name}</span>
        </button>
      {/each}
      <button class="app add" onclick={() => (dialogs.addApp = true)}><span class="tile plus"><Icon name="plus" size={16} /></span><span>{t('앱 추가')}</span></button>
    </div>
    {#if install?.isolation === 'none'}
      <p class="note warn"><Icon name="alert" size={13} /> {install.adapter === 'custom'
          ? t('이 앱은 데이터 폴더를 나눌 방법을 모릅니다. 모든 인스턴스가 같은 로그인을 씁니다. 앱 설정에서 --user-data-dir 지원을 켤 수 있어요.')
          : t('이 앱은 로그인 정보를 데이터 폴더 밖에 둡니다. 인스턴스를 더 만들어도 같은 계정으로 열려요.')}</p>
    {/if}
  </div>

  <label class="field">
    <span class="lb">{t('별명')}</span>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="input" bind:value={alias} {placeholder} autofocus onkeydown={(e) => e.key === 'Enter' && !e.isComposing && create()} />
  </label>

  <div class="field">
    <span class="lb">{t('색')}</span>
    <ColorPick value={color} onchange={(c) => (color = c)} />
  </div>

  {#if ui.snap?.groups.length}
    <label class="field">
      <span class="lb">{t('그룹')}</span>
      <select class="select" bind:value={groupId}>
        <option value="">{t('없음')}</option>
        {#each ui.snap.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
      </select>
    </label>
  {/if}

  {#if install?.supportsDefaultProfile && defaultFree && install.isolation !== 'none'}
    <div class="opt">
      <div>
        <div>{t('앱 기본 프로필 사용')}</div>
        <div class="faint small">{t('평소 쓰던 로그인 그대로. 끄면 새 폴더를 만들어 따로 로그인해요.')}</div>
      </div>
      <Switch label={t('앱 기본 프로필 사용')} checked={useDefault} onchange={(v) => (useDefault = v)} />
    </div>
  {/if}
  <div class="opt">
    <div>{t('만들고 바로 실행')}</div>
    <Switch label={t('만들고 바로 실행')} checked={launchNow} onchange={(v) => (launchNow = v)} />
  </div>

  {#snippet footer()}
    <button class="btn" onclick={close}>{t('취소')}</button>
    <AsyncButton class="btn primary" disabled={!install} {busy} run={create}>{t('만들기')}</AsyncButton>
  {/snippet}
</Modal>

<style>
  .field {
    display: grid;
    gap: 8px;
    margin-bottom: 16px;
  }
  .lb {
    font-size: var(--fs-12);
    font-weight: 600;
    color: var(--text-2);
  }
  .apps {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 8px;
  }
  .app {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 10px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    font-size: var(--fs-13);
    text-align: left;
    min-width: 0;
  }
  .app:hover {
    background: var(--surface-hover);
  }
  .app.on {
    border-color: var(--accent);
    background: var(--accent-softer);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .app img,
  .tile {
    width: 24px;
    height: 24px;
    flex: none;
  }
  .tile {
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: white;
    font-weight: 700;
    font-size: 12px;
  }
  .tile.plus {
    background: var(--well);
    color: var(--text-2);
  }
  .add {
    color: var(--text-2);
    border-style: dashed;
  }
  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 0;
    border-top: 1px solid var(--line);
  }
  .small {
    font-size: var(--fs-12);
  }
  .note {
    display: flex;
    gap: 6px;
    font-size: var(--fs-12);
    margin: 4px 0 0;
    line-height: 1.5;
  }
  .note.warn {
    color: var(--warn);
  }
</style>
