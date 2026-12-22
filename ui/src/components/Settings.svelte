<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { ago, pct as percent } from '../lib/format'
  import { api } from '../lib/api'
  import { t } from '../lib/i18n.svelte'
  import { confirmBox, dialogs, run, settings, toast, ui, visibleInstances } from '../lib/state.svelte'
  import type { Settings as S } from '../lib/types'
  import Icon from './Icon.svelte'
  import { AsyncButton, ColorPick, HotkeyInput, Row, Segmented, Slider, Switch } from './controls'
  import StatusBadge from './StatusBadge.svelte'
  import ThemePicker from './ThemePicker.svelte'
  import { refreshUsage, setHiddenInFloat } from '../lib/actions'
  import { BINDINGS, caps, keysOf, SECTIONS } from '../lib/keymap.svelte'

  const s = $derived(settings())
  const up = $derived(ui.snap!.update)
  const updateText = $derived.by(() => {
    switch (up.status) {
      case 'unsupported':
        return up.reason === 'portable'
          ? t('설치하지 않은 실행 파일이라 자동 업데이트가 꺼져 있어요. 설치 파일로 설치하면 켜져요.')
          : up.reason === 'package'
            ? t('패키지 관리자(apt)로 설치한 버전은 시스템 업데이트로 갱신돼요')
            : up.reason === 'dev'
              ? t('개발 빌드는 자동 업데이트를 하지 않아요')
              : t('이 OS에서는 자동 업데이트를 지원하지 않아요')
      case 'checking':
        return t('확인하는 중…')
      case 'latest':
        return t('최신 버전이에요 · {time}', { time: ago(up.checkedAt, ui.now) })
      case 'downloading':
        return t('v{v} 받는 중 {p}%', { v: up.version, p: up.percent })
      case 'ready':
        return t('v{v} 업데이트를 받았어요. 다시 시작하면 설치돼요', { v: up.version })
      case 'installing':
        return t('설치하는 중…')
      case 'error':
        return {
          network: t('인터넷에 연결할 수 없어요'),
          check: t('업데이트를 확인하지 못했어요'),
          download: t('업데이트를 내려받지 못했어요. 잠시 뒤 다시 확인해 주세요'),
          install: t('업데이트를 설치하지 못했어요. 다시 확인하거나 릴리스 페이지에서 직접 받아 주세요'),
        }[up.message]
      default:
        return t('아직 확인하지 않았어요')
    }
  })
  function set<K extends keyof S>(key: K, value: S[K]) {
    run(api.updateSettings({ [key]: value } as Partial<S>))
  }

  /** The two colour thresholds keep their order: moving one past the other takes it along. */
  function setLevels(warn: number, crit: number, moved: 'warn' | 'crit') {
    run(
      api.updateSettings(
        moved === 'warn' ? { usageWarnPercent: warn, usageCritPercent: Math.max(warn, crit) } : { usageWarnPercent: Math.min(warn, crit), usageCritPercent: crit },
      ),
    )
  }
  function setKeys(id: string, keys: string) {
    const other = keys ? BINDINGS.find((b) => b.id !== id && keysOf(b.id).split(' / ').includes(keys)) : undefined
    set('keymap', { ...s.keymap, [id]: keys })
    if (other) toast(t('「{name}」에도 같은 키가 지정돼 있어요', { name: other.label() }), 'warn', { duration: 5000 })
  }
  const loadingUsage = $derived((ui.snap?.instances ?? []).some((i) => i.usage?.status === 'loading'))

  // Every instance the strip could show (hidden ones too, so they can be put back).
  const floatCandidates = $derived(visibleInstances())
  const installs = $derived(ui.snap?.installations ?? [])
  const countOf = (id: string) => (ui.snap?.instances ?? []).filter((i) => i.installationId === id).length

  async function removeApp(id: string, name: string) {
    const n = countOf(id)
    const r = await confirmBox({
      title: t('{name} 빼기', { name }),
      message: n ? t('이 앱의 인스턴스 {n}개도 목록에서 빠집니다. 프로필 폴더는 그대로 남아요.', { n }) : t('런처 목록에서 뺍니다. 다시 검색하면 돌아와요.'),
      confirm: t('빼기'),
      danger: true,
    })
    if (r.ok) run(api.removeInstallation(id, true))
  }
  async function exportCat() {
    const p = await save({ defaultPath: 'ai-launcher-backup.json', filters: [{ name: 'JSON', extensions: ['json'] }] })
    if (p) await run(api.exportCatalog(p), t('내보냈어요'))
  }
  async function importCat() {
    const p = await open({ multiple: false, filters: [{ name: 'JSON', extensions: ['json'] }] })
    if (typeof p === 'string') await run(api.importCatalog(p), t('가져왔어요'))
  }
  async function reset() {
    const r = await confirmBox({ title: t('설정 초기화'), message: t('모든 설정을 기본값으로 되돌립니다. 인스턴스는 그대로예요.'), confirm: t('초기화'), danger: true })
    if (r.ok) run(api.resetSettings(), t('초기화했어요'))
  }
