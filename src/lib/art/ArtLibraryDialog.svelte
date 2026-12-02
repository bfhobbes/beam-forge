<script lang="ts">
  import { untrack } from "svelte";
  import type { ArtTarget } from "#lib/bindings/art/ArtTarget.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { artDialog } from "./dialog.svelte.js";
  import { artLibrary } from "./library.svelte.js";

  /**
   * Adds SVG/DXF files or a folder to a user art library, or saves the
   * selection as a new item ("save" mode). Either goes into an existing
   * user library or a new one named here.
   */
  const NEW = "";
  const selectClass =
    "h-8 min-w-0 rounded-lg border border-input bg-background px-2 text-sm disabled:opacity-50";

  let library = $state(NEW);
  let libraryName = $state("");
  let name = $state("");
  let category = $state("");
  let problem = $state("");

  const mode = $derived(artDialog.mode);
  const open = $derived(mode !== null);

  // Each opening starts afresh, in the library used last if it still exists.
  $effect(() => {
    if (!open) return;
    untrack(() => {
      const users = artLibrary.userLibraries;
      if (!users.some((other) => other.id === library)) library = users[0]?.id ?? NEW;
      libraryName = "";
      name = "";
      category = "";
      problem = "";
    });
  });

  function target(): ArtTarget | null {
    if (library !== NEW) return { kind: "existing", id: library };
    if (!libraryName.trim()) {
      problem = "Name the new library";
      return null;
    }
    return { kind: "new", name: libraryName.trim() };
  }

  async function add(folder: boolean) {
    problem = "";
    const chosen = target();
    if (!chosen) return;
    const id = await artLibrary.add(chosen, folder);
    if (id) {
      library = id; // the next add goes to the same library
      artDialog.close();
    } else if (artLibrary.notice?.kind === "error") problem = artLibrary.notice.text;
  }

  async function importLightBurn() {
    problem = "";
    if (await artLibrary.importLightBurn()) artDialog.close();
    else if (artLibrary.notice?.kind === "error") problem = artLibrary.notice.text;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    problem = "";
    if (mode !== "save") return;
    if (!name.trim()) {
      problem = "Name the item";
      return;
    }
    const chosen = target();
    if (!chosen) return;
    const id = await artLibrary.saveSelection(chosen, name.trim(), category.trim());
    if (id) {
      library = id;
      artDialog.close();
    } else if (artLibrary.notice?.kind === "error") problem = artLibrary.notice.text;
  }
</script>

<Dialog.Root bind:open={() => open, (next) => !next && artDialog.close()}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{mode === "save" ? "Save selection to art library" : "Add art"}</Dialog.Title>
      <Dialog.Description>
        {mode === "save"
          ? "Keeps the selected objects' outlines to place again later."
          : "Copies SVG or DXF files into an art library, named after each file and filed by folder."}
      </Dialog.Description>
    </Dialog.Header>
    <form class="flex flex-col gap-3" onsubmit={save}>
      {#if mode === "save"}
        <label class="flex flex-col gap-1 text-sm">
          Name
          <Input bind:value={name} placeholder="Logo" autocomplete="off" />
        </label>
        <label class="flex flex-col gap-1 text-sm">
          Category (optional)
          <Input bind:value={category} placeholder="Logos" autocomplete="off" />
        </label>
      {/if}
      <label class="flex flex-col gap-1 text-sm">
        Library
        <select class={selectClass} bind:value={library}>
          {#each artLibrary.userLibraries as option (option.id)}
            <option value={option.id}>{option.name}</option>
          {/each}
          <option value={NEW}>New library…</option>
        </select>
      </label>
      {#if library === NEW}
        <label class="flex flex-col gap-1 text-sm">
          New library name
          <Input bind:value={libraryName} placeholder="My art" autocomplete="off" />
        </label>
      {/if}
      {#if problem}<p role="alert" class="text-sm text-destructive">{problem}</p>{/if}
      {#if mode === "add"}
        <div class="flex items-center gap-2 border-t pt-3 text-sm text-muted-foreground">
          <p class="min-w-0 flex-1">
            LightBurn art libraries (.lbart) import as their own library.
          </p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={artLibrary.busy}
            onclick={importLightBurn}
          >
            Import LightBurn…
          </Button>
        </div>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => artDialog.close()}>Cancel</Button>
        {#if mode === "save"}
          <Button type="submit" disabled={artLibrary.busy}>
            {artLibrary.busy ? "Saving…" : "Save"}
          </Button>
        {:else}
          <Button
            type="button"
            variant="outline"
            disabled={artLibrary.busy}
            onclick={() => add(true)}
          >
            Add folder…
          </Button>
          <Button type="button" disabled={artLibrary.busy} onclick={() => add(false)}>
            Add files…
          </Button>
        {/if}
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
