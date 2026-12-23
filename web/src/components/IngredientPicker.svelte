<script lang="ts">
  import { named, type CatalogueIngredient, type Section } from "../lib/catalogue";
  import Icon from "./Icon.svelte";
  import Search from "./Search.svelte";

  /** Finds one ingredient by any of its names. */
  let {
    ingredients,
    sections,
    chosen = $bindable(),
  }: { ingredients: CatalogueIngredient[]; sections: Section[]; chosen: CatalogueIngredient | null } = $props();

  let query = $state("");
  let found = $derived(named(ingredients, query));
  const place = (i: CatalogueIngredient) => sections.find((s) => s.id === i.section_id)?.name ?? "";
</script>

<Search label="Search names" bind:value={query} />
<div class="found" role="group" aria-label="Ingredients">
  {#each found as i (i.id)}
    <button type="button" class="one" aria-pressed={chosen?.id === i.id} onclick={() => (chosen = i)}>
      <span class="mark">{#if chosen?.id === i.id}<Icon name="check" />{/if}</span>
      <span class="ui-grow">
        <span class="ui-name">{i.name}</span><br />
        <span class="ui-note">{[place(i), ...i.packages.map((p) => p.label)].join(" · ")}</span>
      </span>
    </button>
  {:else}
    <p class="ui-note">No ingredient has that name.</p>
  {/each}
</div>

<style>
  .found {
    max-height: 264px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 3px;
    margin: -3px;
  }
  .one {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: none;
    text-align: left;
    cursor: pointer;
  }
  .one[aria-pressed="true"] {
    border-color: var(--green);
  }
  .mark {
    width: 20px;
    height: 20px;
    color: var(--green);
  }
</style>
