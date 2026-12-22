<script lang="ts">
  // The main pane when nothing is selected: which Claude account to use now, every account's
  // usage side by side, and what is running. Nothing decorative — only numbers you act on.
  import { api } from '../lib/api'
  import { newInstance, primary } from '../lib/actions'
  import { t } from '../lib/i18n.svelte'
  import { caps, keysOf } from '../lib/keymap.svelte'
  import { usageInstances } from '../lib/sidebar.svelte'
  import { dialogs, installationOf, run, settings, ui, visibleInstances } from '../lib/state.svelte'
  import type { Instance } from '../lib/types'
  import { bestClaude, cliNote, cliOf, isLaunching, levelOf, longLabel, mainOrg, scopedOf, usageErrorText, windowsOf } from '../lib/usage'
  import AsyncButton from '../components/AsyncButton.svelte'
  import Icon from '../components/Icon.svelte'
  import StatusBadge from '../components/StatusBadge.svelte'
  import UsageWindow from '../components/UsageWindow.svelte'

  const s = $derived(settings())
  const all = $derived(visibleInstances())
  const accounts = $derived(usageInstances())
  const running = $derived(all.filter((i) => i.running))
  const best = $derived(accounts.length > 1 ? bestClaude(all) : undefined)
  // Per-model allowance shown as its own column (the floating bar keeps to 5-hour / weekly).
  const FABLE = /fable/i
  const hasFable = $derived(accounts.some((a) => scopedOf(mainOrg(a), s, FABLE)))
  const bestWins = $derived(best ? windowsOf(mainOrg(best), s) : null)

  function open(inst: Instance) {
    ui.selected = inst.id
  }
</script>

