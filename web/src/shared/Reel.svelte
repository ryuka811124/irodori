<!-- Plays a list in one area. The picture before stays until the next one is really there, so the area is never empty. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { filmTime, position } from './play'
  import type { Item } from './types'

  let { items, since, t, time, url, still, ready }: { items: Item[]; since: number; t: number; time: () => number; url: (sha: string) => string; still: boolean; ready: () => void } = $props()

  type Layer = { id: number; name: string; item: Item; shown: boolean }
  let layers = $state.raw<Layer[]>([])
  let count = 0
  const at = $derived(position(items, since, t))
  const item = $derived(at ? items[at.index] : undefined)
  const name = $derived(at && item ? `${at.index} ${item.file} ${item.fit}` : '')

  $effect.pre(() => {
    const [n, i] = [name, item]
    untrack(() => {
      if (!i) layers = []
      // one that has not arrived is replaced, one that is visible stays below
      else if (layers.at(-1)?.name !== n) layers = [...layers.filter((l) => l.shown).slice(-1), { id: count++, name: n, item: i, shown: false }]
    })
  })
  const arrived = (id: number) => {
    layers = layers.map((l) => (l.id === id ? { ...l, shown: true } : l))
    ready()
    setTimeout(() => { if (layers.some((l) => l.id === id)) layers = layers.filter((l) => l.id >= id) }, 600)
  }

  const film = (own: string) => (video: HTMLVideoElement) => {
    const follow = () => {
      const now = position(items, since, time())
      if (!now || own !== name) return
      const should = filmTime(now.elapsed, video.duration)
      const off = Math.abs(video.currentTime - should)
      if (off > 0.4 && off < video.duration - 0.4) video.currentTime = should
    }
    video.addEventListener('loadedmetadata', follow)
    const timer = setInterval(follow, 3000)
    void video.play().catch(() => {})
    return () => clearInterval(timer)
  }
  const picture = (i: Item) => url(i.video && i.poster ? i.poster : i.file)
  const next = $derived(at && items.length > 1 ? items[(at.index + 1) % items.length] : undefined)
</script>

{#each layers as l (l.id)}
  {#if l.item.video && !still}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video src={url(l.item.file)} muted loop playsinline preload="auto" class={{ shown: l.shown }} style="object-fit:{l.item.fit}" onloadeddata={() => arrived(l.id)} {@attach film(l.name)}></video>
  {:else}
    <img src={picture(l.item)} alt="" draggable="false" class={{ shown: l.shown, still }} style="object-fit:{l.item.fit}" onload={() => arrived(l.id)} />
  {/if}
{/each}
{#if next && !still && !next.video}<link rel="preload" as="image" href={url(next.file)} />{/if}

<style>
  img, video { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; transition: opacity 0.5s; }
  .shown { opacity: 1; }
  .still { transition: none; }
</style>
