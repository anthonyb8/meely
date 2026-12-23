<script lang="ts">
  import { untrack } from "svelte";
  import DayBar from "../components/DayBar.svelte";
  import Icon from "../components/Icon.svelte";
  import Page from "../components/Page.svelte";
  import Thumb from "../components/Thumb.svelte";
  import Waiting from "../components/Waiting.svelte";
  import { amountText, why } from "../lib/catalogue";
  import { changeWeek, fetchPlan, planning, suggestWeek, type Batch, type Suggestion } from "../lib/plan.svelte";
  import { servingsText } from "../lib/recipe";
  import { back } from "../nav.svelte";

  let suggestion = $state<Suggestion | null>(null);
  let failure = $state<string | null>(null);
  let trouble = $state<string | null>(null);
  let isBusy = $state(false);
  let isFavourites = $state(false);
  // The recipes that stay; what is planned already starts out locked.
  let locked = $state<number[]>([]);
  // What was offered and not kept, so that trying again brings others.
  let turnedDown: number[] = [];

  const batches = (): Batch[] =>
    (suggestion?.plan.batches ?? []).map(({ recipe_id, multiplier }) => ({ recipe_id, multiplier }));

  async function ask(stay: Batch[]) {
    isBusy = true;
    failure = null;
    trouble = null;
    try {
      suggestion = await suggestWeek(planning.week, {
        locked: stay,
        prefer_favourites: isFavourites,
        turned_down: turnedDown,
      });
    } catch (err) {
      if (suggestion === null) failure = why(err, "suggesting a week");
      else trouble = why(err, "suggesting a week");
    } finally {
      isBusy = false;
    }
  }

  async function start() {
    failure = null;
    try {
      const plan = await fetchPlan(planning.week);
      locked = plan.batches.map((b) => b.recipe_id);
      await ask(plan.batches.map(({ recipe_id, multiplier }) => ({ recipe_id, multiplier })));
    } catch (err) {
      failure = why(err, "reading the week");
    }
  }
  untrack(() => void start());

  const staying = () => batches().filter((b) => locked.includes(b.recipe_id));
  function again() {
    const gone = batches().map((b) => b.recipe_id).filter((id) => !locked.includes(id));
    turnedDown = [...new Set([...turnedDown, ...gone])];
    void ask(staying());
  }
  function preferFavourites() {
    isFavourites = !isFavourites;
    turnedDown = [];
    void ask(staying());
  }
  const toggle = (id: number) =>
    (locked = locked.includes(id) ? locked.filter((other) => other !== id) : [...locked, id]);

  async function use() {
    if (isBusy) return;
    isBusy = true;
    trouble = null;
    const week = batches();
    try {
      await changeWeek(planning.week, () => week);
      back();
    } catch (err) {
      trouble = why(err, "keeping the week");
    } finally {
      isBusy = false;
    }
  }

  let plan = $derived(suggestion?.plan ?? null);
  const reason = (id: number) => suggestion?.reasons.find((r) => r.recipe_id === id)?.text ?? "Planned before";
</script>

<Page title="Suggested week">
  {#if plan === null || suggestion === null}
    <Waiting {failure} what="a week" retry={start} />
  {:else}
    <div class="ui-row">
      <button type="button" class="ui-chip" aria-pressed={isFavourites} disabled={isBusy} onclick={preferFavourites}>
        Prefer favourites
      </button>
      <span class="ui-note meals">{plan.meals_covered} of {plan.meals_needed} meals</span>
    </div>
    {#if trouble !== null}<div class="ui-failure" role="alert">{trouble}</div>{/if}
    {#if plan.batches.length === 0}
      <p class="ui-note">The Library has no recipes to suggest from yet.</p>
    {/if}
    <ul aria-label="Suggested batches" aria-busy={isBusy}>
      {#each plan.batches as b (b.recipe_id)}
        {@const isLocked = locked.includes(b.recipe_id)}
        <li class="ui-box">
          <div class="ui-row">
            <Thumb id={b.recipe_id} photo={b.photo} />
            <span class="ui-grow">
              <span class="name">{b.title}</span>
              <span class="makes">
                {servingsText(b)}{#if b.multiplier > 1}{" "}×{b.multiplier}, makes {b.makes}{/if}
              </span>
            </span>
            <button type="button" class="ui-icon outlined" class:locked={isLocked} aria-pressed={isLocked}
              aria-label="Lock {b.title}" onclick={() => toggle(b.recipe_id)}><Icon name="lock" /></button>
          </div>
          <span class="why" class:stays={isLocked}>{isLocked ? "Locked: it stays" : reason(b.recipe_id)}</span>
        </li>
      {/each}
    </ul>
    {#if plan.batches.length > 0}
      <section class="ui-box sums" aria-label="The week it makes">
        {#if plan.protein_g.goal !== null}
          <DayBar name="Protein" unit=" g" day={{ ...plan.protein_g, goal: plan.protein_g.goal }} />
        {/if}
        {#if plan.calories.goal !== null}
          <DayBar name="Calories" day={{ ...plan.calories, goal: plan.calories.goal }} />
        {/if}
        <div class="ui-row">
          <span class="name ui-grow">Left over after the week</span>
          <span class="over">about {amountText(suggestion.left_g, "g")}</span>
        </div>
      </section>
      <div class="ui-row">
        <button type="button" class="ui-btn tall" disabled={isBusy} onclick={again}>Try again</button>
        <button type="button" class="ui-btn green tall ui-grow" disabled={isBusy} onclick={use}>Use this week</button>
      </div>
      <p class="ui-note foot">Nothing is saved until you use it.</p>
    {/if}
  {/if}
</Page>

<style>
  .meals {
    margin-left: auto;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  ul[aria-busy="true"] {
    opacity: 0.6;
  }
  li {
    gap: 8px;
    padding: 10px;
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
  .why {
    font-size: 14px;
    line-height: 1.4;
    color: var(--aqua);
  }
  .stays {
    color: var(--muted);
  }
  .outlined {
    color: var(--muted);
  }
  .outlined.locked {
    border-color: var(--green);
    background: var(--green);
    color: var(--on-accent);
  }
  .sums {
    flex: none;
    gap: 14px;
  }
  .over {
    font-size: 15px;
    font-weight: 700;
    color: var(--green);
  }
  .tall {
    min-height: 48px;
  }
  .foot {
    text-align: center;
    font-size: 13px;
  }
</style>
