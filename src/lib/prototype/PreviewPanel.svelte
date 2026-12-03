<script lang="ts">
  // PROTOTYPE (#67): Preview mode's right panel: estimate by layer, bounds,
  // placement, the preflight checklist, then Frame / Run / Export.
  import { CircleCheck, FileDown, Frame, Play, TriangleAlert } from "@lucide/svelte";
  import { selectionBounds } from "#lib/canvas/arrange.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import { toolpathPreview as preview } from "#lib/toolpath/preview.svelte.js";
  import { clock, fakeJob, workspace } from "./modes.svelte.js";

  let { project }: { project: string } = $props();
  const estimate = $derived(preview.toolpath?.estimate ?? null);
  const bounds = $derived(
    selectionBounds(
      editor.doc,
      editor.doc.objects.map((o) => o.id),
    ),
  );
  const bed = $derived(machineSettings.bed);
  const inside = $derived(
    !bounds ||
      (bounds.minX >= 0 &&
        bounds.minY >= 0 &&
        bounds.maxX <= bed.width &&
        bounds.maxY <= bed.height),
  );
  const layer = (id: string) => editor.doc.layers.find((l) => l.id === id);
  const checks = $derived([
    { ok: inside, title: inside ? "Inside the bed" : "Part of the job is off the bed" },
    { ok: true, title: "Laser mode on ($32=1)" },
    { ok: false, title: "Not framed since the last change" },
    { ok: true, title: "Air assist on for Line layers" },
  ]);
</script>

<aside
  aria-label="Job preview"
  class="flex h-full flex-col gap-4 overflow-auto bg-background p-3 text-sm"
>
  <section class="space-y-1.5">
    <h2 class="font-medium">Estimate</h2>
    {#if estimate}
      <p class="text-2xl font-semibold tabular-nums">~{clock(estimate.seconds)}</p>
      <ul class="space-y-1 text-xs">
        {#each estimate.layers as l (l.layerId)}
          <li class="flex items-center gap-2">
            <span class="size-2.5 rounded-sm" style:background-color={layer(l.layerId)?.color}
            ></span>
            <span class="flex-1 truncate">{layer(l.layerId)?.name ?? l.layerId}</span>
            <span class="text-muted-foreground tabular-nums">{clock(l.seconds)}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="text-xs text-muted-foreground">{preview.problem || "Planning…"}</p>
    {/if}
  </section>

  <section class="space-y-1">
    <h2 class="font-medium">Bounds</h2>
    {#if bounds}
      <p class="text-xs tabular-nums">
        {(bounds.maxX - bounds.minX).toFixed(1)} × {(bounds.maxY - bounds.minY).toFixed(1)} mm at X {bounds.minX.toFixed(
          1,
        )} Y {bounds.minY.toFixed(1)}
      </p>
    {/if}
    <p class="text-xs text-muted-foreground">Bed {bed.width} × {bed.height} mm</p>
  </section>

  <section class="space-y-1">
    <h2 class="font-medium">Start from</h2>
    <select class="h-8 w-full rounded-md border bg-background px-2 text-xs">
      <option>Absolute coordinates</option>
      <option>Current position</option>
      <option>User origin</option>
    </select>
  </section>

  <section class="space-y-1.5">
    <h2 class="font-medium">Before you run</h2>
    <ul class="space-y-1 text-xs">
      {#each checks as c (c.title)}
        <li class="flex items-center gap-1.5">
          {#if c.ok}<CircleCheck class="size-3.5 text-green-600" />{:else}<TriangleAlert
              class="size-3.5 text-amber-500"
            />{/if}
          {c.title}
        </li>
      {/each}
    </ul>
  </section>

  <div class="mt-auto flex flex-col gap-1.5">
    <Button
      disabled={fakeJob.active}
      onclick={() => {
        fakeJob.start(project, preview.toolpath!);
        if (workspace.autoSwitch) workspace.go("machine");
      }}><Play />Run job</Button
    >
    <div class="flex gap-1.5">
      <Button variant="outline" class="flex-1"><Frame />Frame</Button>
      <Button variant="outline" class="flex-1"><FileDown />Export GCode…</Button>
    </div>
    <p class="text-[11px] text-muted-foreground">Prototype: checks and times are made up.</p>
  </div>
</aside>
