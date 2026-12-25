<script lang="ts">
  import Page from "../components/Page.svelte";
  import Stepper from "../components/Stepper.svelte";
  import Waiting from "../components/Waiting.svelte";
  import { ApiError } from "../lib/api";
  import { why } from "../lib/catalogue";
  import { fetchGoals, saveGoals, type Goals } from "../lib/goals";
  import { back } from "../nav.svelte";

  let goals = $state<Goals | null>(null);
  let failure = $state<string | null>(null);
  let trouble = $state<{ message: string; field: string | null } | null>(null);
  let isSaving = $state(false);

  async function load() {
    failure = null;
    try {
      goals = await fetchGoals();
    } catch (err) {
      failure = why(err, "reading your goals");
    }
  }
  void load();

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!goals || isSaving) return;
    isSaving = true;
    trouble = null;
    try {
      await saveGoals(goals);
      back();
    } catch (err) {
      trouble = { message: why(err, "saving your goals"), field: err instanceof ApiError ? err.field : null };
    } finally {
      isSaving = false;
    }
  }
</script>

<Page title="Settings">
  {#snippet action()}
    <button type="submit" form="goals" class="ui-btn green" disabled={isSaving || goals === null}>{isSaving ? "Saving…" : "Save"}</button>
  {/snippet}
  {#if goals === null}
    <Waiting {failure} what="your goals" retry={load} />
  {:else}
    <form id="goals" novalidate onsubmit={save}>
      {#if trouble}<div class="ui-failure" role="alert">{trouble.message}</div>{/if}
      <h2 class="ui-h">Daily goals</h2>
      <p class="lead">Rough is fine. They mark high-protein recipes and colour the week.</p>
      <label class="ui-field">
        <span class="ui-label">Calories a day, about</span>
        <input class="ui-input" type="number" inputmode="numeric" min="0" step="any" bind:value={goals.calories}
          aria-invalid={trouble?.field === "calories"} />
      </label>
      <label class="ui-field">
        <span class="ui-label">Protein a day, about (g)</span>
        <input class="ui-input" type="number" inputmode="numeric" min="0" step="any" bind:value={goals.protein_g}
          aria-invalid={trouble?.field === "protein_g"} />
      </label>
      <div class="ui-row">
        <div class="ui-grow">
          <p class="ui-name">Meals a day you prep</p>
          <p class="ui-note">
            {#if goals.protein_g}
              A portion with {Math.ceil(goals.protein_g / goals.meals_per_day)} g protein or more is marked high protein.
            {:else}
              Set a protein goal to mark high-protein recipes.
            {/if}
          </p>
        </div>
        <Stepper what="Meals a day" value={goals.meals_per_day} max={6} onchange={(n) => goals && (goals.meals_per_day = n)} />
      </div>
    </form>
  {/if}
</Page>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  p {
    margin: 0;
  }
  .lead {
    font-size: 15px;
    line-height: 1.4;
    color: var(--muted);
  }
</style>
