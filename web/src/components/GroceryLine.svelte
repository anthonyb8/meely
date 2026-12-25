<script lang="ts">
  import type { Snippet } from "svelte";
  import { slide } from "svelte/transition";
  import Icon from "./Icon.svelte";

  /** A line of the shopping list: a tap on it ticks it off, and its arrow
   *  opens where it comes from. */
  let {
    name,
    amount,
    ticked,
    ontick,
    children,
  }: { name: string; amount: string; ticked: boolean; ontick: (ticked: boolean) => void; children: Snippet } = $props();

  let isOpen = $state(false);
</script>

<li>
  <div class="line" class:ticked>
    <label>
      <input type="checkbox" checked={ticked} onchange={(e) => ontick(e.currentTarget.checked)} />
      <span class="mark" aria-hidden="true">{#if ticked}<Icon name="check" size={18} width={3} />{/if}</span>
      <span class="name">{name}</span>
      <span class="amount">{amount}</span>
    </label>
    <button type="button" aria-label="Where {name} is used" aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>
      <Icon name={isOpen ? "up" : "down"} size={18} />
    </button>
  </div>
  {#if isOpen}
    <div class="more" transition:slide={{ duration: 160 }}>{@render children()}</div>
  {/if}
</li>

<style>
  .line {
    display: flex;
    align-items: center;
  }
  label {
    flex: 1;
    min-width: 0;
    min-height: 48px;
    display: flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
  }
  input {
    position: absolute;
    opacity: 0;
  }
  .mark {
    flex: none;
    width: 28px;
    height: 28px;
    border: 2px solid var(--line-strong);
    border-radius: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  input:focus-visible + .mark {
    outline: 2px solid var(--blue);
    outline-offset: 2px;
  }
  .name {
    flex: 1;
    min-width: 0;
    font-size: 16px;
    line-height: 1.4;
    font-weight: 600;
    color: var(--fg-strong);
  }
  .amount {
    max-width: 50%;
    font-size: 15px;
    text-align: right;
  }
  .ticked .mark {
    border-color: var(--green);
    background: var(--green);
    color: var(--on-accent);
  }
  .ticked .name,
  .ticked .amount {
    color: var(--muted);
  }
  .ticked .name {
    text-decoration: line-through;
  }
  button {
    flex: none;
    width: 44px;
    height: 48px;
    margin-right: -12px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .more {
    margin: 0 0 8px 40px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg);
    font-size: 14px;
    line-height: 1.4;
  }
</style>
