import type { ActionRegistry } from "#lib/actions/registry.svelte.js";
import { formatShortcut, type Shortcut } from "#lib/actions/shortcut.js";

/** The File menu's fixed entries, top to bottom, with their menu labels. */
export const FILE_MENU: readonly { id: string; label: string }[] = [
  { id: "file.new", label: "New" },
  { id: "file.open", label: "Open…" },
  { id: "file.save", label: "Save" },
  { id: "file.save-as", label: "Save As…" },
  { id: "file.import", label: "Import…" },
];

/** Recent projects register as `file.open-recent:<path>` (see `ProjectFiles.svelte`). */
export const RECENT_PREFIX = "file.open-recent:";

/** One File menu item, read from the action registry. */
export interface MenuEntry {
  id: string;
  label: string;
  shortcut?: Shortcut;
  enabled: boolean;
  /** Why the entry is disabled, or a recent project's full path. */
  detail?: string;
  run: () => void;
}

/** A title bar button for an action: whether it can run, and what its tooltip says. */
export interface ActionButton {
  enabled: boolean;
  tooltip: string;
  run: () => void;
}

/** "Ctrl+Z" off macOS, "⌘Z" on it. */
export function shortcutText(shortcut: Shortcut, mac: boolean): string {
  return formatShortcut(shortcut, mac).join(mac ? "" : "+");
}

/** The fixed File menu entries whose actions are registered, in menu order. */
export function fileMenu(registry: ActionRegistry): MenuEntry[] {
  return FILE_MENU.flatMap(({ id, label }) => {
    const action = registry.get(id);
    if (!action) return [];
    const enabled = registry.enabled(action);
    return [
      {
        id,
        label,
        shortcut: action.shortcut,
        enabled,
        detail: enabled ? undefined : registry.hint(action),
        run: () => void registry.run(id),
      },
    ];
  });
}

/** Recent projects that have a registered open action, labelled by name. */
export function recentMenu(
  registry: ActionRegistry,
  recent: readonly { name: string; path: string }[],
): MenuEntry[] {
  return recent.flatMap(({ name, path }) => {
    const id = `${RECENT_PREFIX}${path}`;
    const action = registry.get(id);
    if (!action) return [];
    return [
      {
        id,
        label: name,
        enabled: registry.enabled(action),
        detail: path,
        run: () => void registry.run(id),
      },
    ];
  });
}

/**
 * A toolbar button for `id`: enabled per the registry, the tooltip the action's
 * title and shortcut while enabled and its hint while not. Missing actions are
 * disabled.
 */
export function actionButton(registry: ActionRegistry, id: string, fallback: string): ActionButton {
  const action = registry.get(id);
  const enabled = action ? registry.enabled(action) : false;
  const title = action?.title ?? fallback;
  const shortcut = action?.shortcut ? ` (${shortcutText(action.shortcut, registry.mac)})` : "";
  return {
    enabled,
    tooltip: enabled ? `${title}${shortcut}` : ((action && registry.hint(action)) ?? title),
    run: () => void registry.run(id),
  };
}

/**
 * The document title centred in the title bar: the project name, whether it
 * has unsaved changes, and its full path for the tooltip.
 */
export function documentTitle(
  project: { name: string; path: string | null },
  dirty: boolean,
): { name: string; dirty: boolean; tooltip: string } {
  return { name: project.name, dirty, tooltip: project.path ?? "Not saved yet" };
}
