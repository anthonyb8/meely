<script lang="ts">
  import { tick } from "svelte";
  import Icon from "../components/Icon.svelte";
  import IngredientPicker from "../components/IngredientPicker.svelte";
  import Page from "../components/Page.svelte";
  import Sheet from "../components/Sheet.svelte";
  import Waiting from "../components/Waiting.svelte";
  import { ApiError } from "../lib/api";
  import {
    createIngredient,
    deleteIngredient,
    fetchCatalogue,
    mergeIngredient,
    saveIngredient,
    why,
    type Catalogue,
    type CatalogueIngredient,
    type IngredientDraft,
  } from "../lib/catalogue";
  import { back } from "../nav.svelte";

  /** The ingredient to edit; null adds one. */
  let { id }: { id: number | null } = $props();

  let catalogue = $state<Catalogue | null>(null);
  let failure = $state<string | null>(null);
  let trouble = $state<{ message: string; field: string | null } | null>(null);
  let isSaving = $state(false);
  let sheet = $state<"merge" | "delete" | null>(null);
  let into = $state<CatalogueIngredient | null>(null);
  let draft = $state<IngredientDraft>({ name: "", section_id: 1, base_unit: "g", aliases: [], conversions: [], packages: [] });
  // The name being added to the other names; null while none is.
  let alias = $state<string | null>(null);
  let main = $state<HTMLFormElement | null>(null);

  let kept = $derived(catalogue?.ingredients.find((i) => i.id === id) ?? null);
  let uses = $derived(kept?.recipes ?? 0);
  let recipes = $derived(uses === 1 ? "1 recipe" : `${uses} recipes`);
  let unit = $derived(draft.base_unit === "each" ? "" : draft.base_unit);

  async function load() {
    failure = null;
    try {
      const read = await fetchCatalogue();
      if (id !== null) {
        const found = read.ingredients.find((i) => i.id === id);
        if (!found) {
          failure = "That ingredient is gone; it may have been merged.";
          return;
        }
        draft = structuredClone(found);
      }
      catalogue = read;
    } catch (err) {
      failure = why(err, "reading the catalogue");
    }
  }
  $effect(() => {
    void load();
  });

  function addAlias() {
    if (alias?.trim()) draft.aliases.push(alias.trim());
    alias = null;
  }

  /** Runs one change to the catalogue, and leaves when it is kept. */
  async function change(doing: string, act: () => Promise<unknown>) {
    if (isSaving) return;
    isSaving = true;
    trouble = null;
    try {
      await act();
      sheet = null;
      back();
    } catch (err) {
      sheet = null;
      trouble = { message: `${why(err, doing)} Nothing was changed.`, field: err instanceof ApiError ? err.field : null };
      await tick();
      main?.scrollIntoView({ block: "start" });
    } finally {
      isSaving = false;
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    addAlias();
    void change("saving the ingredient", () => (id === null ? createIngredient(draft) : saveIngredient(id, draft)));
  }

  /** Adds a row to `list` and puts the cursor in it. */
  async function append<T>(list: T[], row: T, field: string) {
    list.push(row);
    await tick();
    document.getElementById(`${field}-${list.length - 1}`)?.focus();
  }
  const isWrong = (field: string) => trouble?.field === field;
  const focus = (node: HTMLElement) => node.focus();
</script>

<Page title={kept?.name ?? (id === null ? "New ingredient" : "Ingredient")} cancel>
  {#snippet action()}
    <button type="submit" form="ingredient-form" class="ui-btn green" disabled={isSaving || catalogue === null}>
      {isSaving ? "Saving…" : "Save"}
    </button>
  {/snippet}
  {#if catalogue === null}
    <Waiting {failure} what="the ingredient" retry={load} />
  {:else}
    <form id="ingredient-form" novalidate onsubmit={save} bind:this={main}>
      {#if trouble}<div class="ui-failure" role="alert">{trouble.message}</div>{/if}
      <label class="ui-field">
        <span class="ui-label">Name</span>
        <input class="ui-input" type="text" bind:value={draft.name} aria-invalid={isWrong("name")} />
      </label>

      <div class="ui-stack">
        <span class="ui-label" id="aliases">Other names</span>
        {#if draft.aliases.length > 0}
          <ul class="chips" aria-labelledby="aliases">
            {#each draft.aliases as name, n (name)}
              <li>
                {name}
                <button type="button" aria-label="Remove {name}" onclick={() => draft.aliases.splice(n, 1)}><Icon name="x" size={14} /></button>
              </li>
            {/each}
          </ul>
        {/if}
        {#if alias === null}
          <button type="button" class="ui-btn plain" onclick={() => (alias = "")}><Icon name="plus" size={16} />Add a name</button>
        {:else}
          <div class="ui-row">
            <input class="ui-input" type="text" aria-label="Another name" bind:value={alias} use:focus
              onkeydown={(e) => {
                if (e.key !== "Enter") return;
                e.preventDefault();
                addAlias();
              }} />
            <button type="button" class="ui-btn" onclick={addAlias}>Add</button>
          </div>
        {/if}
      </div>

      <div class="ui-row">
        <label class="ui-field">
          <span class="ui-label">Store section</span>
          <select class="ui-input" bind:value={draft.section_id}>
            {#each catalogue.sections as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
          </select>
        </label>
        <label class="ui-field">
          <span class="ui-label">Measured in</span>
          <select class="ui-input" bind:value={draft.base_unit}>
            <option value="g">grams</option>
            <option value="ml">millilitres</option>
            <option value="each">each</option>
          </select>
        </label>
      </div>

      <section class="ui-stack">
        <h2 class="ui-h">Conversions</h2>
        <p class="ui-note">For units meely cannot work out itself.</p>
        {#each draft.conversions as c, n (n)}
          <div class="equation">
            <span>1</span>
            <input id="conversion-{n}" class="ui-input ui-grow" type="text" autocapitalize="none" placeholder="cup"
              aria-label="Unit {n + 1}" bind:value={c.unit} />
            <span>=</span>
            <input class="ui-input size" type="number" inputmode="decimal" min="0" step="any"
              aria-label="Amount in one {c.unit || 'unit'}" bind:value={c.base_amount} />
            <span class="unit">{unit}</span>
            <button type="button" class="ui-icon muted" aria-label="Remove {c.unit || 'conversion'}"
              onclick={() => draft.conversions.splice(n, 1)}><Icon name="x" size={16} /></button>
          </div>
        {/each}
        <button type="button" class="ui-btn plain" onclick={() => append(draft.conversions, { unit: "", base_amount: null }, "conversion")}>
          <Icon name="plus" size={16} />Add a conversion</button>
      </section>

      <section class="ui-stack">
        <h2 class="ui-h">Sold as</h2>
        {#each draft.packages as p, n (n)}
          <div class="equation">
            <input id="package-{n}" class="ui-input ui-grow" type="text" autocapitalize="none" placeholder="2 lb bag"
              aria-label="Package {n + 1}" bind:value={p.label} />
            <span>=</span>
            <input class="ui-input size" type="number" inputmode="decimal" min="0" step="any"
              aria-label="Amount in a {p.label || 'package'}" bind:value={p.base_amount} />
            <span class="unit">{unit}</span>
            <button type="button" class="ui-icon muted" aria-label="Remove {p.label || 'package'}"
              onclick={() => draft.packages.splice(n, 1)}><Icon name="x" size={16} /></button>
          </div>
        {/each}
        <button type="button" class="ui-btn plain" onclick={() => append(draft.packages, { label: "", base_amount: null }, "package")}>
          <Icon name="plus" size={16} />Add a package</button>
      </section>

      {#if kept}
        <section class="ui-stack">
          <p class="ui-note">{uses === 0 ? "No recipe uses it" : `Used in ${recipes}`}</p>
          <div class="ui-row">
            <button type="button" class="ui-btn" onclick={() => (sheet = "merge")}><Icon name="swap" size={16} />Merge into another</button>
            <button type="button" class="ui-btn danger" onclick={() => (sheet = "delete")}>Delete</button>
          </div>
        </section>
      {/if}
    </form>
  {/if}
</Page>

{#if sheet === "merge" && kept && catalogue}
  <Sheet title="Merge {kept.name} into" onclose={() => (sheet = null)}>
    <IngredientPicker ingredients={catalogue.ingredients.filter((i) => i.id !== id)} sections={catalogue.sections} bind:chosen={into} />
    {#if into}
      <p class="ui-note">
        {#if uses > 0}The {uses === 1 ? "recipe" : recipes} that {uses === 1 ? "uses" : "use"} {kept.name} will use {into.name}, and {kept.name} stays{:else}{kept.name}
          stays{/if} as another name for it. This cannot be undone.
      </p>
    {/if}
    <button type="button" class="ui-btn green big" disabled={into === null || isSaving}
      onclick={() => kept && into && change("merging", mergeIngredient.bind(null, kept.id, into.id))}>Merge</button>
    <button type="button" class="ui-btn big" onclick={() => (sheet = null)}>Cancel</button>
  </Sheet>
{:else if sheet === "delete" && kept}
  <Sheet title="Delete {kept.name}?" onclose={() => (sheet = null)}>
    <p class="ui-note">
      {uses === 0 ? "No recipe uses it." : `The lines of ${recipes} that use it stay, but are no longer linked.`}
    </p>
    <button type="button" class="ui-btn danger big" disabled={isSaving}
      onclick={() => kept && change("deleting the ingredient", deleteIngredient.bind(null, kept.id))}>Delete</button>
    <button type="button" class="ui-btn big" onclick={() => (sheet = null)}>Keep it</button>
  </Sheet>
{/if}

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 20px;
    scroll-margin-top: 16px;
  }
  .chips {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chips li {
    display: flex;
    align-items: center;
    min-height: 36px;
    padding-left: 14px;
    border-radius: 18px;
    border: 1px solid var(--line-strong);
    font-size: 14px;
    font-weight: 600;
  }
  .chips button {
    align-self: stretch;
    padding: 0 12px 0 8px;
    border: 0;
    border-radius: 18px;
    background: none;
    color: var(--muted);
    display: flex;
    align-items: center;
    cursor: pointer;
  }
  .equation {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 16px;
    color: var(--muted);
  }
  .size {
    width: 84px;
    flex: none;
  }
  .unit {
    width: 20px;
    font-size: 15px;
  }
</style>
