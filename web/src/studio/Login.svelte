<script lang="ts">
  import { studio } from './store.svelte'
  let server = $state(studio.server)
  let login = $state('')
  let password = $state('')
  let problem = $state('')
  let busy = $state(false)
  const desktop = '__TAURI_INTERNALS__' in window
  async function enter(e: SubmitEvent) {
    e.preventDefault()
    busy = true
    problem = ''
    await studio.login(server, login.trim(), password).catch((e: Error) => (problem = e.message))
    busy = false
  }
</script>

<div class="login">
  <form class="panel" onsubmit={enter}>
    <div class="brand"><img src="/icon.svg" alt="" /><div><h1>Irodori</h1><p class="muted">デジタルサイネージ配信</p></div></div>
    {#if desktop}<label class="field">サーバー<input bind:value={server} required type="url" /></label>{/if}
    <label class="field">ユーザー名<input bind:value={login} required autocomplete="username" /></label>
    <label class="field">パスワード<input bind:value={password} required type="password" autocomplete="current-password" /></label>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    <button class="btn primary" disabled={busy}>{busy ? '確認しています…' : 'ログイン'}</button>
  </form>
</div>

<style>
  .login { display: grid; place-items: center; height: 100%; padding: 16px; background: linear-gradient(160deg, #d8f1ed, #eef3f2 55%, #fdf3d8); }
  form { display: grid; gap: 16px; width: min(380px, 100%); padding: 30px 28px; }
  .brand { display: flex; align-items: center; gap: 14px; margin-bottom: 6px; }
  .brand img { width: 52px; } .brand h1 { font-size: 26px; line-height: 1.2; color: var(--accent); }
  .btn { min-height: 44px; }
  .problem { color: var(--red); font-weight: 600; }
</style>
