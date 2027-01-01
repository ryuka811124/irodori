<!-- An announcement over everything else. Sizes follow the box, so a preview looks like the display. -->
<script lang="ts">
  import type { Emergency } from './types'
  let { emergency }: { emergency: Emergency } = $props()
  const names = { notice: 'お知らせ', warning: '注意', critical: '緊急' }
</script>

<div class="box">
  <div class="alarm {emergency.level}">
    <span class="level">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3 22 20.5H2Z M12 10v5 M12 17.6v.2" /></svg>{names[emergency.level]}
    </span>
    <h1>{emergency.title}</h1>
    {#if emergency.body}<p>{emergency.body}</p>{/if}
  </div>
</div>

<style>
  .box { position: absolute; inset: 0; container-type: size; z-index: 5; }
  .alarm { --u: min(1cqw, 1.5cqh); position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: calc(var(--u) * 2.4); padding: calc(var(--u) * 5); text-align: center; color: #fff; font-family: 'Noto Sans JP', 'Noto Sans CJK JP', sans-serif; }
  .alarm::after { content: ''; position: absolute; inset: calc(var(--u) * 1.4); border: calc(var(--u) * 0.7) solid #fff; border-radius: calc(var(--u) * 1.6); animation: pulse 2s ease-in-out infinite; }
  .notice { background: #1d4ed8; }
  .warning { background: #b45309; }
  .critical { background: #b91c1c; }
  .level { display: flex; align-items: center; gap: 0.35em; font-size: calc(var(--u) * 4); font-weight: 700; }
  svg { width: 1.3em; fill: none; stroke: currentColor; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  h1 { margin: 0; font-size: calc(var(--u) * 8.6); line-height: 1.25; font-weight: 900; text-wrap: balance; }
  p { margin: 0; font-size: calc(var(--u) * 4.2); line-height: 1.6; font-weight: 500; white-space: pre-wrap; text-wrap: balance; }
  @keyframes pulse { 50% { opacity: 0.25; } }
</style>
