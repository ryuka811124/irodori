<script lang="ts">
  import { type Snippet, onMount } from 'svelte'
  import Icon from './Icon.svelte'
  let { title, close, children, footer, wide = false }: { title: string; close: () => void; children: Snippet; footer?: Snippet; wide?: boolean } = $props()
  let box: HTMLDialogElement
  onMount(() => box.showModal())
</script>

<dialog bind:this={box} class={{ wide }} onclose={close} onpointerdown={(e) => e.target === box && box.close()}>
  <div class="inside">
    <header><h2>{title}</h2><button class="btn icon" aria-label="閉じる" onclick={() => box.close()}><Icon name="close" /></button></header>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</dialog>

<style>
  dialog { width: min(480px, calc(100vw - 24px)); max-height: calc(100dvh - 32px); padding: 0; border: 0; border-radius: 16px; color: inherit; box-shadow: 0 24px 70px #0b2b2955; }
  .wide { width: min(780px, calc(100vw - 24px)); }
  dialog::backdrop { background: #0b2b2966; }
  .inside { display: flex; flex-direction: column; max-height: calc(100dvh - 32px); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 14px 14px 12px 20px; border-bottom: 1px solid var(--line); }
  h2 { font-size: 17px; }
  header .btn { border-color: transparent; }
  .body { display: grid; gap: 14px; padding: 18px 20px; overflow: auto; }
  footer { display: flex; justify-content: flex-end; gap: 10px; padding: 12px 20px; border-top: 1px solid var(--line); background: var(--soft); }
</style>
