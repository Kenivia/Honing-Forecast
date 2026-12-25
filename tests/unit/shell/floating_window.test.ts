import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@/../crates/wasm/pkg/hf_wasm.js", () => ({ default: vi.fn() }));
import { flushPromises } from "@vue/test-utils";
import { mount_app } from "../mount";
import {
  reset_scan,
  slots,
} from "@/Components/Character/InventoryScanner/ScanStore";

// a stand-in for the browser's floating window
let pip: any;
beforeEach(() => {
  reset_scan();
  const events = new EventTarget();
  pip = {
    document: document.implementation.createHTMLDocument(),
    addEventListener: events.addEventListener.bind(events),
    close: () => events.dispatchEvent(new Event("pagehide")),
  };
  (window as any).documentPictureInPicture = { requestWindow: async () => pip };
});

const slot = (status: string) => ({ status }) as any;
const open = async (capturing: boolean) => {
  const { default: FloatingWindow } =
    await import("@/Components/Character/InventoryScanner/FloatingWindow.vue");
  const { wrapper } = await mount_app(FloatingWindow, {
    props: { capturing, fps: 29 },
  });
  await wrapper.find("button").trigger("click");
  await flushPromises();
  return wrapper;
};
const text = () => pip.document.body.textContent;

describe("FloatingWindow", () => {
  it("follows the scan", async () => {
    await open(true);
    expect(text()).toContain("Open your inventory");
    slots.value = new Map([["c", slot("Irrelevant")]]);
    await flushPromises();
    expect(text()).toContain("Nothing read yet");
    slots.value = new Map([
      ["a", slot("Good")],
      ["b", slot("NeedTradability")],
      ["c", slot("Irrelevant")],
    ]);
    await flushPromises();
    expect(text()).toContain("1 to hover");
    expect(text()).toContain("1 good, 0 errors, 29 fps scanned");
    slots.value = new Map([["a", slot("Good")]]);
    await flushPromises();
    expect(text()).toContain("All 1 read");
  });

  it("closes from the page and says when nothing is captured", async () => {
    const wrapper = await open(false);
    expect(text()).toContain("Not capturing");
    expect(wrapper.find("button").text()).toBe("Close floating window");
    await wrapper.find("button").trigger("click");
    await flushPromises();
    expect(wrapper.find("button").text()).toBe("Floating window");
    expect(text()).not.toContain("Not capturing");
  });
});
