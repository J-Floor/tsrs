// A small validator helper outside the domain sources. Its mapped type is
// keyed by a filtered key set, so the properties it builds keep no link to
// the shape they came from: only the owner type points back to the domain.
export function oneOf<const T extends readonly string[]>(values: T) {
	return { values };
}

type FieldNames<S> = Extract<keyof S, string>;

export type Infer<S> = {
	[K in FieldNames<S>]: S[K] extends { values: readonly (infer U)[] }
		? U
		: never;
};
