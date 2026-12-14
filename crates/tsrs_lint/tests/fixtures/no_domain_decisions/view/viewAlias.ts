// A view type built on a domain type.
import type { Order } from "../domain/schema.ts";

export type OrderRow = Order & { label: string };
