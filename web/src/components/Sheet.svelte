<script lang="ts">
  import type { Snippet } from "svelte";

  /** A panel risen from the bottom over the screen, on show as long as it is
   *  rendered. It is the browser's own modal dialog, which keeps the keyboard
   *  inside it, closes on Escape and hands focus back. */
  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  $effect(() => dialog?.showModal());
</script>

<!-- A press on the dialog itself, not on what it holds, is on its backdrop;
     the keyboard's way out is Escape. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} aria-label={title} {onclose} onclick={(e) => e.target === dialog && dialog?.close()}>
  <div class="inside">
    <h2 class="ui-h">{title}</h2>
    {@render children()}
  </div>
</dialog>

<style>
  dialog {
    width: 100%;
    max-width: var(--column);
    max-height: 88%;
    margin: auto auto 0;
    padding: 0;
    border: 0;
    border-radius: 20px 20px 0 0;
    background: var(--bg-raised);
    color: var(--fg);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }
  dialog :global(.ui-input) {
    background-color: var(--bg);
  }
  .inside {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 24px 16px calc(24px + var(--safe-bottom));
  }
  @media (prefers-reduced-motion: no-preference) {
    dialog[open] {
      animation: rise 240ms cubic-bezier(0.2, 0.7, 0.2, 1);
    }
  }
  @keyframes rise {
    from {
      transform: translateY(100%);
    }
  }
</style>
