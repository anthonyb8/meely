<script lang="ts">
  import { ApiError, fetchRecipes, type RecipeSummary } from "../lib/api";
  import { fetchImports } from "../lib/imports";
  import { fetchPlan, thisWeek, toggleBatch, type Plan } from "../lib/plan.svelte";
  import { servingsText } from "../lib/recipe";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import Screen from "../components/Screen.svelte";
  import Sheet from "../components/Sheet.svelte";
  import Thumb from "../components/Thumb.svelte";
  import { link } from "../nav.svelte";

  /** Whether the Library is on show rather than under a recipe; it reads
   *  the recipes again each time it comes back, so what was added, changed
   *  or deleted over it shows. */
  let { isActive }: { isActive: boolean } = $props();

  let recipes = $state<RecipeSummary[] | null>(null);
  // Why the last ask failed, in words for the person; null while it has not.
  let failure = $state<string | null>(null);
  let query = $state("");
  let tag = $state<string | null>(null);
  let isHighProtein = $state(false);
  let isMoreOpen = $state(false);

  // How many imported recipes wait to be checked, asked as the menu opens; a
  // failure only leaves the count out, and the Import screen says why.
  let waiting = $state(0);
  function openMore() {
    isMoreOpen = true;
    fetchImports().then(
      (read) => (waiting = read.waiting.length),
      () => (waiting = 0),
    );
  }

  function follow(event: MouseEvent) {
    isMoreOpen = false;
    link(event);
  }

  // The recipes planned this week; null while that is not known, and the
  // cards then offer no way to plan them.
  let planned = $state<Set<number> | null>(null);
  let trouble = $state<string | null>(null);
  const showPlan = (read: Plan) => (planned = new Set(read.batches.map((b) => b.recipe_id)));
  async function plan(id: number, isPlanned: boolean) {
    trouble = null;
    try {
      showPlan(await toggleBatch(thisWeek(), id, isPlanned));
    } catch (err) {
      trouble = err instanceof ApiError ? err.message : "Something went wrong changing the plan.";
    }
  }

  async function load() {
    failure = null;
    try {
      recipes = await fetchRecipes();
    } catch (err) {
      failure = err instanceof ApiError ? err.message : "Something went wrong reading your recipes.";
    }
  }

  $effect(() => {
    if (!isActive) return;
    void load();
    fetchPlan(thisWeek()).then(showPlan, () => (planned = null));
  });

  let tags = $derived([...new Set((recipes ?? []).flatMap((r) => r.tags))].sort());
  let hasHighProtein = $derived(isHighProtein || (recipes ?? []).some((r) => r.is_high_protein));
  // The server lists favourites first, then by title, and the filter keeps that order.
  let shown = $derived.by(() => {
    const words = query.trim().toLowerCase();
    return (recipes ?? []).filter(
      (r) =>
        (!words || [r.title, ...r.ingredients].join("\n").toLowerCase().includes(words)) &&
        (tag === null || r.tags.includes(tag)) &&
        (!isHighProtein || r.is_high_protein),
    );
  });
</script>

