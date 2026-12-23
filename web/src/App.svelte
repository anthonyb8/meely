<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import Empty from "./components/Empty.svelte";
  import Screen from "./components/Screen.svelte";
  import TabBar from "./components/TabBar.svelte";
  import { nav, parse, type Tab } from "./nav.svelte";
  import Catalogue from "./screens/Catalogue.svelte";
  import Imports from "./screens/Imports.svelte";
  import Ingredient from "./screens/Ingredient.svelte";
  import Library from "./screens/Library.svelte";
  import Plan from "./screens/Plan.svelte";
  import Recipe from "./screens/Recipe.svelte";
  import RecipeForm from "./screens/RecipeForm.svelte";
  import Settings from "./screens/Settings.svelte";

  // The screens stack as a native app's do: the tabs stay underneath,
  // scrolled where they were, a recipe slides over them, and its form rises
  // over the recipe.
  let route = $derived(parse(nav.path));
  const slide = { x: window.innerWidth, duration: 280, easing: cubicOut, opacity: 1 };
  const rise = { y: window.innerHeight, duration: 280, easing: cubicOut, opacity: 1 };

  // The tab last on show stays under the screens opened over it.
  let tab = $state<Tab>("library");
  $effect.pre(() => {
    const { screen } = route;
    if (screen === "library" || screen === "plan" || screen === "groceries" || screen === "pantry") tab = screen;
  });
  let isRoot = $derived(route.screen === tab);
  // The recipe under its own edit form stays, so Cancel slides the form
  // away from it rather than bringing it back.
  let recipe = $derived(route.screen === "recipe" || route.screen === "edit" ? route.id : null);

  // The tabs that have nothing in them yet; each gets a screen of its own
  // when its issue builds it.
  const unbuilt = {
    groceries: { title: "Groceries", empty: "Nothing to buy yet", line: "A planned week makes this list." },
    pantry: { title: "Pantry", empty: "Pantry is empty", line: "What you have on hand shows here." },
  };
</script>

<div class="stack">
  <div class="layer root" inert={!isRoot}>
    {#if tab === "library"}
      <Library isActive={isRoot} />
    {:else if tab === "plan"}
      <Plan isActive={isRoot} />
    {:else}
      {@const screen = unbuilt[tab]}
      <Screen title={screen.title}>
        <Empty title={screen.empty} line={screen.line} />
      </Screen>
    {/if}
    <TabBar {tab} />
  </div>
  {#if recipe !== null}
    {#key recipe}
      <div class="layer over" transition:fly={slide} inert={route.screen !== "recipe"}>
        <Recipe id={recipe} isActive={route.screen === "recipe"} />
      </div>
    {/key}
  {/if}
  {#if route.screen === "catalogue" || route.screen === "ingredient"}
    <div class="layer over" transition:fly={slide} inert={route.screen !== "catalogue"}>
      <Catalogue isActive={route.screen === "catalogue"} />
    </div>
  {/if}
  {#if route.screen === "ingredient"}
    <!-- Keyed, so opening one while another slides away does not get its screen. -->
    {#key route.id}
      <div class="layer over" transition:fly={slide}>
        <Ingredient id={route.id} />
      </div>
    {/key}
  {/if}
  {#if route.screen === "settings"}
    <div class="layer over" transition:fly={slide}><Settings /></div>
  {/if}
  {#if route.screen === "import" || route.screen === "review"}
    <div class="layer over" transition:fly={slide} inert={route.screen !== "import"}>
      <Imports isActive={route.screen === "import"} />
    </div>
  {/if}
  {#if route.screen === "review"}
    {#key route.id}
      <div class="layer over" transition:fly={slide}>
        <RecipeForm id={route.id} isReview />
      </div>
    {/key}
  {/if}
  {#if route.screen === "new" || route.screen === "edit"}
    <div class="layer over" transition:fly={rise}>
      <RecipeForm id={route.screen === "edit" ? route.id : null} />
    </div>
  {/if}
</div>

<style>
  .stack {
    position: relative;
    height: 100%;
    overflow: hidden;
  }
  /* Each layer stacks on its own, so nothing raised inside one, such as the
     Library's search, shows through the layer over it. */
  .layer {
    position: absolute;
    inset: 0;
    isolation: isolate;
    background: var(--bg);
  }
  .root {
    display: flex;
    flex-direction: column;
  }
  .over {
    box-shadow: -8px 0 24px rgb(0 0 0 / 0.35);
  }
</style>
