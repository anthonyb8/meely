<script lang="ts">
  import Empty from "./components/Empty.svelte";
  import Screen from "./components/Screen.svelte";
  import TabBar from "./components/TabBar.svelte";
  import { nav, parse } from "./nav.svelte";
  import Library from "./screens/Library.svelte";

  let tab = $derived(parse(nav.path));

  // The tabs that have nothing in them yet; each gets a screen of its own
  // when its issue builds it.
  const unbuilt = {
    plan: { title: "Plan", empty: "No plan yet", line: "The week you plan shows here." },
    groceries: { title: "Groceries", empty: "Nothing to buy yet", line: "A planned week makes this list." },
    pantry: { title: "Pantry", empty: "Pantry is empty", line: "What you have on hand shows here." },
  };
</script>

<div class="app">
  {#if tab === "library"}
    <Library />
  {:else}
    {@const screen = unbuilt[tab]}
    <Screen title={screen.title}>
      <Empty title={screen.empty} line={screen.line} />
    </Screen>
  {/if}
  <TabBar {tab} />
</div>

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
</style>
