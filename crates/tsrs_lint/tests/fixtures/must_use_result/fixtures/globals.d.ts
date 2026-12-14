// The parts of the DOM, Node and Solid types the must-use-result cases use,
// with the same call shapes: a timer callback and an event handler both
// return void.
declare function setTimeout(
	callback: (...args: unknown[]) => void,
	ms?: number
): number;

interface Element {}
interface HTMLElement extends Element {}
interface MouseEvent {
	readonly button: number;
}

// Solid's handler union: a plain function, or a bound [handler, data] pair.
type EventHandler<T, E> = (e: E & { currentTarget: T; target: Element }) => void;
interface BoundEventHandler<T, E> {
	0: (data: any, e: E) => void;
	1: any;
}
type EventHandlerUnion<T, E> = EventHandler<T, E> | BoundEventHandler<T, E>;

declare namespace JSX {
	type Element = unknown;
	interface IntrinsicElements {
		button: { type?: string; onClick?: EventHandlerUnion<HTMLElement, MouseEvent> };
	}
}
