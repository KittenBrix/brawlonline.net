/** semver's order: 1.2.0-beta.1 comes before 1.2.0. */
export function compareVersions(a: string, b: string): number {
  const parts = (text: string) => {
    const [core, pre] = text.replace(/^v/, "").split(/-(.*)/s);
    return {
      numbers: core.split(".").map((n) => Number.parseInt(n, 10) || 0),
      pre: pre ?? null,
    };
  };
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.numbers.length, y.numbers.length); i += 1) {
    const diff = (x.numbers[i] ?? 0) - (y.numbers[i] ?? 0);
    if (diff !== 0) {
      return Math.sign(diff);
    }
  }
  if (x.pre === y.pre) {
    return 0;
  }
  if (x.pre === null) {
    return 1;
  }
  if (y.pre === null) {
    return -1;
  }
  return x.pre < y.pre ? -1 : 1;
}
