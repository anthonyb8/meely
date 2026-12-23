<script lang="ts">
  import { tick } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { fade, fly } from "svelte/transition";
  import Icon from "../components/Icon.svelte";
  import { ApiError, deleteRecipe, fetchRecipe, saveRecipe, uploadPhoto, type Recipe } from "../lib/api";
  import { unsent } from "../lib/photo.svelte";
  import { fetchPlan, thisWeek, toggleBatch, type Plan } from "../lib/plan.svelte";
  import { measure, PLATFORM_NAMES, servingsText, tint } from "../lib/recipe";
  import { back, link } from "../nav.svelte";

  /** The recipe to show, read again each time its page comes back from
   *  under its edit form, so a saved change shows. */
  let { id, isActive }: { id: number; isActive: boolean } = $props();

  let recipe = $state<Recipe | null>(null);
  // Why reading the recipe failed; null while it has not.
  let failure = $state<string | null>(null);
  // Why the last change made here failed, shown over the recipe.
  let trouble = $state<string | null>(null);
  let isBusy = $state(false);
  let isAsking = $state(false);
  let keep = $state<HTMLButtonElement | null>(null);

  async function load() {
    failure = null;
    try {
      recipe = await fetchRecipe(id);
    } catch (err) {
      failure = err instanceof ApiError ? err.message : "Something went wrong reading this recipe.";
    }
  }

  // Whether it is planned this week; null while that is not known.
  let isPlanned = $state<boolean | null>(null);
  const showPlan = (read: Plan) => (isPlanned = read.batches.some((b) => b.recipe_id === id));
  async function togglePlanned() {
    if (isPlanned === null || isBusy) return;
    isBusy = true;
    trouble = null;
    try {
      showPlan(await toggleBatch(thisWeek(), id, isPlanned));
    } catch (err) {
      trouble = err instanceof ApiError ? err.message : "Something went wrong changing the plan.";
    } finally {
      isBusy = false;
    }
  }

  $effect(() => {
    if (!isActive) return;
    void load();
    fetchPlan(thisWeek()).then(showPlan, () => (isPlanned = null));
  });

  // The screen stays awake while a recipe is open, so it can be read at the
  // stove with floury hands. A browser without the Wake Lock API, or one that
  // refuses it, lets the screen sleep as usual. The browser drops the lock
  // when the page is hidden, so it is taken again when the page comes back.
  $effect(() => {
    if (!isActive || !("wakeLock" in navigator)) return;
    let lock: WakeLockSentinel | null = null;
    let isGone = false;
    async function hold() {
      if (document.visibilityState !== "visible") return;
      try {
        const taken = await navigator.wakeLock.request("screen");
        if (isGone) void taken.release();
        else lock = taken;
      } catch {
        // Refused, such as on a battery saver: the screen sleeps as usual.
      }
    }
    void hold();
    document.addEventListener("visibilitychange", hold);
    return () => {
      isGone = true;
      document.removeEventListener("visibilitychange", hold);
      void lock?.release();
    };
  });

  async function toggleFavourite() {
    if (!recipe || isBusy) return;
    isBusy = true;
    trouble = null;
    try {
      recipe = await saveRecipe(id, { ...recipe, favourite: !recipe.favourite });
    } catch (err) {
      trouble = err instanceof ApiError ? err.message : "Something went wrong saving this recipe.";
    } finally {
      isBusy = false;
    }
  }

  async function retryPhoto() {
    if (!unsent.photo || isBusy) return;
    isBusy = true;
    try {
      recipe = await uploadPhoto(id, unsent.photo);
      unsent.recipe = null;
      unsent.photo = null;
    } catch (err) {
      unsent.why = err instanceof ApiError ? err.message : "Something went wrong sending the photo.";
    } finally {
      isBusy = false;
    }
  }

  async function ask() {
    trouble = null;
    isAsking = true;
    await tick();
    keep?.focus();
  }

  async function remove() {
    if (isBusy) return;
    isBusy = true;
    trouble = null;
    try {
      await deleteRecipe(id);
      if (unsent.recipe === id) {
        unsent.recipe = null;
        unsent.photo = null;
      }
      isAsking = false;
      back();
    } catch (err) {
      trouble = err instanceof ApiError ? err.message : "Something went wrong deleting this recipe.";
      isAsking = false;
    } finally {
      isBusy = false;
    }
  }

  let tips = $derived(recipe?.tips.filter((t) => t.kind === "tip") ?? []);
  let notes = $derived(recipe?.tips.filter((t) => t.kind === "cooking_note") ?? []);
  let macros = $derived(
    recipe
      ? [
          { label: "kcal", value: recipe.calories, unit: "", isProtein: false },
          { label: "protein", value: recipe.protein_g, unit: " g", isProtein: true },
          { label: "carbs", value: recipe.carbs_g, unit: " g", isProtein: false },
          { label: "fat", value: recipe.fat_g, unit: " g", isProtein: false },
        ]
      : [],
  );
