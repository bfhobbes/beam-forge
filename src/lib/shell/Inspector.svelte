<script lang="ts">
  import ArtPanel from "#lib/art/ArtPanel.svelte";
  import * as Tabs from "#lib/components/ui/tabs/index.js";
  import LayersPanel from "./LayersPanel.svelte";
  import PrepareMachine from "./PrepareMachine.svelte";
  import SelectionProperties from "./SelectionProperties.svelte";

  import type { InspectorTab } from "./shell-actions.js";

  /**
   * Prepare's right column. `tab` is the open tab, bindable so actions can
   * switch to one. Above the tabs, the machine the design is for; the full
   * machine controls live in Machine mode.
   */
  let { tab = $bindable("properties") }: { tab?: InspectorTab } = $props();
</script>

<aside aria-label="Inspector" class="flex h-full flex-col bg-background">
  <PrepareMachine />
  <Tabs.Root
    bind:value={() => tab, (value) => (tab = value as InspectorTab)}
    class="flex min-h-0 flex-1 flex-col gap-0"
  >
    <div class="border-b p-1.5">
      <Tabs.List class="w-full">
        <Tabs.Trigger value="properties">Properties</Tabs.Trigger>
        <Tabs.Trigger value="layers">Layers</Tabs.Trigger>
        <Tabs.Trigger value="art">Art</Tabs.Trigger>
      </Tabs.List>
    </div>
    <Tabs.Content value="properties" class="min-h-0 overflow-auto p-3">
      <SelectionProperties />
    </Tabs.Content>
    <Tabs.Content value="layers" class="min-h-0 overflow-auto p-3">
      <LayersPanel />
    </Tabs.Content>
    <Tabs.Content value="art" class="min-h-0 overflow-auto p-3">
      <ArtPanel />
    </Tabs.Content>
  </Tabs.Root>
</aside>
