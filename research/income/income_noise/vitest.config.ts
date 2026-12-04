import base from "../../../vitest.config";

export default {
  ...base,
  test: { ...(base as any).test, include: ["research/income/income_noise/*.test.ts"] },
};
