use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_equals_in_for_termination() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-equals-in-for-termination",
        &[ValidCase::ts(
            r"function compliant() {
  for (var i=0; i>10; i+=1){ }
  for (var i=0; i!=10; i*=1){ }
  for (var i=0; i!=10; i++){ }
  for (var i=10; i!=0; i--){ }
  for (var i=0; i!=10; i+=1){ }
  for (var i=10; i!=0; i-=1){ }
  for (var i=10; i!==0; i-=1){ }
  var j = 20;
  for (j=0; j!=10; j++){ }
  for (i = 0; checkSet[i] != null; i++){ }
  for (i = 0, k = 0; j != null; i++, k--){ }
  for (; checkSet[i] != null; i++ ){ }
  for (i = 0; foo(i) == 42; i++){ }
  for ( cur = event.target; cur != this; cur = cur.parentNode || this ){ }
  for (var i=0;; i+=1){ }
  for (var i=0; i!=10;){ }
  for (var i=0; i>=10;){ }
}",
        )],
        &[InvalidCase::ts(
            r#"function non_compliant() {
  for (var i=0; i!=2; i+=2){ }
//              ^^^^
  for (i=0; i==2; i+=2){ }
//          ^^^^
  for (i=10; i==0; i--){ }
  for (var i=0; i===10; i++){ }
//              ^^^^^^

  for(i=from, j=0; i!=to; i+=dir, j++){}

  for (var i=0; i!==2; i+=2){ }
//              ^^^^^

  for (var i=10; i!=0; i++){ }

  for (var i=0; i!=10; i-=1){ }

  for (var i="a"; i!=0; i-=1){ }

  var j = 20;
  for (j=0; j!=10; j--){ }

  for (i = 0, k = 0; k != null; i++, k--){ }

  for (var i=0; i!=10; i+=1){
    i++
  }

  var iii = 0;
  for (var i=0; iii!=10; iii+=1){
    iii++
  }
}"#,
            vec![
                ExpectedError::at("replaceOperator", 2, 17),
                ExpectedError::at("replaceOperator", 4, 13),
                ExpectedError::line("replaceOperator", 6),
                ExpectedError::at("replaceOperator", 7, 17),
                ExpectedError::line("replaceOperator", 10),
                ExpectedError::at("replaceOperator", 12, 17),
                ExpectedError::line("replaceOperator", 15),
                ExpectedError::line("replaceOperator", 17),
                ExpectedError::line("replaceOperator", 19),
                ExpectedError::line("replaceOperator", 22),
                ExpectedError::line("replaceOperator", 24),
                ExpectedError::line("replaceOperator", 26),
                ExpectedError::line("replaceOperator", 31),
            ],
        )],
    );
}
