/** Marks a rule with the condition of the `@container` around it. */
export const CONTAINER: string;
/** Prefixes a declaration whose value uses a `cq*` unit. */
export const CQ: string;
export function flattenContainerRules(css: string): string;
