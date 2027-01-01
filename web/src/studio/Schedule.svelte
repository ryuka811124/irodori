<!-- A week at a glance. Drag a layout onto the calendar, move and stretch the blocks, and look at any moment in advance. -->
<script lang="ts">
  import Stage from '../shared/Stage.svelte'
  import type { Now, Programme } from '../shared/types'
  import Icon from './Icon.svelte'
  import { draggable, droppable, pull } from './drag.svelte'
  import { COLORS, DAYS, clock, dayList, iso, minutesOf, monday } from './format'
  import { clamp, lanes } from './geometry'
  import { type Doc, type Entry, studio } from './store.svelte'

  const d = $derived(studio.data!)
  const planned = (id: string) => studio.data!.entries.filter((e) => e.groups.includes(id)).length
  let group = $state(studio.data!.groups.toSorted((a, b) => planned(b.id) - planned(a.id))[0]?.id ?? '')
  let week = $state(monday(new Date()))
  let chosen = $state<string | null>(null)
  const entry = $derived(studio.get('entry', chosen))
  const HOUR = 44
  const days = $derived(DAYS.map((name, i) => { const date = new Date(week); date.setDate(date.getDate() + i); return { name, i, date, iso: iso(date) } }))
  const today = iso(new Date())

  const mine = $derived(d.entries.filter((e) => e.groups.includes(group)))
  const on = (e: Entry, day: { iso: string; i: number }) => e.from <= day.iso && (!e.until || day.iso <= e.until) && !!(e.days & (1 << day.i))
  const blocks = (day: { iso: string; i: number }) => lanes(mine.filter((e) => on(e, day)).map((e) => ({ id: e.id, entry: e, start: e.start, end: e.end <= e.start ? 1440 : e.end })))
  /** The part of a night entry that belongs to the morning after. */
  const tails = (n: number) => { const before = new Date(week); before.setDate(before.getDate() + n - 1); const day = { iso: iso(before), i: (n + 6) % 7 }; return mine.filter((e) => e.end < e.start && e.end > 0 && on(e, day)) }

  let columns = $state<HTMLElement>()
  const place = (x: number, y: number) => { const r = columns!.getBoundingClientRect(); return { day: clamp(Math.floor(((x - r.left) / r.width) * 7), 0, 6), minute: clamp(Math.round(((y - r.top) / HOUR) * 4) * 15, 0, 1439) } }
  let shadow = $state<{ day: number; start: number; end: number } | null>(null)

  function create(layout: string, day: number, start: number, end = start + 120) {
    const l = studio.get('layout', layout)
    const used = new Set(mine.map((e) => e.color))
    start = Math.min(start, 1425)
    chosen = studio.create('entry', { name: l?.name ?? '予定', groups: [group], layout, from: iso(week) < today ? today : iso(week), until: null, days: 1 << day, start, end: Math.min(end, 1440), priority: 2, color: COLORS.find((c) => !used.has(c)) ?? COLORS[0]! })
  }
  function draw(e: PointerEvent) {
    chosen = null
    if (!studio.canEdit || !d.layouts[0]) return
    const a = place(e.clientX, e.clientY)
    pull(e, (_, __, e) => { const b = place(e.clientX, e.clientY); shadow = { day: a.day, start: Math.min(a.minute, b.minute), end: Math.max(a.minute + 15, b.minute) } }, (moved) => {
      if (moved && shadow) create(studio.get('group', group)?.fallback ?? d.layouts[0]!.id, shadow.day, shadow.start, shadow.end)
      else look(a.day, a.minute)
      shadow = null
    })
  }
  function move(e: PointerEvent, x: Doc<Entry>, edge: '' | 'start' | 'end') {
    chosen = x.id
    if (!studio.canEdit) return void e.stopPropagation()
    const end = x.end <= x.start ? x.end + 1440 : x.end
    let marked = false
    pull(e, (dx, dy, e) => {
      if (!marked) (studio.mark('entry', x.id), (marked = true))
      const by = Math.round((dy / HOUR) * 4) * 15
      if (edge === 'start') return studio.edit('entry', x.id, { start: clamp(x.start + by, 0, Math.min(1425, end - 15)) }, false)
      if (edge === 'end') return studio.edit('entry', x.id, { end: clamp(end + by, x.start + 15, 1440) }, false)
      const start = clamp(x.start + by, 0, Math.max(0, 1440 - (end - x.start)))
      const one = (x.days & (x.days - 1)) === 0 // only entries of a single day move sideways
      studio.edit('entry', x.id, { start, end: start + end - x.start > 1440 ? x.end : start + end - x.start, ...(one ? { days: 1 << place(e.clientX, e.clientY).day } : {}) }, false)
    })
  }
  const change = (c: Partial<Entry>) => entry && studio.edit('entry', entry.id, c)

  // ── looking ahead ──
  let moment = $state<{ day: number; minute: number } | null>(null)
  let seen = $state.raw<{ programme: Programme; now: Now } | null>(null)
  const nowMark = $derived.by(() => { const at = new Date(studio.time() + d.utc_offset * 60_000); return { iso: at.toISOString().slice(0, 10), minute: at.getUTCHours() * 60 + at.getUTCMinutes() } })
  const look = (day: number, minute: number) => (moment = { day, minute })
  const stampOf = $derived(moment ? Date.parse(`${days[moment.day]!.iso}T00:00:00Z`) + (moment.minute - d.utc_offset) * 60_000 : null)
  $effect(() => {
    void d.entries; void d.layouts; void d.playlists
    const [g, at] = [group, stampOf]
    const timer = setTimeout(() => g && studio.call<typeof seen>('GET', `/api/groups/${g}/draft${at ? `?at=${at}` : ''}`).then((r) => (seen = r), () => {}), 450)
    return () => clearTimeout(timer)
  })
  const opened = Date.now()
  let body = $state<HTMLElement>()
  $effect(() => { body?.scrollTo({ top: HOUR * 7.2 }) })
