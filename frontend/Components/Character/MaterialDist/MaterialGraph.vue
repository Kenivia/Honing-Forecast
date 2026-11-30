<script setup lang="ts">
import { GRAPH_FONT_SIZE } from "@/Utils/Constants";
import { cssVar } from "@/Utils/Helpers";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  Chart,
  Filler,
  LinearScale,
  LineController,
  LineElement,
  PointElement,
  type ScriptableContext,
} from "chart.js";
import { color } from "chart.js/helpers";
import HoverTip from "@/Components/Common/HoverTip.vue";
import {
  graph_points,
  hover_xs,
  line_points,
  nearest_index,
  step_mode,
  y_at,
  y_max,
} from "@/Components/Character/MaterialDist/GraphData";

Chart.register(LineController, LineElement, PointElement, LinearScale, Filler);

const props = withDefaults(
  defineProps<{
    data: [number, number][] | null | undefined;
    graphColor?: string;
    cumulative: boolean;
    height?: number;
    materialLabel: string;
    annotations?: (number | null)[];
    annotationColors?: string[];
    annotationPositions?: ("top" | "middle" | "bottom" | "graph")[];
    annotationLabels?: string[];
    maxYoverride?: number;
    tooltipTextFn?: (
      x: number,
      y: number,
      cumulativeY: number,
      material: string,
      color: string,
      is_last: boolean,
    ) => string;
    empty_message?: string;
    upside_down?: boolean;
    histogram?: boolean;
  }>(),
  {
    graphColor: "--text-main",
    height: 40,
    annotations: () => [],
    annotationColors: () => [],
    annotationPositions: () => [],
    annotationLabels: () => [],
    tooltipTextFn: (x, _y, cy) => `<b>X:</b> ${x} <br/> <b>Y:</b> ${cy}`,
    empty_message: "This material is never used",
    upside_down: false,
    histogram: false,
  },
);

const canvas = ref<HTMLCanvasElement | null>(null);
let chart: Chart | null = null;
const hovered = ref<number | null>(null);

const points = computed(() =>
  graph_points(
    props.data,
    props.cumulative,
    props.upside_down,
    props.histogram,
  ),
);
const mode = computed(() =>
  step_mode(points.value, props.histogram, props.upside_down),
);
const hxs = computed(() => hover_xs(points.value, props.histogram));
const isEmpty = computed(() => points.value.length === 0);
const resolvedColor = computed(() =>
  cssVar(props.graphColor, props.graphColor),
);
const hoveredPoint = computed(() =>
  hovered.value === null ? null : points.value[hovered.value],
);

// a null annotation is not drawn; the others keep their colour and label
const annotationList = computed(() =>
  isEmpty.value
    ? []
    : props.annotations.flatMap((x, i) =>
        x === null
          ? []
          : [
              {
                x,
                y: y_at(points.value, x, mode.value),
                color: cssVar(props.annotationColors[i] || "white", "white"),
                position: props.annotationPositions[i] || "top",
                label: props.annotationLabels[i] || "",
              },
            ],
      ),
);

// baseline under the curve; annotations and the hover line over it
const overlay = {
  id: "overlay",
  beforeDatasetsDraw(c: Chart) {
    const { ctx, chartArea: a } = c;
    ctx.save();
    ctx.lineWidth = 1;
    ctx.strokeStyle = cssVar("--text-very-muted", "#9aa3b2");
    ctx.beginPath();
    ctx.moveTo(a.left, a.bottom - 0.5);
    ctx.lineTo(a.right, a.bottom - 0.5);
    ctx.stroke();
    ctx.restore();
  },
  afterDatasetsDraw(c: Chart) {
    const { ctx, chartArea: a, scales } = c;
    const px = (x: number) => scales.x.getPixelForValue(x);
    const py = (y: number) => scales.y.getPixelForValue(y);
    const vline = (x: number, y: number, stroke: string, r: number) => {
      ctx.strokeStyle = stroke;
      ctx.fillStyle = stroke;
      ctx.beginPath();
      ctx.moveTo(px(x), a.bottom);
      ctx.lineTo(px(x), py(y));
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      ctx.arc(px(x), py(y), r, 0, 2 * Math.PI);
      ctx.fill();
    };
    ctx.save();
    ctx.lineWidth = 1;
    ctx.font = `${GRAPH_FONT_SIZE}px ${getComputedStyle(c.canvas).fontFamily}`;
    ctx.textAlign = "center";
    const H = a.bottom - a.top;
    for (const n of annotationList.value) {
      ctx.setLineDash([4, 4]);
      vline(n.x, n.y, n.color, 3.5);
      // kept inside the plot
      const half = ctx.measureText(n.label).width / 2;
      const tx = Math.max(a.left + half, Math.min(a.right - half, px(n.x)));
      const top = GRAPH_FONT_SIZE + 4;
      const ty = {
        top,
        bottom: H,
        middle: (H + top) / 2,
        graph: Math.max(
          top,
          Math.min(H - GRAPH_FONT_SIZE, py(n.y) - a.top - GRAPH_FONT_SIZE),
        ),
      }[n.position];
      ctx.fillText(n.label, tx, a.top + ty);
    }
    if (hoveredPoint.value)
      vline(hxs.value[hovered.value!], hoveredPoint.value.y, "#ffffff", 4);
    ctx.restore();
  },
};

