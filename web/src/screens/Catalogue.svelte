<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import Page from "../components/Page.svelte";
  import Search from "../components/Search.svelte";
  import Waiting from "../components/Waiting.svelte";
  import { bySection, fetchCatalogue, named, why, type Catalogue, type CatalogueIngredient } from "../lib/catalogue";
  import { link } from "../nav.svelte";

  /** Read again each time it comes back from under an ingredient. */
  let { isActive }: { isActive: boolean } = $props();

  let catalogue = $state<Catalogue | null>(null);
  let failure = $state<string | null>(null);
  let query = $state("");

  async function load() {
    failure = null;
    try {
      catalogue = await fetchCatalogue();
    } catch (err) {
      catalogue = null;
      failure = why(err, "reading the catalogue");
    }
  }
  $effect(() => {
    if (isActive) void load();
  });

  let parts = $derived(catalogue ? bySection(catalogue.sections, named(catalogue.ingredients, query)) : []);

  function about(i: CatalogueIngredient): string {
    const names = i.aliases.length ? `also ${i.aliases.map((a) => a.toLowerCase()).join(", ")}` : "";
    const sold = i.packages.map((p) => p.label).join(", ") || (names ? "" : "no package yet");
    return [names, sold].filter(Boolean).join(" · ");
  }
</script>

<Page title="Catalogue">
  {#snippet action()}
    <a class="ui-icon new" href="/catalogue/new" aria-label="New ingredient" onclick={link}><Icon name="plus" size={22} /></a>
  {/snippet}
  {#if catalogue === null}
    <Waiting {failure} what="the catalogue" retry={load} />
  {:else}
    <Search label="Search names" bind:value={query} />
    {#each parts as { section, items } (section.id)}
      <section>
        <h2 class="ui-section">{section.name}</h2>
        <ul class="ui-list">
          {#each items as i (i.id)}
            <li>
              <a href="/catalogue/{i.id}" onclick={link}>
                <span class="ui-grow">
                  <span class="ui-name">{i.name}</span>
                  <span class="ui-note about">{about(i)}</span>
                </span>
                <span class="chevron"><Icon name="next" size={18} /></span>
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      <p class="ui-note">No ingredient has that name.</p>
    {/each}
  {/if}
</Page>

<style>
  .new {
    color: var(--green);
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  a:not(.new) {
    min-height: 52px;
    padding: 6px 0;
    display: flex;
    align-items: center;
    gap: 8px;
    color: inherit;
  }
  .about {
    display: block;
  }
  .chevron {
    display: flex;
    color: var(--muted);
  }
</style>
