<script lang="ts">
  import AlarmDialog from './AlarmDialog.svelte'
  import Devices from './Devices.svelte'
  import History from './History.svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import Layouts from './Layouts.svelte'
  import Library from './Library.svelte'
  import Login from './Login.svelte'
  import Monitor from './Monitor.svelte'
  import PublishDialog from './PublishDialog.svelte'
  import Schedule from './Schedule.svelte'
  import { drag } from './drag.svelte'
  import { studio } from './store.svelte'

  const pages = [
    { id: 'monitor', name: 'モニター', icon: 'monitor', view: Monitor },
    { id: 'library', name: 'スタジオ', icon: 'media', view: Library },
    { id: 'layouts', name: 'レイアウト', icon: 'layout', view: Layouts },
    { id: 'schedule', name: 'スケジュール', icon: 'calendar', view: Schedule },
    { id: 'devices', name: '端末', icon: 'devices', view: Devices },
    { id: 'history', name: '履歴', icon: 'history', view: History },
  ] satisfies { id: string; name: string; icon: IconName; view: unknown }[]
  let hash = $state(location.hash.slice(1))
  const page = $derived(pages.find((p) => p.id === hash) ?? pages[0]!)
  let dialog = $state<'publish' | 'alarm' | null>(null)
  const changed = $derived(Object.values(studio.data?.releases ?? {}).filter((r) => r.changed).length)
  let t = $state(studio.time())
  setInterval(() => (t = studio.time()), 1000)
  const left = (until: number) => { const s = Math.max(0, Math.round((until - t) / 1000)); return `残り ${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}` }
  const targets = (groups: string[]) => studio.data?.devices.filter((d) => groups.includes(d.group)).length ?? 0
  const keys = (e: KeyboardEvent) => {
    const typing = (e.target as HTMLElement).closest('input, textarea, select')
    if ((e.ctrlKey || e.metaKey) && e.key === 'z' && !typing) (e.preventDefault(), studio.undo())
  }
</script>

<svelte:window onhashchange={() => (hash = location.hash.slice(1))} onkeydown={keys} />

