<script lang="ts">
  import {
    createIngredient,
    fetchCatalogue,
    saveIngredient,
    why,
    type BaseUnit,
    type Catalogue,
    type CatalogueIngredient,
  } from "../lib/catalogue";
  import IngredientPicker from "./IngredientPicker.svelte";
  import Sheet from "./Sheet.svelte";
  import Waiting from "./Waiting.svelte";

  /** Gives a recipe line's name to the catalogue: as another name of an
   *  ingredient it has, or as a new one. Either is kept at once. */
  let {
    line,
    mode,
    onclose,
    onlinked,
  }: { line: string; mode: "link" | "create"; onclose: () => void; onlinked: () => void } = $props();

  let catalogue = $state<Catalogue | null>(null);
  let failure = $state<string | null>(null);
  let trouble = $state<string | null>(null);
  let isSaving = $state(false);
  let chosen = $state<CatalogueIngredient | null>(null);
  // svelte-ignore state_referenced_locally
  let name = $state(line.trim().charAt(0).toUpperCase() + line.trim().slice(1));
  let section = $state<number | null>(null);
  let baseUnit = $state<BaseUnit>("g");

  async function load() {
    failure = null;
    try {
      catalogue = await fetchCatalogue();
    } catch (err) {
      failure = why(err, "reading the catalogue");
    }
  }
  void load();

  async function save() {
    if (isSaving) return;
    isSaving = true;
    trouble = null;
    try {
      if (mode === "link" && chosen) {
        await saveIngredient(chosen.id, { ...chosen, aliases: [...chosen.aliases, line] });
      } else if (section !== null) {
        // The line's own name stays a name of it, however it was tidied.
        await createIngredient({ name, section_id: section, base_unit: baseUnit, aliases: [line], conversions: [], packages: [] });
      }
      onlinked();
    } catch (err) {
      trouble = why(err, "saving the ingredient");
    } finally {
      isSaving = false;
    }
  }
</script>

<Sheet title={mode === "link" ? `Link "${line.trim()}" to` : "New ingredient"} {onclose}>
  {#if catalogue === null}
    <Waiting {failure} what="the catalogue" retry={load} />
  {:else}
    {#if trouble !== null}<div class="ui-failure" role="alert">{trouble}</div>{/if}
    {#if mode === "link"}
      <IngredientPicker ingredients={catalogue.ingredients} sections={catalogue.sections} bind:chosen />
      <p class="ui-note">Every recipe that says "{line.trim()}" will use it.</p>
    {:else}
      <label class="ui-field"><span class="ui-label">Name</span><input class="ui-input" type="text" bind:value={name} /></label>
      <div class="ui-row">
        <label class="ui-field">
          <span class="ui-label">Store section</span>
          <select class="ui-input" bind:value={section}>
            <option value={null} disabled>Choose</option>
            {#each catalogue.sections as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
          </select>
        </label>
        <label class="ui-field">
          <span class="ui-label">Measured in</span>
          <select class="ui-input" bind:value={baseUnit}>
            <option value="g">grams</option>
            <option value="ml">millilitres</option>
            <option value="each">each</option>
          </select>
        </label>
      </div>
    {/if}
    <button type="button" class="ui-btn green big" onclick={save}
      disabled={isSaving || (mode === "link" ? chosen === null : section === null || !name.trim())}>
      {mode === "link" ? "Link" : "Create"}
    </button>
  {/if}
  <button type="button" class="ui-btn big" onclick={onclose}>Cancel</button>
</Sheet>
