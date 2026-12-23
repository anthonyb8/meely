<script lang="ts">
  import DayBar from "../components/DayBar.svelte";
  import Icon from "../components/Icon.svelte";
  import Screen from "../components/Screen.svelte";
  import Search from "../components/Search.svelte";
  import Sheet from "../components/Sheet.svelte";
  import Stepper from "../components/Stepper.svelte";
  import Thumb from "../components/Thumb.svelte";
  import Waiting from "../components/Waiting.svelte";
  import WeekPicker from "../components/WeekPicker.svelte";
  import { fetchRecipes, type RecipeSummary } from "../lib/api";
  import { why } from "../lib/catalogue";
  import {
    changeWeek,
    copyWeek,
    fetchPlan,
    planning,
    thisWeek,
    toggleBatch,
    weekAfter,
    weekName,
    type Plan,
    type PlannedBatch,
  } from "../lib/plan.svelte";
  import { servingsText } from "../lib/recipe";
  import { link } from "../nav.svelte";

  /** Read again each time it comes back from under a recipe or Settings. */
  let { isActive }: { isActive: boolean } = $props();

  let plan = $state<Plan | null>(null);
  let failure = $state<string | null>(null);
  // Why the last change failed, shown over the plan.
  let trouble = $state<string | null>(null);
  let isPast = $derived(planning.week < thisWeek());
  let before = $derived(weekAfter(planning.week, -1));

  // Shows a plan unless another week is on show by the time it comes.
  function show(read: Plan) {
    if (read.week === planning.week) plan = read;
  }

  async function load(week: string) {
    failure = null;
    if (plan?.week !== week) plan = null;
    try {
      show(await fetchPlan(week));
    } catch (err) {
      if (week === planning.week) failure = why(err, "reading this week");
    }
  }
  $effect(() => {
    if (isActive) void load(planning.week);
  });

  async function change(saved: Promise<Plan>) {
    trouble = null;
    try {
      show(await saved);
    } catch (err) {
      trouble = why(err, "changing the plan");
    }
  }

  const scale = (batch: PlannedBatch, by: number) =>
    change(
      changeWeek(planning.week, (batches) =>
        batches
          .map((b) => (b.recipe_id === batch.recipe_id ? { ...b, multiplier: b.multiplier + by } : b))
          .filter((b) => b.multiplier > 0),
      ),
    );

  async function copyIntoThisWeek() {
    const from = planning.week;
    planning.week = thisWeek();
    await change(copyWeek(planning.week, from));
  }

  // "2 servings, makes 4": what one batch makes, and what is made in all
  // where that is not already said. A past week has no stepper to show the
  // multiplier, so its rows say it.
  function makesText(b: PlannedBatch): string {
    const times = isPast && b.multiplier > 1 ? ` ×${b.multiplier}` : "";
    const isSaid = b.multiplier === 1 && b.servings_max === null;
    return isSaid ? servingsText(b) : `${servingsText(b)}${times}, makes ${b.makes}`;
  }

  let left = $derived(plan ? plan.meals_needed - plan.meals_covered : 0);

  // The recipes to add from, read as the sheet opens.
  let isAdding = $state(false);
  let recipes = $state<RecipeSummary[] | null>(null);
  let recipesFailure = $state<string | null>(null);
  let query = $state("");
  let found = $derived(
    (recipes ?? []).filter((r) => r.title.toLowerCase().includes(query.trim().toLowerCase())),
  );
  async function add() {
    isAdding = true;
    query = "";
    recipesFailure = null;
    try {
      recipes = await fetchRecipes();
    } catch (err) {
      recipesFailure = why(err, "reading your recipes");
    }
  }
</script>

