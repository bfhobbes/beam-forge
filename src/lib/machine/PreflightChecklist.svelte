<script lang="ts">
  import type { Snippet } from "svelte";
  import { CircleCheck, OctagonX, TriangleAlert } from "@lucide/svelte";
  import { preflightPrefs as prefs, type ChecklistItem } from "./preflight.svelte.js";

  /**
   * The pre-run checklist's body, shared by the design's job dialog and
   * "Run file…": one line per check, then the checklist preferences.
   */
  let {
    items,
    askFramed = false,
    action,
  }: {
    items: readonly ChecklistItem[];
    /** Offer the "Ask whether the job was framed" preference. */
    askFramed?: boolean;
    /** Shown under an item's detail, e.g. a "Frame now" button. */
    action?: Snippet<[ChecklistItem]>;
  } = $props();
</script>

<ul aria-label="Pre-run checks" class="space-y-2 text-sm">
  {#each items as item (item.id)}
    <li class="flex items-start gap-2">
      {#if item.level === "pass"}
        <CircleCheck class="mt-0.5 size-4 shrink-0 text-muted-foreground" aria-label="Passed" />
      {:else if item.level === "warn"}
        <TriangleAlert
          class="mt-0.5 size-4 shrink-0 text-amber-600 dark:text-amber-400"
          aria-label="Warning"
        />
      {:else}
        <OctagonX class="mt-0.5 size-4 shrink-0 text-destructive" aria-label="Blocks the job" />
      {/if}
      <div class="min-w-0 space-y-1">
        <p class={item.level === "pass" ? "text-muted-foreground" : "font-medium"}>
          {item.title}
        </p>
        {#if item.detail}
          <p class="text-xs text-muted-foreground">{item.detail}</p>
        {/if}
        {@render action?.(item)}
      </div>
    </li>
  {/each}
</ul>

<div class="space-y-1 text-xs text-muted-foreground">
  <label class="flex items-center gap-2">
    <input
      type="checkbox"
      class="size-3.5 accent-primary"
      checked={prefs.alwaysShow}
      onchange={(event) => prefs.setAlwaysShow(event.currentTarget.checked)}
    />
    Show this checklist even when everything passes
  </label>
  {#if askFramed}
    <label class="flex items-center gap-2">
      <input
        type="checkbox"
        class="size-3.5 accent-primary"
        checked={prefs.askFramed}
        onchange={(event) => prefs.setAskFramed(event.currentTarget.checked)}
      />
      Ask whether the job was framed
    </label>
  {/if}
</div>
