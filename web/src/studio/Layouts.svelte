<!-- Divides a screen into zones: drag to move, pull the handles to resize, drop playlists on them. -->
<script lang="ts">
  import Stage from '../shared/Stage.svelte'
  import type { Content, Zone } from '../shared/types'
  import Icon, { type IconName } from './Icon.svelte'
  import { draggable, droppable, pull } from './drag.svelte'
  import { length } from './format'
  import { type Guides, pulled, snap } from './geometry'
  import { newId, studio } from './store.svelte'

  const d = $derived(studio.data!)
  let chosen = $state<string | null>(null)
  const layout = $derived(studio.get('layout', chosen) ?? d.layouts[0])
  let zoneId = $state<string | null>(null)
  const zone = $derived(layout?.zones.find((z) => z.id === zoneId))
  let guides = $state<Guides>({ x: [], y: [] })
  let hover = $state<string | null>(null)
  let live = $state(true)
  let [w, h] = $state([0, 0])
  const scale = $derived(layout ? Math.min((w - 48) / layout.width, (h - 48) / layout.height) : 1)
  const HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']
  const KINDS: { kind: Content['kind']; name: string; icon: IconName }[] = [{ kind: 'playlist', name: 'プレイリスト', icon: 'media' }, { kind: 'text', name: 'テキスト', icon: 'text' }, { kind: 'ticker', name: 'テロップ', icon: 'ticker' }, { kind: 'clock', name: '時計', icon: 'clock' }]
  const nameOf = (z: Zone) => (z.kind === 'playlist' ? (studio.get('playlist', z.playlist)?.name ?? 'プレイリスト未設定') : z.kind === 'clock' ? '時計' : z.text || KINDS.find((k) => k.kind === z.kind)!.name)

  const zones = (next: Zone[], undo = true) => layout && studio.edit('layout', layout.id, { zones: next }, undo)
  const change = (id: string, c: object, undo = true) => zones(layout!.zones.map((z) => (z.id === id ? ({ ...z, ...c } as Zone) : z)), undo)

  function add(kind: Content['kind']) {
    if (!layout) return
    const { width: W, height: H } = layout
    const size = Math.round(Math.min(W, H) / 18)
    const made: Record<Content['kind'], Zone> = {
      playlist: { id: newId(), x: W / 4, y: H / 4, w: W / 2, h: H / 2, kind: 'playlist', playlist: null },
      text: { id: newId(), x: W / 10, y: H / 10, w: W / 2, h: size * 3, kind: 'text', text: 'ここに文字', size, color: '#ffffff', fill: '#0f766e', align: 'left' },
      ticker: { id: newId(), x: 0, y: H - size * 2, w: W, h: size * 2, kind: 'ticker', text: 'お知らせを入力してください', size, color: '#ffffff', fill: '#10302d', speed: 160 },
      clock: { id: newId(), x: W - size * 6, y: 0, w: size * 6, h: size * 3, kind: 'clock', size: size * 1.4, color: '#10302d', fill: '#ffffff', date: true },
    }
    const z = made[kind]
    Object.assign(z, { x: Math.round(z.x), y: Math.round(z.y), w: Math.round(z.w), h: Math.round(z.h) })
    if ('size' in z) z.size = Math.round(z.size)
    zones([...layout.zones, z])
    zoneId = z.id
  }
  function grab(e: PointerEvent, z: Zone, handle: string) {
    zoneId = z.id
    if (!studio.canEdit || !layout) return
    const others = layout.zones.filter((o) => o.id !== z.id)
    let marked = false
    pull(e, (dx, dy, e) => {
      if (!marked) (studio.mark('layout', layout.id), (marked = true))
      const r = snap(pulled(z, handle, dx / scale, dy / scale), handle, others, layout, e.altKey ? 0 : 9 / scale)
      guides = r.guides
      change(z.id, r.box, false)
    }, () => (guides = { x: [], y: [] }))
  }
  function nudge(e: KeyboardEvent, z: Zone) {
    if (!studio.canEdit || !layout) return
    if (e.key === 'Delete' || e.key === 'Backspace') return remove(z.id)
    const step = e.shiftKey ? 10 : 1
    const by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key]
    if (!by) return
    e.preventDefault()
    change(z.id, snap(pulled(z, '', by[0]!, by[1]!), '', [], layout, 0).box)
  }
  const remove = (id: string) => (zones(layout!.zones.filter((z) => z.id !== id)), (zoneId = null))
  const front = (z: Zone) => zones([...layout!.zones.filter((o) => o.id !== z.id), z])

  function create(portrait: boolean) {
    const [width, height] = portrait ? [1080, 1920] : [1920, 1080]
    chosen = studio.create('layout', { name: portrait ? '新しい縦型レイアウト' : '新しいレイアウト', width, height, background: '#0b1615', zones: [{ id: newId(), x: 0, y: 0, w: width, h: height, kind: 'playlist', playlist: null }] })
    zoneId = null
  }
  const box = (key: 'x' | 'y' | 'w' | 'h', value: number) => zone && layout && Number.isFinite(value) && change(zone.id, snap({ ...zone, [key]: value }, key === 'w' ? 'e' : key === 'h' ? 's' : '', [], layout, 0).box)
