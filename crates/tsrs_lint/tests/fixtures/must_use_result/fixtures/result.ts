// Stand-ins for a package's handler-edge unwraps, with the same shapes. The
// rule tests name this file in the rule's `consumers` option.
import type { Result } from "neverthrow";

export type Refusal = { type: "Forbidden" };

export function unwrap<T>(result: Result<T, Refusal>): T | undefined {
	return result.unwrapOr(undefined);
}

export function unwrapLogged<T>(
	result: Result<T, Refusal>,
	label: string
): T | undefined {
	return label === "" ? undefined : result.unwrapOr(undefined);
}
