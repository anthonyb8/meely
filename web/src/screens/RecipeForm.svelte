<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import {
    ApiError,
    createRecipe,
    deleteRecipe,
    fetchRecipe,
    saveRecipe,
    uploadPhoto,
    type Macros,
    type Recipe,
    type RecipeDraft,
    type TipKind,
  } from "../lib/api";
  import Icon from "../components/Icon.svelte";
  import LinkSheet from "../components/LinkSheet.svelte";
  import Sheet from "../components/Sheet.svelte";
  import { amountText, matchLines, type Line, type Link } from "../lib/catalogue";
  import { unkept } from "../lib/unkept";
  import { shrink, unsent } from "../lib/photo.svelte";
  import { pageText } from "../lib/recipe";
  import { acceptRecipe, fetchImports, fetchReview, type Review } from "../lib/imports";
  import { back, beforeBack, replace } from "../nav.svelte";

  /** The recipe to edit; null writes a new one. With `isReview`, it is one an
   *  import found: its page shows beside it, and it is accepted into the
   *  library or discarded rather than saved. */
  let { id, isReview = false }: { id: number | null; isReview?: boolean } = $props();

  const MACROS: { field: keyof Macros; label: string }[] = [
    { field: "calories", label: "kcal" },
    { field: "protein_g", label: "Protein g" },
    { field: "carbs_g", label: "Carbs g" },
    { field: "fat_g", label: "Fat g" },
  ];

  interface Row {
    key: number;
    quantity: number | null;
    quantity_max: number | null;
    unit: string;
    name: string;
    preparation: string;
    note: string;
    optional: boolean;
    /** The line as it was read; emptied once the row is changed, so the
     *  server writes it again from the fields. */
    source_text: string;
    isOpen: boolean;
  }

  interface GroupRows {
    key: number;
    name: string;
    rows: Row[];
  }

  // Every row gets a key of its own, so removing one keeps what was typed
  // in the others where it was.
  let keys = 0;
  const blankRow = (): Row => ({
    key: keys++,
    quantity: null,
    quantity_max: null,
    unit: "",
    name: "",
    preparation: "",
    note: "",
    optional: false,
    source_text: "",
    isOpen: false,
  });

  let title = $state("");
  let description = $state("");
  let servings = $state<number | null>(null);
  let servingsMax = $state<number | null>(null);
  let servingLabel = $state("");
  let tags = $state("");
  let macros = $state<Macros>({ calories: null, protein_g: null, carbs_g: null, fat_g: null });
  let groups = $state<GroupRows[]>([{ key: keys++, name: "", rows: [blankRow()] }]);
  let steps = $state<{ key: number; text: string }[]>([{ key: keys++, text: "" }]);
  let tips = $state<{ key: number; kind: TipKind; text: string }[]>([]);
  let videos = $state<{ key: number; url: string }[]>([]);
  // Kept as it was read: the form has no star, and a save must not drop it.
  let favourite = false;

  // The recipe being edited, once read; null for a new one.
  let loaded = $state<Recipe | null>(null);
  // Why reading the recipe to edit failed.
  let failedLoad = $state<string | null>(null);
  // A photo chosen here, shrunk and waiting for the save, and how it looks.
  let photo = $state<Blob | null>(null);
  let preview = $state<string | null>(null);
  let photoTrouble = $state<string | null>(null);
  let isSaving = $state(false);
  // Why the last save was refused, and the field the server named.
  let failure = $state<{ message: string; field: string | null } | null>(null);
  let alertBox = $state<HTMLDivElement | null>(null);

  // The page a waiting recipe was read from, and where it is in the queue.
  let review = $state<Review | null>(null);
  let queue = $state<number[]>([]);
  let isDiscarding = $state(false);
  let at = $derived(id === null ? -1 : queue.indexOf(id));
  // The one to check after this one: the next in the queue, else its first.
  let following = $derived(queue[at + 1] ?? queue.find((other) => other !== id) ?? null);

  // A waiting recipe as it was read or last kept, to tell whether it changed.
  let kept = "";
  const isChanged = () => isReview && loaded !== null && (photo !== null || JSON.stringify(draft()) !== kept);

  /** Keeps what was changed on a waiting recipe, which stays in the queue. */
  async function keep() {
    if (!isReview || loaded === null) return;
    const own = loaded.id;
    if (isChanged()) {
      const now = draft();
      await saveRecipe(own, now);
      kept = JSON.stringify(now);
      if (photo) {
        await uploadPhoto(own, photo);
        photo = null;
      }
    }
    // Also when nothing differs any more: what was held has been put back.
    unkept.delete(own);
  }

  /** Why keeping a waiting recipe failed; its words may be saved when its
   *  photo is not. */
  function whyNot(err: unknown): string {
    const message = err instanceof ApiError ? err.message : "Something went wrong saving this recipe.";
    return JSON.stringify(draft()) === kept ? `${message} The rest is saved.` : `${message} Nothing was saved.`;
  }

  /** Keeps the changes as the browser goes back, which cannot be held up;
   *  what cannot be saved waits for the recipe to be opened again. */
  function keepOnTheWayOut() {
    if (loaded === null) return;
    const { id: own, title } = loaded;
    const held = { title, draft: draft(), photo };
    keep().catch((err: unknown) => unkept.set(own, { ...held, why: whyNot(err) }));
  }

  /** Leaves a waiting recipe by `way` once its changes are kept; one that
   *  cannot be kept stays on screen and says why. */
  async function keepThen(way: () => void) {
    if (isSaving) return;
    isSaving = true;
    failure = null;
    try {
      await keep();
      way();
    } catch (err) {
      failure = { message: whyNot(err), field: err instanceof ApiError ? err.field : null };
      await tick();
      alertBox?.scrollIntoView({ block: "start" });
    } finally {
      isSaving = false;
    }
  }

  // The phone's own back gesture cannot be held, so it keeps the changes on
  // its way out, ahead of the list being read again.
  onDestroy(beforeBack(keepOnTheWayOut));

  /** Counts what is on screen as kept: it was accepted or discarded. */
  function settle() {
    kept = JSON.stringify(draft());
    photo = null;
    if (loaded) unkept.delete(loaded.id);
  }

  function leave() {
    if (following === null) back();
    else replace(`/import/${following}`);
  }

  function fill(recipe: RecipeDraft) {
    title = recipe.title;
    description = recipe.description;
    servings = recipe.servings;
    servingsMax = recipe.servings_max;
    servingLabel = recipe.serving_label ?? "";
    tags = recipe.tags.join(", ");
    macros = { calories: recipe.calories, protein_g: recipe.protein_g, carbs_g: recipe.carbs_g, fat_g: recipe.fat_g };
    favourite = recipe.favourite;
    groups = recipe.groups.map((g) => ({
      key: keys++,
      name: g.name,
      rows: g.ingredients.map((line) => ({ ...line, key: keys++, isOpen: false })),
    }));
    steps = recipe.steps.length ? recipe.steps.map((text) => ({ key: keys++, text })) : [{ key: keys++, text: "" }];
    tips = recipe.tips.map((tip) => ({ ...tip, key: keys++ }));
    videos = recipe.videos.map((v) => ({ key: keys++, url: v.url }));
  }

  async function load() {
    if (id === null) return;
    failedLoad = null;
    try {
      if (isReview) {
        const [found, { waiting }] = await Promise.all([fetchReview(id), fetchImports()]);
        review = found;
        queue = waiting.map((w) => w.id);
        loaded = found.recipe;
        fill(found.recipe);
        kept = JSON.stringify(draft());
        const held = unkept.get(id);
        if (held) {
          fill(held.draft);
          photo = held.photo;
          preview = photo && URL.createObjectURL(photo);
        }
      } else {
        loaded = await fetchRecipe(id);
        fill(loaded);
      }
    } catch (err) {
      failedLoad = err instanceof ApiError ? err.message : "Something went wrong reading this recipe.";
    }
  }

  $effect(() => {
    void load();
  });

  $effect(() => {
    const url = preview;
    return () => {
      if (url) URL.revokeObjectURL(url);
    };
  });

  async function choosePhoto(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    photoTrouble = null;
    try {
      photo = await shrink(file);
      preview = URL.createObjectURL(photo);
    } catch {
      photoTrouble = "That photo could not be read. Try a JPEG or PNG.";
    }
  }

  /** Adds `item` to `list` and, once its row is drawn, focuses its field
   *  `<field>-<key>`. */
  async function append<T extends { key: number }>(list: T[], item: NoInfer<T>, field: string) {
    list.push(item);
    await tick();
    document.getElementById(`${field}-${item.key}`)?.focus();
  }

  function draft(): RecipeDraft {
    return {
      title,
      description,
      servings,
      servings_max: servingsMax,
      serving_label: servingLabel.trim() || null,
      ...macros,
      favourite,
      tags: tags.split(",").map((tag) => tag.trim()),
      groups: groups.map((g) => ({
        name: g.name,
        ingredients: g.rows.map((r) => ({
          quantity: r.quantity,
          quantity_max: r.quantity_max,
          unit: r.unit,
          name: r.name,
          preparation: r.preparation,
          note: r.note,
          optional: r.optional,
          source_text: r.source_text,
        })),
      })),
      steps: steps.map((s) => s.text),
      tips: tips.map((t) => ({ kind: t.kind, text: t.text })),
      videos: videos.map((v) => ({ url: v.url })),
    };
  }

  async function discard() {
    if (id === null || isSaving) return;
    isSaving = true;
    failure = null;
    try {
      await deleteRecipe(id);
      settle();
      leave();
    } catch (err) {
      failure = { message: err instanceof ApiError ? err.message : "Something went wrong discarding it.", field: null };
      await tick();
      alertBox?.scrollIntoView({ block: "start" });
    } finally {
      isDiscarding = false;
      isSaving = false;
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (isSaving || !isReady || unlinked > 0) return;
    isSaving = true;
    failure = null;
    let saved: Recipe;
    try {
      if (id === null) saved = await createRecipe(draft());
      else saved = await (isReview ? acceptRecipe : saveRecipe)(id, draft());
    } catch (err) {
      const message = err instanceof ApiError ? err.message : "Something went wrong saving this recipe.";
      failure = { message: `${message} Nothing was saved.`, field: err instanceof ApiError ? err.field : null };
      isSaving = false;
      await tick();
      alertBox?.scrollIntoView({ block: "start" });
      return;
    }
    // The recipe is kept before its photo is sent, so a photo that fails
    // never costs what was typed; its page says so and tries again.
    if (photo) {
      try {
        await uploadPhoto(saved.id, photo);
      } catch (err) {
        unsent.recipe = saved.id;
        unsent.photo = photo;
        unsent.why = err instanceof ApiError ? err.message : "Something went wrong sending the photo.";
      }
    }
    isSaving = false;
    if (isReview) {
      settle();
      leave();
    } else if (id === null) replace(`/recipes/${saved.id}`);
    else back();
  }

  // What each line links to in the catalogue, by the line's row; a row with
  // no answer yet, or no name, has none.
  let links = $state<Record<number, Link | null>>({});
  let linking = $state<{ line: string; mode: "link" | "create" } | null>(null);

  let asked = 0;
  async function findLinks() {
    const rows = groups.flatMap((g) => g.rows).filter((r) => r.name.trim());
    const lines: Line[] = rows.map((r) => ({ name: r.name, unit: r.unit, quantity: r.quantity, quantity_max: r.quantity_max }));
    const turn = ++asked;
    // A failure leaves the last answer: the links are only a help here, and
    // saving works them out again.
    const found = lines.length ? await matchLines(lines).catch(() => null) : [];
    if (found && turn === asked) links = Object.fromEntries(rows.map((r, n) => [r.key, found[n] ?? null]));
  }

  // Asked again shortly after a line changes, not at every key.
  $effect(() => {
    JSON.stringify(groups.map((g) => g.rows.map((r) => [r.name, r.unit, r.quantity, r.quantity_max])));
    const timer = setTimeout(() => void findLinks(), 250);
    return () => clearTimeout(timer);
  });

  // Only a waiting recipe has to have every line linked.
  let unlinked = $derived(
    isReview ? groups.flatMap((g) => g.rows).filter((r) => r.name.trim() && links[r.key] === null).length : 0,
  );

  const isWrong = (field: string) => failure?.field === field;
  let shownPhoto = $derived(preview ?? (loaded?.photo ? `/photos/${loaded.photo.file}` : null));
  let isReady = $derived(id === null || loaded !== null);
</script>

<div class="screen">
  <header>
    <div class="bar">
      {#if isReview}
        <button type="button" class="ui-icon" aria-label="Back" onclick={() => keepThen(back)}><Icon name="back" size={22} /></button>
        <h1>{at >= 0 ? `Review ${at + 1} of ${queue.length}` : "Review"}</h1>
        <button type="button" class="ui-icon" aria-label="Next recipe" disabled={queue.length < 2} onclick={() => keepThen(leave)}>
          <Icon name="next" size={22} />
        </button>
      {:else}
        <button type="button" class="cancel" onclick={back}>Cancel</button>
        <h1>{id === null ? "New recipe" : "Edit recipe"}</h1>
        <button type="submit" form="recipe-form" class="save" disabled={isSaving || !isReady}>
          {isSaving ? "Saving…" : "Save"}
        </button>
      {/if}
    </div>
  </header>

  <div class="scroll">
    {#if failedLoad !== null}
      <div class="column">
        <div class="failure" role="alert">{failedLoad}</div>
        <button type="button" class="ghost" onclick={load}>Try again</button>
      </div>
    {:else if !isReady}
      <div class="column"><p class="loading" role="status">Loading recipe…</p></div>
    {:else}
      <form id="recipe-form" class="column" class:review={isReview} novalidate onsubmit={save}>
        {#if failure}
          <div class="failure" role="alert" bind:this={alertBox}>{failure.message}</div>
        {/if}
        {#if unlinked > 0}
          <p class="failure must">Link or create {unlinked === 1 ? "1 ingredient" : `${unlinked} ingredients`} before accepting.</p>
        {/if}
        {#if review?.duplicate_of}
          <p class="failure must">It looks the same as {review.duplicate_of}.</p>
        {/if}

        <div class="beside">
        <div class="photo-field">
          <label class="photo" class:chosen={shownPhoto !== null}>
            <input class="hidden" type="file" accept="image/*" onchange={choosePhoto} />
            {#if shownPhoto}
              <img src={shownPhoto} alt="" />
              <span class="change">Change the photo</span>
            {:else}
              <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 8h3l2-3h6l2 3h3v11H4z" /><circle
                  cx="12" cy="13" r="3.5" /></svg>
              <span>Add a photo</span>
            {/if}
          </label>
          {#if photoTrouble}<p class="trouble" role="alert">{photoTrouble}</p>{/if}
        </div>

        {#if review}
          <section class="page-text" aria-label="The book's page">
            <h2 class="ui-section">{review.book}, page {review.page}</h2>
            <p>{pageText(review.page_text)}</p>
          </section>
        {/if}
        </div>

        <div class="fields">
          <label class="field">
            <span class="label" class:wrong={isWrong("title")}>Title</span>
            <input type="text" bind:value={title} aria-invalid={isWrong("title")} />
          </label>
          <label class="field">
            <span class="label">Description</span>
            <textarea rows="2" bind:value={description}></textarea>
          </label>
          <div class="three">
            <label class="field">
              <span class="label" class:wrong={isWrong("servings")}>Servings</span>
              <input type="number" inputmode="numeric" min="1" step="1" bind:value={servings}
                aria-invalid={isWrong("servings")} />
            </label>
            <label class="field">
              <span class="label" class:wrong={isWrong("servings_max")}>To</span>
              <input type="number" inputmode="numeric" min="1" step="1" placeholder="–" bind:value={servingsMax}
                aria-invalid={isWrong("servings_max")} />
            </label>
            <label class="field">
              <span class="label">Counted as</span>
              <input type="text" placeholder="servings" bind:value={servingLabel} />
            </label>
          </div>
          <label class="field">
            <span class="label">Tags, separated by commas</span>
            <input type="text" autocapitalize="none" bind:value={tags} />
          </label>
        </div>

        <fieldset>
          <legend class="h">Per serving <span class="aside">optional</span></legend>
          <div class="four">
            {#each MACROS as macro (macro.field)}
              <label class="field">
                <span class="label" class:wrong={isWrong(macro.field)}>{macro.label}</span>
                <input type="number" inputmode="decimal" min="0" step="any" bind:value={macros[macro.field]}
                  aria-invalid={isWrong(macro.field)} />
              </label>
            {/each}
          </div>
        </fieldset>

        <section class="part">
          <h2 class="h" class:wrong={isWrong("ingredients")}>Ingredients</h2>
          {#each groups as group, g (group.key)}
            <div class="group">
              <label class="field">
                <span class="label">Group name</span>
                <input id="group-{group.key}" class="inset" type="text" placeholder="None" bind:value={group.name} />
              </label>
              {#each group.rows as row, r (row.key)}
                <div class="ingredient" oninput={() => (row.source_text = "")}>
                  <div class="line">
                    <input id="quantity-{row.key}" class="inset quantity" type="number" inputmode="decimal" min="0"
                      step="any" aria-label="Quantity" bind:value={row.quantity} />
                    <input class="inset unit" type="text" autocapitalize="none" aria-label="Unit" bind:value={row.unit} />
                    <input class="inset name" type="text" aria-label="Ingredient" bind:value={row.name}
                      aria-invalid={isWrong("ingredients") && g === 0 && r === 0} />
                    <button type="button" class="x" aria-label="Remove {row.name.trim() || 'ingredient'}"
                      onclick={() => group.rows.splice(r, 1)}>×</button>
                  </div>
                  {#if row.name.trim() && row.key in links}
                    {@const link = links[row.key]}
                    <div class="link" class:loose={!link || (link.base_amount === null && row.quantity !== null)}>
                      <Icon name="link" size={14} />
                      {#if !link}
                        <span>Not linked</span>
                        <button type="button" class="ui-btn small" aria-label="Link {row.name.trim()}"
                          onclick={() => (linking = { line: row.name, mode: "link" })}>Link</button>
                        <button type="button" class="ui-btn small" aria-label="Create {row.name.trim()}"
                          onclick={() => (linking = { line: row.name, mode: "create" })}>Create</button>
                      {:else if link.base_amount !== null}
                        <span>{link.name} · {amountText(link.base_amount, link.base_unit)}</span>
                      {:else if row.quantity !== null}
                        <span>{link.name} · no weight for {row.unit.trim() ? `"${row.unit.trim()}"` : "one"}</span>
                      {:else}
                        <span>{link.name}</span>
                      {/if}
                    </div>
                  {/if}
                  <button type="button" class="more" aria-expanded={row.isOpen} aria-controls="more-{row.key}"
                    onclick={() => (row.isOpen = !row.isOpen)}>
                    {row.isOpen ? "Less" : "More: up to, preparation, note"}
                  </button>
                  {#if row.isOpen}
                    <div class="extra" id="more-{row.key}">
                      <label class="field">
                        <span class="label">Up to</span>
                        <input type="number" inputmode="decimal" min="0" step="any" bind:value={row.quantity_max} />
                      </label>
                      <label class="field">
                        <span class="label">Preparation</span>
                        <input type="text" placeholder="diced" bind:value={row.preparation} />
                      </label>
                      <label class="field wide">
                        <span class="label">Note</span>
                        <input type="text" placeholder="or maple syrup" bind:value={row.note} />
                      </label>
                      <label class="check wide">
                        <input type="checkbox" bind:checked={row.optional} />
                        Optional
                      </label>
                    </div>
                  {/if}
                </div>
              {/each}
              <button type="button" class="add" onclick={() => void append(group.rows, blankRow(), "quantity")}>+ Add ingredient</button>
            </div>
          {/each}
          <button type="button" class="add" onclick={() => void append(groups, { key: keys++, name: "", rows: [blankRow()] }, "group")}>+ Add group</button>
        </section>

        <section class="part">
          <h2 class="h">Steps</h2>
          {#each steps as step, n (step.key)}
            <div class="row">
              <span class="number" aria-hidden="true">{n + 1}</span>
              <textarea id="step-{step.key}" rows="2" aria-label="Step {n + 1}" bind:value={step.text}></textarea>
              <button type="button" class="x" aria-label="Remove step {n + 1}" onclick={() => steps.splice(n, 1)}>×</button>
            </div>
          {/each}
          <button type="button" class="add" onclick={() => void append(steps, { key: keys++, text: "" }, "step")}>+ Add step</button>
        </section>

        <section class="part">
          <h2 class="h">Tips and cooking notes</h2>
          {#each tips as tip, n (tip.key)}
            <div class="tip">
              <div class="kinds" role="group" aria-label="Kind of tip {n + 1}">
                <button type="button" class="kind" aria-pressed={tip.kind === "tip"} onclick={() => (tip.kind = "tip")}>Tip</button>
                <button type="button" class="kind" aria-pressed={tip.kind === "cooking_note"}
                  onclick={() => (tip.kind = "cooking_note")}>Cooking note</button>
              </div>
              <div class="row">
                <textarea id="tip-{tip.key}" rows="2" aria-label="Tip {n + 1}" bind:value={tip.text}></textarea>
                <button type="button" class="x" aria-label="Remove tip {n + 1}" onclick={() => tips.splice(n, 1)}>×</button>
              </div>
            </div>
          {/each}
          <button type="button" class="add" onclick={() => void append(tips, { key: keys++, kind: "tip", text: "" }, "tip")}>+ Add tip</button>
        </section>

        <section class="part">
          <h2 class="h" class:wrong={isWrong("videos")}>Videos</h2>
          {#each videos as video, n (video.key)}
            <div class="row">
              <input id="video-{video.key}" type="url" inputmode="url" autocapitalize="none" aria-label="Video link {n + 1}"
                bind:value={video.url}
                aria-invalid={isWrong("videos") && video.url.trim() !== "" && !!failure?.message.includes(video.url.trim())} />
              <button type="button" class="x" aria-label="Remove video link {n + 1}" onclick={() => videos.splice(n, 1)}>×</button>
            </div>
          {/each}
          <span class="hint">YouTube, TikTok or Instagram links.</span>
          <button type="button" class="add" onclick={() => void append(videos, { key: keys++, url: "" }, "video")}>+ Add video link</button>
        </section>

        {#if isReview}
          <div class="ui-row">
            <button type="button" class="ui-btn danger" onclick={() => (isDiscarding = true)}>Discard</button>
            <button type="submit" class="save-all ui-grow" disabled={isSaving || unlinked > 0}>
              {isSaving ? "Saving…" : "Accept"}
            </button>
          </div>
        {:else}
          <button type="submit" class="save-all" disabled={isSaving}>{isSaving ? "Saving…" : "Save recipe"}</button>
        {/if}
      </form>
    {/if}
  </div>
</div>

{#if isDiscarding}
  <Sheet title="Discard this recipe?" onclose={() => (isDiscarding = false)}>
    <p class="ui-note">{title} does not join the library. Importing the book again does not bring it back.</p>
    <button type="button" class="ui-btn danger big" disabled={isSaving} onclick={discard}>Discard</button>
    <button type="button" class="ui-btn big" onclick={() => (isDiscarding = false)}>Keep it</button>
  </Sheet>
{/if}
{#if linking}
  <LinkSheet line={linking.line} mode={linking.mode} onclose={() => (linking = null)}
    onlinked={() => {
      linking = null;
      void findLinks();
    }} />
{/if}

<style>
  .screen {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  header {
    flex: none;
    padding: max(12px, calc(var(--safe-top) + 6px)) 8px 8px;
    border-bottom: 1px solid var(--bg-high);
  }
  .bar {
    max-width: var(--column);
    margin: 0 auto;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .cancel {
    min-height: 44px;
    padding: 0 12px;
    border: 0;
    background: none;
    color: var(--fg-strong);
    font-size: 16px;
    cursor: pointer;
  }
  h1 {
    margin: 0;
    font-size: 17px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  .save {
    min-height: 44px;
    padding: 0 18px;
    border: 0;
    border-radius: 22px;
    background: var(--green);
    color: var(--on-accent);
    font-size: 16px;
    font-weight: 600;
    cursor: pointer;
  }
  .save:disabled,
  .save-all:disabled {
    background: var(--bg-high);
    color: var(--muted);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .column {
    max-width: var(--column);
    margin: 0 auto;
    padding: 16px 16px calc(24px + var(--safe-bottom));
    display: flex;
    flex-direction: column;
    gap: 26px;
  }
  .loading {
    margin: 0;
    font-size: 15px;
    color: var(--muted);
  }
  .failure {
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--red-bg);
    color: var(--fg-strong);
    font-size: 15px;
    line-height: 1.5;
    scroll-margin-top: 16px;
  }
  .ghost {
    align-self: flex-start;
    min-height: 44px;
    padding: 0 20px;
    border-radius: 22px;
    border: 1px solid var(--line-strong);
    background: var(--bg-high);
    color: var(--fg-strong);
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
  }
  .must {
    margin: 0;
  }
  .beside {
    display: flex;
    flex-direction: column;
    gap: inherit;
  }
  .page-text {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .page-text p {
    margin: 0;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--bg-raised);
    font-size: 14px;
    line-height: 1.45;
    white-space: pre-line;
  }
  /* On a wide screen the book's page stays beside the form it is checked
     against. */
  @media (min-width: 1000px) {
    .review {
      max-width: 1032px;
      display: grid;
      grid-template-columns: 380px minmax(0, 1fr);
      column-gap: 32px;
      align-items: start;
    }
    .review > :global(*) {
      grid-column: 2;
    }
    .review > .beside {
      grid-column: 1;
      grid-row: 1 / span 20;
      position: sticky;
      top: 16px;
      max-height: calc(100vh - 100px);
      overflow-y: auto;
    }
  }
  .photo-field {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .photo {
    position: relative;
    height: 180px;
    border-radius: 14px;
    border: 1px dashed var(--line-strong);
    background: var(--bg-raised);
    color: var(--muted);
    font-size: 15px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    overflow: hidden;
    cursor: pointer;
  }
  .photo.chosen {
    border-style: solid;
  }
  .photo:focus-within {
    outline: 2px solid var(--blue);
    outline-offset: 2px;
  }
  .photo img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .change {
    position: absolute;
    right: 10px;
    bottom: 10px;
    padding: 6px 12px;
    border-radius: 16px;
    background: rgb(29 32 33 / 0.7);
    color: var(--fg-strong);
    font-size: 14px;
    font-weight: 600;
  }
  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    overflow: hidden;
  }
  .trouble {
    margin: 0;
    font-size: 14px;
    color: var(--red);
  }
  .fields {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .label {
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  .wrong {
    color: var(--red);
  }
  input[type="text"],
  input[type="number"],
  input[type="url"],
  textarea {
    width: 100%;
    min-height: 44px;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--bg-raised);
    color: var(--fg-strong);
    font: inherit;
    font-size: 16px;
    line-height: 1.4;
  }
  /* A number is typed on the phone's keypad; the desktop's spinner arrows
     only crowd the narrow fields. */
  input[type="number"] {
    appearance: textfield;
  }
  input[type="number"]::-webkit-inner-spin-button,
  input[type="number"]::-webkit-outer-spin-button {
    appearance: none;
    margin: 0;
  }
  input::placeholder,
  textarea::placeholder {
    color: var(--muted);
  }
  textarea {
    resize: vertical;
  }
  input[aria-invalid="true"] {
    border-color: var(--red);
  }
  .three {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .four {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }
  legend {
    padding: 0;
    margin-bottom: 10px;
  }
  .h {
    margin: 0;
    font-size: 18px;
    font-weight: 700;
    color: var(--fg-strong);
  }
  .h.wrong {
    color: var(--red);
  }
  .aside {
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  .part {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .group {
    padding: 12px;
    border-radius: 14px;
    background: var(--bg-raised);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .group input.inset {
    background: var(--bg);
  }
  .ingredient {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .line {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .line .quantity {
    flex: none;
    width: 64px;
  }
  .line .unit {
    flex: none;
    width: 80px;
  }
  .name {
    flex: 1;
    min-width: 0;
  }
  .x {
    flex: none;
    width: 44px;
    height: 44px;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--muted);
    font-size: 20px;
    cursor: pointer;
  }
  .more {
    align-self: flex-start;
    min-height: 36px;
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--muted);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
  .link {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    padding-left: 4px;
    font-size: 14px;
    font-weight: 600;
    color: var(--muted);
  }
  .link > :global(svg) {
    color: var(--green);
  }
  .loose,
  .loose > :global(svg) {
    color: var(--yellow);
  }
  .extra {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    padding: 10px;
    border-radius: 10px;
    background: var(--bg);
  }
  .extra input[type="text"],
  .extra input[type="number"] {
    background: var(--bg-raised);
  }
  .wide {
    grid-column: span 2;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    font-size: 15px;
  }
  .check input {
    width: 22px;
    height: 22px;
    accent-color: var(--green);
  }
  .add {
    align-self: flex-start;
    min-height: 44px;
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--green);
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .number {
    flex: none;
    width: 28px;
    height: 44px;
    display: flex;
    align-items: center;
    color: var(--green);
    font-weight: 700;
  }
  .tip {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .kinds {
    display: flex;
    gap: 6px;
  }
  .kind {
    min-height: 36px;
    padding: 0 14px;
    border-radius: 18px;
    border: 1px solid var(--line-strong);
    background: none;
    color: var(--fg);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
  .kind[aria-pressed="true"] {
    border-color: var(--green);
    background: var(--green);
    color: var(--on-accent);
  }
  .hint {
    font-size: 13px;
    color: var(--muted);
  }
  .save-all {
    min-height: 52px;
    border: 0;
    border-radius: 26px;
    background: var(--green);
    color: var(--on-accent);
    font-size: 17px;
    font-weight: 700;
    cursor: pointer;
  }
</style>
