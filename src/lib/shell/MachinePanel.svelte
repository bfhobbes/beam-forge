<script lang="ts">
  import { ChevronRight, FileCode } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import ConnectionPanel from "#lib/machine/ConnectionPanel.svelte";
  import JogPad from "#lib/machine/JogPad.svelte";
  import MachineConsole from "#lib/machine/MachineConsole.svelte";
  import SetupChecklist from "#lib/machine/SetupChecklist.svelte";
  import { machine } from "#lib/machine/connection.svelte.js";
  import { machineJob as job } from "#lib/machine/job.svelte.js";
  import { rememberedFlag } from "./remembered-flag.js";

  /**
   * Machine's right column: connection, setup, jogging, Run file… and the
   * console, collapsed at the bottom. The job itself has its card under the
   * bed view; Frame and Run are on the mode bar.
   */

  // The console starts collapsed; opening or closing it is remembered.
  const remembered = rememberedFlag("beam-forge:machine-console-open", false);
  let consoleOpen = $state(remembered.read());
  function toggleConsole() {
    consoleOpen = !consoleOpen;
    remembered.save(consoleOpen);
  }
</script>

<aside aria-label="Machine" class="h-full space-y-3 overflow-auto bg-background p-3">
  <ConnectionPanel />
  <SetupChecklist />
  <JogPad />
  <Button
    size="sm"
    variant="outline"
    class="w-full"
    disabled={!machine.connected || job.active}
    title={!machine.connected
      ? "Connect to a machine first."
      : job.active
        ? "A job is running."
        : "Pick a GCode file, check it and run it"}
    onclick={() => void job.runFile()}
  >
    <FileCode />Run file…
  </Button>
  {#if consoleOpen}
    <MachineConsole oncollapse={toggleConsole} />
  {:else}
    <h3 class="text-sm font-medium">
      <button
        type="button"
        class="flex items-center gap-1 rounded hover:text-foreground/80"
        aria-expanded="false"
        onclick={toggleConsole}
      >
        <ChevronRight class="size-4" />Console
      </button>
    </h3>
  {/if}
</aside>