<Screen title="Plan" fill>
  {#snippet action()}
    {#if !isPast}
      <button type="button" class="ui-btn green" onclick={add}><Icon name="plus" size={18} />Add</button>
    {/if}
  {/snippet}

  <WeekPicker />
  {#if trouble !== null}<div class="ui-failure" role="alert">{trouble}</div>{/if}
  {#if plan === null}
    <Waiting {failure} what="the week" retry={() => load(planning.week)} />
  {:else if plan.batches.length === 0}
    <div class="none">
      <Icon name="week" size={44} width={1.6} />
      <p class="title">{isPast ? "Nothing was planned" : "Nothing planned"}</p>
      {#if !isPast}
        <p>Add recipes to cover the week's {plan.meals_needed} meals.</p>
        <button type="button" class="ui-btn"
          onclick={() => change(copyWeek(planning.week, before))}>Copy {weekName(before).toLowerCase()}</button>
      {/if}
    </div>
  {:else}
    <section class="ui-box cover" aria-label="The week so far">
      <div class="ui-row">
        <span class="covered ui-grow">{plan.meals_covered} of {plan.meals_needed} meals covered</span>
        {#if !isPast && left > 0}<span class="left">{left} to go</span>{/if}
        {#if !isPast && left < 0}<span class="ui-note">{-left} spare</span>{/if}
      </div>
      {#if !isPast}
        <div class="ui-track">
          <div style:width="{Math.min((100 * plan.meals_covered) / plan.meals_needed, 100)}%"
            style:background="var(--green)"></div>
        </div>
        {#if plan.protein_g.goal !== null}
          <DayBar name="Protein" unit=" g" day={{ ...plan.protein_g, goal: plan.protein_g.goal }} />
        {/if}
        {#if plan.calories.goal !== null}
          <DayBar name="Calories" day={{ ...plan.calories, goal: plan.calories.goal }} />
        {/if}
        {#if plan.protein_g.goal === null && plan.calories.goal === null}
          <a class="goals" href="/settings" onclick={link}>Set daily goals to see how the week fits them</a>
        {:else if plan.uncounted.length > 0}
          <p class="ui-note">Without {plan.uncounted.join(", ")}, whose calories or protein are not known.</p>
        {/if}
      {/if}
    </section>

    <ul aria-label="Batches">
      {#each plan.batches as b (b.recipe_id)}
        <li>
          <a href="/recipes/{b.recipe_id}" onclick={link}>
            <Thumb id={b.recipe_id} photo={b.photo} />
            <span class="ui-grow">
              <span class="name">{b.title}</span>
              <span class="makes">{makesText(b)}</span>
            </span>
          </a>
          {#if !isPast}
            <Stepper what="Batches of {b.title}" value={b.multiplier} text="×{b.multiplier}" min={0}
              onchange={(n) => scale(b, n - b.multiplier)} />
          {/if}
        </li>
      {/each}
    </ul>
    {#if isPast}
      <button type="button" class="ui-btn green big" onclick={copyIntoThisWeek}>Copy into this week</button>
    {/if}
  {/if}
</Screen>

{#if isAdding}
  <Sheet title="Add to the week" onclose={() => (isAdding = false)}>
    {#if trouble !== null}<div class="ui-failure" role="alert">{trouble}</div>{/if}
    {#if recipes === null || recipesFailure !== null}
      <Waiting failure={recipesFailure} what="your recipes" retry={add} />
    {:else}
      <Search bind:value={query} label="Search recipes" />
      <ul class="pick">
        {#each found as r (r.id)}
          {@const isPlanned = plan?.batches.some((b) => b.recipe_id === r.id) ?? false}
          <li>
            <Thumb id={r.id} photo={r.photo} />
            <span class="ui-grow">
              <span class="name">{r.title}</span>
              <span class="makes">{servingsText(r)}{#if r.protein_g !== null}{" "}· {Math.round(r.protein_g)} g protein{/if}</span>
            </span>
            <button type="button" class="ui-icon outlined" class:on={isPlanned} aria-pressed={isPlanned}
              aria-label="Plan {r.title}" onclick={() => change(toggleBatch(planning.week, r.id, isPlanned))}>
              <Icon name={isPlanned ? "check" : "plus"} />
            </button>
          </li>
        {:else}
          <li class="ui-note">{recipes.length === 0 ? "The Library has no recipes yet." : "No recipes match."}</li>
        {/each}
      </ul>
    {/if}
    <button type="button" class="ui-btn big" onclick={() => (isAdding = false)}>Done</button>
  </Sheet>
{/if}

<style>
  .none {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
    color: var(--muted);
  }
  .none p {
    margin: 0;
    font-size: 15px;
  }
  .none .title {
    font-size: 18px;
    font-weight: 600;
    color: var(--fg-strong);
  }
  .cover {
    flex: none;
    gap: 14px;
  }
  .covered {
    font-size: 16px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  .left {
    font-size: 14px;
    font-weight: 600;
    color: var(--yellow);
  }
  .goals {
    font-size: 14px;
    color: var(--blue);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: 14px;
    background: var(--bg-raised);
  }
  .pick li {
    padding: 0;
  }
  li a {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    color: inherit;
  }
  .name,
  .makes {
    display: block;
    line-height: 1.4;
  }
  .name {
    font-size: 15px;
    font-weight: 600;
    color: var(--fg-strong);
  }
  .makes {
    font-size: 13px;
    color: var(--muted);
  }
  .on {
    color: var(--green);
  }
</style>
