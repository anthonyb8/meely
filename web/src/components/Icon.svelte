<script module lang="ts">
  const PATHS = {
    plus: "M12 5v14M5 12h14",
    back: "M15 5l-7 7 7 7",
    next: "M9 5l7 7-7 7",
    up: "M6 15l6-6 6 6",
    down: "M6 9l6 6 6-6",
    check: "M5 12l5 5 9-10",
    x: "M6 6l12 12M18 6L6 18",
    more: "M5 12h.01M12 12h.01M19 12h.01",
    search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
    link: "M9 15l6-6M11 6l1-1a4 4 0 0 1 6 6l-1 1M13 18l-1 1a4 4 0 0 1-6-6l1-1",
    swap: "M4 8h14l-3-3M20 16H6l3 3",
    book: "M4 5a2 2 0 0 1 2-2h12v16H6a2 2 0 0 0-2 2zM4 21V5",
    pdf: "M6 3h8l4 4v14H6zM14 3v4h4",
    gear: "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4",
    lock: "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3",
    week: "M4 6h16v14H4zM4 10h16M9 3v4M15 3v4",
    bowl: "M3 12h18a9 9 0 0 1-18 0zM8 8c0-2 2-2 2-4M13 8c0-2 2-2 2-4",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  /** A decorative drawing in the colour of the text around it; whatever
   *  holds it says in words what it means. */
  let { name, size = 20, width = 2 }: { name: IconName; size?: number; width?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={width}
  stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={PATHS[name]} /></svg>

<style>
  svg {
    flex: none;
  }
</style>
