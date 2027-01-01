<!-- One layout of a programme. Tells when all its pictures are there. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import Reel from './Reel.svelte'
  import { localTime } from './play'
  import type { Now, Programme } from './types'

  let { programme, now, time, url, still, width, height, ready }: {
    programme: Programme | null
    now: Now | null
    time: () => number
    url: (sha: string) => string
    still: boolean
    width: number
    height: number
    ready: () => void
  } = $props()

  // svelte-ignore state_referenced_locally
  let t = $state(time())
  onMount(() => {
    const timer = setInterval(() => (t = time()), still ? 1000 : 200)
    const patience = setTimeout(ready, 4000) // a file that does not come must not hold up the rest
    return () => (clearInterval(timer), clearTimeout(patience))
  })

  const layout = $derived(now?.layout ? programme?.layouts[now.layout] : undefined)
  const scale = $derived(layout ? Math.min(width / layout.width, height / layout.height) : 1)
  const clock = $derived(localTime(t, programme?.utc_offset ?? 0))

  const itemsOf = (list: string | null) => (list && programme?.playlists[list]?.items) || []
  const waiting = new Set<string>()
  onMount(() => {
    for (const z of layout?.zones ?? []) if (z.kind === 'playlist' && itemsOf(z.playlist).length) waiting.add(z.id)
    if (!waiting.size) ready()
  })
  const arrived = (zone: string) => { if (waiting.delete(zone) && !waiting.size) ready() }

  const ticker = (speed: number, width: number) => (line: HTMLElement) => {
    // the place of the text follows from the clock, so neighbouring displays show the same words
    const start = () => {
      const duration = ((width + line.offsetWidth) / Math.max(speed, 10)) * 1000
      line.getAnimations().forEach((a) => a.cancel())
      line.animate([{ transform: `translateX(${width}px)` }, { transform: `translateX(${-line.offsetWidth}px)` }], { duration, iterations: Infinity }).currentTime = time() % duration
    }
    start()
    void document.fonts.ready.then(() => line.isConnected && start())
  }
</script>

{#if layout && width > 0}
  <div class="stage" style="width:{layout.width}px;height:{layout.height}px;background:{layout.background};transform:translate(-50%,-50%) scale({scale})">
    {#each layout.zones as z (z.id)}
      <div class="zone {z.kind}" style="left:{z.x}px;top:{z.y}px;width:{z.w}px;height:{z.h}px;{z.kind === 'playlist' ? '' : `background:${z.fill};color:${z.color};font-size:${z.size}px`}">
        {#if z.kind === 'playlist'}
          <Reel items={itemsOf(z.playlist)} since={now?.since ?? 0} {t} {time} {url} {still} ready={() => arrived(z.id)} />
        {:else if z.kind === 'text'}
          <p style="text-align:{z.align}">{z.text}</p>
        {:else if z.kind === 'ticker'}
          <span class="line" {@attach ticker(still ? z.speed / 2 : z.speed, z.w)}>{z.text}</span>
        {:else}
          <span class="time">{clock.time}</span>
          {#if z.date}<span class="date">{clock.date}</span>{/if}
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .stage { position: absolute; left: 50%; top: 50%; overflow: hidden; font-family: 'Noto Sans JP', 'Noto Sans CJK JP', 'Hiragino Sans', 'Yu Gothic', sans-serif; }
  .zone { position: absolute; overflow: hidden; }
  .text { display: flex; align-items: center; padding: 0 0.6em; }
  .text p { margin: 0; width: 100%; white-space: pre-wrap; line-height: 1.45; font-weight: 700; }
  .ticker { display: flex; align-items: center; }
  .line { white-space: pre; font-weight: 700; will-change: transform; }
  .clock { display: flex; flex-direction: column; align-items: center; justify-content: center; line-height: 1.15; }
  .time { font-weight: 700; font-variant-numeric: tabular-nums; letter-spacing: 0.02em; }
  .date { font-size: 0.34em; font-weight: 500; }
</style>
