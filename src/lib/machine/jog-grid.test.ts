import { afterEach, describe, expect, it } from "vite-plus/test";
import { render } from "svelte/server";
import { JOG_PAD, JOG_STEPS, machineControl } from "./control.svelte.js";
import JogGrid from "./JogGrid.svelte";
import JogPad from "./JogPad.svelte";

const initial = machineControl.step;
afterEach(() => machineControl.setStep(initial));

/** The step the rendered toggle group has on. */
function selectedStep(body: string): string | undefined {
  const items = [...body.matchAll(/<button[^>]*data-state="on"[^>]*>\s*(?:<!---->)?\s*([\d.]+)/g)];
  return items.map((match) => match[1]).at(0);
}

describe("JogGrid", () => {
  it("shows machineControl's step as the selected step", () => {
    for (const step of JOG_STEPS) {
      machineControl.setStep(step);
      expect(selectedStep(render(JogGrid).body)).toBe(String(step));
    }
  });

  it("has the eight arrows around Go to work origin", () => {
    const { body } = render(JogGrid);
    for (const arrow of JOG_PAD) expect(body).toContain(`aria-label="${arrow.label}"`);
    expect(body).toContain('aria-label="Go to work origin"');
  });

  it("is what JogPad jogs with", () => {
    machineControl.setStep(50);
    const { body } = render(JogPad);
    expect(body.match(/aria-label="Jog (?:back|front|left|right)/g)).toHaveLength(JOG_PAD.length);
    expect(selectedStep(body)).toBe("50");
  });
});
