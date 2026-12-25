<script lang="ts">
  import { planning, weekAfter, weekDates, weekName } from "../lib/plan.svelte";
  import Icon from "./Icon.svelte";

  /** Moves the week that Plan and Groceries show. */
  const move = (weeks: number) => (planning.week = weekAfter(planning.week, weeks));
</script>

<div class="week">
  <button type="button" class="ui-icon" aria-label="Week before" onclick={() => move(-1)}><Icon name="back" /></button>
  <div aria-live="polite">
    <h2>{weekName(planning.week)}</h2>
    <p>{weekDates(planning.week)}</p>
  </div>
  <button type="button" class="ui-icon" aria-label="Week after" onclick={() => move(1)}><Icon name="next" /></button>
</div>

<style>
  .week {
    flex: none;
    display: flex;
    align-items: center;
    padding: 4px;
    border-radius: 14px;
    background: var(--bg-raised);
  }
  div div {
    flex: 1;
    text-align: center;
    line-height: 1.4;
  }
  h2,
  p {
    margin: 0;
  }
  h2 {
    font-size: 16px;
    color: var(--fg-strong);
  }
  p {
    font-size: 13px;
    color: var(--muted);
  }
</style>
