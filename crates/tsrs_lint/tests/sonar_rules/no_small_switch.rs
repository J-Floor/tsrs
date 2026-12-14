use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_small_switch() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-small-switch",
        &[
            ValidCase::ts("switch (a) { case 1: case 2: break; default: doSomething(); break; }"),
            ValidCase::ts("switch (a) { case 1: break; default: doSomething(); break; case 2: }"),
            ValidCase::ts("switch (a) { case 1: break; case 2: }"),
            ValidCase::ts(
                r"type Direction = 'north';
function describeDirection(direction: Direction): string {
  switch (direction) {
    case 'north':
      return 'heading north';
    default:
      const _exhaustiveCheck: never = direction;
      return _exhaustiveCheck;
  }
}",
            ),
            ValidCase::ts(
                r"type Action = { type: 'load' };
function reduce(action: Action, state: unknown): unknown {
  switch (action.type) {
    case 'load':
      return state;
    default:
      const _: never = action.type;
      return _;
  }
}",
            ),
            ValidCase::ts(
                r"function assertNever(x: never): never {
  throw new Error('Unhandled discriminated union member: ' + x);
}
type Status = 'active';
function handleStatus(status: Status): string {
  switch (status) {
    case 'active':
      return 'processing active status';
    default:
      assertNever(status);
  }
}",
            ),
            ValidCase::ts(
                r"function assertNever(x: never): never {
  throw new Error('Unhandled: ' + x);
}
type Status = 'active';
function handleStatus(status: Status): never {
  switch (status) {
    case 'active':
      throw new Error('active');
    default:
      return assertNever(status);
  }
}",
            ),
            ValidCase::ts(
                r"function assertNever(x: never): never {
  throw new Error('Unhandled: ' + x);
}
type Status = 'active';
function handleStatus(status: Status): void {
  switch (status) {
    case 'active':
      console.log('active');
      break;
    default:
      throw assertNever(status);
  }
}",
            ),
            ValidCase::ts(
                r"function assertNever(x: never): never {
  throw new Error('Unhandled action: ' + x);
}
type Action = { type: 'load' };
function reduce(action: Action, state: unknown): unknown {
  switch (action.type) {
    case 'load':
      return state;
    default:
      assertNever(action.type);
  }
}",
            ),
        ],
        &[
            InvalidCase::ts(
                "switch (a) { case 1: doSomething(); break; default: doSomething(); }",
                vec![ExpectedError::at("replaceSwitch", 1, 1)],
            ),
            InvalidCase::ts(
                "switch (a) { case 1: break; }",
                vec![ExpectedError::at("replaceSwitch", 1, 1)],
            ),
            InvalidCase::ts("switch (a) {}", vec![ExpectedError::at("replaceSwitch", 1, 1)]),
            InvalidCase::ts(
                r"function handle(x: string): void {
  switch (x) {
    case 'a':
      console.log('a');
      break;
    default:
      console.log('other');
  }
}",
                vec![ExpectedError::id("replaceSwitch")],
            ),
            InvalidCase::ts(
                r"type Status = 'active';
function handleStatus(status: Status): string {
  switch (status) {
    case 'active':
      return 'active';
    default:
      throw new Error('unreachable');
  }
}",
                vec![ExpectedError::id("replaceSwitch")],
            ),
            InvalidCase::ts(
                r"function logValue(x: unknown): void { console.log(x); }
type Status = 'active';
function handleStatus(status: Status): void {
  switch (status) {
    case 'active':
      console.log('active');
      break;
    default:
      logValue(status);
  }
}",
                vec![ExpectedError::id("replaceSwitch")],
            ),
            InvalidCase::ts(
                r"function failWith(x: unknown): never { throw new Error(String(x)); }
type Status = 'active';
function handleStatus(status: Status): void {
  switch (status) {
    case 'active':
      break;
    default:
      failWith(status);
  }
}",
                vec![ExpectedError::id("replaceSwitch")],
            ),
            InvalidCase::ts(
                r"function fail(): never { throw new Error('boom'); }
function handle(x: string): void {
  switch (x) {
    case 'a':
      break;
    default:
      const _exhaustiveCheck: never = fail();
  }
}",
                vec![ExpectedError::id("replaceSwitch")],
            ),
            InvalidCase::ts(
                r"function fail(): never { throw new Error('boom'); }
function assertNever(x: never): never { throw new Error(String(x)); }
function handle(x: string): void {
  switch (x) {
    case 'a':
      break;
    default:
      return assertNever(fail());
  }
}",
                vec![ExpectedError::id("replaceSwitch")],
            ),
        ],
    );
}