<Screen title="Library" fill={recipes !== null && recipes.length > 0}>
  {#snippet action()}
    <button type="button" class="ui-icon outlined more" aria-label="More" onclick={openMore}>
      <Icon name="more" width={3} />
    </button>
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
  {:else}
    <div class="find">
      <label class="search">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2"
          stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" /></svg>
        <span class="hidden">Search recipes</span>
        <input type="search" placeholder="Search titles and ingredients" bind:value={query} />
      </label>
      {#if tags.length > 0 || hasHighProtein}
        <div class="chips" role="group" aria-label="Tags">
          {#if hasHighProtein}
            <button type="button" class="chip" aria-pressed={isHighProtein}
              onclick={() => (isHighProtein = !isHighProtein)}>high protein</button>
          {/if}
          {#each tags as name (name)}
            <button type="button" class="chip" aria-pressed={tag === name}
              onclick={() => (tag = tag === name ? null : name)}>{name}</button>
          {/each}
        </div>
      {/if}
    </div>
    {#if trouble !== null}<div class="failure" role="alert">{trouble}</div>{/if}
    <ul class="cards">
      {#each shown as r (r.id)}
        <li>
          <a class="card" href="/recipes/{r.id}" onclick={link}>
            <Thumb id={r.id} photo={r.photo} size={84} />
            <div class="about">
              <div class="top">
                <span class="title">{r.title}</span>
                {#if r.favourite}
                  <svg role="img" aria-label="Favourite" width="18" height="18" viewBox="0 0 24 24" fill="var(--yellow)"
                    stroke="var(--yellow)" stroke-width="1.5" stroke-linejoin="round"
                    ><path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z" /></svg>
                {/if}
              </div>
              <span class="meta">
                {servingsText(r)}{#if r.protein_g !== null}&nbsp;· {Math.round(r.protein_g)} g protein{/if}
              </span>
              {#if r.tags.length > 0 || r.is_high_protein}
                <div class="tags">
                  {#if r.is_high_protein}<span class="ui-tag green">high protein</span>{/if}
                  {#each r.tags as t (t)}<span class="tag">{t}</span>{/each}
                </div>
              {/if}
            </div>
          </a>
          {#if planned !== null}
            {@const isPlanned = planned.has(r.id)}
            <button type="button" class="ui-icon outlined" class:planned={isPlanned} aria-pressed={isPlanned}
              aria-label="{r.title} in this week" onclick={() => plan(r.id, isPlanned)}>
              <Icon name={isPlanned ? "check" : "plus"} />
            </button>
          {/if}
        </li>
      {/each}
    </ul>
    {#if shown.length === 0}
      <p class="none">No recipes match. Try another word or tag.</p>
    {/if}
  {/if}
</Screen>

{#if isMoreOpen}
  <Sheet title="More" onclose={() => (isMoreOpen = false)}>
    <a class="place" href="/catalogue" onclick={follow}>
      <Icon name="book" size={22} />
      <span class="ui-grow"><span class="ui-name">Catalogue</span><br />
        <span class="ui-note">Ingredients, their other names and packages</span></span>
      <Icon name="next" size={18} />
    </a>
    <a class="place" href="/import" onclick={follow}>
      <Icon name="pdf" size={22} />
      <span class="ui-grow"><span class="ui-name">Import</span><br />
        <span class="ui-note">Recipes read from a PDF</span></span>
      {#if waiting > 0}<span class="ui-tag yellow">{waiting} to review</span>{:else}<Icon name="next" size={18} />{/if}
    </a>
    <a class="place" href="/settings" onclick={follow}>
      <Icon name="gear" size={22} />
      <span class="ui-grow"><span class="ui-name">Settings</span><br />
        <span class="ui-note">Daily calories, protein and meals</span></span>
      <Icon name="next" size={18} />
    </a>
    <button type="button" class="ui-btn big" onclick={() => (isMoreOpen = false)}>Close</button>
  </Sheet>
{/if}

<style>
  .more {
    margin-left: auto;
  }
  .place {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 56px;
    color: var(--fg-strong);
  }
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
  /* The search stays in reach while the cards scroll under it. */
  .find {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--bg);
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 4px 0 2px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--bg-raised);
  }
  .search:focus-within {
    border-color: var(--blue);
  }
  .search svg {
    flex: none;
  }
  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    color: var(--fg-strong);
    font: inherit;
    font-size: 16px;
    outline: none;
  }
  .search input::placeholder {
    color: var(--muted);
  }
  /* The browser's own clear button is a bright white or grey cross; this
     one is drawn in the field's muted colour, like its magnifier. */
  .search input::-webkit-search-cancel-button {
    -webkit-appearance: none;
    appearance: none;
    width: 18px;
    height: 18px;
    background: var(--muted);
    mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='2.5' stroke-linecap='round'%3E%3Cpath d='M6 6l12 12M18 6L6 18'/%3E%3C/svg%3E")
      center / contain no-repeat;
    cursor: pointer;
  }
  .chips {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    /* Room for a chip's focus ring, which the scroller would clip. */
    margin: 0 -16px;
    padding: 3px 16px;
    scrollbar-width: none;
  }
  .chip {
    flex: none;
    min-height: 36px;
    padding: 0 14px;
    border-radius: 18px;
    border: 1px solid var(--line-strong);
    background: var(--bg);
    color: var(--fg);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
  .chip[aria-pressed="true"] {
    border-color: var(--green);
    background: var(--green);
    color: var(--on-accent);
  }
  .cards {
    flex: none;
    margin: 0;
    padding: 2px 0 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .cards li {
    display: flex;
    align-items: center;
    padding-right: 10px;
    border-radius: 14px;
    background: var(--bg-raised);
  }
  .card {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 12px;
    padding: 10px;
    color: inherit;
  }
  .planned {
    color: var(--green);
  }
  .about {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .top {
    display: flex;
    gap: 6px;
    align-items: flex-start;
  }
  .top svg {
    flex: none;
  }
  .title {
    flex: 1;
    font-size: 16px;
    font-weight: 600;
    line-height: 1.3;
    color: var(--fg-strong);
  }
  .meta {
    font-size: 14px;
    color: var(--muted);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
  }
  .tag {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--bg-high);
    font-size: 12px;
    color: var(--fg);
  }
  .none {
    margin: 40px 0 0;
    text-align: center;
    font-size: 15px;
    color: var(--muted);
  }
</style>
