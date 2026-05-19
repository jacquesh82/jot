export interface PasteLine {
  type: string;
  content: string;
}

const LINE_TRIGGERS: Array<[RegExp, string]> = [
  [/^### (.*)$/, "h3"],
  [/^## (.*)$/, "h2"],
  [/^# (.*)$/, "h1"],
  [/^\* (.*)$/, "bullet"],
  [/^- (.*)$/, "bullet"],
  [/^\[x\] (.*)$/, "todo_done"],
  [/^\[ \] (.*)$/, "todo"],
  [/^> (.*)$/, "quote"],
  [/^---$/, "divider"],
];

/** Parse a single line into a typed PasteLine. */
export function parseLine(line: string): PasteLine {
  for (const [re, type] of LINE_TRIGGERS) {
    const m = line.match(re);
    if (m) return { type, content: type === "divider" ? "" : (m[1] ?? "") };
  }
  return { type: "text", content: line };
}

/** Return true if line has a structured prefix. */
function isStructured(line: string): boolean {
  return parseLine(line).type !== "text";
}

/**
 * Decide whether to split pasted text into multiple blocks.
 * Rules:
 *  - Single line → no split (returns null)
 *  - Multi-line into non-empty block → no split (returns null)
 *  - Multi-line into empty block, 0 structured lines → no split (returns null)
 *  - Multi-line into empty block, ≥1 structured line → split (returns PasteLine[])
 */
export function shouldSplit(
  pastedText: string,
  blockIsEmpty: boolean,
): PasteLine[] | null {
  const lines = pastedText.split("\n").filter((l, i, arr) =>
    !(i === arr.length - 1 && l.trim() === "")
  );
  if (lines.length <= 1) return null;
  if (!blockIsEmpty) return null;
  const hasStructured = lines.some(isStructured);
  if (!hasStructured) return null;
  return lines.map(parseLine);
}
