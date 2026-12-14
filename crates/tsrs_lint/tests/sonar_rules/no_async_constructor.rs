use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_async_constructor() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-async-constructor",
        &[
            ValidCase::ts(
                r"
async function fetchData() { return Promise.resolve(); }
class MyClass {
  init: () => Promise<void>;
  constructor() {
    this.init = () => fetchData();
  }
}
",
            ),
            ValidCase::ts(
                r"
class TaskQueue {
  private tail: Promise<void>;
  constructor() {
    this.tail = Promise.resolve();
    this.tail = Promise.resolve() as Promise<void>;
    this.tail = Promise.resolve()!;
  }
}
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"async function fetchData() { return Promise.resolve(); }
class MyClass {
  constructor() {
    Promise.resolve().then(() => fetchData());
  }
}",
                vec![ExpectedError::at("noAsyncConstructor", 4, 5)],
            ),
            InvalidCase::ts(
                r"class OptionalChains {
  tail: Promise<void> | undefined;
  constructor() {
    this.tail = Promise?.resolve();
    this.tail = Promise.resolve?.();
    this.tail = Promise?.resolve()!;
  }
}",
                vec![
                    ExpectedError::at("noAsyncConstructor", 4, 5),
                    ExpectedError::at("noAsyncConstructor", 5, 5),
                    ExpectedError::at("noAsyncConstructor", 6, 5),
                ],
            ),
            InvalidCase::ts(
                r"class PromiseArgs {
  tail: Promise<unknown>;
  constructor() {
    this.tail = Promise.resolve(undefined);
    this.tail = Promise.reject();
  }
}",
                vec![
                    ExpectedError::line("noAsyncConstructor", 4),
                    ExpectedError::line("noAsyncConstructor", 5),
                ],
            ),
        ],
    );
}
