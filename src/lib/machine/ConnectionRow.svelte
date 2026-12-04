<script lang="ts">
  import { Plug, RefreshCw, Unplug } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { machine } from "./connection.svelte.js";

  /**
   * The port picker, status dot and Connect / Disconnect, over the one app-wide
   * {@link machine} connection. Shared by Machine's connection panel and
   * Prepare's machine section, so connecting in either shows in both.
   */

  const busy = $derived(machine.state.status === "connecting");
  const locked = $derived(machine.state.status !== "disconnected");
  const dot = $derived(
    machine.connected ? "bg-emerald-500" : busy ? "bg-amber-500" : "bg-muted-foreground/40",
  );
</script>

<div class="space-y-2">
  <div class="flex items-center gap-2">
    <span
      role="img"
      aria-label={machine.statusText}
      title={machine.statusText}
      class="size-2 shrink-0 rounded-full {dot}"
    ></span>
    <select
      aria-label="Port"
      class="h-8 min-w-0 flex-1 rounded-lg border border-input bg-background px-2 text-sm disabled:opacity-50"
      value={machine.portKey}
      disabled={locked || machine.ports.length === 0}
      onchange={(event) => machine.select(event.currentTarget.value)}
    >
      {#each machine.ports as port (port.key)}
        <option value={port.key}>{port.label}</option>
      {:else}
        <option value="">No ports found</option>
      {/each}
    </select>
    <Button
      variant="outline"
      size="icon"
      aria-label="Refresh ports"
      disabled={locked || machine.refreshing}
      onclick={() => machine.refresh()}
    >
      <RefreshCw class={machine.refreshing ? "animate-spin" : ""} />
    </Button>
    {#if locked}
      <Button variant="outline" onclick={() => machine.disconnect()}>
        <Unplug />{busy ? "Cancel" : "Disconnect"}
      </Button>
    {:else}
      <Button onclick={() => machine.connect()}><Plug />Connect</Button>
    {/if}
  </div>
  {#if !machine.available}
    <p class="text-xs text-muted-foreground">
      Browser preview: machine connection needs the desktop app.
    </p>
  {/if}
  {#if machine.problem}
    <p role="alert" class="text-sm text-destructive">{machine.problem}</p>
  {/if}
</div>
