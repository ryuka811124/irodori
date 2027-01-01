<!-- Media on the left, playlists in the middle, preview on the right, and the timeline of the chosen playlist below. -->
<script lang="ts">
  import Stage from '../shared/Stage.svelte'
  import { position } from '../shared/play'
  import Icon from './Icon.svelte'
  import { draggable, droppable, pull } from './drag.svelte'
  import { bytes, length } from './format'
  import { slotAt } from './geometry'
  import { type Media, type PlaylistItem, studio } from './store.svelte'

  const d = $derived(studio.data!)
  let search = $state('')
  let kind = $state<'all' | 'image' | 'video'>('all')
  let chosen = $state<string | null>(null)
  const list = $derived(studio.get('playlist', chosen) ?? d.playlists[0])
  let clip = $state<number | null>(null)
  const media = $derived(d.media.filter((m) => (kind === 'all' || m.kind === kind) && m.name.includes(search.trim())))
  const total = $derived(list?.items.reduce((n, i) => n + i.ms, 0) ?? 0)
  const sum = (items: PlaylistItem[]) => items.reduce((n, i) => n + i.ms, 0)
  const item = (m: Media): PlaylistItem => ({ media: m.id, ms: m.kind === 'video' ? Math.max(1000, m.ms ?? 0) : 8000, fit: 'cover' })

  // ── upload ──
  let files: HTMLInputElement
  let over = $state(false)
  let sending = $state(0)
  async function upload(chosen: FileList | null | undefined) {
    if (!chosen?.length) return
    const form = new FormData()
    for (const f of chosen) form.append('file', f)
    sending++
    await studio.act(studio.call('POST', '/api/media', form), `${chosen.length} 件を受け取りました。変換しています`)
    sending--
  }

  // ── playing ──
  let origin = $state(Date.now())
  let paused = $state<number | null>(null)
  let t = $state(0)
  const time = () => paused ?? Date.now()
  $effect(() => { const i = setInterval(() => (t = total ? (time() - origin) % total : 0), 50); return () => clearInterval(i) })
  const seek = (ms: number) => { origin = Date.now() - ms; if (paused !== null) paused = Date.now(); t = ms }
  const stage = $derived.by(() => {
    const first = list?.items[0] && studio.media(list.items[0].media)
    const portrait = (first?.height ?? 0) > (first?.width ?? 1)
    const [width, height] = portrait ? [1080, 1920] : [1920, 1080]
    return { ...studio.draft({ name: '', width, height, background: '#0b1615', zones: [{ id: 'z', x: 0, y: 0, w: width, h: height, kind: 'playlist', playlist: 'p' }] })!, playlists: { p: { name: '', items: studio.items(list) } } }
  })
  const playing = $derived(list ? (position(list.items, 0, t)?.index ?? null) : null)

  // ── timeline ──
  let zoom = $state(14) // pixels for a second
  let track = $state<HTMLElement>()
  let gap = $state<number | null>(null)
  const px = (ms: number) => Math.max(34, (ms / 1000) * zoom)
  const widths = $derived(list?.items.map((i) => px(i.ms)) ?? [])
  const left = (ms: number) => { // the same scale as the clips, which have a smallest width
    let x = 0
    for (const [n, i] of (list?.items ?? []).entries()) { if (ms < i.ms) return x + (ms / i.ms) * widths[n]!; ms -= i.ms; x += widths[n]! }
    return x
  }
  const at = (x: number) => { let ms = 0; for (const [n, i] of (list?.items ?? []).entries()) { if (x < widths[n]!) return ms + (x / widths[n]!) * i.ms; x -= widths[n]!; ms += i.ms } return Math.max(0, ms - 1) }
  const inside = (x: number) => x - track!.getBoundingClientRect().left
  const set = (items: PlaylistItem[], undo = true) => list && studio.edit('playlist', list.id, { items }, undo)
  const insert = (id: string, n: number) => { const m = studio.media(id); if (m && list) { set(list.items.toSpliced(n, 0, item(m))); clip = n } }

  let moving = $state<{ from: number; dx: number } | null>(null)
  function move(e: PointerEvent, n: number) {
    clip = n
    if (!studio.canEdit) return
    pull(e, (dx, _, e) => { moving = { from: n, dx }; gap = slotAt(widths, inside(e.clientX)) }, (moved) => {
      if (moved && gap !== null && list) {
        const to = gap > n ? gap - 1 : gap
        if (to !== n) { const one = list.items[n]!; set(list.items.toSpliced(n, 1).toSpliced(to, 0, one)); clip = to }
      }
      moving = gap = null
    })
  }
  function stretch(e: PointerEvent, n: number) {
    clip = n
    const before = list!.items[n]!.ms
    studio.mark('playlist', list!.id)
    pull(e, (dx) => set(list!.items.with(n, { ...list!.items[n]!, ms: Math.max(1000, Math.round((before + (dx / zoom) * 1000) / 500) * 500) }), false))
  }
  const change = (n: number, c: Partial<PlaylistItem>) => set(list!.items.with(n, { ...list!.items[n]!, ...c }))
  const drop = (n: number) => { set(list!.items.toSpliced(n, 1)); clip = null }
  function create() {
    chosen = studio.create('playlist', { name: '新しいプレイリスト', items: [] })
    clip = null
  }
  const step = $derived([1, 2, 5, 10, 30, 60].find((s) => s * zoom >= 62) ?? 120)
