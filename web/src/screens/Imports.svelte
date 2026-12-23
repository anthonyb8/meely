<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import Page from "../components/Page.svelte";
  import Waiting from "../components/Waiting.svelte";
  import { why } from "../lib/catalogue";
  import { fetchImports, type Import, type Imports } from "../lib/imports";
  import { tint } from "../lib/recipe";
  import { link } from "../nav.svelte";

  /** Read again each time it comes back from under a recipe's check, and
   *  every few seconds while an import is reading. */
  let { isActive }: { isActive: boolean } = $props();

  let read = $state<Imports | null>(null);
  let failure = $state<string | null>(null);

  async function load() {
    try {
      read = await fetchImports();
      failure = null;
    } catch (err) {
      failure = why(err, "reading the imports");
    }
  }
  $effect(() => {
    if (!isActive) return;
    void load();
    const timer = setInterval(() => {
      if (read?.imports.some((i) => i.status === "reading")) void load();
    }, 3000);
    return () => clearInterval(timer);
  });

  const MARKS = { reading: "blue", stopped: "red", done: "green" } as const;
  const count = (n: number) => n.toLocaleString("en-US");
  const percent = (i: Import) => (i.pages_total ? Math.round((100 * i.pages_done) / i.pages_total) : 0);
</script>

<Page title="Import">
  {#if read === null}
    <Waiting {failure} what="the imports" retry={load} />
  {:else if read.imports.length === 0}
    <div class="none">
      <Icon name="pdf" size={44} width={1.6} />
      <p class="ui-name">No imports yet</p>
      <p>On the computer that runs meely, run:</p>
      <code>meely import cookbook.pdf</code>
      <p>Its recipes wait here for you to check. The command needs an Anthropic API key, and says how to set it.</p>
    </div>
  {:else}
    {#if failure !== null}<div class="ui-failure" role="alert">{failure}</div>{/if}
    {#each read.imports as i (i.id)}
      <section class="ui-box" aria-label={i.file_name}>
        <div class="ui-row">
          <span class="ui-name ui-grow">{i.file_name}</span>
          <span class="ui-tag {MARKS[i.status]}">{i.status}</span>
        </div>
        <div class="track" role="progressbar" aria-label="Pages read" aria-valuenow={percent(i)}>
          <div class="{MARKS[i.status]}" style:width="{percent(i)}%"></div>
        </div>
        <p class="ui-note">
          Page {i.pages_done} of {i.pages_total}{#if i.status === "stopped" && i.failure}{" "}· {i.failure}{:else}{" "}· {count(i.input_tokens)}
            tokens in, {count(i.output_tokens)} out{/if}
        </p>
        {#if i.pages_missed.length > 0}
          <p class="missed">
            {i.pages_missed.length === 1 ? "Page" : "Pages"} {i.pages_missed.join(", ")} could not be read. Add
            {i.pages_missed.length === 1 ? "its recipe" : "their recipes"} by hand.
          </p>
        {/if}
        {#if i.status === "stopped"}<p>Run the same command again to carry on from page {i.pages_done + 1}.</p>{/if}
      </section>
    {/each}

    {#if read.waiting.length > 0}
      <div class="ui-row">
        <h2 class="ui-h ui-grow">To review</h2>
        <span class="ui-note">{read.waiting.length === 1 ? "1 recipe" : `${read.waiting.length} recipes`}</span>
      </div>
      <ul>
        {#each read.waiting as w (w.id)}
          <li>
            <a href="/import/{w.id}" onclick={link}>
              {#if w.photo}
                <img class="thumb" src="/photos/{w.photo}" alt="" loading="lazy" />
              {:else}
                <span class="thumb" style:background={tint(w.id)}><Icon name="bowl" size={30} width={1.6} /></span>
              {/if}
              <span class="ui-grow about">
                <span class="ui-name">{w.title}</span>
                <span class="ui-note">{read.imports.length > 1 ? `${w.book} · ` : ""}Page {w.page}</span>
                {#if w.unlinked > 0 || w.duplicate_of}
                  <span class="tags">
                    {#if w.unlinked > 0}<span class="ui-tag yellow">{w.unlinked} not linked</span>{/if}
                    {#if w.duplicate_of}<span class="ui-tag red">likely duplicate</span>{/if}
                  </span>
                {/if}
              </span>
              <span class="chevron"><Icon name="next" size={18} /></span>
            </a>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="ui-note">No recipes are waiting to be checked.</p>
    {/if}
  {/if}
</Page>

<style>
  p {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
  }
  .none {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 0 8px;
    text-align: center;
    color: var(--muted);
  }
  .none p {
    font-size: 15px;
  }
  .none .ui-name {
    font-size: 18px;
  }
  code {
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--bg-raised);
    color: var(--fg-strong);
    font-family: ui-monospace, monospace;
    font-size: 15px;
  }
  .missed {
    color: var(--yellow);
  }
  .track {
    height: 10px;
    border-radius: 5px;
    background: var(--bg-high);
    overflow: hidden;
  }
  .track div {
    height: 100%;
    border-radius: 5px;
    transition: width 300ms;
  }
  .track .blue {
    background: var(--blue);
  }
  .track .red {
    background: var(--red);
  }
  .track .green {
    background: var(--green);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  a {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px;
    border-radius: 14px;
    background: var(--bg-raised);
    color: inherit;
  }
  .thumb {
    flex: none;
    width: 64px;
    height: 64px;
    border-radius: 10px;
    object-fit: cover;
    display: flex;
    align-items: center;
    justify-content: center;
    color: rgb(29 32 33 / 0.5);
  }
  .about {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chevron {
    display: flex;
    color: var(--muted);
  }
</style>
