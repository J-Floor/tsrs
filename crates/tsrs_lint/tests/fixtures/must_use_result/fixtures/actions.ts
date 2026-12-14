// Stand-ins for a frontend's Result consumers, with the same shapes: one
// returned from a factory (called bare or as a method), one plain function.
import { type Result, ResultAsync } from "neverthrow";

export type ClientError = { code: string; message: string };

export function call<T>(
	promise: Promise<T>,
	message: string
): ResultAsync<T, ClientError> {
	return ResultAsync.fromPromise(promise, () => ({
		code: "Unknown",
		message,
	}));
}

export function createActionError() {
	async function trackResult<T>(
		action: PromiseLike<Result<T, ClientError>>
	): Promise<Result<T, ClientError>> {
		return action;
	}
	return { trackResult };
}

export async function settleRosterAction(
	scope: string,
	personId: string | undefined,
	action: ResultAsync<unknown, ClientError>
): Promise<boolean> {
	const result = await action;
	return result.isOk() && scope !== personId;
}
