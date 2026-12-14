// Domain types the rule tests compare against.
export type Invoice = { id: string; state: "draft" | "sent" | "paid" };

export type Shipment =
	| { kind: "parcel"; weight: number }
	| { kind: "letter"; pages: number };

// A tag that is one literal in one member and a literal union in the other:
// the sets are disjoint, so `status` discriminates.
export type Outcome =
	| { status: "ok"; id: string }
	| { status: "offline" | "busy" | "debounced" };

// A literal-union field whose members share `open`: the sets overlap, so
// `state` does not discriminate.
export type Lookup =
	| { state: "open" | "closed" }
	| { state: "open" | "archived" };
