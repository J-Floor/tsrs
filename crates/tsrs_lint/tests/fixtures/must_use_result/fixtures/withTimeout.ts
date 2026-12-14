// A stand-in for the one file whose Promise resolver may take a Result: it
// races the work against a timer. Named in the rule's `resolverFile` option.
import { err, type Result, ResultAsync } from "neverthrow";

export function withTimeout<T, E>(
	work: PromiseLike<Result<T, E>>,
	ms: number
): ResultAsync<T, E | { code: "Timeout" }> {
	const timeout = new Promise<Result<T, E | { code: "Timeout" }>>(
		(resolve) => {
			setTimeout(() => {
				resolve(err({ code: "Timeout" }));
			}, ms);
		}
	);
	return new ResultAsync(Promise.race([Promise.resolve(work), timeout]));
}