function gradient(c: ScriptableContext<"line">) {
  const a = c.chart.chartArea;
  if (!a) return undefined;
  const g = c.chart.ctx.createLinearGradient(0, a.top, 0, a.bottom);
  g.addColorStop(0, color(resolvedColor.value).alpha(0.38).rgbString());
  g.addColorStop(1, color(resolvedColor.value).alpha(0.08).rgbString());
  return g;
}

function config() {
  const pts = points.value;
  return {
    data: {
      datasets: [
        {
          data: line_points(pts, props.histogram),
          stepped: mode.value,
          borderColor: resolvedColor.value,
          borderWidth: 2.1,
          backgroundColor: gradient,
          fill: "origin",
          pointRadius: 0,
        },
      ],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      animation: false as const,
      parsing: false as const,
      events: [],
      // keeps a near-zero line on the canvas
      layout: { padding: { bottom: 2 }, autoPadding: false },
      scales: {
        x: {
          type: "linear" as const,
          display: false,
          min: 0,
          max: Math.max(0, ...pts.map((p) => p.x)) || 1,
        },
        y: {
          type: "linear" as const,
          display: false,
          min: 0,
          max: y_max(pts, props.cumulative, props.maxYoverride) * 1.1,
        },
      },
      plugins: { legend: { display: false }, tooltip: { enabled: false } },
    },
  };
}

function onMouseMove(e: MouseEvent) {
  if (!chart || isEmpty.value) return;
  hovered.value = nearest_index(
    hxs.value,
    chart.scales.x.getValueForPixel(e.offsetX)!,
  );
}

// the hovered dot in viewport coordinates, where the tooltip is pinned
function dotPosition() {
  const rect = canvas.value!.getBoundingClientRect();
  return {
    x: rect.left + chart!.scales.x.getPixelForValue(hxs.value[hovered.value!]),
    y: rect.top + chart!.scales.y.getPixelForValue(hoveredPoint.value!.y),
  };
}

onMounted(() => {
  // jsdom has no canvas
  if (!canvas.value!.getContext("2d")) return;
  chart = new Chart(canvas.value!, {
    type: "line",
    plugins: [overlay],
    ...config(),
  } as any);
});
watch(
  () => [
    points.value,
    mode.value,
    resolvedColor.value,
    props.maxYoverride,
    annotationList.value,
  ],
  () => {
    if (!chart) return;
    if (hovered.value !== null && hovered.value >= points.value.length)
      hovered.value = null;
    const next = config();
    chart.data = next.data as any;
    chart.options = next.options as any;
    chart.update("none");
  },
);
watch(hovered, () => chart?.draw());
onBeforeUnmount(() => chart?.destroy());
</script>

<template>
  <div class="material-graph">
    <HoverTip
      class="w-full"
      placement="left"
      :anchor="hoveredPoint && (() => dotPosition())"
    >
      <div class="relative w-full min-w-45" :style="{ height: `${height}px` }">
        <canvas
          ref="canvas"
          role="img"
          aria-label="Material graph"
          @mousemove="onMouseMove"
          @mouseleave="hovered = null"
        ></canvas>
        <span
          v-if="isEmpty"
          class="pointer-events-none absolute top-1/2 left-1 -translate-y-1/3 text-xs text-(--text-main) opacity-85"
        >
          {{ empty_message }}
        </span>
      </div>
      <template #tip>
        <span
          v-if="hoveredPoint"
          v-html="
            props.tooltipTextFn!(
              hoveredPoint.x,
              hoveredPoint.y,
              hoveredPoint.cumulativeY,
              materialLabel,
              resolvedColor,
              hovered === points.length - 1,
            )
          "
        />
      </template>
    </HoverTip>
  </div>
</template>

<style scoped>
.material-graph {
  width: 100%;
  cursor: crosshair;
  height: 41px;
  padding-left: 0.5rem;
}
</style>