</script>

<div class="schedule">
  <section class="panel left">
    <div class="head"><h2>グループ</h2></div>
    <div class="groups" role="radiogroup" aria-label="グループ">{#each d.groups as g (g.id)}<button role="radio" aria-checked={g.id === group} onclick={() => ((group = g.id), (chosen = null))}><Icon name="monitor" size={16} /><span class="cut">{g.name}</span></button>{/each}</div>
    <div class="head line"><h2>レイアウト</h2><span class="muted small">ドラッグ →</span></div>
    <div class="layouts scroll">
      {#each d.layouts as l (l.id)}<div class="layout" {@attach draggable(() => (studio.canEdit ? { type: 'layout', id: l.id, label: l.name } : null))}><span class="mini"><Stage programme={studio.draft(l)} now={{ layout: 'x', slot: null, since: 0 }} time={studio.time} url={studio.url} still /></span><b class="cut">{l.name}</b></div>{/each}
    </div>
  </section>

  <section class="panel week">
    <div class="head"><h2 class="num">{week.getFullYear()}年 {week.getMonth() + 1}月{week.getDate()}日 〜 {days[6]!.date.getMonth() + 1}月{days[6]!.date.getDate()}日</h2>
      <button class="btn small" onclick={() => (week = monday(new Date()))}>今週</button>
      <button class="btn icon" aria-label="前の週" onclick={() => (week = new Date(week.getFullYear(), week.getMonth(), week.getDate() - 7))}><Icon name="left" /></button><button class="btn icon" aria-label="次の週" onclick={() => (week = new Date(week.getFullYear(), week.getMonth(), week.getDate() + 7))}><Icon name="right" /></button></div>
    <div class="names"><span></span>{#each days as day (day.i)}<b class={{ today: day.iso === today, sat: day.i === 5, sun: day.i === 6 }}>{day.name}<small class="num">{day.date.getDate()}</small></b>{/each}</div>
    <div class="body scroll" bind:this={body}>
      <div class="hours">{#each { length: 24 } as _, n (n)}<span class="num" style="height:{HOUR}px">{n ? `${n}:00` : ''}</span>{/each}</div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="columns" bind:this={columns} style="height:{HOUR * 24}px;--hour:{HOUR}px" onpointerdown={draw}
        {@attach droppable({ accepts: (l) => l.type === 'layout', over: (_, x, y) => { const p = place(x, y); shadow = { day: p.day, start: p.minute, end: Math.min(1440, p.minute + 120) } }, leave: () => (shadow = null), drop: (l, x, y) => { const p = place(x, y); create(l.id, p.day, p.minute) } })}>
        {#each days as day (day.i)}
          <div class={['day', { past: day.iso < today }]}>
            {#each tails(day.i) as e (e.id)}<div class="tail" style="height:{(e.end / 60) * HOUR}px;--c:{e.color}"></div>{/each}
            {#each blocks(day) as b (b.id)}
              <div class={['block', { on: b.id === chosen }]} role="button" tabindex="0" aria-label="{b.entry.name} {clock(b.entry.start)}から{clock(b.entry.end)}" style="top:{(b.start / 60) * HOUR}px;height:{Math.max(15, ((b.end - b.start) / 60) * HOUR - 2)}px;left:{(b.lane / b.of) * 100}%;width:calc({100 / b.of}% - 3px);--c:{b.entry.color}" onpointerdown={(e) => move(e, b.entry, '')} onkeydown={(e) => e.key === 'Enter' && (chosen = b.id)}>
                <b>{b.entry.name}</b><small class="num">{clock(b.entry.start)}–{clock(b.entry.end)}</small>
                {#if studio.canEdit}<i class="top" role="presentation" onpointerdown={(e) => move(e, b.entry, 'start')}></i><i class="bottom" role="presentation" onpointerdown={(e) => move(e, b.entry, 'end')}></i>{/if}
              </div>
            {/each}
            {#if day.iso === nowMark.iso}<i class="now" style="top:{(nowMark.minute / 60) * HOUR}px"></i>{/if}
            {#if moment?.day === day.i}<i class="moment" style="top:{(moment.minute / 60) * HOUR}px"><em class="num">{clock(moment.minute)}</em></i>{/if}
            {#if shadow?.day === day.i}<div class="shadow num" style="top:{(shadow.start / 60) * HOUR}px;height:{((shadow.end - shadow.start) / 60) * HOUR}px">{clock(shadow.start)}–{clock(shadow.end)}</div>{/if}
          </div>
        {/each}
      </div>
    </div>
  </section>

  <section class="panel side scroll">
    <div class="head"><h2>{moment ? `${DAYS[moment.day]}曜 ${clock(moment.minute)} の画面` : '今の画面（編集中の内容）'}</h2>{#if moment}<button class="btn small" onclick={() => (moment = null)}>今に戻す</button>{/if}</div>
    <div class="screen">{#if seen}<Stage programme={seen.programme} now={seen.now} time={() => (stampOf ?? studio.time() - (Date.now() - opened)) + Date.now() - opened} url={studio.url} still />{/if}</div>
    {#if entry}
      <fieldset disabled={!studio.canEdit}>
        <label class="field">名前<input value={entry.name} maxlength="60" onchange={(e) => e.currentTarget.value.trim() && change({ name: e.currentTarget.value.trim() })} /></label>
        <label class="field">レイアウト<select value={entry.layout} onchange={(e) => change({ layout: e.currentTarget.value })}>{#each d.layouts as l (l.id)}<option value={l.id}>{l.name}</option>{/each}</select></label>
        <div class="two"><label class="field">開始<input type="time" value={clock(entry.start)} onchange={(e) => e.currentTarget.value && change({ start: minutesOf(e.currentTarget.value) })} /></label><label class="field">終了<input type="time" value={clock(entry.end % 1440)} onchange={(e) => e.currentTarget.value && change({ end: minutesOf(e.currentTarget.value) || 1440 })} /></label></div>
        <div class="field">曜日<div class="days">{#each DAYS as name, i (name)}<button aria-pressed={!!(entry.days & (1 << i))} onclick={() => (entry.days ^ (1 << i)) && change({ days: entry.days ^ (1 << i) })}>{name}</button>{/each}</div><div class="row"><button class="btn small" onclick={() => change({ days: 31 })}>平日</button><button class="btn small" onclick={() => change({ days: 96 })}>土日</button><button class="btn small" onclick={() => change({ days: 127 })}>毎日</button></div></div>
        <div class="two"><label class="field">期間の始め<input type="date" value={entry.from} onchange={(e) => e.currentTarget.value && change({ from: e.currentTarget.value })} /></label><label class="field">終わり（任意）<input type="date" min={entry.from} value={entry.until ?? ''} onchange={(e) => change({ until: e.currentTarget.value || null })} /></label></div>
        <label class="field">優先度（重なったとき、大きい方を表示）<select value={entry.priority} onchange={(e) => change({ priority: +e.currentTarget.value })}>{#each [1, 2, 3, 4, 5] as n (n)}<option value={n}>{n}</option>{/each}</select></label>
        <div class="field">色<div class="row">{#each COLORS as c (c)}<button class={['color', { on: entry.color === c }]} style="background:{c}" aria-label="色 {c}" onclick={() => change({ color: c })}></button>{/each}</div></div>
        <div class="field">流すグループ{#each d.groups as g (g.id)}<label class="row plain"><input type="checkbox" checked={entry.groups.includes(g.id)} onchange={() => { const next = entry.groups.includes(g.id) ? entry.groups.filter((x) => x !== g.id) : [...entry.groups, g.id]; if (next.length) change({ groups: next }) }} />{g.name}</label>{/each}</div>
        {#if studio.canEdit}<button class="btn danger" onclick={async () => { if (await studio.remove('entry', entry.id)) chosen = null }}><Icon name="trash" size={16} />この予定を削除</button>{/if}
      </fieldset>
    {:else}
      <div class="list">
        <p class="muted small">空いた所をドラッグすると予定を作れます。クリックすると、その時刻の画面を先に見られます。</p>
        {#each mine as e (e.id)}<button onclick={() => (chosen = e.id)} style="--c:{e.color}"><b class="cut">{e.name}</b><small class="muted num">{dayList(e.days)} {clock(e.start)}–{clock(e.end)}</small></button>{/each}
        {#if studio.isAdmin && group}<label class="field">予定がない時間のレイアウト<select value={studio.get('group', group)?.fallback ?? ''} onchange={(e) => studio.edit('group', group, { fallback: e.currentTarget.value || null })}><option value="">（なし）</option>{#each d.layouts as l (l.id)}<option value={l.id}>{l.name}</option>{/each}</select></label>{/if}
      </div>
    {/if}
  </section>
</div>

<style>
  .schedule { display: grid; grid-template-columns: 208px minmax(0, 1fr) 296px; gap: 14px; height: 100%; padding: 16px; } .panel { display: flex; flex-direction: column; min-height: 0; } .side { overflow: auto; }
  .line { border-top: 1px solid var(--line); } .groups { display: grid; gap: 2px; padding: 8px; } .groups button { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border: 0; border-radius: 9px; background: none; text-align: left; font-weight: 600; font-size: 13px; } .groups button:hover { background: var(--soft); } .groups [aria-checked='true'] { background: var(--accent-soft); color: var(--accent); }
  .layouts { display: grid; gap: 10px; padding: 10px 12px 14px; align-content: start; } .layout { display: grid; gap: 4px; cursor: grab; user-select: none; touch-action: pan-y; font-size: 12.5px; } .mini { position: relative; display: block; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; pointer-events: none; } .layout:hover .mini { box-shadow: 0 0 0 2px var(--bright); }
  .names { display: grid; grid-template-columns: 50px repeat(7, 1fr); padding-right: 12px; border-bottom: 1px solid var(--line); } .names b { display: flex; align-items: baseline; justify-content: center; gap: 6px; padding: 7px 0; font-size: 13px; } .names small { font-size: 16px; } .names .sat { color: #1d4ed8; } .names .sun { color: var(--red); } .names .today small { display: grid; place-items: center; width: 27px; height: 27px; border-radius: 50%; background: var(--accent); color: #fff; }
  .body { flex: 1; display: grid; grid-template-columns: 50px 1fr; overflow-y: scroll; } .hours span { display: block; padding-right: 7px; text-align: right; font-size: 11.5px; color: var(--muted); transform: translateY(-9px); }
  .columns { position: relative; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); background: repeating-linear-gradient(#dbe5e3 0 1px, transparent 1px var(--hour)); user-select: none; touch-action: pan-y; cursor: crosshair; } .day { position: relative; border-left: 1px solid var(--line); } .past { background: #f1f5f480; }
  .block { position: absolute; margin-left: 2px; padding: 3px 7px; border-radius: 7px; border-left: 4px solid var(--c); background: color-mix(in srgb, var(--c) 24%, #fff); font-size: 12px; line-height: 1.35; overflow: hidden; cursor: grab; touch-action: none; } .block:hover { background: color-mix(in srgb, var(--c) 34%, #fff); } .block.on { background: var(--c); color: #fff; box-shadow: 0 0 0 2px #fff, 0 0 0 4px var(--c); z-index: 3; } .block b { display: block; word-break: break-all; }
  .block i { position: absolute; left: 0; right: 0; height: 7px; cursor: ns-resize; } .block .top { top: 0; } .block .bottom { bottom: 0; } .tail { position: absolute; inset: 0 2px auto; border-radius: 0 0 7px 7px; background: repeating-linear-gradient(135deg, color-mix(in srgb, var(--c) 30%, #fff) 0 6px, color-mix(in srgb, var(--c) 14%, #fff) 6px 12px); }
  .now, .moment { position: absolute; left: 0; right: 0; height: 2px; background: #f43f5e; z-index: 4; pointer-events: none; } .now::before { content: ''; position: absolute; left: -4px; top: -4px; width: 10px; height: 10px; border-radius: 50%; background: #f43f5e; } .moment { background: #7c3aed; } .moment em { position: absolute; right: 2px; bottom: 3px; padding: 0 7px; border-radius: 5px; background: #7c3aed; color: #fff; font-style: normal; font-size: 11.5px; font-weight: 600; }
  .shadow { position: absolute; inset-inline: 2px; display: grid; place-items: center; border: 2px dashed var(--accent); border-radius: 8px; background: #14b8a633; font-size: 12px; font-weight: 700; color: #0b5750; z-index: 5; pointer-events: none; }
  .screen { position: relative; flex: none; aspect-ratio: 16 / 9; background: #0b1615; } fieldset { display: grid; gap: 12px; margin: 0; padding: 14px; border: 0; min-width: 0; } .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; } .two > * { min-width: 0; }
  .days { display: grid; grid-template-columns: repeat(7, 1fr); gap: 4px; } .days button { height: 32px; border: 1px solid var(--line); border-radius: 8px; background: #fff; font-weight: 700; } .days [aria-pressed='true'] { background: var(--accent); border-color: var(--accent); color: #fff; }
  .color { width: 24px; height: 24px; border: 0; border-radius: 50%; } .color.on { box-shadow: 0 0 0 2px #fff, 0 0 0 4px var(--dark); } .plain { font-weight: 400; color: var(--text); }
  .list { display: grid; gap: 8px; padding: 14px; } .list button { display: grid; padding: 8px 11px; border: 1px solid var(--line); border-left: 6px solid var(--c); border-radius: 9px; background: #fff; text-align: left; } .list button:hover { background: var(--soft); } .list .field { margin-top: 8px; }
  @media (max-width: 1100px) { .schedule { display: flex; flex-direction: column; overflow: auto; } .panel { flex: none; } .week { height: 560px; } .layouts { grid-auto-flow: column; grid-auto-columns: 140px; overflow: auto; } .groups { grid-auto-flow: column; overflow: auto; } .side { overflow: visible; } .screen { max-height: 240px; } }
</style>
