<script lang="ts">
  import Icon from "./Icon.svelte";

  /** A search field named by `label`. */
  let { label, value = $bindable() }: { label: string; value: string } = $props();
</script>

<label class="search">
  <Icon name="search" size={18} />
  <input type="search" placeholder={label} aria-label={label} autocapitalize="none" bind:value />
</label>

<style>
  .search {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--bg-raised);
    color: var(--muted);
  }
  :global(dialog) .search {
    background: var(--bg);
  }
  .search:focus-within {
    border-color: var(--blue);
  }
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    color: var(--fg-strong);
    font: inherit;
    font-size: 16px;
    outline: none;
    appearance: none;
  }
  input::placeholder {
    color: var(--muted);
  }
  input::-webkit-search-cancel-button {
    filter: grayscale(1) opacity(0.6);
  }
</style>
