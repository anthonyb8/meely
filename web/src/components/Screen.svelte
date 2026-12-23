<script lang="ts">
  import type { Snippet } from "svelte";

  /** A tab's screen: its name as the heading, with room beside it for the
   *  screen's own action, over the screen's content. The content sits in the
   *  middle, as a lone message does, unless it is to `fill` the screen from
   *  the top, as a list does. */
  let {
    title,
    action,
    fill = false,
    children,
  }: { title: string; action?: Snippet; fill?: boolean; children: Snippet } = $props();
</script>

<div class="screen">
  <header>
    <h1>{title}</h1>
    {@render action?.()}
  </header>
  <main class:fill>{@render children()}</main>
</div>

<style>
  .screen {
    flex: 1;
    min-height: 0;
    width: 100%;
    max-width: var(--column);
    margin: 0 auto;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    /* The height of an action, so a heading sits in the same place on every
       tab, with or without one. */
    min-height: 44px;
    box-sizing: content-box;
    padding: max(32px, calc(var(--safe-top) + 12px)) 16px 12px;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  main {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 0 24px 24px;
  }
  main.fill {
    align-items: stretch;
    justify-content: flex-start;
    gap: 10px;
    padding: 0 16px 16px;
  }
</style>
