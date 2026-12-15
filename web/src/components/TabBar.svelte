<script lang="ts">
  import { link, type Tab } from "../nav.svelte";

  /** The app's four places, one tap apart, with the one on show lit. */
  let { tab }: { tab: Tab } = $props();

  const tabs: { id: Tab; href: string; label: string; icon: string }[] = [
    { id: "library", href: "/", label: "Library", icon: "M4 5a2 2 0 0 1 2-2h12v16H6a2 2 0 0 0-2 2zM4 21V5" },
    { id: "plan", href: "/plan", label: "Plan", icon: "M4 6h16v14H4zM4 10h16M9 3v4M15 3v4" },
    { id: "groceries", href: "/groceries", label: "Groceries", icon: "M5 8h14l-1.5 11h-11zM9 8a3 3 0 0 1 6 0" },
    { id: "pantry", href: "/pantry", label: "Pantry", icon: "M6 7h12v13H6zM8 3h8v4H8zM6 12h12" },
  ];
</script>

<nav aria-label="Screens">
  <div class="tabs">
    {#each tabs as t (t.id)}
      <a class="tab" class:on={tab === t.id} href={t.href} onclick={link} aria-current={tab === t.id ? "page" : undefined}>
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
          stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={t.icon} /></svg>
        <span>{t.label}</span>
      </a>
    {/each}
  </div>
</nav>

<style>
  nav {
    flex: none;
    padding: 8px 8px var(--bottom);
    border-top: 1px solid var(--bg-high);
    background: var(--bg);
  }
  .tabs {
    display: flex;
    max-width: var(--column);
    margin: 0 auto;
  }
  .tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    min-height: 48px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
  }
  .tab.on {
    color: var(--green);
  }
</style>