</script>

<div class="studio">
  <section class={['panel library', { over }]} ondragover={(e) => { e.preventDefault(); over = true }} ondragleave={() => (over = false)} ondrop={(e) => { e.preventDefault(); over = false; void upload(e.dataTransfer?.files) }} role="group" aria-label="素材">
    <div class="head"><h2>素材</h2><span class="muted small">{d.media.length} 件</span>
      {#if studio.canEdit}<button class="btn small" disabled={sending > 0} onclick={() => files.click()}><Icon name="upload" size={16} />{sending ? '送信中…' : '追加'}</button>{/if}
      <input bind:this={files} type="file" multiple hidden accept="image/*,video/*,.mkv,.mov" onchange={() => { void upload(files.files).then(() => (files.value = '')) }} /></div>
    <div class="find"><label class="search"><Icon name="search" size={16} /><input placeholder="名前で探す" bind:value={search} /></label>
      <div class="tabs">{#each [['all', 'すべて'], ['image', '画像'], ['video', '動画']] as const as [k, name] (k)}<button class={{ on: kind === k }} onclick={() => (kind = k)}>{name}</button>{/each}</div></div>
    <div class="thumbs scroll">
      {#each media as m (m.id)}
        <div class={['thumb', { ready: m.state === 'ready' }]} title="{m.name}（{bytes(m.size)}）" {@attach draggable(() => (studio.canEdit && m.state === 'ready' ? { type: 'media', id: m.id, label: m.name, image: m.thumb ? studio.url(m.thumb) : undefined } : null))}>
          <div class="pic">
            {#if m.thumb}<img src={studio.url(m.thumb)} alt="" draggable="false" />{:else if m.state === 'failed'}<span class="bad">変換できません</span>{:else}<span class="num">{m.state === 'working' ? `変換中 ${m.progress}%` : '変換待ち'}</span><i style="width:{m.progress}%"></i>{/if}
            {#if m.kind === 'video' && m.ms}<b class="num"><Icon name="play" size={10} />{length(m.ms)}</b>{/if}
          </div>
          <span class="name cut">{m.name}</span>
          {#if studio.canEdit}<button class="del" aria-label="{m.name}を削除" onpointerdown={(e) => e.stopPropagation()} onclick={() => studio.act(studio.call('DELETE', `/api/media/${m.id}`), '削除しました')}><Icon name="trash" size={14} /></button>{/if}
        </div>
      {:else}<p class="empty">{d.media.length ? '見つかりません' : 'ここに画像や動画をドロップしてください'}</p>{/each}
    </div>
  </section>

  <section class="panel lists">
    <div class="head"><h2>プレイリスト</h2>{#if studio.canEdit}<button class="btn small" onclick={create}><Icon name="plus" size={16} />新規</button>{/if}</div>
    <div class="scroll">
      {#each d.playlists as p (p.id)}
        <div class={['playlist', { on: p.id === list?.id }]} style="--c:{studio.colorOf(p.id)}" role="button" tabindex="0" onclick={() => ((chosen = p.id), (clip = null), seek(0))} onkeydown={(e) => e.key === 'Enter' && (chosen = p.id)}
          {@attach droppable({ accepts: (l) => l.type === 'media', drop: (l) => { const m = studio.media(l.id); if (m) studio.edit('playlist', p.id, { items: [...studio.get('playlist', p.id)!.items, item(m)] }); chosen = p.id } })}>
          <b class="cut">{p.name}</b><span class="muted small num">{p.items.length} 件 ・ {length(sum(p.items))}</span>
          <div class="strip">{#each p.items.slice(0, 6) as i, n (n)}{const m = $derived(studio.media(i.media))}{#if m?.thumb}<img src={studio.url(m.thumb)} alt="" draggable="false" />{/if}{/each}</div>
        </div>
      {/each}
    </div>
  </section>

  <section class="panel preview">
    {#if list}
      <div class="head">
        {#if studio.canEdit}<input class="title" value={list.name} aria-label="プレイリストの名前" maxlength="60" onchange={(e) => e.currentTarget.value.trim() && studio.edit('playlist', list.id, { name: e.currentTarget.value.trim() })} />{:else}<h2>{list.name}</h2>{/if}
        <button class="btn icon" aria-label={paused === null ? '一時停止' : '再生'} onclick={() => { if (paused === null) paused = Date.now(); else { origin += Date.now() - paused; paused = null } }}><Icon name={paused === null ? 'pause' : 'play'} /></button>
        {#if studio.canEdit}<button class="btn icon danger" aria-label="プレイリストを削除" onclick={() => studio.remove('playlist', list.id)}><Icon name="trash" /></button>{/if}
      </div>
      <div class="screen">{#key list.id}<Stage programme={stage} now={{ layout: 'x', slot: null, since: origin }} {time} url={studio.url} />{/key}</div>
      <div class="inspect">
        {#if clip !== null && list.items[clip]}
          {const i = $derived(list.items[clip]!)}
          <b class="cut">{studio.media(i.media)?.name}</b>
          <label>表示 <input class="input num" type="number" min="1" max="3600" step="0.5" disabled={!studio.canEdit} value={i.ms / 1000} onchange={(e) => +e.currentTarget.value >= 1 && change(clip!, { ms: Math.round(+e.currentTarget.value * 1000) })} /> 秒</label>
          <select class="input" aria-label="合わせ方" disabled={!studio.canEdit} value={i.fit} onchange={(e) => change(clip!, { fit: e.currentTarget.value })}><option value="cover">枠いっぱい</option><option value="contain">全体を表示</option></select>
          {#if studio.canEdit}<button class="btn small danger" onclick={() => drop(clip!)}><Icon name="trash" size={15} />外す</button>{/if}
        {:else}<span class="muted">下のタイムラインで項目を選ぶと、秒数を変えられます。</span>{/if}
      </div>
    {:else}<p class="empty">プレイリストを作ってください</p>{/if}
  </section>

  <section class="panel timeline">
    <div class="head"><h2>タイムライン</h2><span class="muted small num">{length(t)} / {length(total)}</span><label class="zoom muted small">拡大 <input type="range" min="5" max="50" bind:value={zoom} /></label></div>
    <div class="lane scroll" {@attach droppable({ accepts: (l) => l.type === 'media' && !!list, over: (_, x) => (gap = slotAt(widths, inside(x))), leave: () => (gap = null), drop: (l, x) => insert(l.id, slotAt(widths, inside(x))) })}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="track" bind:this={track} style="width:{widths.reduce((a, b) => a + b, 0) + 160}px">
        <div class="ruler" onpointerdown={(e) => { seek(at(inside(e.clientX))); pull(e, (_, __, e) => seek(at(Math.max(0, inside(e.clientX))))) }}>
          {#each Array.from({ length: Math.floor(total / 1000 / step) + 1 }, (_, n) => n * step) as s (s)}<i style="left:{left(s * 1000)}px">{length(s * 1000)}</i>{/each}
        </div>
        <div class="clips">
          {#each list?.items ?? [] as i, n (`${n} ${i.media}`)}
            {const m = $derived(studio.media(i.media))}
            <div class={['clip', { on: clip === n, now: playing === n, moving: moving?.from === n }]} style="width:{widths[n]}px;--c:{studio.colorOf(list!.id)};{moving?.from === n ? `transform:translateX(${moving.dx}px)` : ''};{m?.thumb ? `background-image:url(${studio.url(m.thumb)})` : ''}" role="button" tabindex="0" aria-label="{m?.name} {length(i.ms)}"
              onpointerdown={(e) => move(e, n)} onkeydown={(e) => { if (studio.canEdit && (e.key === 'Delete' || e.key === 'Backspace')) drop(n); if (e.key === 'Enter') clip = n }}>
              <span class="cut">{#if m?.kind === 'video'}<Icon name="film" size={12} />{/if}{m?.name}</span><b class="num">{length(i.ms)}</b>
              {#if studio.canEdit}<i class="edge" role="presentation" onpointerdown={(e) => stretch(e, n)}></i>{/if}
            </div>
          {:else}<p class="hint">ここに素材をドラッグしてください</p>{/each}
          {#if gap !== null}<i class="gap" style="left:{widths.slice(0, gap).reduce((a, b) => a + b, 0)}px"></i>{/if}
        </div>
        {#if total}<i class="head-line" style="left:{left(t)}px"></i>{/if}
      </div>
    </div>
  </section>
</div>

<style>
  .studio { display: grid; grid-template: minmax(0, 1fr) 190px / minmax(260px, 1.05fr) 280px minmax(360px, 1.5fr); gap: 14px; height: 100%; padding: 16px; }
  .panel { display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
  .library.over { outline: 3px dashed var(--bright); outline-offset: -6px; }
  .find { display: grid; gap: 8px; padding: 10px 12px; }
  .search { display: flex; align-items: center; gap: 7px; padding: 0 10px; border: 1px solid #c5d4d1; border-radius: 9px; color: var(--muted); } .search input { flex: 1; min-width: 0; height: 34px; border: 0; outline: 0; background: none; color: var(--text); }
  .search:focus-within { border-color: var(--bright); box-shadow: 0 0 0 2px var(--accent-soft); }
  .tabs { display: flex; gap: 4px; } .tabs button { flex: 1; padding: 4px; border: 0; border-radius: 7px; background: #edf3f2; font-size: 12.5px; font-weight: 600; color: var(--muted); } .tabs .on { background: var(--accent); color: #fff; }
  .thumbs { display: grid; grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); gap: 10px; padding: 2px 12px 14px; align-content: start; }
  .thumb { position: relative; user-select: none; touch-action: pan-y; } .thumb.ready { cursor: grab; }
  .pic { position: relative; display: grid; place-items: center; aspect-ratio: 16 / 10; border-radius: 9px; overflow: hidden; background: #e3ebea; font-size: 12px; color: var(--muted); } .pic img { width: 100%; height: 100%; object-fit: cover; position: absolute; }
  .thumb:hover .pic { box-shadow: 0 0 0 2px var(--bright); }
  .pic > b { position: absolute; right: 5px; bottom: 5px; display: flex; align-items: center; gap: 3px; padding: 0 6px; border-radius: 5px; background: #0b1615c9; color: #fff; font-size: 11px; }
  .pic > i { position: absolute; left: 0; bottom: 0; height: 4px; background: var(--bright); } .bad { color: var(--red); font-weight: 600; }
  .name { display: block; margin-top: 3px; font-size: 12px; }
  .del { position: absolute; top: 5px; right: 5px; display: none; place-items: center; width: 26px; height: 26px; border: 0; border-radius: 7px; background: #fffffff0; color: var(--red); } .thumb:hover .del, .del:focus-visible { display: grid; }
  .lists .scroll { display: grid; gap: 8px; padding: 12px; align-content: start; }
  .playlist { display: grid; gap: 1px; padding: 9px 11px 9px 13px; border: 1px solid var(--line); border-left: 6px solid var(--c); border-radius: 10px; cursor: pointer; background: #fff; } .playlist:hover { background: var(--soft); } .playlist.on { border-color: var(--c); background: color-mix(in srgb, var(--c) 9%, #fff); }
  .strip { display: flex; gap: 3px; margin-top: 5px; height: 26px; } .strip img { width: 40px; height: 26px; border-radius: 4px; object-fit: cover; }
  .title { flex: 1; min-width: 0; height: 34px; border: 1px solid transparent; border-radius: 8px; padding: 0 8px; margin-left: -8px; font-size: 15px; font-weight: 700; } .title:hover { border-color: var(--line); } .title:focus { border-color: var(--bright); outline: 0; }
  .screen { position: relative; flex: 1; min-height: 140px; background: #0b1615; }
  .inspect { display: flex; align-items: center; gap: 12px; min-height: 54px; padding: 8px 14px; } .inspect b { flex: 1; } .inspect label { white-space: nowrap; } .inspect .input { width: 84px; min-height: 32px; } .inspect select.input { width: 118px; }
  .timeline { grid-column: 1 / -1; } .zoom { display: flex; align-items: center; gap: 6px; } .zoom input { width: 110px; accent-color: var(--accent); }
  .lane { flex: 1; overflow-y: hidden; padding: 0 14px; } .track { position: relative; min-width: 100%; height: 100%; user-select: none; }
  .ruler { position: relative; height: 24px; cursor: pointer; touch-action: none; } .ruler i { position: absolute; top: 3px; padding-left: 5px; border-left: 1px solid #a9c4c0; font-size: 11px; line-height: 16px; font-style: normal; color: var(--muted); white-space: nowrap; }
  .clips { position: relative; display: flex; height: 84px; }
  .clip { position: relative; flex: none; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; padding: 5px 8px; border: 2px solid #fff; border-top: 6px solid var(--c); border-radius: 9px; background: #24413e center / cover; color: #fff; font-size: 12px; cursor: grab; touch-action: none; overflow: hidden; }
  .clip::before { content: ''; position: absolute; inset: 0; background: linear-gradient(#0b1615b0, #0b161530 55%, #0b161590); } .clip > * { position: relative; max-width: 100%; } .clip span { display: flex; align-items: center; gap: 4px; font-weight: 600; }
  .clip.now { border-color: #fde68a; border-top-color: var(--c); } .clip.on { border-color: var(--bright); box-shadow: 0 0 0 2px var(--bright); z-index: 1; } .clip.moving { opacity: 0.8; z-index: 3; cursor: grabbing; }
  .clip .edge { position: absolute; top: 0; right: 0; bottom: 0; width: 11px; cursor: ew-resize; background: linear-gradient(90deg, transparent, #ffffff60); } .clip .edge:hover { background: var(--bright); }
  .gap { position: absolute; top: -4px; bottom: -4px; width: 4px; margin-left: -2px; border-radius: 3px; background: #f43f5e; z-index: 4; }
  .head-line { position: absolute; top: 0; height: 110px; width: 2px; margin-left: -1px; background: #f43f5e; pointer-events: none; z-index: 2; } .head-line::before { content: ''; position: absolute; top: 0; left: -4px; border: 5px solid transparent; border-top-color: #f43f5e; }
  .hint { width: 100%; display: grid; place-items: center; border: 2px dashed #b9cfcb; border-radius: 10px; color: var(--muted); }
  @media (max-width: 1060px) { .studio { display: flex; flex-direction: column; overflow: auto; } .panel { flex: none; } .library { max-height: 340px; } .lists { max-height: 260px; } .preview { height: 340px; } .timeline { height: 190px; } .inspect { flex-wrap: wrap; } }
</style>