<div class="overview">
  <header>
    <h1>{t('개요')}</h1>
    <p class="muted">{t('인스턴스 {n}개 · 실행 중 {m}개', { n: all.length, m: running.length })}</p>
  </header>

  {#if !all.length}
    <div class="empty">
      <p class="t">{t('아직 인스턴스가 없어요')}</p>
      <p class="d">{t('설치된 앱을 찾지 못했어요. 앱을 추가하거나 다시 찾아보세요.')}</p>
      <div class="btns">
        <button class="btn primary" onclick={() => (dialogs.addApp = true)}>{t('앱 추가')}</button>
        <AsyncButton class="btn" run={() => run(api.rescan(), t('다시 찾았어요'))}>{t('다시 찾기')}</AsyncButton>
      </div>
    </div>
  {:else}
    {#if best && bestWins && (bestWins.w5 || bestWins.ww)}
      <section class="pick">
        <StatusBadge inst={best} size={36} />
        <div class="who">
          <div class="lab truncate">{t('지금 쓰기 좋은 Claude 계정')}</div>
          <div class="name truncate">{best.alias} <span class="faint">{best.usage?.report?.email ?? ''}</span></div>
        </div>
        <dl class="stats num">
          {#if bestWins.w5}<div class={levelOf(bestWins.w5, s)}><dt>{t('5시간')}</dt><dd>{Math.round(bestWins.w5.shown)}%</dd></div>{/if}
          {#if bestWins.ww}<div class={levelOf(bestWins.ww, s)}><dt>{longLabel(bestWins.ww.q)}</dt><dd>{Math.round(bestWins.ww.shown)}%</dd></div>{/if}
        </dl>
        <button class="btn primary" disabled={isLaunching(best)} onclick={() => primary(best)}>
          {#if isLaunching(best)}{t('여는 중…')}{:else if best.running}<Icon name="focus" size={14} /> {t('앞으로 가져오기')}{:else}<Icon name="play" size={11} /> {t('열기')}{/if}
        </button>
      </section>
    {/if}

    {#if accounts.length}
      <section>
        <div class="h2-row">
          <h2>{t('계정별 사용량')}</h2>
          <span class="faint small">{s.usageValue === 'used' ? t('쓴 양 기준') : t('남은 양 기준')}</span>
        </div>
        <div class="table" class:fable={hasFable} role="table">
          <div class="tr th" role="row">
            <div role="columnheader">{t('계정')}</div>
            <div role="columnheader">{t('5시간')}</div>
            <div role="columnheader">{t('주간')}</div>
            {#if hasFable}<div role="columnheader">Fable</div>{/if}
          </div>
          {#each accounts as a (a.id)}
            {@const w = windowsOf(mainOrg(a), s)}
            {@const fable = scopedOf(mainOrg(a), s, FABLE)}
            <div class="tr" role="row" tabindex="0" onclick={() => open(a)} onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), open(a))}>
              <div class="acc" role="cell">
                <StatusBadge inst={a} size={24} />
                <div class="who">
                  <div class="name-row">
                    <span class="name truncate">{a.alias}</span>
                    {#if best?.id === a.id}<span class="tag">{t('추천')}</span>{/if}
                    {#if cliOf(a.usageKind)}<span class="tag cli" title={cliNote(a)}>CLI</span>{/if}
                  </div>
                  <div class="faint small truncate">{a.usage?.report?.email || installationOf(a)?.name}</div>
                </div>
              </div>
              {#if w.w5 || w.ww}
                <div role="cell">{#if w.w5}<UsageWindow q={w.w5.q} col="fiveHour" />{/if}</div>
                <div role="cell">{#if w.ww}<UsageWindow q={w.ww.q} col="weekly" />{/if}</div>
                {#if hasFable}<div role="cell">{#if fable}<UsageWindow q={fable.q} col={fable.q.kind} />{/if}</div>{/if}
              {:else}
                <div class="span2 muted small" class:span3={hasFable} role="cell">{a.usage?.error ? usageErrorText(a.usage.error, a.usage.nextAt, a.usageKind) : t('불러오는 중…')}</div>
              {/if}
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <section>
      <h2>{t('실행 중')}</h2>
      {#if running.length}
        <div class="run-list">
          {#each running as r (r.id)}
            <div class="run-row">
              <StatusBadge inst={r} size={24} />
              <button class="link truncate" onclick={() => open(r)}>{r.alias}</button>
              <span class="faint small truncate">{installationOf(r)?.name}</span>
              <button class="btn sm" onclick={() => primary(r)}><Icon name="focus" size={13} /> {t('전환')}</button>
            </div>
          {/each}
        </div>
      {:else}
        <p class="faint">{t('실행 중인 인스턴스가 없어요. 왼쪽에서 고르거나 명령 팔레트로 찾아 실행하세요.')}</p>
      {/if}
    </section>

    <p class="foot faint">
      <button class="link" onclick={() => newInstance()}>{t('새 인스턴스')}</button>
      <span>·</span>
      <button class="link" onclick={() => (ui.palette = true)}>{t('명령 팔레트')} {#each caps(keysOf('palette')) as c, k (k)}<span class="kbd">{c}</span>{/each}</button>
    </p>
  {/if}
</div>

<style>
  .overview {
    container: overview / inline-size;
    --knock: var(--layer);
    max-width: 960px;
    margin: 0 auto;
    padding: 28px 32px 40px;
  }
  h1 {
    margin: 0;
    font-size: var(--fs-22);
    font-weight: 650;
    letter-spacing: -0.015em;
  }
  header p {
    margin: 4px 0 0;
    font-size: var(--fs-13);
  }
  section {
    margin-top: 32px;
  }
  h2 {
    margin: 0 0 12px;
    font-size: var(--fs-15);
    font-weight: 650;
  }
  .small {
    font-size: var(--fs-12);
  }
  /* The answer to "which account now": one line, its two numbers, one button. The table below is
     the evidence, so the bars are not repeated here. */
  .pick {
    --knock: var(--s1);
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px 14px 18px;
    border-radius: var(--r-lg);
    background: var(--s1);
    border: 1px solid var(--line);
  }
  .stats {
    display: flex;
    gap: 24px;
    margin: 0 8px 0 0;
  }
  .stats div {
    display: grid;
    justify-items: end;
    gap: 2px;
  }
  .stats dt {
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .stats dd {
    margin: 0;
    font-size: var(--fs-17);
    font-weight: 650;
    line-height: 1.1;
  }
  .stats .warn dd {
    color: var(--st-warn);
  }
  .stats .crit dd {
    color: var(--st-crit);
  }
  .h2-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .h2-row h2 {
    margin: 0;
  }
  .th {
    padding-top: 9px;
    padding-bottom: 9px;
    font-size: var(--fs-12);
    color: var(--text-3);
    background: var(--s1);
    border-radius: var(--r-md) var(--r-md) 0 0;
  }
  .th:hover {
    background: var(--s1);
  }
  .name-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .tag {
    flex: none;
    padding: 1px 6px;
    border-radius: var(--r-pill);
    font-size: var(--fs-12);
    line-height: 16px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  /* Numbers read through a CLI sign-in: a quiet mark, explained on hover. */
  .tag.cli {
    color: var(--text-2);
    background: var(--s2);
    cursor: help;
  }
  .who {
    flex: 1;
    min-width: 0;
  }
  .lab {
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .name {
    font-size: var(--fs-15);
    font-weight: 600;
  }
  .name .faint {
    font-size: var(--fs-13);
    font-weight: 400;
  }
  .table {
    container: usage / inline-size;
    display: grid;
    border: 1px solid var(--line);
    border-radius: var(--r-md);
  }
  .tr {
    display: grid;
    grid-template-columns: minmax(200px, 1.4fr) 1fr 1fr;
    align-items: center;
    gap: 28px;
    padding: 12px 16px;
    outline: none;
  }
  .fable .tr {
    grid-template-columns: minmax(200px, 1.4fr) 1fr 1fr 1fr;
    gap: 24px;
  }
  .span3 {
    grid-column: span 3;
  }
  /* Cells may shrink below their one-line note; the note truncates instead of widening the column. */
  .tr > div {
    min-width: 0;
  }
  .tr + .tr {
    border-top: 1px solid var(--line);
  }
  .tr:hover {
    background: var(--hover);
  }
  .tr:not(.th):active {
    background: var(--press);
  }
  .tr:focus-visible {
    box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--accent) 60%, transparent);
  }
  .tr .name {
    font-size: var(--fs-13);
  }
  .acc {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .span2 {
    grid-column: span 2;
  }
  .run-list {
    display: grid;
    gap: 2px;
  }
  .run-row {
    display: grid;
    grid-template-columns: auto auto 1fr auto;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--r-md);
  }
  .run-row:hover {
    background: var(--hover);
  }
  .link {
    border: 0;
    background: none;
    padding: 0;
    color: var(--text);
    font-size: var(--fs-13);
    text-align: left;
  }
  .link:hover {
    color: var(--accent);
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 40px;
    font-size: var(--fs-12);
  }
  .foot .link {
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .empty {
    margin-top: 24px;
    padding: 20px;
    border: 1px solid var(--line);
    border-radius: var(--r-md);
  }
  .empty .t {
    margin: 0 0 4px;
    font-weight: 600;
  }
  .empty .d {
    margin: 0 0 14px;
    color: var(--text-2);
  }
  .btns {
    display: flex;
    gap: 8px;
  }
  /* Laid out by the space the table really has (the sidebar and window width both change it),
     not by the window. Narrow: the account goes on its own line and the windows share the row
     below, so each keeps room for a one-line note. Very narrow: one window per line, each
     labelled again since the column header no longer lines up. */
  @container usage (max-width: 640px) {
    .tr,
    .fable .tr {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 10px 20px;
    }
    .fable .tr {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .acc {
      grid-column: 1 / -1;
    }
    .th > div:first-child {
      display: none;
    }
    .th {
      padding-top: 8px;
      padding-bottom: 8px;
    }
  }
  @container usage (max-width: 380px) {
    .tr,
    .fable .tr {
      grid-template-columns: minmax(0, 1fr);
    }
    .span2,
    .span3 {
      grid-column: auto;
    }
    .th {
      display: none;
    }
    .tr :global(.lab.colhide) {
      display: block;
    }
  }
  /* The recommendation keeps its name on one line; numbers and button move under it. */
  @container overview (max-width: 560px) {
    .pick {
      flex-wrap: wrap;
      row-gap: 10px;
    }
    .pick .who {
      flex: 1 1 calc(100% - 50px);
    }
    .stats {
      flex: 1;
      margin-left: 50px;
    }
  }
</style>
