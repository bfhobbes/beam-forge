<script lang="ts">
  import { onMount } from "svelte";
  import { Copy, Minus, Square, X } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  /**
   * Minimise, maximise/restore and close for the undecorated main window.
   * Desktop only: the browser preview has no window to control. Close asks
   * the window to close, so `CloseGuard`'s close handler still runs, the same
   * as Alt+F4 or the taskbar's Close window.
   */
  const appWindow = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const refresh = () =>
      appWindow
        .isMaximized()
        .then((value) => (maximized = value))
        .catch(() => {});
    void refresh();
    appWindow
      .onResized(() => void refresh())
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  const button =
    "inline-flex h-full w-11 items-center justify-center text-foreground/80 outline-none hover:bg-accent hover:text-accent-foreground focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset [&_svg]:size-4";
</script>

<div class="-mr-2.5 ml-1 flex h-full items-stretch" role="group" aria-label="Window">
  <button type="button" class={button} aria-label="Minimise" onclick={() => appWindow.minimize()}>
    <Minus />
  </button>
  <button
    type="button"
    class={button}
    aria-label={maximized ? "Restore" : "Maximise"}
    onclick={() => appWindow.toggleMaximize()}
  >
    {#if maximized}<Copy class="size-3.5! -scale-x-100" />{:else}<Square class="size-3.5!" />{/if}
  </button>
  <button
    type="button"
    class="{button} hover:bg-destructive hover:text-white focus-visible:bg-destructive focus-visible:text-white"
    aria-label="Close"
    onclick={() => appWindow.close()}
  >
    <X />
  </button>
</div>
