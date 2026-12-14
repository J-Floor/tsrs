use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_jsx_no_leaked_render() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "jsx-no-leaked-render",
        &[
            ValidCase::tsx(
                r"
declare const List: any;
const Component = (count: boolean, collection: any) => (
  <div>{count && <List elements={collection} />}</div>
);
",
            ),
            ValidCase::tsx(
                r"
declare const List: any;
const Component = (collection: any) => {
  const test = '';
  return <div>{test && <List elements={collection} />}</div>;
};
",
            ),
        ],
        &[
            InvalidCase::tsx(
                r"declare const List: any;
const Component = (count: number, collection: any) => (
  <div>{count && <List elements={collection} />}</div>
);",
                vec![
                    ExpectedError::at("nonBooleanMightRender", 3, 9)
                        .with_suggestions(vec!["suggestConversion"]),
                ],
            ),
            InvalidCase::tsx(
                r"declare const List: any;
const Component = (collection: Array<number>) => (
  <div>{collection.length && <List elements={collection} />}</div>
);",
                vec![
                    ExpectedError::at("nonBooleanMightRender", 3, 9)
                        .with_suggestions(vec!["suggestConversion"]),
                ],
            ),
            InvalidCase::tsx(
                r"declare const List: any;
const Component = (test: number, count: number, collection: any) => (
  <div>{(test || (count)) && <List elements={collection} />}</div>
);",
                vec![
                    ExpectedError::at("nonBooleanMightRender", 3, 10)
                        .with_suggestions(vec!["suggestConversion"]),
                    ExpectedError::at("nonBooleanMightRender", 3, 19)
                        .with_suggestions(vec!["suggestConversion"]),
                ],
            ),
            InvalidCase::tsx(
                r"import 'react-native';
declare const List: any;
const Component = (text: string, collection: any) => (
  <div>{text && <List elements={collection} />}</div>
);",
                vec![
                    ExpectedError::at("nonBooleanMightRender", 4, 9)
                        .with_suggestions(vec!["suggestConversion"]),
                ],
            ),
        ],
    );
}
