<script lang="ts">
  import DeviceDialog from './DeviceDialog.svelte'
  import Dialog from './Dialog.svelte'
  import Icon from './Icon.svelte'
  import { ago, bytes } from './format'
  import { newId, studio } from './store.svelte'

  const d = $derived(studio.data!)
  let search = $state('')
  let group = $state('')
  let only = $state(false)
  let open = $state<string | null>(null)
  let dialog = $state<'add' | 'key' | null>(null)
  const list = $derived(d.devices.filter((x) => (!group || x.group === group) && x.name.includes(search.trim()) && (!only || !x.online)))
  const nameOf = (id: string) => d.groups.find((g) => g.id === id)?.name ?? ''

  let [code, name, target, count, key] = $state(['', '', '', 50, ''])
  const start = (what: 'add' | 'key') => { [code, name, key] = ['', '', '']; target = group || d.groups[0]?.id || ''; dialog = what }
  async function add() {
    if (await studio.act(studio.call('POST', '/api/devices', { code, name, group: target }), `「${name}」を登録しました`)) dialog = null
  }
  const make = () => studio.act(studio.call<{ key: string }>('POST', '/api/keys', { group: target, uses: count }).then((r) => (key = r.key)))
  const inGroup = (id: string) => d.devices.filter((x) => x.group === id)
</script>

