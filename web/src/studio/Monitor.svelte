<!-- What is on the screens at this moment: one large picture for each group, and every display as a dot. -->
<script module lang="ts">
  let hidden = $state<string[]>([]) // stays as it is while other pages are open
</script>

<script lang="ts">
  import Alarm from '../shared/Alarm.svelte'
  import { announcement } from '../shared/play'
  import Stage from '../shared/Stage.svelte'
  import DeviceDialog from './DeviceDialog.svelte'
  import Icon from './Icon.svelte'
  import { ago } from './format'
  import { type Device, studio } from './store.svelte'

  const d = $derived(studio.data!)
  let open = $state<string | null>(null)
  let t = $state(studio.time())
  $effect(() => { const i = setInterval(() => (t = studio.time()), 1000); return () => clearInterval(i) })

  const wanted = (x: Device) => d.releases[x.group]?.hash ?? null
  const stateOf = (x: Device) => (!x.online ? 'off' : x.status.next ? 'busy' : x.status.active === wanted(x) ? 'good' : 'old')
  const NAMES = { good: '最新を表示中', busy: '取得中', old: '前の版を表示中', off: '切断' }
  const all = $derived(Object.groupBy(d.devices, (x) => x.group))
  const count = (list: Device[] | undefined, s: string) => list?.filter((x) => stateOf(x) === s).length ?? 0
  const online = $derived(d.devices.filter((x) => x.online).length)
  const good = $derived(count(d.devices, 'good'))
  const busy = $derived(count(d.devices, 'busy'))
  const sites = $derived(Object.entries(Object.groupBy(d.groups, (g) => g.site)))
  const shown = $derived(d.groups.filter((g) => !hidden.includes(g.id)))
  const progress = (list: Device[]) => { const total = list.reduce((n, x) => n + x.status.total, 0); return total ? Math.round((list.reduce((n, x) => n + x.status.done, 0) / total) * 100) : 0 }
  const now = (hash: string | null | undefined) => (hash ? d.now[hash] : null) ?? null
  const alarm = (group: string) => announcement(d.emergencies.filter((e) => e.groups.includes(group)).map((e) => e.emergency), t)
</script>

