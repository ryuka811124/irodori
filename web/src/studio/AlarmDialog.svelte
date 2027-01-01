<script lang="ts">
  import Alarm from '../shared/Alarm.svelte'
  import type { Level } from '../shared/types'
  import Dialog from './Dialog.svelte'
  import { studio } from './store.svelte'
  let { close }: { close: () => void } = $props()
  const levels: { id: Level; name: string }[] = [{ id: 'notice', name: 'お知らせ' }, { id: 'warning', name: '注意' }, { id: 'critical', name: '緊急' }]
  const examples = [
    { name: '地震', level: 'critical', title: '地震が発生しました', body: '落ち着いて、窓や棚から離れてください。\nエレベーターは使わないでください。' },
    { name: '避難', level: 'critical', title: '避難してください', body: '係員の案内に従い、近くの非常口から外へ出てください。' },
    { name: '迷子', level: 'notice', title: '迷子のお知らせ', body: '青いシャツを着た 4 歳くらいのお子さまをお預かりしています。\n1 階 総合案内へお越しください。' },
    { name: '悪天候', level: 'warning', title: '大雨警報が出ています', body: '屋外駐車場と地下通路のご利用にご注意ください。' },
  ] satisfies { name: string; level: Level; title: string; body: string }[]
  let level = $state<Level>('critical')
  let title = $state('')
  let body = $state('')
  let minutes = $state(30)
  let chosen = $state(studio.data!.groups.map((g) => g.id))
  let busy = $state(false)
  const screens = $derived(studio.data!.devices.filter((d) => chosen.includes(d.group)).length)
  async function send() {
    busy = true
    if (await studio.act(studio.call('POST', '/api/emergencies', { level, title, body, minutes, groups: chosen }), `緊急放送を ${screens} 台へ送りました`)) close()
    busy = false
  }
</script>

<Dialog title="緊急放送" {close} wide>
  <div class="two">
    <div class="form">
      <div class="row examples"><span class="muted small">文例</span>{#each examples as e (e.name)}<button class="btn small" onclick={() => ({ level, title, body } = e)}>{e.name}</button>{/each}</div>
      <div class="levels" role="radiogroup" aria-label="種類">
        {#each levels as l (l.id)}<button class="{l.id} level" role="radio" aria-checked={level === l.id} onclick={() => (level = l.id)}>{l.name}</button>{/each}
      </div>
      <label class="field">見出し<input bind:value={title} maxlength="40" placeholder="例: 地震が発生しました" /></label>
      <label class="field">本文<textarea bind:value={body} rows="4" maxlength="200"></textarea></label>
      <label class="field">表示する時間（分）<input type="number" min="1" max="1440" bind:value={minutes} /></label>
    </div>
    <div class="form">
      <div class="preview"><Alarm emergency={{ id: '', level, title: title || '見出し', body, until: 0 }} /></div>
      <fieldset>
        <legend>対象のグループ</legend>
        {#each studio.data!.groups as g (g.id)}<label class="row"><input type="checkbox" bind:group={chosen} value={g.id} />{g.name}</label>{/each}
      </fieldset>
    </div>
  </div>
  <p class="muted small">番組より前に、すぐ表示されます。通信が切れた画面でも、指定した時間が過ぎると自動で消えます。</p>
  {#snippet footer()}
    <button class="btn" onclick={close}>やめる</button>
    <button class="btn solid" disabled={busy || !title.trim() || !chosen.length || !(minutes >= 1)} onclick={send}><strong>{screens} 台に放送する</strong></button>
  {/snippet}
</Dialog>

<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; }
  .form { display: grid; gap: 14px; align-content: start; }
  .examples { flex-wrap: wrap; }
  .levels { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .level { min-height: 42px; border: 2px solid var(--line); border-radius: 10px; background: #fff; font-weight: 700; }
  .level.notice { --c: #1d4ed8; } .level.warning { --c: #b45309; } .level.critical { --c: #b91c1c; }
  .level { color: var(--c); } .level[aria-checked='true'] { background: var(--c); border-color: var(--c); color: #fff; }
  .preview { position: relative; aspect-ratio: 16 / 9; border-radius: 10px; overflow: hidden; }
  fieldset { display: grid; gap: 6px; margin: 0; padding: 10px 14px 12px; border: 1px solid var(--line); border-radius: 10px; }
  legend { padding: 0 6px; font-size: 13px; font-weight: 600; color: var(--muted); }
  @media (max-width: 720px) { .two { grid-template-columns: 1fr; } }
</style>
