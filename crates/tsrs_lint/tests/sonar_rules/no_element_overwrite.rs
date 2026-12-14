use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_element_overwrite() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-element-overwrite",
        &[
            ValidCase::ts(
                r"const a = {b: new Map()};
(a?.b.set)(1, 2);
(a?.b.set)(1, 3);",
            ),
            ValidCase::ts(
                r#"
      fruits[1] = "banana";
      fruits[2] = "apple";"#,
            ),
            ValidCase::ts(
                r#"
      fruits[1] = "banana";
      vegerables[1] = "tomato";"#,
            ),
            ValidCase::ts(
                r#"
      fruits[1] = "banana";
      console.log("Hello");
      fruits[1] = "apple"; // FN"#,
            ),
            ValidCase::ts(
                r#"
      fruits[1] = "banana";
      foo(fruits);
      fruits[1] = "apple";"#,
            ),
            ValidCase::ts(
                r#"
      fruits[1] = "banana";
      if (cond) {
        fruits[1] = "apple";
      }"#,
            ),
            ValidCase::ts(
                r#"
      fruits[2] = "orange";
      fruits[2] = fruits[2] + ";";"#,
            ),
            ValidCase::ts(
                r#"
      this.fruits[2] = "orange";
      this.fruits[2] = foo(this.fruits) + ";";"#,
            ),
            ValidCase::ts(
                r#"
      this.fruits[2] = "orange";
      this.fruits[2] = foo(this.bar, this.fruits);"#,
            ),
            ValidCase::ts(
                r"
      function anotherCollection() {
        var x = [1,], y = [1, ];
        x[1] = 3;
        y[1] = x[1];
        x[1] = 43; // Compliant
      }",
            ),
            ValidCase::ts(
                r"
      function indexChanges() {
        var nums = [];
        var i = 1;
        nums[i++] = 42;
        nums[i++] = 43;
        i += 1;
        nums[i] = 2;
        i += 1;
        nums[i] = 2;
      }",
            ),
        ],
        &[
            InvalidCase::ts(
                r#"
      fruits[1] = "banana";
      fruits[1] = "apple";"#,
                vec![ExpectedError::at("verifyIntendedIndex", 3, 7)],
            ),
            InvalidCase::ts(
                r#"
      fruits[1] = "banana";
    //^^^^^^^^^^^^^^^^^^^^>
      fruits[1] = "apple";
    //^^^^^^^^^^^^^^^^^^^"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r#"
      fruits[1] = "banana";
      fruits[2] = "orange";
      fruits[1] = "apple";"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r#"
      this.fruits[1] = "banana";
      this.fruits[1] = "apple";"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r#"
      this.fruits[1] = "banana";
      this.fruits[1] = foo(this.bar);"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r#"
      for (var i = 0; i < 10; i++) {
        fruits[i] = "melon";
        fruits[i] = "pear";
        fruits[i++] = "another";
      }"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r#"
        myMap.set("key", 1);
        myMap.set("key", 2);
        myMap.clear();
        myMap.set("key", 1);"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r"
        mySet.add(1);
        mySet.add(2);
        mySet.add(3);
        mySet.add(2);
        mySet.clear();
        mySet.add(2);",
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
            InvalidCase::ts(
                r"
      function switchTest(kind) {
        var result = [];
        switch (kind) {
          case 1:
            result[1] = 1;
            result[1] = 2;
            break;
          case 2:
            result[2] = 1;
            result[2] = 2;
            break;
        }
      }",
                vec![
                    ExpectedError::id("verifyIntendedIndex"),
                    ExpectedError::id("verifyIntendedIndex"),
                ],
            ),
            InvalidCase::ts(
                r#"
        fruits[''] = "banana";
        fruits[''] = "apple";"#,
                vec![ExpectedError::id("verifyIntendedIndex")],
            ),
        ],
    );
}