<div class="page monitor">
  <div class="tiles">
    <div class="panel tile"><span>接続中</span><strong class="num">{online}<small> / {d.devices.length} 台</small></strong></div>
    <div class="panel tile"><span>最新の番組を表示</span><strong class="num">{good}<small> 台</small></strong></div>
    <div class={['panel tile', { busy }]}><span>取得中</span><strong class="num">{busy}<small> 台{#if busy}（{progress(d.devices.filter((x) => x.status.next))}%）{/if}</small></strong></div>
    <div class={['panel tile', { warn: online < d.devices.length }]}><span>切断</span><strong class="num">{d.devices.length - online}<small> 台</small></strong></div>
  </div>
  <div class="columns">
    <aside class="panel">
      <div class="head"><h2>グループ</h2></div>
      {#each sites as [site, groups] (site)}
        <h3>{site}</h3>
        {#each groups! as g (g.id)}
          {const list = $derived(all[g.id] ?? [])}
          <label><input type="checkbox" checked={!hidden.includes(g.id)} onchange={() => (hidden = hidden.includes(g.id) ? hidden.filter((x) => x !== g.id) : [...hidden, g.id])} /><span class="grow cut">{g.name}</span><b class={['num', { bad: list.some((x) => !x.online) }]}>{list.filter((x) => x.online).length}/{list.length}</b></label>
        {/each}
      {/each}
      <div class="legend">{#each Object.entries(NAMES) as [s, name] (s)}<span><i class={s}></i>{name}</span>{/each}</div>
      <div class="head log"><h2>最近の操作</h2></div>
      <ul>{#each d.log.slice(0, 8) as l (l.id)}<li><span>{l.what}</span><small class="muted">{l.who} ・ {ago(l.at, t)}</small></li>{/each}</ul>
    </aside>
    <div class="cards">
      {#each shown as g (g.id)}
        {const list = $derived(all[g.id] ?? [])}
        {const hash = $derived(d.releases[g.id]?.hash)}
        {const on = $derived(now(hash))}
        {const a = $derived(alarm(g.id))}
        <section class="panel card">
          <div class="head">
            <h2 class="cut">{g.name}</h2>
            {#if list.some((x) => x.status.next && x.online)}<span class="chip amber num">取得中 {progress(list.filter((x) => x.status.next))}%</span>
            {:else}<span class={['chip num', { red: count(list, 'good') < list.length }]}>最新 {count(list, 'good')}/{list.length}</span>{/if}
          </div>
          <div class={['screen', { portrait: g.portrait }]}>
            <Stage programme={studio.programme(hash)} now={on} time={studio.time} url={studio.url} />
            {#if a}<Alarm emergency={a} />{/if}
            {#if !hash}<p>まだ配信されていません</p>{/if}
          </div>
          <div class="under"><Icon name="layout" size={15} /><span class="cut">{(on?.layout && studio.programme(hash)?.layouts[on.layout]?.name) || 'なし'}</span><span class="muted cut">{on?.slot ? studio.get('entry', on.slot)?.name ?? '' : '予定なし（標準）'}</span></div>
          <div class="dots">{#each list as x (x.id)}<button class={stateOf(x)} title="{x.name} ・ {NAMES[stateOf(x)]}" aria-label="{x.name} {NAMES[stateOf(x)]}" onclick={() => (open = x.id)}></button>{/each}</div>
        </section>
      {/each}
    </div>
  </div>
</div>
{#if open}<DeviceDialog id={open} close={() => (open = null)} />{/if}

<style>
  .tiles { display: grid; grid-template-columns: repeat(4, 1fr); gap: 14px; }
  .tile { padding: 11px 18px; } .tile span { color: var(--muted); font-size: 13px; font-weight: 600; }
  .tile strong { display: block; font-size: 28px; line-height: 1.2; } .tile small { margin-left: 5px; font-size: 14px; font-weight: 500; color: var(--muted); }
  .tile.busy strong { color: var(--amber); } .tile.warn strong { color: var(--red); }
  .columns { display: grid; grid-template-columns: 264px 1fr; gap: 14px; align-items: start; }
  aside h3 { padding: 12px 14px 4px; color: var(--muted); font-size: 12px; }
  aside label { display: flex; align-items: center; gap: 9px; padding: 6px 14px; cursor: pointer; }
  aside label:hover { background: var(--soft); } aside b { font-size: 12.5px; color: var(--accent); } aside b.bad { color: var(--red); }
  .legend { display: grid; grid-template-columns: 1fr 1fr; gap: 4px 8px; margin: 12px 14px; padding-top: 12px; border-top: 1px solid var(--line); font-size: 12px; color: var(--muted); }
  .legend span { display: flex; align-items: center; gap: 6px; } .legend i { width: 11px; height: 11px; border-radius: 3px; }
  .log { border-top: 1px solid var(--line); }
  ul { list-style: none; margin: 0; padding: 4px 14px 12px; } li { padding: 7px 0; border-bottom: 1px solid #edf2f1; font-size: 13px; line-height: 1.4; } li:last-child { border: 0; } li small { display: block; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(330px, 1fr)); gap: 14px; }
  .card { overflow: hidden; }
  .screen { position: relative; aspect-ratio: 16 / 9; background: #0b1615; } .screen p { position: absolute; inset: 0; display: grid; place-items: center; color: #9fb8b4; }
  .under { display: flex; align-items: center; gap: 7px; padding: 9px 14px 4px; font-size: 13px; font-weight: 600; } .under .muted { margin-left: auto; font-weight: 400; }
  .dots { display: flex; flex-wrap: wrap; gap: 3px; padding: 6px 14px 14px; }
  .dots button { width: 11px; height: 11px; padding: 0; border: 0; border-radius: 3px; transition: background 0.4s; } .dots button:hover { outline: 2px solid var(--dark); }
  .good { background: #14b8a6; } .busy { background: #f59e0b; } .old { background: #a78bfa; } .off { background: #e11d48; }
  .tile.busy { background: #fffaf0; }
  @media (max-width: 1000px) { .columns { grid-template-columns: 1fr; } .cards { grid-row: 1; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); } }
  @media (max-width: 620px) { .tiles { grid-template-columns: 1fr 1fr; gap: 8px; } .tile { padding: 8px 14px; } .tile strong { font-size: 23px; } }
</style>
