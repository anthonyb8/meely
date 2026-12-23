<script lang="ts">
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import IngredientPicker from "../components/IngredientPicker.svelte";
  import Screen from "../components/Screen.svelte";
  import Search from "../components/Search.svelte";
  import Sheet from "../components/Sheet.svelte";
  import Waiting from "../components/Waiting.svelte";
  import {
    amountText,
    bySection,
    fetchCatalogue,
    named,
    why,
    type Catalogue,
    type CatalogueIngredient,
  } from "../lib/catalogue";
  import { fetchPantry, measures, removeStock, saveStock, type PantryItem, type Stock } from "../lib/pantry";

  let catalogue = $state<Catalogue | null>(null);
  let stock = $state<Map<number, Stock>>(new Map());
  let failure = $state<string | null>(null);
  let query = $state("");

  const keep = (items: PantryItem[]) => (stock = new Map(items.map((i) => [i.ingredient_id, i])));
  async function load() {
    failure = null;
    try {
      const [all, items] = await Promise.all([fetchCatalogue(), fetchPantry()]);
      keep(items);
      catalogue = all;
    } catch (err) {
      failure = why(err, "reading the pantry");
    }
  }
  void load();

  let held = $derived((catalogue?.ingredients ?? []).filter((i) => stock.has(i.id)));
  let parts = $derived(catalogue ? bySection(catalogue.sections, named(held, query)) : []);

  // Adding picks an ingredient first, then says how much of it, as editing does.
  let isPicking = $state(false);
  let picked = $state<CatalogueIngredient | null>(null);
  let editing = $state<CatalogueIngredient | null>(null);
  let amount = $state<number | null>(null);
  let unit = $state("");
  let isStaple = $state(false);
  let isSaving = $state(false);
  let trouble = $state<string | null>(null);
  let units = $derived(editing ? measures(editing) : []);

  function add() {
    picked = null;
    isPicking = true;
  }
  $effect(() => {
    if (isPicking && picked) {
      isPicking = false;
      edit(picked);
    }
  });

  function edit(i: CatalogueIngredient) {
    const has = stock.get(i.id);
    // The largest of the plain units it fills, so 1000 g reads as 1 kg.
    const [small, large] = measures(i);
    const isLarge = i.base_unit !== "each" && large !== undefined && (has?.base_amount ?? 0) >= large.size;
    const measure = isLarge ? large : small;
    unit = measure?.name ?? i.base_unit;
    amount = has ? Number((has.base_amount / (measure?.size ?? 1)).toFixed(3)) : null;
    isStaple = has?.staple ?? false;
    trouble = null;
    editing = i;
  }

  async function change(saved: () => Promise<PantryItem[]>) {
    if (isSaving) return;
    isSaving = true;
    trouble = null;
    try {
      keep(await saved());
      editing = null;
    } catch (err) {
      trouble = why(err, "changing the pantry");
    } finally {
      isSaving = false;
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    const i = editing;
    if (!i) return;
    if (!isStaple && (amount === null || amount < 0)) {
      trouble = `Say how much ${i.name} there is.`;
      return;
    }
    const size = units.find((u) => u.name === unit)?.size ?? 1;
    void change(() => saveStock(i.id, { base_amount: Math.max(amount ?? 0, 0) * size, staple: isStaple }));
  }
</script>

<Screen title="Pantry" fill={catalogue !== null && held.length > 0}>
  {#snippet action()}
    {#if catalogue !== null}
      <button type="button" class="ui-btn green" onclick={add}><Icon name="plus" size={18} />Add</button>
    {/if}
  {/snippet}
  {#if catalogue === null}
    <Waiting {failure} what="the pantry" retry={load} />
  {:else if held.length === 0}
    <Empty title="Pantry is empty" line="Add what you have at home, and mark what you always have as a staple." />
  {:else}
    <Search label="Search the pantry" bind:value={query} />
    {#each parts as { section, items } (section.id)}
      <section>
        <h2 class="ui-section">{section.name}</h2>
        <ul class="ui-list">
          {#each items as i (i.id)}
            {@const has = stock.get(i.id)}
            <li>
              <button type="button" class="item" onclick={() => edit(i)}>
                <span class="ui-name ui-grow">{i.name}</span>
                {#if has?.staple}<span class="ui-tag">staple</span>
                {:else}<span class:gone={!has?.base_amount}>{amountText(has?.base_amount ?? 0, i.base_unit)}</span>{/if}
                <span class="chevron"><Icon name="next" size={18} /></span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      <p class="ui-note">Nothing in the pantry has that name.</p>
    {/each}
  {/if}
</Screen>

{#if isPicking && catalogue}
  <Sheet title="Add to the pantry" onclose={() => (isPicking = false)}>
    <IngredientPicker ingredients={catalogue.ingredients} sections={catalogue.sections} bind:chosen={picked} />
    <button type="button" class="ui-btn big" onclick={() => (isPicking = false)}>Cancel</button>
  </Sheet>
{/if}
{#if editing}
  {@const id = editing.id}
  <Sheet title={editing.name} onclose={() => (editing = null)}>
    <form novalidate onsubmit={save}>
      {#if trouble}<div class="ui-failure" role="alert">{trouble}</div>{/if}
      <div class="ui-row">
        <label class="ui-field">
          <span class="ui-label">I have</span>
          <input class="ui-input" type="number" inputmode="decimal" min="0" step="any" disabled={isStaple} bind:value={amount} />
        </label>
        <label class="ui-field">
          <span class="ui-label">Unit</span>
          <select class="ui-input" disabled={isStaple} bind:value={unit}>
            {#each units as u (u.name)}<option>{u.name}</option>{/each}
          </select>
        </label>
      </div>
      <label class="ui-row staple">
        <span class="ui-grow">
          <span class="ui-name">Staple</span><br />
          <span class="ui-note">Always in the house, so never on the list.</span>
        </span>
        <input type="checkbox" role="switch" aria-label="Staple" bind:checked={isStaple} />
      </label>
      <button type="submit" class="ui-btn green big" disabled={isSaving}>{isSaving ? "Saving…" : "Save"}</button>
      {#if stock.has(id)}
        <button type="button" class="ui-btn danger big" disabled={isSaving} onclick={() => change(() => removeStock(id))}>
          Take out of the pantry
        </button>
      {/if}
    </form>
  </Sheet>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .item {
    width: 100%;
    min-height: 48px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg);
    font-size: 15px;
    text-align: left;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .gone,
  .chevron {
    color: var(--muted);
  }
  .chevron {
    display: flex;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .staple {
    min-height: 52px;
    cursor: pointer;
  }
  :disabled.ui-input {
    opacity: 0.5;
  }
  [role="switch"] {
    flex: none;
    appearance: none;
    width: 52px;
    height: 32px;
    margin: 0;
    padding: 3px;
    border-radius: 16px;
    background: var(--line-strong);
    cursor: pointer;
    transition: background 160ms;
  }
  [role="switch"]::before {
    content: "";
    display: block;
    width: 26px;
    height: 26px;
    border-radius: 13px;
    background: var(--fg-strong);
    transition: translate 160ms;
  }
  [role="switch"]:checked {
    background: var(--green);
  }
  [role="switch"]:checked::before {
    translate: 20px;
  }
</style>