</script>

<div class="settings">
  <section>
    {#if ui.page === 'general'}
      <h1>{t('일반')}</h1>
      <Row label={t('언어')}>
        <Segmented value={s.language} onchange={(v) => set('language', v)} options={[{ value: 'system', label: t('시스템') }, { value: 'ko', label: '한국어' }, { value: 'en', label: 'English' }]} />
      </Row>
      <Row label={t('컴퓨터를 켤 때 런처 시작')} desc={t('로그인하면 플로팅 바와 트레이 아이콘이 떠요')}>
        <Switch checked={s.startWithOs} onchange={(v) => set('startWithOs', v)} />
      </Row>
      <Row label={t('이 창은 열지 않고 시작')} desc={t('끄면 컴퓨터를 켤 때 이 창도 함께 열려요')}>
        <Switch checked={s.startHidden} disabled={!s.startWithOs} onchange={(v) => set('startHidden', v)} />
      </Row>
      <Row label={t('이미 실행 중이면 앞으로 가져오기')} desc={t('끄면 실행을 누를 때마다 앱에 다시 실행 요청을 보내요')}>
        <Switch checked={s.focusIfRunning} onchange={(v) => set('focusIfRunning', v)} />
      </Row>
      <Row label={t('실행 후 런처 창 숨기기')}>
        <Switch checked={s.hideAfterLaunch} onchange={(v) => set('hideAfterLaunch', v)} />
      </Row>
      <Row label={t('강제 종료 전에 묻기')}>
        <Switch checked={s.confirmQuitInstance} onchange={(v) => set('confirmQuitInstance', v)} />
      </Row>
      <h2>{t('트레이')}</h2>
      <Row label={t('트레이 아이콘 클릭')}>
        <Segmented value={s.trayLeftClick} onchange={(v) => set('trayLeftClick', v)} options={[{ value: 'popup', label: t('빠른 실행') }, { value: 'main', label: t('관리 창') }]} />
      </Row>
      <Row label={t('트레이 아이콘 더블클릭')} desc={t('더블클릭을 쓰면 한 번 클릭은 더블클릭 간격만큼 기다렸다 동작해요')}>
        <Segmented value={s.trayDoubleClick} onchange={(v) => set('trayDoubleClick', v)} options={[{ value: 'main', label: t('관리 창') }, { value: 'quick', label: t('빠른 실행') }, { value: 'none', label: t('사용 안 함') }]} />
      </Row>
    {:else if ui.page === 'appearance'}
      <h1>{t('모양')}</h1>
      <Row label={t('테마')} desc={keysOf('theme') ? t('{keys}로 차례로 바꿀 수 있어요', { keys: keysOf('theme') }) : undefined} stack>
        <ThemePicker value={s.theme} accent={s.accent} onchange={(v) => set('theme', v)} />
      </Row>
      <Row label={t('강조색')} desc={s.theme === 'claude' ? t('Claude 테마는 자기 강조색(주황)을 써요') : undefined} stack>
        <ColorPick value={s.accent} onchange={(c) => set('accent', c)} />
      </Row>
      <Row label={t('창 배경 효과')} desc={t('Windows가 창 뒤를 비춰 보이게 하는 소재예요. Mica Alt는 배경화면 색이 은은하게, 아크릴은 뒤의 창까지 흐리게 비쳐요.')}>
        <select
          class="select w"
          aria-label={t('창 배경 효과')}
          value={s.glass ? s.backgroundEffect : 'none'}
          onchange={(e) => {
            const v = (e.target as HTMLSelectElement).value as S['backgroundEffect']
            run(api.updateSettings({ glass: v !== 'none', backgroundEffect: v }))
          }}
        >
          <option value="tabbed">Mica Alt</option>
          <option value="mica">Mica</option>
          <option value="acrylic">{t('아크릴')}</option>
          <option value="none">{t('없음 (불투명)')}</option>
        </select>
      </Row>
      <Row label={t('투명도')} desc={t('높을수록 배경 효과가 더 비쳐요')}>
        <Slider value={s.glassStrength} min={0} max={100} disabled={!s.glass} format={percent} onchange={(v) => set('glassStrength', v)} />
      </Row>
      <Row label={t('목록 밀도')} desc={t('사이드바 행 높이')}>
        <Segmented value={s.density} onchange={(v) => set('density', v)} options={[{ value: 'comfortable', label: t('여유') }, { value: 'compact', label: t('촘촘') }]} />
      </Row>
      <Row label={t('움직임 줄이기')}>
        <Switch checked={s.reduceMotion} onchange={(v) => set('reduceMotion', v)} />
      </Row>
    {:else if ui.page === 'float'}
      <h1>{t('플로팅 바')}</h1>
      <div class="tip">
        <Icon name="float" size={14} />
        <span>{t('런처가 켜져 있는 동안 늘 떠 있어요. 긴 옆면을 끌면 아이콘 크기만, 양 끝을 끌면 보이는 칸 수만 바뀌고, 모서리는 둘 다 바꿔요. 넘치는 아이콘은 휠로 넘겨요. 작업 표시줄에 끌어다 놓으면 가로로 붙어요.')}</span>
      </div>
      <h2>{t('놓기')}</h2>
      {#if s.floatDocked}
        <Row label={t('작업 표시줄에 붙어 있어요')} desc={t('손잡이를 좌우로 끌면 옮겨지고 아이콘·위젯·알림 영역에 붙어요. 작업 표시줄 밖으로 끌어내면 놓을 자리가 미리 보이고, 놓으면 떨어져요')}>
          <button class="btn sm" onclick={() => api.floatUndock()}>{t('떼기')}</button>
        </Row>
        <Row label={t('작업 표시줄에서 보이는 칸')} desc={s.floatDockSlots ? t('{n}칸 · 양 끝을 끌어도 바뀌어요', { n: s.floatDockSlots }) : t('자동 · 양 끝을 끌어도 바뀌어요')}>
          <button class="btn sm" disabled={!s.floatDockSlots} onclick={() => set('floatDockSlots', 0)}>{t('자동')}</button>
        </Row>
      {/if}
      <Row label={t('방향')} desc={s.floatDocked ? t('작업 표시줄에서는 늘 가로예요. 떼면 이 방향으로 놓여요') : t('플로팅 바 손잡이를 우클릭해도 바꿀 수 있어요')}>
        <Segmented value={s.floatOrientation} onchange={(v) => set('floatOrientation', v)} options={[{ value: 'vertical', label: t('세로') }, { value: 'horizontal', label: t('가로') }]} />
      </Row>
      <Row label={t('크기')} desc={t('모서리를 끌어도 바뀌어요')}>
        <Slider value={s.floatSize} min={28} max={220} format={(v) => percent((v / 44) * 100)} onchange={(v) => set('floatSize', v)} />
      </Row>
      <Row label={t('보이는 칸')} desc={s.floatSlots ? t('{n}칸 · 양 끝을 끌어도 바뀌어요', { n: s.floatSlots }) : t('모두 · 양 끝을 끌어도 바뀌어요')}>
        <button class="btn sm" disabled={!s.floatSlots} onclick={() => set('floatSlots', 0)}>{t('모두 보이기')}</button>
      </Row>
      <Row label={t('항상 위에')}>
        <Switch checked={s.floatAlwaysOnTop} onchange={(v) => set('floatAlwaysOnTop', v)} />
      </Row>
      {#if !s.floatDocked}
        <Row label={t('위치 초기화')} desc={t('바가 화면 밖에 있거나 안 보일 때 처음 자리로 가져와요')}>
          <button class="btn sm" disabled={!s.floatPosition} onclick={() => set('floatPosition', null)}>{t('초기화')}</button>
        </Row>
      {/if}

      <h2>{t('모양')}</h2>
      <Row label={t('사용량 고리')} desc={t('「둘 다」는 바깥 고리가 주간, 안쪽 고리가 5시간이에요. 흰 눈금은 고르게 썼을 때의 위치예요.')} stack>
        <Segmented
          value={s.floatRing}
          onchange={(v) => set('floatRing', v)}
          options={[
            { value: 'both', label: t('둘 다') },
            { value: 'tight', label: t('더 빠듯한 쪽') },
            { value: '5h', label: t('5시간') },
            { value: 'weekly', label: t('주간') },
            { value: 'none', label: t('끄기') },
          ]}
        />
      </Row>
      <Row label={t('색 점')} desc={t('아이콘 구석에 인스턴스 색 점을 그려요. 점 둘레 고리는 실행 중(돌면 시작하는 중), 노랑·빨강 고리는 사용량이 빠듯하다는 뜻이에요')}>
        <Switch checked={s.floatBadges} onchange={(v) => set('floatBadges', v)} />
      </Row>
      <Row label={t('실행 중이 아닌 아이콘 흐리게')}>
        <Switch checked={s.floatDimIdle} onchange={(v) => set('floatDimIdle', v)} />
      </Row>
      <Row label={t('불투명도')}>
        <Slider value={s.floatOpacity} min={30} max={100} format={percent} onchange={(v) => set('floatOpacity', v)} />
      </Row>
      <Row label={t('상세 창 열기 단추')} desc={t('끄면 바가 그만큼 짧아져요. 손잡이 우클릭으로도 열 수 있어요')}>
        <Switch checked={s.floatShowOpen} onchange={(v) => set('floatShowOpen', v)} />
      </Row>

      <h2>{t('아이콘')}</h2>
      <Row label={t('실행 중인 것만 보이기')} desc={t('켜 둔 앱만 바에 올려요')}>
        <Switch checked={s.floatRunningOnly} onchange={(v) => set('floatRunningOnly', v)} />
      </Row>
      <Row label={t('마우스를 올리면 사용량 보기')} desc={t('계정과 5시간·주간 사용량, 초기화까지 남은 시간')}>
        <Switch checked={s.floatTips} onchange={(v) => set('floatTips', v)} />
      </Row>
      <Row label={t('바에 보일 인스턴스')} desc={t('플로팅 바에서 아이콘을 우클릭해 숨겨도 돼요')} stack>
        <div class="pick">
          {#each floatCandidates as inst (inst.id)}
            <label class="pick-row">
              <StatusBadge {inst} size={22} badge={false} />
              <span class="pick-name">{inst.alias}</span>
              <Switch checked={!inst.advanced.hiddenInFloat} onchange={(v) => setHiddenInFloat(inst, !v)} />
            </label>
          {/each}
        </div>
      </Row>

      <h2>{t('마그넷')}</h2>
      <Row label={t('가장자리에 붙이기')} desc={t('끌어서 옮길 때 화면 가장자리에 착 붙어요')}>
        <Switch checked={s.floatSnapEdges} onchange={(v) => set('floatSnapEdges', v)} />
      </Row>
      <Row label={t('다른 창에도 붙이기')} desc={t('열려 있는 창의 가장자리에도 붙어요')}>
        <Switch checked={s.floatSnapWindows} disabled={!s.floatSnapEdges} onchange={(v) => set('floatSnapWindows', v)} />
      </Row>
      <Row label={t('붙는 거리')}>
        <Slider value={s.floatSnapDistance} min={4} max={32} disabled={!s.floatSnapEdges} format={(v) => `${v}px`} onchange={(v) => set('floatSnapDistance', v)} />
      </Row>
    {:else if ui.page === 'shortcuts'}
      <h1>{t('단축키')}</h1>
      <h2>{t('어디서든 (전역)')}</h2>
      <p class="lead">{t('런처 창이 숨어 있어도 동작해요. 다른 앱과 겹치면 켜지지 않을 수 있어요.')}</p>
      <Row label={t('빠른 실행 열기')} desc={t('어디서든 눌러 검색하고 Enter로 실행')}>
        <HotkeyInput value={s.quickHotkey} onchange={(v) => set('quickHotkey', v)} />
        <Switch checked={s.quickHotkeyEnabled} onchange={(v) => set('quickHotkeyEnabled', v)} />
      </Row>
      <Row label={t('상세 창 열기/닫기')}>
        <HotkeyInput value={s.floatHotkey} onchange={(v) => set('floatHotkey', v)} />
        <Switch checked={s.floatHotkeyEnabled} onchange={(v) => set('floatHotkeyEnabled', v)} />
      </Row>
      <Row label={t('가장 여유 있는 Claude 실행')} desc={t('5시간·주간 사용량이 가장 낮은 Claude 인스턴스를 띄워요')}>
        <HotkeyInput value={s.bestClaudeHotkey} onchange={(v) => set('bestClaudeHotkey', v)} />
        <Switch checked={s.bestClaudeHotkeyEnabled} onchange={(v) => set('bestClaudeHotkeyEnabled', v)} />
      </Row>
      {#each SECTIONS as sec (sec.id)}
        <h2>{t('런처 창')} · {sec.label()}</h2>
        {#each BINDINGS.filter((b) => b.section === sec.id) as b (b.id)}
          {@const custom = s.keymap?.[b.id]}
          <Row label={b.label()}>
            {#if b.fixed}
              <span class="keys">{#each b.keys.split(' / ') as alt, ai (ai)}{#if ai > 0}<span class="faint">/</span>{/if}{#each caps(alt) as c, k (k)}<span class="kbd">{c}</span>{/each}{/each}</span>
            {:else}
              <HotkeyInput app value={keysOf(b.id)} onchange={(v) => setKeys(b.id, v)} />
              <button class="icon-btn sm" title={t('지우기')} aria-label={t('지우기')} disabled={!keysOf(b.id)} onclick={() => set('keymap', { ...s.keymap, [b.id]: '' })}><Icon name="x" size={14} /></button>
              <button class="icon-btn sm" title={t('기본값으로')} aria-label={t('기본값으로')} disabled={custom === undefined} onclick={() => {
                const next = { ...s.keymap }
                delete next[b.id]
                set('keymap', next)
              }}><Icon name="refresh" size={14} /></button>
            {/if}
          </Row>
        {/each}
      {/each}
    {:else if ui.page === 'taskbar'}
      <h1>{t('작업 표시줄')}</h1>
      <p class="lead">{t('여기 설정은 모든 인스턴스의 기본값입니다. 인스턴스마다 편집 → 고급에서 따로 바꿀 수 있어요.')}</p>
      {#if ui.snap?.os !== 'windows'}<p class="lead warn">{t('작업 표시줄 분리는 Windows 기능이에요. Linux에서는 앱 메뉴 항목으로 고정하세요.')}</p>{/if}
      <Row label={t('인스턴스마다 작업 표시줄 버튼 나누기')} desc={t('같은 앱의 다른 계정 창을 별도 버튼으로 나눠, 각각 작업 표시줄에 고정할 수 있어요. 끄면 앱 하나로 합쳐 보여요.')}>
        <Switch checked={s.taskbarSeparate} onchange={(v) => set('taskbarSeparate', v)} />
      </Row>
      <Row label={t('기본 프로필 인스턴스도 나누기')} desc={t('끄면 앱을 평소대로 연 기본 인스턴스는 원래 앱 버튼에 그대로 둡니다')}>
        <Switch checked={s.taskbarTagDefaultInstance} disabled={!s.taskbarSeparate} onchange={(v) => set('taskbarTagDefaultInstance', v)} />
      </Row>
      <Row label={t('색 배지 아이콘')} desc={t('나눈 버튼의 아이콘 구석에 인스턴스 색 점을 그려 구분해요')}>
        <Switch checked={s.taskbarBadge} onchange={(v) => set('taskbarBadge', v)} />
      </Row>
      <Row label={t('고정한 버튼은 런처를 거쳐 실행')} desc={t('고정 버튼을 누르면 런처가 그 인스턴스 폴더로 정확히 띄워요. 끄면 앱 기본 실행(기본 프로필)이 열려요.')}>
        <Switch checked={s.taskbarRelaunchThroughLauncher} onchange={(v) => set('taskbarRelaunchThroughLauncher', v)} />
      </Row>
      <Row label={t('실행 상태 확인 주기')} desc={t('짧을수록 반응이 빠르고 CPU를 조금 더 써요')}>
        <Slider value={s.taskbarRescanSeconds} min={1} max={10} format={(n) => t('{n}초', { n })} onchange={(v) => set('taskbarRescanSeconds', v)} />
      </Row>
      <div class="tip">
        <Icon name="info" size={14} />
        <span>{t('고정하는 법: 인스턴스를 실행한 뒤 작업 표시줄에 생긴 버튼을 우클릭 → "작업 표시줄에 고정". 고정한 뒤에는 버튼 이름·아이콘을 바꿔도 Windows가 예전 것을 기억할 수 있어요.')}</span>
      </div>
    {:else if ui.page === 'usage'}
      <h1>{t('사용량')}</h1>
      <p class="lead">{t('사용량은 각 인스턴스가 쓰는 프로필 폴더의 로그인으로만 조회해요. 다른 인스턴스나 CLI의 로그인을 섞어 쓰지 않습니다. 로그인 정보는 이 PC 안에서만 풀고 저장하지 않아요.')}</p>
      <Row label={t('사용량 조회')}>
        <Switch checked={s.usageEnabled} onchange={(v) => set('usageEnabled', v)} />
      </Row>
      <Row label={t('새로고침 주기')} desc={t('서비스 요청 제한 때문에 2분보다 짧게는 묻지 않아요')}>
        <Slider value={s.usageRefreshMinutes} min={2} max={60} format={(m) => t('{m}분', { m })} onchange={(v) => set('usageRefreshMinutes', v)} />
      </Row>
      <Row label={t('숫자와 막대')} desc={t('남은 양을 보여 줄지 쓴 양을 보여 줄지 골라요')}>
        <Segmented value={s.usageValue} onchange={(v) => set('usageValue', v)} options={[{ value: 'left', label: t('남은 양') }, { value: 'used', label: t('쓴 양') }]} />
      </Row>
      <Row label={t('막대 색')} desc={t('「주의만 색」은 여유 있는 막대를 회색으로 두어 빠듯한 계정이 먼저 눈에 띄어요')}>
        <Segmented value={s.usageBarTone} onchange={(v) => set('usageBarTone', v)} options={[{ value: 'calm', label: t('주의만 색') }, { value: 'accent', label: t('강조색') }]} />
      </Row>
      <Row label={t('페이스 눈금')} desc={t('기간 동안 고르게 썼다면 지금 있어야 할 위치를 흰 눈금으로 표시해요')}>
        <Switch checked={s.usageShowPace} onchange={(v) => set('usageShowPace', v)} />
      </Row>
      <Row label={t('초기화까지 남은 시간 표시')}>
        <Switch checked={s.usageShowReset} onchange={(v) => set('usageShowReset', v)} />
      </Row>
      <Row label={t('주의 색 기준')} desc={t('쓴 양이 이만큼을 넘으면 노란색')}>
        <Slider value={s.usageWarnPercent} min={30} max={95} format={percent} onchange={(v) => setLevels(v, s.usageCritPercent, 'warn')} />
      </Row>
      <Row label={t('위험 색 기준')} desc={t('쓴 양이 이만큼을 넘으면 빨간색')}>
        <Slider value={s.usageCritPercent} min={50} max={100} format={percent} onchange={(v) => setLevels(s.usageWarnPercent, v, 'crit')} />
      </Row>
      <h2>{t('알림')}</h2>
      <Row label={t('한도에 가까워지면 알리기')} desc={t('위험 색 기준을 넘으면 한 번 알리고, 여유 있는 다른 Claude 계정을 함께 알려 줘요')}>
        <Switch checked={s.notifyLow} onchange={(v) => set('notifyLow', v)} />
      </Row>
      <Row label={t('한도가 초기화되면 알리기')} desc={t('한도 임박이었던 기간이 다시 채워지면 알려 줘요')}>
        <Switch checked={s.notifyReset} onchange={(v) => set('notifyReset', v)} />
      </Row>
      <Row label={t('지금 모두 새로고침')}>
        <AsyncButton icon="refresh" busy={loadingUsage} disabled={!s.usageEnabled} run={() => refreshUsage()}>{t('새로고침')}</AsyncButton>
      </Row>
    {:else if ui.page === 'apps'}
      <h1>{t('앱 관리')}</h1>
      <p class="lead">{t('기본 경로에 설치된 앱은 자동으로 찾아요. 다른 위치의 프로그램은 경로로 추가하세요.')}</p>
      <div class="bar">
        <AsyncButton icon="refresh" run={() => run(api.rescan(), t('다시 찾았어요'))}>{t('다시 찾기')}</AsyncButton>
        <button class="btn sm primary" onclick={() => (dialogs.addApp = true)}><Icon name="plus" size={13} /> {t('앱 추가')}</button>
      </div>
      <div class="apps">
        {#each installs as i (i.id)}
          <div class="app" class:missing={!i.present}>
            {#if ui.icons[i.id]}<img src={ui.icons[i.id]} alt="" />{:else}<span class="tile" style:background={i.brand.color}>{i.brand.letter}</span>{/if}
            <div class="info">
              <div class="nm">{i.name} {#if !i.present}<span class="badge warn">{t('찾을 수 없음')}</span>{/if}</div>
              <div class="faint small truncate" title={i.exe}>
                {i.adapter === 'webapp' ? String(i.options.url ?? '') : i.exe}
              </div>
              <div class="faint small">
                {i.isolation === 'userDataDir' ? t('계정 분리 지원') : t('계정 분리 없음')} · {t('인스턴스 {n}개', { n: countOf(i.id) })}
              </div>
            </div>
            <div class="ops">
              {#if i.adapter === 'custom'}
                <label class="chk" title="--user-data-dir">
                  <input type="checkbox" checked={i.options.userDataDir === true} onchange={(e) => run(api.updateInstallation(i.id, { options: { userDataDir: (e.target as HTMLInputElement).checked } }))} />
                  --user-data-dir
                </label>
              {/if}
              <button class="icon-btn sm" title={i.hidden ? t('보이기') : t('숨기기')} aria-label={i.hidden ? t('보이기') : t('숨기기')} onclick={() => run(api.updateInstallation(i.id, { hidden: !i.hidden }))}><Icon name={i.hidden ? 'eye-off' : 'eye'} size={15} /></button>
              <button class="icon-btn sm" title={t('빼기')} aria-label={t('빼기')} onclick={() => removeApp(i.id, i.name)}><Icon name="trash" size={15} /></button>
            </div>
          </div>
        {/each}
      </div>
    {:else if ui.page === 'data'}
      <h1>{t('데이터')}</h1>
      <Row label={t('삭제할 때 휴지통으로')} desc={t('끄면 프로필 폴더를 바로 지워요')}>
        <Switch checked={s.deleteMovesToTrash} onchange={(v) => set('deleteMovesToTrash', v)} />
      </Row>
      <Row label={t('인스턴스 삭제 시 폴더도 지우기를 기본으로')}>
        <Switch checked={s.deleteProfileByDefault} onchange={(v) => set('deleteProfileByDefault', v)} />
      </Row>
      <Row label={t('웹앱 프로필 저장 위치')} desc={s.profilesRoot || t('기본 위치')} stack>
        <div class="btns">
          <button
            class="btn sm"
            onclick={async () => {
              const p = await open({ directory: true })
              if (typeof p === 'string') set('profilesRoot', p)
            }}>{t('바꾸기')}</button
          >
          {#if s.profilesRoot}<button class="btn sm" onclick={() => set('profilesRoot', null)}>{t('기본으로')}</button>{/if}
        </div>
      </Row>
      <Row label={t('백업')} desc={t('인스턴스 목록과 설정(로그인 정보 제외)')}>
        <AsyncButton run={exportCat}>{t('내보내기')}</AsyncButton>
        <AsyncButton run={importCat}>{t('가져오기')}</AsyncButton>
      </Row>
      <Row label={t('설정 폴더')} desc={ui.snap?.configDir ?? ''}>
        <button class="btn sm" onclick={() => run(api.openConfigDir())}><Icon name="folder" size={13} /> {t('열기')}</button>
      </Row>
      <Row label={t('설정 초기화')}>
        <button class="btn sm danger" onclick={reset}>{t('초기화')}</button>
      </Row>
    {:else}
      <h1>{t('정보')}</h1>
      <div class="about">
        <img src="/icon.png" alt="" />
        <div>
          <div class="nm">AI Launcher</div>
          <div class="faint">{t('버전')} {ui.snap?.version}</div>
        </div>
      </div>
      <p class="lead">{t('여러 계정의 AI 데스크톱 앱을 나란히 띄우는 런처. 각 인스턴스는 자기 데이터 폴더를 쓰고, 사용량은 그 폴더의 로그인으로만 조회합니다.')}</p>
      <h2>{t('업데이트')}</h2>
      <div class="upd">
        <div class="upd-state">
          <span class="dot {up.status}"></span>
          <span>{updateText}</span>
        </div>
        {#if up.status === 'downloading'}
          <span class="bar"><span class="fill" style:width="{up.percent}%"></span></span>
        {/if}
        <div class="upd-actions">
          {#if up.status === 'ready'}
            <AsyncButton class="btn sm primary" run={() => run(api.installUpdate())}>{t('다시 시작해 업데이트')}</AsyncButton>
          {:else if up.status !== 'unsupported'}
            <AsyncButton icon="refresh" busy={up.status === 'checking' || up.status === 'downloading' || up.status === 'installing'} run={() => run(api.checkUpdate())}>{t('업데이트 확인')}</AsyncButton>
          {/if}
        </div>
      </div>
      {#if (up.status === 'ready' || up.status === 'downloading') && up.notes}
        <pre class="notes">{up.notes}</pre>
      {/if}
      <Row label={t('업데이트 자동 확인')} desc={t('6시간마다 새 버전을 확인해 뒤에서 받아 둬요')}>
        <Switch checked={s.checkUpdates} disabled={up.status === 'unsupported'} onchange={(v) => set('checkUpdates', v)} />
      </Row>
      <Row label={t('새벽에 자동 설치')} desc={t('받아 둔 업데이트를 {h}시에 설치하고 런처만 다시 시작해요. 실행 중인 앱은 닫히지 않아요.', { h: s.updateHour })}>
        <select class="select hour" value={s.updateHour} disabled={!s.autoInstallUpdates || up.status === 'unsupported'} onchange={(e) => set('updateHour', +(e.target as HTMLSelectElement).value)}>
          {#each Array.from({ length: 24 }, (_, i) => i) as h (h)}<option value={h}>{t('{h}시', { h })}</option>{/each}
        </select>
        <Switch checked={s.autoInstallUpdates} disabled={up.status === 'unsupported'} onchange={(v) => set('autoInstallUpdates', v)} />
      </Row>
      <Row label={t('릴리스 페이지')}>
        <button class="btn sm" onclick={() => openUrl('https://github.com/ngnearSINE/ai-launcher/releases')}><Icon name="external" size={13} /> GitHub</button>
      </Row>
      <Row label={t('종료')} desc={t('런처를 끝내도 실행 중인 앱은 그대로예요')}>
        <button class="btn sm" onclick={() => api.quitApp()}>{t('런처 종료')}</button>
      </Row>
    {/if}
  </section>
</div>

<style>
  /* The page is a flex row: take its full width so the scroll bar sits on the window's edge. */
  .settings {
    flex: 1;
    min-width: 0;
    height: 100%;
    min-height: 0;
    overflow: auto;
  }
  .keys {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  section {
    padding: 20px 32px 48px;
    max-width: 760px;
  }
  .pick {
    display: grid;
    gap: 2px;
    margin-top: 4px;
  }
  .pick-row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    padding: 0 4px 0 8px;
    border-radius: var(--r-md);
  }
  .pick-row:hover {
    background: var(--surface-hover);
  }
  .pick-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--fs-13);
  }
  h1 {
    font-size: var(--fs-22);
    font-weight: 700;
    letter-spacing: -0.02em;
    margin: 4px 0 12px;
  }
  h2 {
    font-size: var(--fs-13);
    font-weight: 650;
    color: var(--text-2);
    margin: 28px 0 4px;
  }
  .lead {
    color: var(--text-2);
    font-size: var(--fs-13);
    line-height: 1.6;
    margin: 0 0 8px;
  }
  .lead.warn {
    color: var(--warn);
  }
  .w {
    width: 220px;
  }
  .tip {
    display: flex;
    gap: 8px;
    margin-top: 16px;
    padding: 12px;
    border-radius: var(--r-lg);
    background: var(--accent-softer);
    font-size: var(--fs-12);
    color: var(--text-2);
    line-height: 1.6;
  }
  .tip :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--accent);
  }
  .bar {
    display: flex;
    gap: 8px;
    margin: 4px 0 12px;
  }
  .apps {
    display: grid;
    gap: 8px;
  }
  .app {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .app.missing {
    opacity: 0.6;
  }
  .app img,
  .tile {
    width: 32px;
    height: 32px;
    flex: none;
  }
  .tile {
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: white;
    font-weight: 700;
  }
  .info {
    flex: 1;
    min-width: 0;
  }
  .nm {
    font-weight: 600;
  }
  .small {
    font-size: var(--fs-12);
  }
  .ops {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .chk {
    display: flex;
    gap: 5px;
    align-items: center;
    font-size: var(--fs-11);
    font-family: var(--mono);
    color: var(--text-2);
    margin-right: 6px;
  }
  .badge {
    font-size: var(--fs-11);
    padding: 1px 6px;
    border-radius: var(--r-pill);
    font-weight: 500;
  }
  .badge.warn {
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 14%, transparent);
  }
  .btns {
    display: flex;
    gap: 8px;
  }
  .upd {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    margin: 8px 0 6px;
    border-radius: var(--r-lg);
    background: var(--well);
  }
  .upd-state {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--fs-13);
    min-width: 0;
  }
  .upd .dot {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--text-3);
  }
  .upd .dot.latest {
    background: var(--ok);
  }
  .upd .dot.ready,
  .upd .dot.downloading,
  .upd .dot.checking {
    background: var(--accent);
  }
  .upd .dot.error {
    background: var(--crit);
  }
  .upd .bar {
    width: 120px;
    height: 5px;
    border-radius: 5px;
    background: var(--track);
    overflow: hidden;
  }
  .upd .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 300ms var(--ease);
  }
  .notes {
    margin: 0 0 8px;
    padding: 10px 12px;
    max-height: 180px;
    overflow: auto;
    border-radius: var(--r-md);
    background: var(--surface-2);
    font-family: var(--font);
    font-size: var(--fs-12);
    color: var(--text-2);
    white-space: pre-wrap;
    user-select: text;
  }
  .hour {
    width: 90px;
  }
  .about {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 14px;
  }
  .about img {
    width: 56px;
    height: 56px;
  }
  .about .nm {
    font-size: var(--fs-17);
  }
</style>