<div class="page devices">
  <section class="groups">
    {#each d.groups as g (g.id)}
      <div class="panel group">
        {#if studio.isAdmin}<input class="title" value={g.name} aria-label="グループの名前" maxlength="60" onchange={(e) => e.currentTarget.value.trim() && studio.edit('group', g.id, { name: e.currentTarget.value.trim() })} />{:else}<b>{g.name}</b>{/if}
        <span class="muted small">{g.site} ・ {g.portrait ? '縦型' : '横型'}</span><span class="num">{inGroup(g.id).filter((x) => x.online).length} / {inGroup(g.id).length} 台</span>
        {#if studio.isAdmin && !inGroup(g.id).length}<button class="btn icon" aria-label="{g.name}を削除" onclick={() => studio.remove('group', g.id)}><Icon name="trash" size={16} /></button>{/if}
      </div>
    {/each}
    {#if studio.isAdmin}<button class="btn" onclick={() => studio.create('group', { name: '新しいグループ', site: d.groups.at(-1)?.site ?? '本社', portrait: false, fallback: d.layouts[0]?.id ?? null }, newId())}><Icon name="plus" />グループ</button>{/if}
  </section>
  <section class="panel table">
    <div class="head">
      <div class="row tools"><label class="search"><Icon name="search" size={16} /><input placeholder="画面の名前で探す" bind:value={search} /></label><select class="input" bind:value={group} aria-label="グループで絞る"><option value="">すべてのグループ</option>{#each d.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select><label class="row"><input type="checkbox" bind:checked={only} />切断だけ</label><span class="muted small num">{list.length} 台</span></div>
      {#if studio.isAdmin}<button class="btn" onclick={() => start('key')}><Icon name="key" />まとめて登録</button><button class="btn primary" onclick={() => start('add')}><Icon name="plus" />画面を登録</button>{/if}
    </div>
    <div class="scroll">
      <table>
        <thead><tr><th>画面</th><th>グループ</th><th>状態</th><th>番組</th><th>大きさ</th><th>保存済み</th><th>最後の通信</th></tr></thead>
        <tbody>
          {#each list as x (x.id)}
            <tr onclick={() => (open = x.id)}>
              <td><button class="link">{x.name}</button></td><td>{nameOf(x.group)}</td><td>{#if x.online}<span class="chip">接続中</span>{:else}<span class="chip red">切断</span>{/if}</td>
              <td class="num">{x.status.active?.slice(0, 8) ?? '—'} {#if x.status.next}<span class="chip amber">取得中</span>{:else if x.status.active === d.releases[x.group]?.hash && x.status.active}<Icon name="check" size={14} />{/if}</td>
              <td class="num">{x.width} × {x.height}</td><td class="num">{bytes(x.status.cache)}</td><td>{x.online ? 'たった今' : ago(x.seen, studio.time())}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if !list.length}<p class="empty">{d.devices.length ? '見つかりません' : '「画面を登録」から、最初の画面を追加してください'}</p>{/if}
    </div>
  </section>
</div>

{#if open}<DeviceDialog id={open} close={() => (open = null)} />{/if}
{#if dialog === 'add'}
  <Dialog title="画面を登録" close={() => (dialog = null)}>
    <p class="muted">新しい画面に出ている 6 文字の番号を入力してください。</p>
    <label class="field">番号<input class="code" bind:value={code} maxlength="7" placeholder="ABC 234" autocomplete="off" spellcheck="false" /></label>
    <label class="field">画面の名前<input bind:value={name} maxlength="60" placeholder="例: 1 階 エスカレーター横" /></label>
    <label class="field">グループ<select bind:value={target}>{#each d.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></label>
    {#snippet footer()}<button class="btn" onclick={() => (dialog = null)}>やめる</button><button class="btn primary" disabled={code.replace(/\s/g, '').length !== 6 || !name.trim() || !target} onclick={add}>登録する</button>{/snippet}
  </Dialog>
{:else if dialog === 'key'}
  <Dialog title="まとめて登録" close={() => (dialog = null)}>
    <p class="muted">番号を入力せずに、多くの画面を一度に登録するためのキーです。24 時間だけ使えます。</p>
    <label class="field">グループ<select bind:value={target} disabled={!!key}>{#each d.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></label>
    <label class="field">台数<input type="number" min="1" max="5000" bind:value={count} disabled={!!key} /></label>
    {#if key}<div class="field">登録キー（今だけ表示）<code>{key}</code></div>{/if}
    {#snippet footer()}<button class="btn" onclick={() => (dialog = null)}>閉じる</button>{#if !key}<button class="btn primary" disabled={!target || !(count >= 1)} onclick={make}>キーを作る</button>{/if}{/snippet}
  </Dialog>
{/if}

<style>
  .groups { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; } .group { position: relative; display: grid; gap: 1px; width: 226px; padding: 10px 14px; } .group .num { font-weight: 700; } .group .btn { position: absolute; right: 8px; bottom: 8px; border-color: transparent; }
  .title { width: calc(100% + 7px); height: 28px; margin-left: -7px; padding: 0 6px; border: 1px solid transparent; border-radius: 7px; font-weight: 700; } .title:hover { border-color: var(--line); } .title:focus { border-color: var(--bright); outline: 0; }
  .table { flex: 1; display: flex; flex-direction: column; min-height: 300px; overflow: hidden; } .head { flex-wrap: wrap; } .tools { flex-wrap: wrap; gap: 12px; } .tools .input { width: 210px; min-height: 36px; } .search { display: flex; align-items: center; gap: 7px; padding: 0 10px; border: 1px solid #c5d4d1; border-radius: 9px; color: var(--muted); } .search input { width: 180px; height: 34px; border: 0; outline: 0; background: none; color: var(--text); }
  table { width: 100%; border-collapse: collapse; } th { position: sticky; top: 0; padding: 8px 14px; background: var(--soft); text-align: left; font-size: 12.5px; color: var(--muted); z-index: 1; } td { padding: 8px 14px; border-top: 1px solid #e8efed; white-space: nowrap; } tbody tr { cursor: pointer; } tbody tr:hover { background: var(--soft); }
  .link { padding: 0; border: 0; background: none; font-weight: 600; } .code { font: 700 26px 'JetBrains Mono', 'Noto Sans Mono', monospace !important; letter-spacing: 0.12em; text-transform: uppercase; text-align: center; } code { padding: 10px 12px; border-radius: 8px; background: var(--dark); color: #a7f3e6; font-size: 14px; word-break: break-all; user-select: all; }
</style>
