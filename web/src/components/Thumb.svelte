<script lang="ts">
  import { tint } from "../lib/recipe";
  import Icon from "./Icon.svelte";

  /** A recipe's cover photo, small, or a bowl in its own colour. */
  let { id, photo, size = 56 }: { id: number; photo: string | null; size?: number } = $props();
</script>

{#if photo}
  <img style:width="{size}px" style:height="{size}px" src="/photos/{photo}" alt="" loading="lazy" />
{:else}
  <span style:width="{size}px" style:height="{size}px" style:background={tint(id)}>
    <Icon name="bowl" size={Math.round(size * 0.48)} width={1.6} />
  </span>
{/if}

<style>
  img,
  span {
    flex: none;
    border-radius: 10px;
    object-fit: cover;
    display: flex;
    align-items: center;
    justify-content: center;
    color: rgb(29 32 33 / 0.5);
  }
</style>
