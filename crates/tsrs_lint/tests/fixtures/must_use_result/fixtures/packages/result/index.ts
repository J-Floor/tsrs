// Stand-in for @j-os/result's `ignore`, at a path ending in
// packages/result/index.ts: the rule's built-in consumer, named in no option.
import type { Result } from "neverthrow";

export function ignore(result: Result<unknown, unknown>): void {
	result.unwrapOr(undefined);
}
