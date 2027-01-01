<!-- Draws a programme at a moment in time. The displays and every preview in the studio use this component. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import Scene from './Scene.svelte'
  import type { Now, Programme } from './types'

  let { programme, now, time, url, still = false }: {
    programme: Programme | null
    now: Now | null
    /** Unix milliseconds by the clock of the server. */
    time: () => number
    url: (sha: string) => string
    /** Pictures instead of films, for small previews. */
    still?: boolean
  } = $props()

  let width = $state(0)
  let height = $state(0)
  // When the layout changes, the one before stays until all pictures of the new one are there.
  type View = { layout: string; programme: Programme | null; now: Now | null; shown: boolean }
  let views = $state.raw<View[]>([])
  $effect.pre(() => {
    const view = { layout: now?.layout ?? '', programme, now }
    untrack(() => {
      const last = views.at(-1)
      views = last?.layout === view.layout ? [...views.slice(0, -1), { ...view, shown: last.shown }] : [...views.filter((v) => v.shown).slice(-1).filter((v) => v.layout !== view.layout), { ...view, shown: false }]
    })
  })
  function ready(layout: string) {
    views = views.map((v) => (v.layout === layout ? { ...v, shown: true } : v))
    setTimeout(() => { if (views.at(-1)?.layout === layout) views = views.slice(-1) }, 600)
  }
</script>

<div class="frame" bind:clientWidth={width} bind:clientHeight={height}>
  {#each views as v (v.layout)}
    <div class={['view', { shown: v.shown, still }]}>
      {#if width > 0}<Scene programme={v.programme} now={v.now} {time} {url} {still} {width} {height} ready={() => ready(v.layout)} />{/if}
    </div>
  {/each}
</div>

<style>
  .frame { position: absolute; inset: 0; overflow: hidden; background: #0b1615; }
  .view { position: absolute; inset: 0; opacity: 0; transition: opacity 0.5s; }
  .shown { opacity: 1; }
  .still { transition: none; }
</style>
