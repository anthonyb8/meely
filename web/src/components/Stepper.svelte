<script lang="ts">
  /** A small whole number changed a step at a time; `what` names it. */
  let {
    value,
    what,
    text = String(value),
    min = 1,
    max = 99,
    onchange,
  }: { value: number; what: string; text?: string; min?: number; max?: number; onchange: (value: number) => void } = $props();
</script>

<div class="stepper" role="group" aria-label={what}>
  <button type="button" aria-label="One fewer" disabled={value <= min} onclick={() => onchange(value - 1)}>−</button>
  <output>{text}</output>
  <button type="button" aria-label="One more" disabled={value >= max} onclick={() => onchange(value + 1)}>+</button>
</div>

<style>
  .stepper {
    flex: none;
    display: flex;
    align-items: center;
    border: 1px solid var(--line-strong);
    border-radius: 23px;
    background: var(--bg-high);
  }
  button {
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: none;
    color: var(--fg-strong);
    font-size: 22px;
    cursor: pointer;
  }
  button:disabled {
    color: var(--line-strong);
    cursor: default;
  }
  output {
    min-width: 20px;
    text-align: center;
    font-size: 16px;
    font-weight: 700;
    color: var(--fg-strong);
  }
</style>
