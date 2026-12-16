//! Port of `J-Floor/tsgolint`'s
//! `internal/rules/no_domain_decisions/no_domain_decisions_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const VIEW_IMPORTS: &str = r#"
import type { Invoice, Lookup, Outcome, Shipment } from "../domain/model.ts";
import type { Order, Tagged } from "../domain/schema.ts";
import type { OrderRow } from "./viewAlias.ts";

declare const invoice: Invoice;
declare const other: Invoice;
declare const shipment: Shipment;
declare const outcome: Outcome;
declare const lookup: Lookup;
declare const order: Order;
declare const row: OrderRow;
void [invoice, other, shipment, outcome, lookup, order, row];
"#;

#[test]
fn no_domain_decisions_matches_go_tests() {
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/no_domain_decisions");
    let root = fixture_dir.to_string_lossy().replace('\\', "/");
    let opts =
        format!(r#"{{"root":"{root}","viewFiles":["view/**"],"domainSources":["domain/**"]}}"#);

    let valid_view = |code: &str| {
        ValidCase::new(format!("{VIEW_IMPORTS}\n{code}"), "view/case.tsx")
            .with_options(opts.clone())
            .preserve_filename()
    };
    let invalid_view = |code: &str| {
        InvalidCase::new(
            format!("{VIEW_IMPORTS}\n{code}"),
            "view/case.tsx",
            vec![ExpectedError::id("askTheBackend")],
        )
        .with_options(opts.clone())
        .preserve_filename()
    };

    let valid = vec![
        valid_view(r#"export const isParcel = shipment.kind === "parcel";"#),
        valid_view(
            r#"export function label(shipment: Shipment): number {
        if (shipment.kind === "parcel") return 1;
        if (shipment.kind === "letter") return 2;
        return 0;
      }"#,
        ),
        valid_view(r#"export const isFirst = (u: Tagged) => u.kind === "first";"#),
        valid_view(r#"export const sent = ["sent", "paid"].includes(...[invoice.state]);"#),
        valid_view(r#"export const notOk = outcome.status !== "ok";"#),
        valid_view(
            r#"type Tab = "one" | "two";
      declare const tab: Tab;
      export const onFirst = tab === "one";"#,
        ),
        valid_view(
            r#"type Row = Invoice & { tab: "one" | "two" };
      declare const tabbed: Row;
      export const onFirst = tabbed.tab === "one";"#,
        ),
        valid_view(
            r#"const LABELS: Record<Invoice["state"], string> = { draft: "Draft", sent: "Sent", paid: "Paid" };
      export const label = LABELS[invoice.state];"#,
        ),
        valid_view("export const same = invoice.state === other.state;"),
        valid_view(r#"export const isFirst = invoice.id === "first";"#),
        ValidCase::new(
            r#"import type { Invoice } from "./model.ts";
      declare const invoice: Invoice;
      export const isPaid = invoice.state === "paid";"#,
            "domain/case.ts",
        )
        .with_options(opts.clone())
        .preserve_filename(),
    ];

    let invalid = vec![
        invalid_view(r#"export const isPaid = invoice.state === "paid";"#),
        invalid_view(r#"export const unpaid = "paid" !== invoice.state;"#),
        invalid_view(
            r#"export function describe(): string {
        switch (invoice.state) {
          case "draft":
            return "Not sent";
          default:
            return "Sent";
        }
      }"#,
        ),
        invalid_view(r#"export const sent = ["sent", "paid"].includes(invoice.state);"#),
        invalid_view(r#"export const isOpen = order.status === "open";"#),
        invalid_view(r#"export const isOpen = lookup.state === "open";"#),
        invalid_view(r#"export const isClosed = row.status === "closed";"#),
        invalid_view(
            r#"export function isOpenFirst(u: Tagged): boolean {
        if (u.kind !== "first") return false;
        return u.state === "open";
      }"#,
        ),
    ];

    run_rule_tester(&fixture_dir, "no-domain-decisions", &valid, &invalid);
}
