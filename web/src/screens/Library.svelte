<script lang="ts">
  import { ApiError, fetchRecipes, type Recipe } from "../lib/api";
  import Empty from "../components/Empty.svelte";
  import Screen from "../components/Screen.svelte";
  import { link } from "../nav.svelte";

  let recipes = $state<Recipe[] | null>(null);
  // Why the last ask failed, in words for the person; null while it has not.
  let failure = $state<string | null>(null);

  async function load() {
    failure = null;
    recipes = null;
    try {
      recipes = await fetchRecipes();
    } catch (err) {
      failure = err instanceof ApiError ? err.message : "Something went wrong reading your recipes.";
    }
  }

  $effect(() => {
    void load();
  });
</script>

<Screen title="Library">
  {#snippet action()}
    <a class="add" href="/recipes/new" onclick={link}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"
        stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
      Add
    </a>
  {/snippet}

  {#if failure !== null}
    <div class="failure" role="alert">{failure}</div>
    <button type="button" class="retry" onclick={load}>Try again</button>
  {:else if recipes === null}
    <p class="loading" role="status">Loading recipes…</p>
  {:else if recipes.length === 0}
    <Empty title="No recipes yet" line="Recipes you add show here.">
      {#snippet icon()}
        <svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"
          stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
          ><path d="M4 5a2 2 0 0 1 2-2h12v16H6a2 2 0 0 0-2 2z" /><path d="M4 21V5M8 7h6" /></svg>
      {/snippet}
    </Empty>
  {/if}
</Screen>

<style>
  .add {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 44px;
    padding: 0 18px;
    border-radius: 22px;
    background: var(--green);
    color: var(--on-accent);
    font-size: 16px;
    font-weight: 600;
  }
  .loading {
    margin: 0;
    font-size: 15px;
    color: var(--muted);
  }
  .failure {
    width: 100%;
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--red-bg);
    color: var(--fg-strong);
    font-size: 15px;
    line-height: 1.5;
  }
  .retry {
    min-height: 44px;
    padding: 0 20px;
    border-radius: 22px;
    border: 1px solid var(--line-strong);
    background: var(--bg-high);
    color: var(--fg-strong);
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
  }
</style>
