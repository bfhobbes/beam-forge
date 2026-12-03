<script lang="ts">
  import ConnectionPanel from "#lib/machine/ConnectionPanel.svelte";
  import JobPanel from "#lib/machine/JobPanel.svelte";
  import JogPad from "#lib/machine/JogPad.svelte";
  import MachineConsole from "#lib/machine/MachineConsole.svelte";
  import SetupChecklist from "#lib/machine/SetupChecklist.svelte";

  /** Machine's right column: connection, setup, the job, jogging and the console. */
</script>

<aside aria-label="Machine" class="h-full space-y-3 overflow-auto bg-background p-3">
  <ConnectionPanel />
  <SetupChecklist />
  <JobPanel />
  <JogPad />
  <MachineConsole />
</aside>
