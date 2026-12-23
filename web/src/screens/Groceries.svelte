<script lang="ts">
  import { untrack } from "svelte";
  import Empty from "../components/Empty.svelte";
  import GroceryLine from "../components/GroceryLine.svelte";
  import Screen from "../components/Screen.svelte";
  import Waiting from "../components/Waiting.svelte";
  import WeekPicker from "../components/WeekPicker.svelte";
  import { amountText, bySection, fetchCatalogue, why, type Section } from "../lib/catalogue";
  import {
    buyText,
    fetchGroceries,
    putAway,
    tickLine,
    type Groceries,
    type GroceryItem,
    type WrittenLine,
  } from "../lib/groceries";
  import { planning } from "../lib/plan.svelte";

  let list = $state<Groceries | null>(null);
  let sections = $state<Section[]>([]);
  let failure = $state<string | null>(null);
  let trouble = $state<string | null>(null);
  let isBusy = $state(false);

  async function load(week: string) {
    failure = null;
    if (list?.week !== week) list = null;
    try {
      const [read, catalogue] = await Promise.all([fetchGroceries(week), fetchCatalogue()]);
      if (week !== planning.week) return;
      sections = catalogue.sections;
      list = read;
    } catch (err) {
      if (week === planning.week) failure = why(err, "reading the list");
    }
  }
  $effect(() => {
    const { week } = planning;
    // Only another week reads the list again, not the list itself changing.
    untrack(() => void load(week));
  });

  // The tick shows at once and comes off again if it could not be kept.
  async function tick(line: GroceryItem | WrittenLine, ticked: boolean) {
    trouble = null;
    line.ticked = ticked;
    try {
      await tickLine(planning.week, line.key, ticked);
    } catch (err) {
      line.ticked = !ticked;
      trouble = why(err, "keeping that tick");
    }
  }

  async function put() {
    if (isBusy) return;
    isBusy = true;
    trouble = null;
    try {
      list = await putAway(planning.week);
    } catch (err) {
      trouble = why(err, "putting the shopping away");
    } finally {
      isBusy = false;
    }
  }

  let parts = $derived(list ? bySection(sections, list.items) : []);
  let ticked = $derived(list?.items.filter((i) => i.ticked).length ?? 0);
  let empty = $derived.by(() => {
    if (!list || list.items.length + list.written.length > 0) return null;
    if (list.is_cooked) return { title: "Already cooked", line: "There is nothing left to buy for this week." };
    if (!list.is_planned) return { title: "Nothing to buy yet", line: "A planned week makes this list." };
    return { title: "Nothing to buy", line: "The pantry has all this week needs." };
  });
</script>

<Screen title="Groceries" fill>
  <WeekPicker />
  {#if trouble !== null}<div class="ui-failure" role="alert">{trouble}</div>{/if}
  {#if list === null}
    <Waiting {failure} what="the list" retry={() => load(planning.week)} />
  {:else if empty}
    <div class="none"><Empty title={empty.title} line={empty.line} /></div>
  {:else}
    {#each parts as { section, items } (section.id)}
      <section aria-label={section.name}>
        <h2 class="ui-section">{section.name}</h2>
        <ul class="ui-list">
          {#each items as item (item.key)}
            <GroceryLine name={item.name} amount={buyText(item)} ticked={item.ticked} ontick={(on) => tick(item, on)}>
              <dl>
                {#each item.uses as u, n (n)}
                  <div>
                    <dt>{u.recipe}{#if u.multiplier > 1}{" "}×{u.multiplier}{/if}<br /><span class="muted">{u.text}</span></dt>
                    <dd>{amountText(u.base_amount ?? 0, item.base_unit)}</dd>
                  </div>
                {/each}
                {#if item.in_pantry > 0}
                  <div class="muted"><dt>In the pantry</dt><dd>{amountText(item.in_pantry, item.base_unit)}</dd></div>
                {/if}
                <div class="left"><dt>Left after the week</dt><dd>{amountText(item.left, item.base_unit)}</dd></div>
              </dl>
            </GroceryLine>
          {/each}
        </ul>
      </section>
    {/each}
    {#if list.written.length > 0}
      <section aria-label="Not linked or no amount">
        <h2 class="ui-section">Not linked or no amount</h2>
        <ul class="ui-list">
          {#each list.written as line (line.key)}
            <GroceryLine name={line.text} amount="as written" ticked={line.ticked} ontick={(on) => tick(line, on)}>
              {#each line.uses as u, n (n)}<div>{u.recipe}{#if u.multiplier > 1}{" "}×{u.multiplier}{/if}</div>{/each}
            </GroceryLine>
          {/each}
        </ul>
      </section>
    {/if}
    {#if ticked > 0}
      <div class="away">
        <button type="button" class="ui-btn green big" disabled={isBusy} onclick={put}>
          Put away {ticked} ticked {ticked === 1 ? "item" : "items"}
        </button>
        <p>Adds what you bought to the pantry.</p>
      </div>
    {/if}
  {/if}
</Screen>

<style>
  .none {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 4px;
  }
  dl {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  dl div {
    display: flex;
    gap: 12px;
  }
  dt {
    flex: 1;
    min-width: 0;
  }
  dd {
    margin: 0;
  }
  .muted {
    color: var(--muted);
  }
  .left {
    font-weight: 600;
    color: var(--green);
  }
  .away {
    padding-top: 4px;
    text-align: center;
  }
  .away p {
    margin: 6px 0 0;
    font-size: 13px;
    color: var(--muted);
  }
</style>
