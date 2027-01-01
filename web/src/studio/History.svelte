<script lang="ts">
  import Icon from './Icon.svelte'
  import { stamp } from './format'
  import { studio } from './store.svelte'
  const d = $derived(studio.data!)
  let group = $state(studio.data!.groups[0]?.id ?? '')
  let list = $state.raw<{ id: number; hash: string; at: number; author: string }[]>([])
  $effect(() => { void d.releases[group]?.hash; if (group) void studio.call<typeof list>('GET', `/api/groups/${group}/releases`).then((r) => (list = r), () => {}) })
</script>

<div class="page">
  <div class="two">
    <section class="panel">
      <div class="head"><h2>配信した版</h2><select class="input" bind:value={group} aria-label="グループ">{#each d.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></div>
      <ul>{#each list as r, n (r.id)}<li><code>{r.hash.slice(0, 8)}</code><span class="grow">{stamp(r.at)} <small class="muted">{r.author}</small></span>{#if n === 0}<span class="chip">表示中の版</span>{:else if studio.isAdmin}<button class="btn small" onclick={() => studio.act(studio.call('POST', `/api/groups/${group}/releases/${r.id}`), '前の版を配信しました')}><Icon name="undo" size={15} />この版に戻す</button>{/if}</li>{:else}<li class="muted">まだ配信されていません</li>{/each}</ul>
    </section>
    <section class="panel"><div class="head"><h2>操作の記録</h2></div><ul>{#each d.log as l (l.id)}<li><span class="grow">{l.what}</span><small class="muted num">{stamp(l.at)} {l.who}</small></li>{/each}</ul></section>
  </div>
</div>

<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; align-items: start; } .input { width: 230px; min-height: 34px; } ul { list-style: none; margin: 0; padding: 4px 16px 12px; } li { display: flex; align-items: center; gap: 12px; min-height: 46px; padding: 6px 0; border-bottom: 1px solid #e8efed; } li:last-child { border: 0; } code { padding: 2px 8px; border-radius: 6px; background: #e7eded; }
  @media (max-width: 860px) { .two { grid-template-columns: 1fr; } }
</style>
