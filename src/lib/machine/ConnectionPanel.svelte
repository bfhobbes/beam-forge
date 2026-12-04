<script lang="ts">
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { BAUD_RATES, machine } from "./connection.svelte.js";
  import ConnectionRow from "./ConnectionRow.svelte";
  import StatusReadout from "./StatusReadout.svelte";
  import LaserModeWarning from "./LaserModeWarning.svelte";
  import MachineSettingsDialog from "./MachineSettingsDialog.svelte";
  import SafetyNotice from "./SafetyNotice.svelte";

  const locked = $derived(machine.state.status !== "disconnected");
  // Baud rate means nothing to the simulators, reached over TCP.
  const kind = $derived(machine.selectedPort?.address.kind);
  const noBaud = $derived(kind === "tcp" || kind === "launch");
</script>

<section aria-label="Machine connection" class="space-y-3">
  <div class="flex items-center justify-between gap-2">
    <h2 class="text-sm font-medium">Machine</h2>
    <Badge variant={machine.connected ? "default" : "outline"} role="status">
      {machine.statusText}
    </Badge>
  </div>
  <ConnectionRow />
  <select
    aria-label="Baud rate"
    class="h-8 w-full min-w-0 rounded-lg border border-input bg-background px-2 text-sm disabled:opacity-50"
    value={machine.baud}
    disabled={locked || noBaud}
    onchange={(event) => machine.setBaud(Number(event.currentTarget.value))}
  >
    {#each BAUD_RATES as baud (baud)}
      <option value={baud}>{baud} baud</option>
    {/each}
  </select>
  <SafetyNotice />
  {#if machine.connected}
    <StatusReadout status={machine.status} />
  {/if}
  <LaserModeWarning />
  <MachineSettingsDialog />
</section>
