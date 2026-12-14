// A domain type inferred from a validator: its `status` property is built
// by the mapped type in lib/infer.ts.
import { type Infer, oneOf } from "../lib/infer.ts";

const orderShape = { status: oneOf(["open", "closed"]) };

export type Order = Infer<typeof orderShape> & { id: string };

// A two-variant union inferred from validators: each variant has a distinct
// `kind` literal and a shared `state` literal union.
const firstShape = { kind: oneOf(["first"]), state: oneOf(["open", "closed"]) };
const secondShape = {
	kind: oneOf(["second"]),
	state: oneOf(["open", "closed"]),
};

export type Tagged = Infer<typeof firstShape> | Infer<typeof secondShape>;
