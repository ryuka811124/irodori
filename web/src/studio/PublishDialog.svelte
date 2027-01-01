<script lang="ts">
  import Dialog from './Dialog.svelte'
  import { stamp } from './format'
  import { studio } from './store.svelte'
  let { close }: { close: () => void } = $props()
  const groups = $derived(studio.data!.groups)
  const release = (id: string) => studio.data!.releases[id]
  const count = (id: string) => studio.data!.devices.filter((d) => d.group === id).length
  // svelte-ignore state_referenced_locally
  let chosen = $state(groups.filter((g) => release(g.id)?.changed).map((g) => g.id))
  let busy = $state(false)
  async function publish() {
    busy = true
    const screens = chosen.reduce((n, g) => n + count(g), 0)
    if (await studio.act(studio.call('POST', '/api/publish', { groups: chosen }), `${screens} 台へ配信を始めました`)) close()
    busy = false
  }
</script>

<Dialog title="画面へ配信" {close}>
  <p class="muted">編集した内容は、配信するまで画面に出ません。配信先を選んでください。</p>
  <div class="list">
    {#each groups as g (g.id)}
      {const r = $derived(release(g.id))}
      <label class={{ off: !r?.changed }}>
        <input type="checkbox" bind:group={chosen} value={g.id} disabled={!r?.changed} />
        <span class="grow"><b>{g.name}</b><small class="muted">{count(g.id)} 台{r?.at ? ` ・ 前回 ${stamp(r.at)} ${r.author}` : ''}</small></span>
        {#if r?.changed}<span class="chip amber">変更あり</span>{:else}<span class="chip grey">最新</span>{/if}
      </label>
    {/each}
  </div>
  {#snippet footer()}
    <button class="btn" onclick={close}>閉じる</button>
    <button class="btn primary" disabled={busy || !chosen.length} onclick={publish}>{chosen.length} グループに配信する</button>
  {/snippet}
</Dialog>

<style>
  .list { display: grid; gap: 8px; }
  label { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border: 1px solid var(--line); border-radius: 11px; cursor: pointer; }
  label:has(:checked) { border-color: var(--bright); background: #f0faf8; }
  label.off { cursor: default; }
  small { display: block; }
</style>
