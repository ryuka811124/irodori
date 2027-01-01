<!-- The page on every display. All it needs comes from the agent on the same computer. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import Alarm from '../shared/Alarm.svelte'
  import { announcement } from '../shared/play'
  import Stage from '../shared/Stage.svelte'
  import type { View } from '../shared/types'

  let view = $state.raw<View | null>(null)
  let t = $state(Date.now())
  const time = () => Date.now() + (view?.clock_offset ?? 0)
  onMount(() => {
    const events = new EventSource('/view')
    events.onmessage = (e) => (view = JSON.parse(e.data))
    const timer = setInterval(() => (t = time()), 500)
    return () => (events.close(), clearInterval(timer))
  })
  const alarm = $derived(view ? announcement(view.emergencies, t) : null)
  let lostAt = $state(0)
  $effect(() => {
    if (view?.online) lostAt = 0
    else if (view && !lostAt) lostAt = Date.now()
  })
</script>

{#if view?.code}
  <main class="welcome">
    <p>この画面はまだ登録されていません</p>
    <strong>{view.code.slice(0, 3)}<i></i>{view.code.slice(3)}</strong>
    <p>スタジオの「端末」で、この番号を入力してください</p>
  </main>
{:else if view?.programme}
  <Stage programme={view.programme} now={view.now} {time} url={(sha) => `/files/${sha}`} />
{:else if view}
  <main class="welcome"><p>{view.name || '接続しています'}</p><p class="small">{view.online ? '番組の配信を待っています' : 'サーバーに接続しています…'}</p></main>
{/if}
{#if alarm}<Alarm emergency={alarm} />{/if}
{#if view?.identify}<div class="name">{view.name}</div>{/if}
{#if view?.programme && !view.online}
  <div class={['offline', { quiet: t - lostAt > 12_000 }]}><b></b><span>オフライン: 保存済みの番組を再生中</span></div>
{/if}

<style>
  :global(html), :global(body) { margin: 0; height: 100%; overflow: hidden; background: #0b1615; cursor: none; }
  .welcome { position: fixed; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4vmin; color: #e7f6f3; background: radial-gradient(circle at 50% 30%, #115e59, #0b2b29 75%); font: 500 4.4vmin 'Noto Sans JP', 'Noto Sans CJK JP', sans-serif; }
  .welcome p { margin: 0; }
  .welcome .small { font-size: 3vmin; color: #9fd3cb; }
  strong { font: 700 21vmin/1 'JetBrains Mono', 'Noto Sans Mono', monospace; letter-spacing: 0.06em; color: #fde68a; }
  strong i { display: inline-block; width: 0.3em; }
  .name { position: fixed; inset: 0; z-index: 9; display: grid; place-items: center; background: #0f766ee8; color: #fff; font: 900 11vmin 'Noto Sans JP', 'Noto Sans CJK JP', sans-serif; text-align: center; }
  .offline { position: fixed; right: 2vmin; bottom: 2vmin; z-index: 6; display: flex; align-items: center; gap: 1.2vmin; padding: 1.1vmin 2vmin; border-radius: 9vmin; background: #0b1615cc; color: #fff; font: 500 2.6vmin 'Noto Sans JP', 'Noto Sans CJK JP', sans-serif; transition: opacity 1s; }
  .offline b { width: 1.6vmin; height: 1.6vmin; border-radius: 50%; background: #fb923c; }
  .quiet { opacity: 0.55; background: none; }
  .quiet span { display: none; }
</style>
