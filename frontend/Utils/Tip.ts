import { nextTick, shallowReactive, type Directive } from "vue";

// v-tip="text": a HoverTip card on any element, without a wrapper. One shared HoverTip
// (App.vue) is pointed at the hovered element; never sticky, so plain text only. v-tip:right picks the side (default bottom);
// v-tip.truncated shows only while cut off.
export type Side = "top" | "bottom" | "left" | "right";
type Layer = {
  enter: () => void;
  leave: () => void;
  tap: (event: PointerEvent) => void;
};
type Text = string | null | undefined;
type Bound = { text: Text; side: Side; truncated: boolean };

export const tip = shallowReactive({
  el: null as HTMLElement | null,
  text: null as string | null,
  side: "bottom" as Side,
  layer: null as Layer | null,
});

const bound = new WeakMap<HTMLElement, Bound>();

// a drag closes the card, which would otherwise stay open under it
document.addEventListener("dragstart", () => tip.layer?.leave(), true);

function read(binding: { value: Text; arg?: string }) {
  return { text: binding.value, side: (binding.arg || "bottom") as Side };
}

function show(el: HTMLElement, then: (layer: Layer) => void) {
  const { text, side, truncated } = bound.get(el)!;
  if (truncated && el.scrollWidth <= el.clientWidth) return;
  tip.el = el;
  tip.text = text || null;
  tip.side = side;
  // the layer reads the new props on its next render
  nextTick(() => tip.layer && then(tip.layer));
}

export const vTip: Directive<HTMLElement, Text> = {
  mounted(el, binding) {
    // v-tip never nests (empty ones aside); tests fail on it (children mount first, so check both ways)
    if (import.meta.env.MODE === "test" && binding.value) {
      el.dataset.vTip = "";
      if (
        el.parentElement?.closest("[data-v-tip]") ||
        el.querySelector("[data-v-tip]")
      )
        throw new Error("v-tip inside another v-tip");
    }
    bound.set(el, {
      ...read(binding),
      truncated: !!binding.modifiers.truncated,
    });
    el.addEventListener("mouseenter", () => show(el, (layer) => layer.enter()));
    el.addEventListener("mouseleave", () => {
      if (tip.el === el) tip.layer?.leave();
    });
    el.addEventListener("pointerdown", (event) => {
      if (event.pointerType === "touch") show(el, (layer) => layer.tap(event));
    });
  },
  updated(el, binding) {
    Object.assign(bound.get(el)!, read(binding));
    if (tip.el !== el) return;
    tip.text = binding.value || null;
    tip.side = bound.get(el)!.side;
  },
  beforeUnmount(el) {
    if (tip.el !== el) return;
    tip.el = null;
    tip.text = null;
    tip.layer?.leave();
  },
};
