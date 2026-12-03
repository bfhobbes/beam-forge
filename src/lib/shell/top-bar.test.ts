import { afterEach, describe, expect, it } from "vite-plus/test";
import { render } from "svelte/server";
import { actions } from "#lib/actions/registry.svelte.js";
import { lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import TopBar from "./TopBarFixture.svelte";

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
  lifecycle.dirty = false;
});

function register(...ids: string[]) {
  cleanups.push(actions.register(...ids.map((id) => ({ id, title: id, group: "Test", run() {} }))));
}

describe("TopBar", () => {
  it("is one bar: File menu, Save, Undo, Redo and the project tab", () => {
    register("file.new", "file.save", "edit.undo");
    const { body } = render(TopBar, { props: { name: "Coaster", path: "C:/work/coaster.bfp" } });
    expect(body).toContain('data-tauri-drag-region="deep"');
    expect(body).toMatch(/>\s*File/);
    for (const label of ["Save", "Undo", "Redo", "New project"])
      expect(body).toContain(`aria-label="${label}"`);
    expect(body).toMatch(/role="tab"[^>]*aria-selected="true"/);
    expect(body).toContain("Coaster");
    expect(body).not.toContain("(unsaved changes)");
  });

  it("disables Redo while its action is missing or disabled", () => {
    register("edit.undo");
    const { body } = render(TopBar);
    expect(body).toMatch(/<button[^>]*aria-label="Undo"(?![^>]*disabled)[^>]*>/);
    expect(body).toMatch(
      /<button[^>]*aria-label="Redo"[^>]*disabled[^>]*>|<button[^>]*disabled[^>]*aria-label="Redo"/,
    );
  });

  it("marks the tab while there are unsaved changes", () => {
    lifecycle.dirty = true;
    const { body } = render(TopBar, { props: { name: "Coaster" } });
    expect(body).toContain("(unsaved changes)");
  });

  it("has no window buttons in the browser preview", () => {
    const { body } = render(TopBar);
    expect(body).toContain("Browser preview");
    expect(body).not.toContain('aria-label="Minimise"');
  });
});
