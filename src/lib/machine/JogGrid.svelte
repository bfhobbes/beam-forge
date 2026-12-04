<script lang="ts">
  import { onDestroy, type Snippet } from "svelte";
  import {
    ArrowDown,
    ArrowDownLeft,
    ArrowDownRight,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowUpLeft,
    ArrowUpRight,
    LocateFixed,
  } from "@lucide/svelte";
  import type { JogDirection } from "#lib/bindings/JogDirection.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ToggleGroup from "#lib/components/ui/toggle-group/index.js";
  import { JOG_PAD, JOG_STEPS, machineControl as control } from "./control.svelte.js";

  /**
   * The 8-way jog grid (Go to work origin in the middle) and the step sizes,
   * shared by the Machine jog pad and the mode bar's jog popover so hold,
   * release and cancel behave the same. Unmounting it stops a held jog.
   */
  let { children }: { children?: Snippet } = $props();

  const icons = [
    ArrowUpLeft,
    ArrowUp,
    ArrowUpRight,
    ArrowLeft,
    ArrowRight,
    ArrowDownLeft,
    ArrowDown,
    ArrowDownRight,
  ];
  const pad = JOG_PAD.map((arrow, index) => ({ ...arrow, icon: icons[index] }));
  // The origin button sits in the middle of the 3×3 grid.
  const top = pad.slice(0, 4);
  const bottom = pad.slice(4);

  const holding = (arrow: JogDirection) =>
    control.holding?.x === arrow.x && control.holding?.y === arrow.y;

  // A held jog stops if the machine can no longer jog (an alarm, a
  // disconnect) or the grid goes away, even if the release never arrives.
  $effect(() => {
    if (control.holding && !control.canJog) control.cancel();
  });
  onDestroy(() => control.cancel());

  function onpointerdown(event: PointerEvent, arrow: JogDirection) {
    if (event.button !== 0) return;
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
    control.press(arrow);
  }

  function onkeydown(event: KeyboardEvent, arrow: JogDirection) {
    if ((event.key === "Enter" || event.key === " ") && !event.repeat) {
      event.preventDefault();
      void control.jog(arrow);
    }
  }
</script>

<!-- Releases bubble here from the captured button; one outside it, or lost to a
     disabled button, still stops the jog. -->
<svelte:window onblur={() => control.cancel()} onpointerup={() => control.release()} />

{#snippet arrowButton(arrow: (typeof pad)[number])}
  <Button
    variant={holding(arrow) ? "default" : "outline"}
    size="icon"
    class="size-9 touch-none"
    aria-label={arrow.label}
    title="{arrow.label}: click to jog {control.step} mm, hold to keep moving"
    disabled={!control.canJog && !holding(arrow)}
    onpointerdown={(event: PointerEvent) => onpointerdown(event, arrow)}
    onpointercancel={() => control.cancel()}
    onkeydown={(event: KeyboardEvent) => onkeydown(event, arrow)}
  >
    <arrow.icon />
  </Button>
{/snippet}

<div class="flex gap-3">
  <div class="grid shrink-0 grid-cols-3 gap-1">
    {#each top as arrow (arrow.label)}
      {@render arrowButton(arrow)}
    {/each}
    <Button
      variant="outline"
      size="icon"
      class="size-9"
      aria-label="Go to work origin"
      title="Go to work origin (X0 Y0)"
      disabled={!control.idle}
      onclick={() => control.goToOrigin()}
    >
      <LocateFixed />
    </Button>
    {#each bottom as arrow (arrow.label)}
      {@render arrowButton(arrow)}
    {/each}
  </div>

  <div class="min-w-0 flex-1 space-y-2">
    <ToggleGroup.Root
      type="single"
      variant="outline"
      size="sm"
      class="w-full"
      aria-label="Jog step"
      bind:value={() => String(control.step), (step) => step && control.setStep(Number(step))}
    >
      {#each JOG_STEPS as step (step)}
        <ToggleGroup.Item value={String(step)} class="flex-1 px-1 tabular-nums">
          {step}
        </ToggleGroup.Item>
      {/each}
    </ToggleGroup.Root>
    <p class="text-xs text-muted-foreground">Step, mm</p>
    {@render children?.()}
  </div>
</div>
