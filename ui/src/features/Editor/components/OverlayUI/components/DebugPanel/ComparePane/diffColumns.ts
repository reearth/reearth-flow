export function diffColumns(
  main: readonly string[],
  compare: readonly string[],
) {
  const mainSet = new Set(main);
  const compareSet = new Set(compare);
  return {
    added: compare.filter((c) => !mainSet.has(c)),
    removed: main.filter((c) => !compareSet.has(c)),
  };
}
