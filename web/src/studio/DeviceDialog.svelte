<script lang="ts">
  import Alarm from '../shared/Alarm.svelte'
  import { announcement } from '../shared/play'
  import Stage from '../shared/Stage.svelte'
  import Dialog from './Dialog.svelte'
  import Icon from './Icon.svelte'
  import { ago, bytes } from './format'
  import { studio } from './store.svelte'
  let { id, close }: { id: string; close: () => void } = $props()
  const x = $derived(studio.data!.devices.find((d) => d.id === id))
  const release = $derived(x && studio.data!.releases[x.group])
  // svelte-ignore state_referenced_locally
  let name = $state(x?.name ?? '')
  // svelte-ignore state_referenced_locally
  let group = $state(x?.group ?? '')
  let sure = $state(false)
  const alarm = $derived(x?.online ? announcement(studio.data!.emergencies.filter((e) => e.groups.includes(x.group)).map((e) => e.emergency), studio.time()) : null)
</script>

{#if x}
  <Dialog title={x.name} {close} wide>
    <div class="two">
      <div>
        <div class="screen">
          <Stage programme={studio.programme(x.status.active)} now={x.status.active ? (studio.data!.now[x.status.active] ?? null) : null} time={studio.time} url={studio.url} />
          {#if alarm}<Alarm emergency={alarm} />{/if}
        </div>
        <p class="muted small note">{x.online ? 'この画面が表示している番組から描いた見本です。' : '最後に分かっている番組です。通信が切れていても、画面は保存済みの番組を流し続けます。'}</p>
      </div>
      <dl>
        <dt>状態</dt><dd>{#if x.online}<span class="chip">接続中</span>{:else}<span class="chip red">切断</span>（{ago(x.seen, studio.time())}）{/if}</dd>
        <dt>番組</dt><dd class="num">{x.status.active?.slice(0, 8) ?? 'なし'} {#if x.status.next}<span class="chip amber">取得中 {Math.round((x.status.done / Math.max(1, x.status.total)) * 100)}%</span>{:else if x.status.active === release?.hash}<span class="chip">最新</span>{:else}<span class="chip grey">前の版</span>{/if}</dd>
        <dt>画面</dt><dd class="num">{x.width} × {x.height}</dd>
        <dt>保存済み</dt><dd class="num">{bytes(x.status.cache)}</dd>
        <dt>時計のずれ</dt><dd class="num">{x.status.clock_offset} ミリ秒（補正済み）</dd>
        {#if x.status.problem}<dt>問題</dt><dd>{x.status.problem}</dd>{/if}
        {#if studio.canEdit}<dt></dt><dd><button class="btn small" disabled={!x.online} onclick={() => studio.act(studio.call('POST', `/api/devices/${id}/identify`), '画面に名前を表示しています')}><Icon name="eye" size={16} />画面に名前を出す</button></dd>{/if}
      </dl>
    </div>
    {#if studio.isAdmin}
      <div class="edit">
        <label class="field">名前<input bind:value={name} maxlength="60" /></label>
        <label class="field">グループ<select bind:value={group}>{#each studio.data!.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></label>
      </div>
    {/if}
    {#snippet footer()}
      {#if studio.isAdmin}
        <button class="btn danger left" onclick={async () => { if (!sure) return void (sure = true); if (await studio.act(studio.call('DELETE', `/api/devices/${id}`), '登録を解除しました')) close() }}>{sure ? '本当に解除する' : '登録を解除'}</button>
        <button class="btn primary" disabled={!name.trim() || (name === x.name && group === x.group)} onclick={async () => { if (await studio.act(studio.call('PUT', `/api/devices/${id}`, { name, group }), '保存しました')) close() }}>保存</button>
      {:else}<button class="btn" onclick={close}>閉じる</button>{/if}
    {/snippet}
  </Dialog>
{/if}

<style>
  .two { display: grid; grid-template-columns: 1.15fr 1fr; gap: 20px; }
  .screen { position: relative; aspect-ratio: 16 / 9; border-radius: 10px; overflow: hidden; background: #0b1615; }
  .note { margin-top: 8px; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 9px 14px; margin: 0; align-content: start; } dt { color: var(--muted); } dd { margin: 0; }
  .edit { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; padding-top: 14px; border-top: 1px solid var(--line); }
  .left { margin-right: auto; }
  @media (max-width: 720px) { .two, .edit { grid-template-columns: 1fr; } }
</style>