{#if !studio.data}
  {#if studio.token}<div class="wait">読み込んでいます…</div>{:else}<Login />{/if}
{:else}
  <div class="app">
    <header>
      <a class="logo" href="#monitor"><img src="/icon.svg" alt="" />Irodori</a>
      <h1>{page.name}</h1>
      <span class={['chip', { red: !studio.connected }]}>{studio.connected ? 'サーバー接続中' : '再接続しています'}</span>
      <span class="grow"></span>
      {#if studio.canEdit}<button class="btn icon undo" title="元に戻す（Ctrl+Z）" aria-label="元に戻す" disabled={!studio.undoable} onclick={() => studio.undo()}><Icon name="undo" /></button>{/if}
      {#if studio.isAdmin}
        <button class="btn danger" onclick={() => (dialog = 'alarm')}><Icon name="alarm" />緊急放送</button>
        <button class="btn primary" onclick={() => void studio.saved().then(() => (dialog = 'publish'))}><Icon name="send" />配信{#if changed}<b class="count">{changed}</b>{/if}</button>
      {:else if changed}<span class="chip amber">未配信の変更 {changed}</span>{/if}
      <button class="btn user" title="ログアウト" onclick={() => studio.logout()}><span class="cut">{studio.data.user.name}</span><Icon name="out" size={16} /></button>
    </header>
    <nav>
      {#each pages as p (p.id)}<a href="#{p.id}" class={{ on: p === page }} aria-current={p === page ? 'page' : undefined}><Icon name={p.icon} size={22} />{p.name}</a>{/each}
    </nav>
    <main>
      {#each studio.data.emergencies as a (a.emergency.id)}
        <div class="alert {a.emergency.level}">
          <Icon name="alarm" /><strong class="cut">{a.emergency.title}</strong>
          <span class="num">{a.shown} / {targets(a.groups)} 台に表示</span><span class="num">{left(a.emergency.until)}</span>
          {#if studio.isAdmin}<button class="btn small" onclick={() => studio.act(studio.call('DELETE', `/api/emergencies/${a.emergency.id}`), '緊急放送を終了しました')}>終了する</button>{/if}
        </div>
      {/each}
      <div class="content"><page.view /></div>
    </main>
  </div>
  {#if dialog === 'publish'}<PublishDialog close={() => (dialog = null)} />{/if}
  {#if dialog === 'alarm'}<AlarmDialog close={() => (dialog = null)} />{/if}
{/if}

{#if drag.load}
  <div class={['ghost', { good: drag.good }]} style="left:{drag.x}px;top:{drag.y}px">
    {#if drag.load.image}<img src={drag.load.image} alt="" />{/if}<span class="cut">{drag.load.label}</span>
  </div>
{/if}
{#if studio.toast}<div class={['toast', { bad: studio.toast.bad }]} role="status">{studio.toast.text}</div>{/if}

<style>
  .wait { display: grid; place-items: center; height: 100%; color: var(--muted); }
  .app { display: grid; grid-template: 58px minmax(0, 1fr) / 92px minmax(0, 1fr); height: 100%; }
  header { grid-column: 1 / -1; display: flex; align-items: center; gap: 12px; padding: 0 16px 0 14px; background: var(--panel); border-bottom: 1px solid var(--line); z-index: 2; }
  .logo { display: flex; align-items: center; gap: 9px; font-weight: 800; font-size: 19px; color: var(--accent); text-decoration: none; letter-spacing: -0.01em; }
  .logo img { width: 32px; }
  h1 { margin-left: 14px; padding-left: 16px; border-left: 1px solid var(--line); font-size: 17px; }
  .count { display: grid; place-items: center; min-width: 20px; height: 20px; padding: 0 5px; border-radius: 99px; background: #fde68a; color: #5b3a02; font-size: 12px; }
  .user { border-color: transparent; max-width: 170px; }
  nav { display: flex; flex-direction: column; gap: 4px; padding: 12px 8px; background: var(--panel); border-right: 1px solid var(--line); }
  nav a { display: grid; justify-items: center; gap: 3px; padding: 10px 0 8px; border-radius: 12px; color: var(--muted); text-decoration: none; font-size: 11px; font-weight: 600; white-space: nowrap; }
  nav a:hover { background: var(--soft); }
  nav a.on { background: var(--accent-soft); color: var(--accent); }
  main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .content { flex: 1; min-height: 0; }
  .alert { display: flex; align-items: center; gap: 14px; padding: 8px 16px; color: #fff; background: #1d4ed8; }
  .alert.warning { background: #b45309; } .alert.critical { background: #b91c1c; }
  .alert strong { margin-right: auto; }
  .alert .btn { color: var(--text); }
  .ghost { position: fixed; z-index: 99; display: flex; align-items: center; gap: 8px; max-width: 240px; padding: 5px 12px 5px 5px; border-radius: 10px; background: var(--dark); color: #fff; font-weight: 600; font-size: 13px; transform: translate(12px, 10px); box-shadow: 0 10px 30px #0b2b2955; pointer-events: none; opacity: 0.75; }
  .ghost.good { background: var(--accent); opacity: 1; }
  .ghost img { width: 64px; height: 36px; object-fit: cover; border-radius: 6px; }
  .toast { position: fixed; left: 50%; bottom: 26px; z-index: 98; transform: translateX(-50%); max-width: min(560px, 90vw); padding: 11px 20px; border-radius: 11px; background: var(--dark); color: #fff; font-weight: 600; box-shadow: 0 12px 34px #0b2b2955; }
  .toast.bad { background: var(--red); }
  @media (max-width: 820px) {
    .app { grid-template: 54px minmax(0, 1fr) 62px / minmax(0, 1fr); }
    header { padding: 0 10px; gap: 6px; } header h1, header .chip, .user span, .undo { display: none; }
    .logo { font-size: 17px; }
    nav { grid-row: 3; flex-direction: row; padding: 5px; border: 0; border-top: 1px solid var(--line); }
    nav a { flex: 1; padding: 6px 0 4px; font-size: 10px; }
    main { grid-row: 2; }
    .alert { flex-wrap: wrap; gap: 6px 12px; }
  }
</style>
