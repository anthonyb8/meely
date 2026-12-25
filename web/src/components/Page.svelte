<script lang="ts">
  import type { Snippet } from "svelte";
  import { back } from "../nav.svelte";
  import Icon from "./Icon.svelte";

  /** A screen over a tab: a bar with the way back, its title and the
   *  screen's own action, over content that scrolls. `cancel` is for a
   *  screen that leaving loses something typed. */
  let {
    title,
    cancel = false,
    wide = false,
    action,
    children,
  }: { title: string; cancel?: boolean; wide?: boolean; action?: Snippet; children: Snippet } = $props();
</script>

<div class="page">
  <header>
    <div class="bar" class:wide>
      <div class="side">
        {#if cancel}
          <button type="button" class="cancel" onclick={back}>Cancel</button>
        {:else}
          <button type="button" class="ui-icon" aria-label="Back" onclick={back}><Icon name="back" size={22} /></button>
        {/if}
      </div>
      <h1>{title}</h1>
      <div class="side end">{@render action?.()}</div>
    </div>
  </header>
  <div class="scroll">
    <main class:wide>{@render children()}</main>
  </div>
</div>

<style>
  .page {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  header {
    flex: none;
    padding: max(12px, calc(var(--safe-top) + 6px)) 8px 8px;
    border-bottom: 1px solid var(--bg-high);
  }
  .bar {
    max-width: var(--column);
    margin: 0 auto;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  /* Both sides take the same room, so the title stays in the middle. */
  .side {
    flex: 1 0 0;
    display: flex;
  }
  .end {
    justify-content: flex-end;
  }
  .cancel {
    min-height: 44px;
    padding: 0 12px;
    border: 0;
    background: none;
    color: var(--fg-strong);
    font-size: 16px;
    cursor: pointer;
  }
  h1 {
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 17px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  main {
    box-sizing: border-box;
    min-height: 100%;
    max-width: var(--column);
    margin: 0 auto;
    padding: 16px 16px calc(24px + var(--safe-bottom));
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .wide {
    max-width: 1032px;
  }
</style>
