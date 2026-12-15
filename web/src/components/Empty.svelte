<script lang="ts">
  import type { Snippet } from "svelte";

  /** What a screen shows while it has nothing: what is missing, and a line
   *  on what will fill it. */
  let { title, line, icon }: { title: string; line: string; icon?: Snippet } = $props();
</script>

<div class="empty">
  {@render icon?.()}
  <p class="title">{title}</p>
  <p class="line">{line}</p>
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 0 8px;
    text-align: center;
    color: var(--muted);
  }
  p {
    margin: 0;
  }
  .title {
    font-size: 18px;
    font-weight: 600;
    color: var(--fg-strong);
  }
  /* An icon over the title sits a little further from it than the line under. */
  :global(svg) + .title {
    margin-top: 8px;
  }
  .line {
    font-size: 15px;
    line-height: 1.5;
  }
</style>