</script>

<svelte:window onkeydown={(e) => isAsking && e.key === "Escape" && (isAsking = false)} />

<div class="page" inert={isAsking}>
  <div class="column">
    <div class="cover">
      {#if recipe?.photo}
        <img src="/photos/{recipe.photo.file}" alt="" />
      {:else}
        <div class="placeholder" style:background={recipe ? tint(recipe.id) : "var(--bg-high)"} aria-hidden="true">
          <svg width="96" height="96" viewBox="0 0 24 24" fill="none" stroke="var(--on-accent)" stroke-opacity="0.4"
            stroke-width="1.3" stroke-linecap="round"><path d="M3 12h18a9 9 0 0 1-18 0zM8 8c0-2 2-2 2-4M13 8c0-2 2-2 2-4" /></svg>
        </div>
      {/if}
      <div class="over-cover">
        <a class="round" href="/" aria-label="Back to Library" onclick={(e) => { e.preventDefault(); back(); }}>
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
        </a>
        {#if recipe}
          <div class="actions">
            <button type="button" class="round" aria-label="Favourite" aria-pressed={recipe.favourite}
              disabled={isBusy} onclick={toggleFavourite}>
              <svg width="22" height="22" viewBox="0 0 24 24" fill={recipe.favourite ? "var(--yellow)" : "none"}
                stroke={recipe.favourite ? "var(--yellow)" : "var(--fg-strong)"} stroke-width="1.8" stroke-linejoin="round"
                aria-hidden="true"><path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z" /></svg>
            </button>
            <a class="pill" href="/recipes/{id}/edit" onclick={link}>Edit</a>
          </div>
        {/if}
      </div>
    </div>

    <div class="body">
      {#if failure !== null}
        <div class="failure" role="alert">{failure}</div>
        <button type="button" class="ghost" onclick={load}>Try again</button>
      {:else if recipe === null}
        <p class="loading" role="status">Loading recipe…</p>
      {:else}
        {#if unsent.recipe === id}
          <div class="failure" role="alert">
            <span>The recipe is saved, but its photo did not upload: {unsent.why}</span>
            <button type="button" class="ghost" disabled={isBusy} onclick={retryPhoto}>Try the photo again</button>
          </div>
        {/if}
        {#if trouble !== null}
          <div class="failure" role="alert">{trouble}</div>
        {/if}

        <div class="heading">
          <h1>{recipe.title}</h1>
          {#if recipe.description}<p class="description">{recipe.description}</p>{/if}
          {#if recipe.tags.length > 0}
            <div class="tags">{#each recipe.tags as t (t)}<span class="tag">{t}</span>{/each}</div>
          {/if}
        </div>

        <section class="macros" aria-label="Per serving">
          <div class="ui-row">
            <span class="per ui-grow">{servingsText(recipe)} · per serving</span>
            {#if recipe.is_high_protein}<span class="ui-tag green">high protein</span>{/if}
          </div>
          <div class="tiles">
            {#each macros as m (m.label)}
              <div class="tile">
                <div class="value" class:protein={m.isProtein}>
                  {m.value === null ? "–" : `${Math.round(m.value)}${m.unit}`}
                </div>
                <div class="label">{m.label}</div>
              </div>
            {/each}
          </div>
        </section>

        {#if isPlanned !== null}
          <button type="button" class="ui-btn big plan" class:planned={isPlanned} aria-pressed={isPlanned} onclick={togglePlanned}>
            <Icon name={isPlanned ? "check" : "plus"} />{isPlanned ? "In this week" : "Add to this week"}
          </button>
        {/if}

        {#each recipe.videos as video (video.url)}
          <a class="video" href={video.url} target="_blank" rel="noopener noreferrer">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
              stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="5" width="19" height="14" rx="4" /><path
                d="M10 9.5v5l4.5-2.5z" fill="currentColor" /></svg>
            Watch on {PLATFORM_NAMES[video.platform]}
          </a>
        {/each}

        <section class="list">
          <h2>Ingredients</h2>
          {#each recipe.groups as group, at (at)}
            {#if group.name}<h3>{group.name}</h3>{/if}
            <ul class="lines">
              {#each group.ingredients as line, n (n)}
                {@const size = measure(line)}
                <li>
                  {#if size}<strong>{size}</strong>{" "}{/if}{line.name}{#if line.preparation}, {line.preparation}{/if}{#if line.note}{" "}({line.note}){/if}{#if line.optional}{" "}<span class="muted">(optional)</span>{/if}
                </li>
              {/each}
            </ul>
          {/each}
        </section>

        {#if recipe.steps.length > 0}
          <section class="list">
            <h2>Steps</h2>
            <ol class="steps">
              {#each recipe.steps as step, n (n)}
                <li><span class="number" aria-hidden="true">{n + 1}</span><span>{step}</span></li>
              {/each}
            </ol>
          </section>
        {/if}

        {#if tips.length > 0}
          <section class="list">
            <h2>Tips</h2>
            {#each tips as tip, n (n)}<p class="box">{tip.text}</p>{/each}
          </section>
        {/if}
        {#if notes.length > 0}
          <section class="list">
            <h2>Cooking notes</h2>
            {#each notes as note, n (n)}<p class="box">{note.text}</p>{/each}
          </section>
        {/if}

        <button type="button" class="delete" onclick={ask}>Delete recipe</button>
      {/if}
    </div>
  </div>
</div>

{#if isAsking && recipe}
  <div class="backdrop" transition:fade={{ duration: 160 }}>
    <button type="button" class="outside" aria-hidden="true" tabindex="-1" onclick={() => (isAsking = false)}></button>
    <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="delete-title" aria-describedby="delete-line"
      transition:fly={{ y: 320, duration: 240, easing: cubicOut, opacity: 1 }}>
      <h2 id="delete-title">Delete this recipe?</h2>
      <p id="delete-line">{recipe.title} {recipe.photo ? "and its photo are" : "is"} removed for good{#if recipe.weeks_planned > 0}, and from
        the {recipe.weeks_planned === 1 ? "week" : `${recipe.weeks_planned} weeks`} it is planned in{/if}.</p>
      <button type="button" class="confirm" disabled={isBusy} onclick={remove}>Delete</button>
      <button type="button" class="keep" bind:this={keep} onclick={() => (isAsking = false)}>Keep it</button>
    </div>
  </div>
{/if}

<style>
  .page {
    height: 100%;
    overflow-y: auto;
    background: var(--bg);
  }
  .column {
    max-width: var(--column);
    margin: 0 auto;
  }
  .cover {
    position: relative;
    height: 280px;
  }
  .cover img,
  .placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    object-fit: cover;
  }
  .over-cover {
    position: absolute;
    top: max(12px, calc(var(--safe-top) + 6px));
    left: 12px;
    right: 12px;
    display: flex;
    justify-content: space-between;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .round,
  .pill {
    height: 44px;
    border: 0;
    border-radius: 22px;
    background: rgb(29 32 33 / 0.7);
    color: var(--fg-strong);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .round {
    width: 44px;
    cursor: pointer;
  }
  .pill {
    padding: 0 18px;
    font-size: 15px;
    font-weight: 600;
  }
  .body {
    padding: 20px 16px calc(40px + var(--safe-bottom));
    display: flex;
    flex-direction: column;
    gap: 22px;
  }
  .loading {
    margin: 0;
    font-size: 15px;
    color: var(--muted);
  }
  .failure {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--red-bg);
    color: var(--fg-strong);
    font-size: 15px;
    line-height: 1.5;
  }
  .ghost {
    align-self: flex-start;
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
  .heading {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 700;
    line-height: 1.2;
    color: var(--fg-strong);
  }
  .description {
    margin: 0;
    font-size: 15px;
    line-height: 1.5;
    color: var(--muted);
    white-space: pre-line;
  }
  .tags {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .tag {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--bg-high);
    font-size: 12px;
  }
  .macros {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .per {
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .tile {
    padding: 10px 8px;
    border-radius: 10px;
    background: var(--bg-raised);
    text-align: center;
  }
  .value {
    font-size: 18px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  .value.protein {
    color: var(--green);
  }
  .label {
    font-size: 12px;
    color: var(--muted);
  }
  /* The big buttons sit closer together than the sections around them. */
  .plan + .video {
    margin-top: -12px;
  }
  .planned {
    color: var(--green);
  }
  .video {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 48px;
    border-radius: 24px;
    border: 1px solid var(--line-strong);
    background: var(--bg-high);
    color: var(--fg-strong);
    font-size: 16px;
    font-weight: 600;
  }
  /* Two video buttons sit closer than the sections around them. */
  .video + .video {
    margin-top: -12px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h2 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  h3 {
    margin: 4px 0 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--yellow);
  }
  .lines + h3 {
    margin-top: 8px;
  }
  .lines,
  .steps {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    font-size: 16px;
  }
  .lines {
    gap: 8px;
    line-height: 1.4;
  }
  .lines strong {
    font-weight: 600;
    color: var(--fg-strong);
  }
  .muted {
    color: var(--muted);
  }
  .steps {
    gap: 14px;
    line-height: 1.5;
  }
  .steps li {
    display: flex;
    gap: 12px;
  }
  .number {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 14px;
    background: var(--bg-high);
    color: var(--green);
    font-size: 14px;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .box {
    margin: 0;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--bg-raised);
    font-size: 15px;
    line-height: 1.5;
    white-space: pre-line;
  }
  .delete {
    align-self: center;
    min-height: 44px;
    padding: 0 20px;
    border: 0;
    background: none;
    color: var(--red);
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
  }
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 5;
    display: flex;
    flex-direction: column;
    align-items: center;
    background: rgb(0 0 0 / 0.55);
  }
  .outside {
    flex: 1;
    width: 100%;
    border: 0;
    background: none;
  }
  .sheet {
    width: 100%;
    max-width: var(--column);
    padding: 24px 16px calc(16px + var(--bottom));
    border-radius: 20px 20px 0 0;
    background: var(--bg-raised);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .sheet h2 {
    margin: 0;
  }
  .sheet p {
    margin: 0 0 8px;
    font-size: 15px;
    line-height: 1.5;
    color: var(--muted);
  }
  .confirm,
  .keep {
    min-height: 48px;
    border-radius: 24px;
    font-size: 16px;
    cursor: pointer;
  }
  .confirm {
    border: 0;
    background: var(--red);
    color: var(--on-accent);
    font-weight: 700;
  }
  .keep {
    border: 1px solid var(--line-strong);
    background: var(--bg-high);
    color: var(--fg-strong);
    font-weight: 600;
  }
</style>
