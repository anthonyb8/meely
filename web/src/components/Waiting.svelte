<script lang="ts">
  /** What a screen shows until its data is read: that it is being read, or
   *  why it could not be, with a way to try again. */
  let { failure, what, retry }: { failure: string | null; what: string; retry: () => void } = $props();
</script>

{#if failure !== null}
  <div class="ui-failure" role="alert">{failure}</div>
  <button type="button" class="ui-btn retry" onclick={retry}>Try again</button>
{:else}
  <p class="ui-note" role="status">Loading {what}…</p>
{/if}

<style>
  .retry {
    align-self: flex-start;
  }
</style>