</script>

<div class="layouts">
  <section class="panel list">
    <div class="head"><h2>レイアウト</h2></div>
    <div class="scroll">
      {#each d.layouts as l (l.id)}
        <button class={['item', { on: l.id === layout?.id }]} onclick={() => ((chosen = l.id), (zoneId = null))}>
          <span class="mini"><Stage programme={studio.draft(l)} now={{ layout: 'x', slot: null, since: 0 }} time={studio.time} url={studio.url} still /></span><span class="cut">{l.name}</span>
        </button>
      {/each}
    </div>
    {#if studio.canEdit}<div class="new"><button class="btn small" onclick={() => create(false)}><Icon name="plus" size={15} />横型</button><button class="btn small" onclick={() => create(true)}><Icon name="plus" size={15} />縦型</button></div>{/if}
  </section>

  {#if layout}
    <section class="panel editor">
      <div class="head">
        {#if studio.canEdit}<input class="title" value={layout.name} aria-label="レイアウトの名前" maxlength="60" onchange={(e) => e.currentTarget.value.trim() && studio.edit('layout', layout.id, { name: e.currentTarget.value.trim() })} />{:else}<h2>{layout.name}</h2>{/if}
        <span class="muted small num">{layout.width} × {layout.height}</span>
        {#if studio.canEdit}{#each KINDS as k (k.kind)}<button class="btn small" onclick={() => add(k.kind)}><Icon name={k.icon} size={16} />{k.name}</button>{/each}{/if}
      </div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="desk" bind:clientWidth={w} bind:clientHeight={h} onpointerdown={() => (zoneId = null)}>
        <div class="canvas" style="width:{layout.width * scale}px;height:{layout.height * scale}px;background:{layout.background}">
          {#if live && w}<Stage programme={studio.draft(layout)} now={{ layout: 'x', slot: null, since: 0 }} time={studio.time} url={studio.url} />{/if}
          {#each layout.zones as z (z.id)}
            <div class={['zone', { on: z.id === zoneId, hover: hover === z.id }]} role="button" tabindex="0" aria-label={nameOf(z)} style="left:{z.x * scale}px;top:{z.y * scale}px;width:{z.w * scale}px;height:{z.h * scale}px;--c:{z.kind === 'playlist' ? studio.colorOf(z.playlist ?? '') : '#64748b'}"
              onpointerdown={(e) => grab(e, z, '')} onkeydown={(e) => nudge(e, z)} onfocus={() => (zoneId = z.id)}
              {@attach droppable({ accepts: (l) => l.type === 'playlist' && z.kind === 'playlist', over: () => (hover = z.id), leave: () => (hover = null), drop: (l) => (change(z.id, { playlist: l.id }), (zoneId = z.id)) })}>
              <span class="tag cut">{z.kind === 'playlist' ? nameOf(z) : KINDS.find((k) => k.kind === z.kind)!.name}</span>
              {#if z.id === zoneId && studio.canEdit}{#each HANDLES as handle (handle)}<i class="handle {handle}" role="presentation" onpointerdown={(e) => grab(e, z, handle)}></i>{/each}{/if}
            </div>
          {/each}
          {#each guides.x as x (x)}<i class="guide v" style="left:{x * scale}px"></i>{/each}
          {#each guides.y as y (y)}<i class="guide h" style="top:{y * scale}px"></i>{/each}
        </div>
      </div>
    </section>

    <section class="panel side scroll">
      {#if zone}
        <div class="head"><h2>{KINDS.find((k) => k.kind === zone.kind)!.name}</h2>
          {#if studio.canEdit}<button class="btn icon" title="手前へ" aria-label="手前へ" onclick={() => front(zone)}><Icon name="front" /></button><button class="btn icon danger" aria-label="領域を削除" onclick={() => remove(zone.id)}><Icon name="trash" /></button>{/if}</div>
        <fieldset disabled={!studio.canEdit}>
          <div class="four">{#each [['x', '左'], ['y', '上'], ['w', '幅'], ['h', '高さ']] as const as [k, name] (k)}<label class="field">{name}<input type="number" value={zone[k]} onchange={(e) => box(k, +e.currentTarget.value)} /></label>{/each}</div>
          {#if zone.kind === 'playlist'}
            <label class="field">流すもの<select value={zone.playlist ?? ''} onchange={(e) => change(zone.id, { playlist: e.currentTarget.value || null })}><option value="">（なし）</option>{#each d.playlists as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></label>
          {:else}
            {#if zone.kind !== 'clock'}<label class="field">文字<textarea rows="3" maxlength="500" value={zone.text} oninput={(e) => change(zone.id, { text: e.currentTarget.value }, false)} onfocus={() => studio.mark('layout', layout.id)}></textarea></label>{/if}
            <label class="field">文字の大きさ <span class="row"><input type="range" min="16" max="240" value={zone.size} onpointerdown={() => studio.mark('layout', layout.id)} oninput={(e) => change(zone.id, { size: +e.currentTarget.value }, false)} /><b class="num">{zone.size}</b></span></label>
            <div class="row colors"><label class="field">文字色<input type="color" value={zone.color.slice(0, 7)} onchange={(e) => change(zone.id, { color: e.currentTarget.value })} /></label><label class="field">背景色<input type="color" value={zone.fill.slice(0, 7)} onchange={(e) => change(zone.id, { fill: e.currentTarget.value })} /></label></div>
            {#if zone.kind === 'text'}<label class="field">そろえ方<select value={zone.align} onchange={(e) => change(zone.id, { align: e.currentTarget.value })}><option value="left">左</option><option value="center">中央</option><option value="right">右</option></select></label>
            {:else if zone.kind === 'ticker'}<label class="field">流れる速さ <input type="range" min="40" max="500" step="10" value={zone.speed} onchange={(e) => change(zone.id, { speed: +e.currentTarget.value })} /></label>
            {:else}<label class="row"><input type="checkbox" checked={zone.date} onchange={(e) => change(zone.id, { date: e.currentTarget.checked })} />日付も表示</label>{/if}
          {/if}
        </fieldset>
      {:else}
        <div class="head"><h2>画面全体</h2>{#if studio.canEdit}<button class="btn icon danger" aria-label="レイアウトを削除" onclick={() => studio.remove('layout', layout.id)}><Icon name="trash" /></button>{/if}</div>
        <fieldset disabled={!studio.canEdit}><label class="field">背景色<input type="color" value={layout.background.slice(0, 7)} onchange={(e) => studio.edit('layout', layout.id, { background: e.currentTarget.value })} /></label><label class="row"><input type="checkbox" bind:checked={live} />編集中も映像を流す</label></fieldset>
      {/if}
      <div class="head lists"><h2>プレイリスト</h2><span class="muted small">領域へドラッグ</span></div>
      <div class="drag">{#each d.playlists as p (p.id)}<div class="chipbar" style="--c:{studio.colorOf(p.id)}" {@attach draggable(() => (studio.canEdit ? { type: 'playlist', id: p.id, label: p.name } : null))}><b class="cut">{p.name}</b><span class="muted small num">{length(p.items.reduce((n, i) => n + i.ms, 0))}</span></div>{/each}</div>
    </section>
  {:else}<p class="empty">レイアウトを作ってください</p>{/if}
</div>

<style>
  .layouts { display: grid; grid-template-columns: 208px minmax(0, 1fr) 268px; gap: 14px; height: 100%; padding: 16px; }
  .panel { display: flex; flex-direction: column; min-height: 0; } .side { overflow: auto; }
  .list .scroll { flex: 1; display: grid; gap: 8px; padding: 12px; align-content: start; }
  .item { display: grid; gap: 5px; padding: 7px; border: 2px solid transparent; border-radius: 11px; background: none; text-align: left; font-size: 13px; font-weight: 600; } .item:hover { background: var(--soft); } .item.on { border-color: var(--bright); background: #f0faf8; }
  .mini { position: relative; display: block; aspect-ratio: 16 / 9; border-radius: 7px; overflow: hidden; }
  .new { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; padding: 10px 12px; border-top: 1px solid var(--line); }
  .editor .head { flex-wrap: wrap; } .title { flex: 1; min-width: 130px; height: 32px; border: 1px solid transparent; border-radius: 8px; padding: 0 8px; margin-left: -8px; font-size: 15px; font-weight: 700; } .title:hover { border-color: var(--line); } .title:focus { border-color: var(--bright); outline: 0; }
  .desk { flex: 1; display: grid; place-items: center; min-height: 260px; overflow: hidden; border-radius: 0 0 14px 14px; background: #dfe8e6 radial-gradient(#b9cbc8 1px, transparent 1px) 0 0 / 18px 18px; }
  .canvas { position: relative; box-shadow: 0 8px 36px #10302d40; }
  .zone { position: absolute; outline: 1.5px dashed #ffffffb0; outline-offset: -1.5px; cursor: move; touch-action: none; } .zone:hover { outline: 2px solid var(--c); outline-offset: -2px; } .zone.on { outline: 3px solid var(--bright); outline-offset: -3px; z-index: 2; } .zone.hover { outline: 5px solid var(--c); outline-offset: -5px; background: color-mix(in srgb, var(--c) 30%, transparent); }
  .tag { position: absolute; left: 6px; top: 6px; max-width: calc(100% - 12px); padding: 1px 9px; border-radius: 6px; background: var(--c); color: #fff; font-size: 12px; font-weight: 600; }
  .handle { position: absolute; width: 14px; height: 14px; margin: -7px; border: 2px solid var(--accent); border-radius: 4px; background: #fff; touch-action: none; }
  .handle[class*='n'] { top: 3px; } .handle[class*='s'] { top: calc(100% - 3px); } .handle.e, .handle.w { top: 50%; } .handle.n, .handle.s { left: 50%; }
  .handle.nw, .handle.w, .handle.sw { left: 3px; } .handle.ne, .handle.e, .handle.se { left: calc(100% - 3px); } .handle.ne, .handle.nw { top: 3px; } .handle.se, .handle.sw { top: calc(100% - 3px); } .handle.s { top: calc(100% - 3px); }
  .handle.n, .handle.s { cursor: ns-resize; } .handle.e, .handle.w { cursor: ew-resize; } .handle.nw, .handle.se { cursor: nwse-resize; } .handle.ne, .handle.sw { cursor: nesw-resize; }
  .guide { position: absolute; background: #f43f5e; z-index: 3; pointer-events: none; } .guide.v { top: -14px; bottom: -14px; width: 1.5px; } .guide.h { left: -14px; right: -14px; height: 1.5px; }
  fieldset { display: grid; gap: 12px; margin: 0; padding: 14px; border: 0; } .four { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; } .colors { gap: 20px; } input[type='range'] { flex: 1; min-width: 0; accent-color: var(--accent); }
  .lists { margin-top: auto; border-top: 1px solid var(--line); } .drag { display: grid; gap: 6px; padding: 10px 14px 14px; }
  .chipbar { display: flex; align-items: center; gap: 8px; padding: 7px 10px; border: 1px solid var(--line); border-left: 6px solid var(--c); border-radius: 8px; cursor: grab; user-select: none; touch-action: none; } .chipbar b { flex: 1; font-size: 13px; } .chipbar:hover { background: var(--soft); }
  @media (max-width: 1060px) { .layouts { display: flex; flex-direction: column; overflow: auto; } .panel { flex: none; } .list .scroll { grid-auto-flow: column; grid-auto-columns: 150px; overflow: auto; } .editor { height: 440px; } .side { overflow: visible; } }
</style>
