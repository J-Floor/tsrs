// Same names as the Result consumers in result.ts, actions.ts and
// packages/result/index.ts, declared
// elsewhere: handing a Result to these is still a drop.
import type { Result } from "neverthrow";

export function unwrap<T>(result: Result<T, unknown>): T | undefined {
	return result.unwrapOr(undefined);
}

export function trackResult<T, E>(result: Result<T, E>): void {
	result.match(
		() => undefined,
		() => undefined
	);
}

export function ignore(result: Result<unknown, unknown>): void {
	result.unwrapOr(undefined);
}
