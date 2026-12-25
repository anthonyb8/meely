<script lang="ts">
  import type { Day } from "../lib/plan.svelte";

  /** One macro of the week's average day against its goal. */
  let { name, day, unit = "" }: { name: string; day: Day & { goal: number }; unit?: string } = $props();

  const COLOURS = { good: "var(--green)", near: "var(--yellow)", off: "var(--red)" } as const;
  let colour = $derived(COLOURS[day.fit ?? "off"]);
  const count = (n: number) => Math.round(n).toLocaleString("en-US");
  let share = $derived((100 * day.amount) / day.goal);
  let words = $derived.by(() => {
    // The server says what is within; a rounded share would call 10.4% off so.
    if (day.fit === "good" && share <= 110) return "Within 10% of your goal";
    const off = Math.round(Math.abs(share - 100));
    return `${off}% ${share < 100 ? "under" : "over"} your goal`;
  });
</script>

<div class="bar" role="group" aria-label={name}>
  <div class="ui-row">
    <span class="name ui-grow">{name}</span>
    <span class="amount" style:color={colour}>{count(day.amount)}{unit}</span>
    <span class="ui-note">of {count(day.goal)}{unit} a day</span>
  </div>
  <div class="ui-track"><div style:width="{Math.min(share, 100)}%" style:background={colour}></div></div>
  <span class="words">{words}</span>
</div>

<style>
  .bar {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    font-size: 15px;
    font-weight: 600;
    color: var(--fg-strong);
  }
  .amount {
    font-size: 15px;
    font-weight: 700;
  }
  .words {
    font-size: 13px;
    line-height: 1.4;
    color: var(--muted);
  }
</style>
