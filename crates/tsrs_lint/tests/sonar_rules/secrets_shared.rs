//! Integration tests for `sonar_rules::shared::secrets` ported from
//! `internal/sonar/secrets/secret_exclusion_test.go`.

use regex::Regex;
use tsrs_lint::sonar_rules::shared::secrets::{
    compiled_patterns, has_pattern_rewrite, is_exact_excluded_secret_value,
    is_excluded_secret_value, match_at_most_five_chars, match_four_repeated, shannon_entropy,
    unsupported_patterns, v8_log,
};

const KNOWN_NON_SECRETS: &[(&str, &str)] = &[
    ("", "FAKE_VALUE"),
    ("abc", "FAKE_VALUE"),
    ("samplepassword", "FAKE_VALUE"),
    ("EXAMPLE_SECRET", "FAKE_VALUE"),
    ("deadbeef", "FAKE_VALUE"),
    ("qwerty", "FAKE_VALUE"),
    ("${secret}", "FAKE_VALUE"),
    ("#{{secret}}", "FAKE_VALUE"),
    ("$foo_bar", "FAKE_VALUE"),
    ("password1234", "FAKE_VALUE"),
    ("passwd", "FAKE_VALUE"),
    ("p@ssword", "FAKE_VALUE"),
    ("p@ssw0rd", "FAKE_VALUE"),
    ("undefined", "FAKE_VALUE"),
    ("true", "FAKE_VALUE"),
    ("null", "FAKE_VALUE"),
    ("(bool)True", "FAKE_VALUE"),
    ("(bool)False", "FAKE_VALUE"),
    ("yourpassword", "FAKE_VALUE"),
    ("abbbbc", "FAKE_VALUE"),
    ("111111", "FAKE_VALUE"),
    ("1fj28...askn3i", "FAKE_VALUE"),
    ("admin123", "FAKE_VALUE"),
    ("vncpass", "FAKE_VALUE"),
    ("super-secret-p4ssw0rd", "FAKE_VALUE"),
    ("arn:aws:secretsmanager:us-east-1:123456789012:secret:db-pass", "FAKE_VALUE"),
    ("hunter2", "SECRET"),
    ("letmein", "SECRET"),
    ("abc123", "SECRET"),
    ("changeme", "SECRET"),
    ("changeit", "SECRET"),
    ("unknown", "SECRET"),
    ("optional", "SECRET"),
    ("enabled", "SECRET"),
    ("disabled", "SECRET"),
    ("string", "SECRET"),
    ("random", "SECRET"),
    ("token", "SECRET"),
    ("__api_key__", "PLACEHOLDER"),
    ("TODO: fill in", "PLACEHOLDER"),
    ("FIXME: fill in", "PLACEHOLDER"),
    ("${env_var}", "PLACEHOLDER"),
    ("value-${env_var}", "PLACEHOLDER"),
    ("#{{db_host}}", "PLACEHOLDER"),
    ("((vault_ref))", "PLACEHOLDER"),
    ("$(get_key)", "PLACEHOLDER"),
    ("`get_key`", "PLACEHOLDER"),
    ("$MY_VAR", "PLACEHOLDER"),
    ("{db_host}", "PLACEHOLDER"),
    ("%{db_host}", "PLACEHOLDER"),
    ("{{db_host}}", "PLACEHOLDER"),
    ("System.getenv(\"DB_HOST\")", "PLACEHOLDER"),
    ("process.env.HOST", "PLACEHOLDER"),
    ("%GITHUB_TOKEN%", "PLACEHOLDER"),
    ("config['db_url']", "PLACEHOLDER"),
    ("Read-Host", "PLACEHOLDER"),
    ("<db-host>", "PLACEHOLDER"),
    ("<api_endpoint>", "PLACEHOLDER"),
    ("(config_ref)", "PLACEHOLDER"),
    ("[db_url]", "PLACEHOLDER"),
    ("%(db_url)s", "PLACEHOLDER"),
    ("@variables('host')", "PLACEHOLDER"),
    ("encrypted:YWJjZGVm", "ENCRYPTED"),
    ("{cipher}1e3faa2cdab2deae117dca102e52922a", "ENCRYPTED"),
    ("enc[QUJDRA==]", "ENCRYPTED"),
    ("ENC{QUJDRA==}", "ENCRYPTED"),
    ("%enc{QUJDRA==}", "ENCRYPTED"),
    ("ENC(QUJDRA==)", "ENCRYPTED"),
    ("op://vault/item/key", "REFERENCE"),
    ("VAULT[path/to/key access_token]", "REFERENCE"),
    ("/var/keys/gsa-key.json", "STRUCTURED_FORMAT"),
    ("v1.2.3", "STRUCTURED_FORMAT"),
    (">=1.0.0", "STRUCTURED_FORMAT"),
    ("~1.4.5-alpha", "STRUCTURED_FORMAT"),
    ("4.0.9(@types/node@22.13.4)", "STRUCTURED_FORMAT"),
    ("oci://localhost:5001", "STRUCTURED_FORMAT"),
    ("https://svc:Xk9Lm2Qp7Rs4Tv1Wz0@db.internal:5432/Xk9Lm2Qp7Rs4Tv1Wz0?token=Xk9Lm2Qp7Rs4Tv1Wz0#Xk9Lm2Qp7Rs4Tv1Wz0", "STRUCTURED_FORMAT"),
];

const SECRET_CANDIDATES: &[&str] = &[
    "Xk9Lm2Qp7Rs4Tv1Wz0",
    "9f8e7d6c5b4a392817",
    "Tr0ub4dor&3xpl0!t",
    "prefix(bool)True",
    "(bool)FalseSuffix",
    "__not_closed",
    "mytoken123",
    "this_should_remain_unknown",
];

const UPSTREAM_PATTERNS: &[&str] = &[
    "^.{0,5}$",
    "sample|example|placeholder|replace|change|foo|bar|test|fake|abcd",
    "redacted|cafebabe|deadbeef|whatever|123456|admin|pass|secret|default|dummy|qwerty|setting|obfuscated",
    "^(my)?pass(word|wd)?\\d{0,5}$",
    "p[@a]ssw[o0]rd",
    "^(?:none|undefined|null|true|false|yes|no|1|0)$",
    "^\\(bool\\)(?:true|false)$",
    "^your",
    "(?<repeated>.)\\k<repeated>{3}",
    "\\.\\.\\.",
    "^(?:\\\\)?\\${1,2}\\{[^}]+\\}",
    "(?:\\\\)?\\${1,2}\\{[^}]+\\}$",
    "^\\#{1,2}[{(]",
    "^\\(\\(.*\\)\\)$",
    "^\\$\\(",
    "^`[^`]+`$",
    "^(?:\\\\)?\\${1,2}\\w+\\${0,2}$",
    "^%?\\{[^}]+\\}$",
    "^\\{{2,}[^}]+\\}{2,}",
    "\\b(get)?env(iron)?\\b",
    "process\\.env\\.",
    "^%[^%]+%$",
    "config[\\(\\[]",
    "Read-Host",
    "^<[\\w\\.\\t -]{1,10}>",
    "^<[^>]+>$",
    "^\\\\?\\([^)]+\\)$",
    "^\\[[^\\]]+\\]$",
    "^%\\([^)]+\\)s$",
    "^@\\w+\\([^)]*\\)$",
    "^__.+__$",
    "^(?:todo|fixme)\\b",
    "^encrypted:[a-zA-Z0-9+\\/]+={0,2}$",
    "^\\{cipher\\}",
    "^enc\\[",
    "^%?enc\\{",
    "^enc\\([^)]*\\)$",
    "^arn:aws:secretsmanager:",
    "^op:\\/[\\S\\ ]+$",
    "^vault\\[",
    "^(?:/[a-z0-9_.-]+){3,}$",
    "^(?:>=?|<=?|[~^])?v?(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)(?:-((?:0|[1-9]\\d*|\\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\\.(?:0|[1-9]\\d*|\\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\\+([0-9a-zA-Z-]+(?:\\.[0-9a-zA-Z-]+)*))?$",
    "^v?\\d+(?:\\.\\d+)+(?:\\([^()]*\\))+$",
    "^[a-zA-Z][a-zA-Z0-9+.-]*://\\S+$",
];

const JS_DIFFERENTIAL_CASES: &[(&str, &[usize], bool)] = &[
    ("", &[0], false),
    (" ", &[0], false),
    ("abcde", &[0, 1], false),
    ("abcdef", &[1], false),
    ("\u{1F600}\u{1F600}", &[0], false),
    ("\u{1F600}\u{1F600}\u{1F600}", &[], false),
    ("\n", &[], false),
    ("a\n", &[], false),
    ("aaaa\n", &[8], false),
    ("aaa\naaa", &[], false),
    ("\u{2028}", &[], false),
    ("abc\u{2029}", &[], false),
    ("\u{017F}ample", &[], false),
    ("sample", &[1], false),
    ("SAMPLE", &[1], false),
    ("Kelvin", &[], false),
    ("tokeK", &[0], false),
    ("str\u{0130}ng", &[], false),
    ("STRING", &[], true),
    ("Token", &[0], true),
    ("TOKEN", &[0], true),
    ("\u{017F}ecret", &[], false),
    ("\u{212A}elvin", &[], false),
    ("\u{017F}\u{017F}\u{017F}\u{017F}", &[0, 8], false),
    ("KKKK", &[0, 8], false),
    ("kKkK", &[0, 8], false),
    ("sSsS", &[0, 8], false),
    ("\u{01C6}\u{01C5}\u{01C4}\u{01C6}", &[0, 8], false),
    ("\u{1F80}\u{1F88}\u{1F80}\u{1F88}", &[0], false),
    ("\u{1F80}\u{1F80}\u{1F80}\u{1F80}", &[0, 8], false),
    ("\u{00DF}\u{00DF}\u{00DF}\u{00DF}", &[0, 8], false),
    ("\u{0131}I\u{0131}I", &[0], false),
    ("iIiI", &[0, 8], false),
    ("\u{00E9}\u{00C9}\u{00E9}\u{00C9}", &[0, 8], false),
    ("op:/a b", &[38], false),
    ("op:/a\u{00A0}b", &[], false),
    ("op:/ a", &[38], false),
    ("op:/\u{3000}", &[0], false),
    ("op:/\u{FEFF}", &[0], false),
    ("op:/\u{180E}", &[0, 38], false),
    ("http://a b", &[], false),
    ("http://a\u{00A0}b", &[], false),
    ("http://a\u{FEFF}b", &[], false),
    ("http://a\u{180E}b", &[43], false),
    ("x://\u{2028}", &[], false),
    ("abc", &[0], false),
    ("samplepassword", &[1, 2, 4], false),
    ("EXAMPLE_SECRET", &[1, 2], false),
    ("deadbeef", &[2], false),
    ("qwerty", &[2], false),
    ("${secret}", &[2, 10, 11], false),
    ("#{{secret}}", &[2, 12], false),
    ("$foo_bar", &[1, 16], false),
    ("password1234", &[2, 3, 4], false),
    ("passwd", &[2, 3], false),
    ("p@ssword", &[4], false),
    ("p@ssw0rd", &[4], false),
    ("undefined", &[5], false),
    ("true", &[0, 5], false),
    ("null", &[0, 5], false),
    ("(bool)True", &[6], false),
    ("(bool)False", &[6], false),
    ("yourpassword", &[2, 4, 7], false),
    ("abbbbc", &[8], false),
    ("111111", &[8], false),
    ("1fj28...askn3i", &[9], false),
    ("admin123", &[2], false),
    ("vncpass", &[2], false),
    ("super-secret-p4ssw0rd", &[2], false),
    ("arn:aws:secretsmanager:us-east-1:123456789012:secret:db-pass", &[2, 37], false),
    ("hunter2", &[], true),
    ("letmein", &[], true),
    ("abc123", &[], true),
    ("changeme", &[1], true),
    ("changeit", &[1], true),
    ("unknown", &[], true),
    ("optional", &[], true),
    ("enabled", &[], true),
    ("disabled", &[], true),
    ("string", &[], true),
    ("random", &[], true),
    ("token", &[0], true),
    ("__api_key__", &[30], false),
    ("TODO: fill in", &[31], false),
    ("FIXME: fill in", &[31], false),
    ("${env_var}", &[10, 11], false),
    ("value-${env_var}", &[11], false),
    ("#{{db_host}}", &[12], false),
    ("((vault_ref))", &[13], false),
    ("$(get_key)", &[14], false),
    ("`get_key`", &[15], false),
    ("$MY_VAR", &[16], false),
    ("{db_host}", &[17], false),
    ("%{db_host}", &[17], false),
    ("{{db_host}}", &[18], false),
    ("System.getenv(\"DB_HOST\")", &[19], false),
    ("process.env.HOST", &[19, 20], false),
    ("%GITHUB_TOKEN%", &[21], false),
    ("config['db_url']", &[22], false),
    ("Read-Host", &[23], false),
    ("<db-host>", &[24, 25], false),
    ("<api_endpoint>", &[25], false),
    ("(config_ref)", &[26], false),
    ("[db_url]", &[27], false),
    ("%(db_url)s", &[28], false),
    ("@variables('host')", &[29], false),
    ("encrypted:YWJjZGVm", &[32], false),
    ("{cipher}1e3faa2cdab2deae117dca102e52922a", &[33], false),
    ("enc[QUJDRA==]", &[34], false),
    ("ENC{QUJDRA==}", &[35], false),
    ("%enc{QUJDRA==}", &[35], false),
    ("ENC(QUJDRA==)", &[36], false),
    ("op://vault/item/key", &[38, 43], false),
    ("VAULT[path/to/key access_token]", &[39], false),
    ("/var/keys/gsa-key.json", &[40], false),
    ("v1.2.3", &[41], false),
    (">=1.0.0", &[41], false),
    ("~1.4.5-alpha", &[41], false),
    ("4.0.9(@types/node@22.13.4)", &[42], false),
    ("oci://localhost:5001", &[43], false),
    ("https://svc:Xk9Lm2Qp7Rs4Tv1Wz0@db.internal:5432/Xk9Lm2Qp7Rs4Tv1Wz0?token=Xk9Lm2Qp7Rs4Tv1Wz0#Xk9Lm2Qp7Rs4Tv1Wz0", &[43], false),
    ("Xk9Lm2Qp7Rs4Tv1Wz0", &[], false),
    ("9f8e7d6c5b4a392817", &[], false),
    ("Tr0ub4dor&3xpl0!t", &[], false),
    ("prefix(bool)True", &[], false),
    ("(bool)FalseSuffix", &[], false),
    ("__not_closed", &[], false),
    ("mytoken123", &[], false),
    ("this_should_remain_unknown", &[], false),
    ("\u{00A0}", &[0], false),
    ("To\u{212A}en", &[0], true),
    ("TO\u{212A}EN", &[0], true),
    ("\u{212A}\u{212A}\u{212A}\u{212A}", &[0, 8], false),
    ("\u{017F}S\u{017F}S", &[0], false),
    ("\u{01C4}\u{01C4}\u{01C4}\u{01C4}", &[0, 8], false),
    ("\u{1F08}\u{0399}\u{1F08}\u{0399}\u{1F08}\u{0399}\u{1F08}\u{0399}", &[], false),
    ("OP:/A B", &[38], false),
    ("OP:/A\u{00A0}B", &[], false),
    ("OP:/\u{180E}", &[0, 38], false),
    ("HTTP://A\u{180E}B", &[43], false),
    ("samplepassword\n", &[1, 2, 4], false),
    ("\u{017F}amplepa\u{017F}\u{017F}word", &[], false),
    ("pa\u{017F}\u{017F}word1234", &[], false),
    ("(bool)Fal\u{017F}e", &[], false),
    ("yourpa\u{017F}\u{017F}word", &[7], false),
    ("un\u{212A}nown", &[], true),
    ("di\u{017F}abled", &[], false),
    ("\u{017F}tring", &[], false),
    ("to\u{212A}en", &[0], true),
    ("Sy\u{017F}tem.getenv(\"DB_HOST\")", &[19], false),
    ("proce\u{017F}\u{017F}.env.HOST", &[19], false),
    ("Read-Ho\u{017F}t", &[], false),
    ("<db-ho\u{017F}t>", &[25], false),
    ("%(db_url)\u{017F}", &[], false),
    ("@variable\u{017F}('ho\u{017F}t')", &[], false),
    ("/var/key\u{017F}/g\u{017F}a-key.j\u{017F}on", &[], false),
    ("/var/\u{212A}eys/gsa-\u{212A}ey.json", &[], false),
    ("http\u{017F}://\u{017F}vc:Xk9Lm2Qp7R\u{017F}4Tv1Wz0@db.internal:5432/Xk9Lm2Qp7R\u{017F}4Tv1Wz0?token=Xk9Lm2Qp7R\u{017F}4Tv1Wz0#Xk9Lm2Qp7R\u{017F}4Tv1Wz0", &[], false),
];

const V8_LOG_RATIONAL_CASES: &[(f64, f64, u64)] = &[
    (4.0, 13.0, 0xbff2_dbc5_5768_deb2_u64),
    (5.0, 13.0, 0xbfee_938c_bceb_16dc_u64),
    (5.0, 14.0, 0xbff0_7952_35c1_ea1c_u64),
    (8.0, 15.0, 0xbfe4_1d8f_e846_72ae_u64),
    (13.0, 16.0, 0xbfca_93ed_3c8a_d9e4_u64),
    (13.0, 18.0, 0xbfd4_d3b8_79d0_29ab_u64),
    (3.0, 19.0, 0xbffd_8881_915c_634e_u64),
    (11.0, 19.0, 0xbfe1_7d49_3a15_ef82_u64),
    (12.0, 19.0, 0xbfdd_68fa_4988_a57e_u64),
    (11.0, 21.0, 0xbfe4_b12b_73c1_dd94_u64),
    (1.0, 22.0, 0xc008_ba74_773d_c5c8_u64),
    (15.0, 22.0, 0xbfd8_82f1_ef83_ed46_u64),
    (8.0, 23.0, 0xbff0_e597_7d2c_10fa_u64),
    (9.0, 23.0, 0xbfee_064e_0c92_c396_u64),
    (14.0, 23.0, 0xbfdf_c59f_37cf_c244_u64),
    (13.0, 24.0, 0xbfe3_9e8d_4582_82a0_u64),
    (17.0, 25.0, 0xbfd8_aeb1_af98_6dcb_u64),
    (8.0, 26.0, 0xbff2_dbc5_5768_deb2_u64),
    (9.0, 26.0, 0xbff0_f954_e086_2f84_u64),
    (10.0, 26.0, 0xbfee_938c_bceb_16dc_u64),
    (5.0, 27.0, 0xbffa_fb7d_7819_7bec_u64),
    (10.0, 28.0, 0xbff0_7952_35c1_ea1c_u64),
    (3.0, 29.0, 0xc002_2643_8e77_7c9a_u64),
    (11.0, 29.0, 0xbfef_0554_513b_1b4c_u64),
    (12.0, 29.0, 0xbfec_3c88_3be9_7e88_u64),
    (16.0, 30.0, 0xbfe4_1d8f_e846_72ae_u64),
    (5.0, 31.0, 0xbffd_315a_9934_c980_u64),
    (13.0, 31.0, 0xbfeb_cf28_757e_7c24_u64),
    (15.0, 31.0, 0xbfe7_3ae0_3d0f_8cec_u64),
    (11.0, 32.0, 0xbff1_15e0_0e73_223e_u64),
    (26.0, 32.0, 0xbfca_93ed_3c8a_d9e4_u64),
    (20.0, 33.0, 0xbfe0_0659_e587_54fe_u64),
    (29.0, 33.0, 0xbfc0_8a02_907b_ab24_u64),
    (23.0, 34.0, 0xbfd9_03f4_1f3a_d02b_u64),
    (6.0, 35.0, 0xbffc_37a8_abf5_c788_u64),
    (1.0, 1.0, 0x0000_0000_0000_0000_u64),
    (1.0, 2.0, 0xbfe6_2e42_fefa_39ef_u64),
    (1.0, 3.0, 0xbff1_93ea_7aad_030b_u64),
    (2.0, 3.0, 0xbfd9_f323_ecbf_984d_u64),
    (1.0, 4.0, 0xbff6_2e42_fefa_39ef_u64),
    (3.0, 4.0, 0xbfd2_6962_1134_db92_u64),
    (1.0, 10.0, 0xc002_6bb1_bbb5_5515_u64),
    (7.0, 10.0, 0xbfd6_d3c3_24e1_3f50_u64),
    (1.0, 100.0, 0xc012_6bb1_bbb5_5515_u64),
    (99.0, 100.0, 0xbf84_9545_3e6f_d4bc_u64),
];

const V8_LOG_EDGE_CASES: &[(u64, u64)] = &[
    (0x3ff0_0000_0000_0000_u64, 0x0000_0000_0000_0000_u64),
    (0x4000_0000_0000_0000_u64, 0x3fe6_2e42_fefa_39ef_u64),
    (0x3fe0_0000_0000_0000_u64, 0xbfe6_2e42_fefa_39ef_u64),
    (0x4010_0000_0000_0000_u64, 0x3ff6_2e42_fefa_39ef_u64),
    (0x3ff0_0000_8000_0000_u64, 0x3e9f_ffff_8000_02ab_u64),
    (0x3ff0_0000_0000_0001_u64, 0x3caf_ffff_ffff_ffff_u64),
    (0x4000_0000_4000_0000_u64, 0x3fe6_2e43_7efa_38ef_u64),
    (0x3fef_ffff_8000_0000_u64, 0xbe90_0000_2000_0055_u64),
    (0x0010_0000_0000_0000_u64, 0xc086_232b_dd7a_bcd2_u64),
    (0x0000_0000_0000_0001_u64, 0xc087_4385_446d_71c3_u64),
    (0x0000_0000_0100_0000_u64, 0xc086_be6f_b273_9468_u64),
    (0x3ff6_a09e_667f_3bcd_u64, 0x3fd6_2e42_fefa_39f0_u64),
    (0x3fe6_a09e_667f_3bcd_u64, 0xbfd6_2e42_fefa_39ee_u64),
    (0x3ff8_0000_0000_0000_u64, 0x3fd9_f323_ecbf_984c_u64),
    (0x4024_0000_0000_0000_u64, 0x4002_6bb1_bbb5_5516_u64),
];

const SHANNON_ENTROPY_CASES: &[(&str, u64)] = &[
    ("", 0x0000_0000_0000_0000_u64),
    ("aaaaabbbbbbbbbbbbb", 0x3feb_46e7_39a7_b290_u64),
    ("a", 0x0000_0000_0000_0000_u64),
    ("aaaa", 0x0000_0000_0000_0000_u64),
    ("abcd", 0x4000_0000_0000_0000_u64),
    ("xK9#mP2$vL5nQ8wR", 0x4010_0000_0000_0000_u64),
    ("0123456789abcdef9876", 0x400f_601b_d646_703e_u64),
    ("a1b2c3d4e5f6g7h8i9j0", 0x4011_49a7_84bc_d1b9_u64),
    ("\u{1F600}\u{1F600}a", 0x3fef_c7f0_e38a_5510_u64),
    ("\u{00E9}\u{1F600}x9", 0x3ffd_b87e_758f_6be9_u64),
    ("Tr0ub4dor&3xpl0!t", 0x400e_d13d_d5f4_66b7_u64),
    ("correct horse battery staple", 0x400b_f51a_fb22_50e2_u64),
    ("9f8e7d6c5b4a392817", 0x400e_b156_f8f5_12c0_u64),
    ("abababbbbb", 0x3fec_3388_f8ce_aa0a_u64),
    ("aaabababaaaaaaababbaaaaaabbbaa", 0x3fec_3388_f8ce_aa0a_u64),
    ("aa1b1bb111a1b11b1a1b1baa1bab11a1abb", 0x3ff8_d727_6a65_3c56_u64),
    ("ababbba", 0x3fef_86fd_27eb_b77f_u64),
    ("abb", 0x3fed_62ad_f1ea_257b_u64),
    ("baa1a11", 0x3ff7_2e59_4dd5_f84a_u64),
    ("bacababcbbaabcabbabbcacbbaacabacababca", 0x3ff8_82e9_cdb9_b568_u64),
    ("aaaaaaaaaaaaababababababbabbaaaaabbbab", 0x3fed_a880_7421_30aa_u64),
    ("aaabbabaa", 0x3fed_62ad_f1ea_257b_u64),
    ("\u{1F600}###\u{00E9}a#\u{00E9}##1\u{1F600}\u{1F600}aa\u{00E9}##1aa1a\u{1F600}a#\u{1F600}\u{00E9}#\u{00E9}\u{00E9}aa\u{1F600}#", 0x4000_9daf_be86_2e14_u64),
    ("cbaaacbcbcacabcbcaccb", 0x3ff8_e810_dd1a_6e09_u64),
    ("11a1aaa1baaa1aa1abb1ab111abbb1b", 0x3ff9_0927_a98f_e387_u64),
    ("7ge6gbjd3h46h2h3", 0x400a_9f5f_d8a9_063f_u64),
    ("c69i6f265dg808", 0x400a_9951_c015_2fe2_u64),
    ("a1aa1b11bbbab1bbb1bbb11abbbbabba1aaaaabb", 0x3ff8_3f3e_b20c_210e_u64),
    ("bbbbaabbababbaaaabaababaaaababaabbba", 0x3fef_edc0_890f_37ab_u64),
    ("aba11111bb1b1", 0x3ff6_b680_aa53_225d_u64),
    ("67895d2c1dc6b963da4i4b9gaf7iddia63", 0x400e_6057_a48d_5f08_u64),
    ("1a11baab11b1b1aaa11bba1ba1ba1a11aa1b11b", 0x3ff8_c812_9002_3123_u64),
    ("caccccbabacccbcbccaccbcbbbb", 0x3ff6_d820_a469_7341_u64),
    ("iddi5gb2ci982aah477f", 0x400d_7935_5067_4209_u64),
    ("eb2h14098e272", 0x4009_7258_90b0_aed0_u64),
    ("i522b008ii6j2ggh643a", 0x400c_5f1b_9754_e0a1_u64),
    ("1ba1b111a1", 0x3ff5_ef69_e3f9_d53f_u64),
    ("bbabcaac", 0x3ff8_fafe_c548_31f2_u64),
    ("b1bba1abba1aa1b1aabbaa1abbb1babb", 0x3ff8_7ef3_439d_5a68_u64),
    ("ababaaa", 0x3feb_9eaf_06cf_f495_u64),
    ("c5i09f85aa8185", 0x4007_e1bf_49fa_ede1_u64),
    ("aabbaababbaaaababaa", 0x3fee_61e9_3166_cd07_u64),
    ("abcbbbaabaabbbabbcccbaccaabacaaaaa", 0x3ff8_5440_12d4_7f70_u64),
    ("hefh5aefjc2dgi73h0jjdci78824105", 0x4010_0252_9091_fdf2_u64),
    ("f0aa2f13ig6deh547ejjfej5i1", 0x400e_c0ba_eea2_8b46_u64),
    ("bbabaaababbbbbaaababbaba", 0x3fef_d6ea_6c22_65c1_u64),
    ("11a", 0x3fed_62ad_f1ea_257b_u64),
    ("bbababbbaabaaaaabbaabbbbbbbaaabaabaabbbb", 0x3fef_c4ce_ee85_d212_u64),
];

#[test]
fn test_corpus_is_populated() {
    assert!(!KNOWN_NON_SECRETS.is_empty(), "corpus declares no known non-secrets");
    assert!(!SECRET_CANDIDATES.is_empty(), "corpus declares no secret candidates");
    assert!(!compiled_patterns().is_empty(), "no upstream pattern was compiled");
}

#[test]
fn test_every_upstream_pattern_compiles() {
    let unsupported = unsupported_patterns();
    assert!(
        unsupported.is_empty(),
        "patterns rejected by the engine exclude nothing: {unsupported:?}"
    );
}

#[test]
fn test_every_compiled_pattern_is_exercised_by_corpus() {
    let mut unexercised = Vec::new();
    for p in compiled_patterns() {
        let hit = KNOWN_NON_SECRETS.iter().any(|(value, _)| p.is_match(value));
        if !hit {
            unexercised.push(p.source.as_str());
        }
    }
    assert!(unexercised.is_empty(), "patterns matching no known non-secret: {unexercised:?}");
}

#[test]
fn test_excludes_every_known_non_secret() {
    for &(value, category) in KNOWN_NON_SECRETS {
        assert!(
            is_excluded_secret_value(value),
            "known non-secret {value:?} ({category}) would be reported"
        );
    }
}

#[test]
fn test_excludes_exact_match_values_regardless_of_case() {
    let patterns = compiled_patterns();
    let mut exact_only = Vec::new();
    for &(value, _) in KNOWN_NON_SECRETS {
        if !patterns.iter().any(|p| p.is_match(value)) {
            exact_only.push(value);
        }
    }
    assert!(!exact_only.is_empty(), "no known non-secret relies on the exact-match set alone");
    for value in exact_only {
        let upper = value.to_uppercase();
        assert!(
            is_excluded_secret_value(&upper),
            "exact-match exclusion is no longer case-insensitive for {upper:?}"
        );
    }
}

#[test]
fn test_excludes_no_secret_candidate() {
    for &value in SECRET_CANDIDATES {
        assert!(
            !is_excluded_secret_value(value),
            "real-looking secret {value:?} would be silently hidden"
        );
    }
}

#[test]
fn test_differential_against_javascript() {
    let compiled = compiled_patterns();
    let sources: Vec<&str> = compiled.iter().map(|p| p.source.as_str()).collect();
    assert_eq!(sources, UPSTREAM_PATTERNS, "pattern list differs from JS reference");

    let mut covered = vec![false; compiled.len()];
    for &(value, expected_indices, expected_exact) in JS_DIFFERENTIAL_CASES {
        for &idx in expected_indices {
            covered[idx] = true;
        }
        let mut any_pattern = false;
        for (i, p) in compiled.iter().enumerate() {
            let got = p.is_match(value);
            any_pattern = any_pattern || got;
            let want = expected_indices.contains(&i);
            assert_eq!(
                got, want,
                "pattern {i} {:?} on {value:?}: got {got}, JS {want}",
                p.source
            );
        }
        assert_eq!(
            is_excluded_secret_value(value),
            any_pattern || expected_exact,
            "is_excluded_secret_value({value:?})"
        );
        assert_eq!(
            is_exact_excluded_secret_value(value),
            expected_exact,
            "exact match on {value:?}"
        );
    }
    for (i, &is_covered) in covered.iter().enumerate() {
        assert!(is_covered, "reference data never matches pattern {i} {:?}", compiled[i].source);
    }
}

#[test]
fn test_non_rewritten_patterns_avoid_engine_sensitive_constructs() {
    assert_eq!(unsupported_patterns(), [] as [&str; 0]);
    // Unescaped dot, \s \S \W \D, lookaround, backreference, \u escapes, \p classes, \c.
    let risky =
        Regex::new(r"(^|[^\\])\.|\\[sSWD]|\(\?[<=!]|\\k|\\[0-9]|\\u|\\p|\\P|\\c").expect("valid");
    let char_class = Regex::new(r"\[(\\.|[^\]\\])*\]").expect("valid");
    for p in compiled_patterns() {
        if has_pattern_rewrite(&p.source) {
            continue;
        }
        let stripped = char_class.replace_all(&p.source, "[]");
        assert!(
            !risky.is_match(&stripped),
            "pattern {:?} uses a construct that differs between JS and Rust regex and has no rewrite",
            p.source
        );
    }
}

#[test]
fn test_match_at_most_five_chars() {
    let cases: &[(&str, bool)] = &[
        ("", true),
        ("abcde", true),
        ("abcdef", false),
        ("ab\n", false),
        ("\r", false),
        ("a\u{2028}", false),
        ("a\u{2029}b", false),
        ("\u{00A0}\u{3000}", true),
        ("\u{1F600}\u{1F600}", true),
        ("\u{1F600}\u{1F600}a", true),
        ("\u{1F600}\u{1F600}ab", false),
        ("\u{1F600}\u{1F600}\u{1F600}", false),
        ("\u{00E9}", true),
    ];
    for &(input, want) in cases {
        assert_eq!(
            match_at_most_five_chars(input),
            want,
            "match_at_most_five_chars({input:?})"
        );
    }
}

#[test]
fn test_match_four_repeated() {
    let cases: &[(&str, bool)] = &[
        ("aaaa", true),
        ("AaAa", true),
        ("xaaaay", true),
        ("aaa", false),
        ("aaabaaa", false),
        ("\u{017F}\u{017F}\u{017F}\u{017F}", true),
        ("\u{017F}s\u{017F}s", false),
        ("KKKK", true),
        ("kKkK", true),
        ("k\u{212A}k\u{212A}", false),
        ("\u{212A}\u{212A}\u{212A}\u{212A}", true),
        ("\u{01C6}\u{01C5}\u{01C4}\u{01C6}", true),
        ("\u{1F80}\u{1F88}\u{1F80}\u{1F88}", false),
        ("\u{1F80}\u{1F80}\u{1F80}\u{1F80}", true),
        ("\u{0131}I\u{0131}I", false),
        ("\u{00E9}\u{00C9}\u{00E9}\u{00C9}", true),
        ("a\naaa", false),
        ("aaa\naaa", false),
        ("\n\n\n\n", false),
        ("\u{2028}\u{2028}\u{2028}\u{2028}", false),
        ("    ", true),
        ("\u{1F600}\u{1F600}\u{1F600}\u{1F600}", false),
        ("ab\u{1F600}aaaa", true),
        ("aa\u{1F600}aa", false),
        ("1111", true),
    ];
    for &(input, want) in cases {
        assert_eq!(match_four_repeated(input), want, "match_four_repeated({input:?})");
    }
}

fn match_pattern(source_pattern: &str, input: &str) -> bool {
    for p in compiled_patterns() {
        if p.source == source_pattern {
            return p.is_match(input);
        }
    }
    panic!("no pattern {source_pattern:?}");
}

#[test]
fn test_rewritten_patterns() {
    let cases: &[(&str, &str, bool)] = &[
        (r"^\(\(.*\)\)$", "((abc))", true),
        (r"^\(\(.*\)\)$", "((a\nb))", false),
        (r"^\(\(.*\)\)$", "((a\u{2028}b))", false),
        (r"^\(\(.*\)\)$", "((a\rb))", false),
        (r"^\(\(.*\)\)$", "((a\u{00A0}b\u{1F600}))", true),
        (r"^\(\(.*\)\)$", "((abc)", false),
        (r"^__.+__$", "__x__", true),
        (r"^__.+__$", "____", false),
        (r"^__.+__$", "__a\u{2029}b__", false),
        (r"^__.+__$", "__not_closed", false),
        (r"^op:\/[\S\ ]+$", "op:/vault/my secret", true),
        (r"^op:\/[\S\ ]+$", "op:/a\tb", false),
        (r"^op:\/[\S\ ]+$", "op:/a\u{00A0}b", false),
        (r"^op:\/[\S\ ]+$", "op:/a\u{FEFF}b", false),
        (r"^op:\/[\S\ ]+$", "op:/a\u{000B}b", false),
        (r"^op:\/[\S\ ]+$", "op:/a\u{180E}b", true),
        (r"^op:\/[\S\ ]+$", "op:/", false),
        (r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$", "https://example.com/x", true),
        (r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$", "https://exa mple", false),
        (r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$", "https://a\u{00A0}b", false),
        (r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$", "https://a\u{3000}b", false),
        (r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$", "https://a\u{180E}b", true),
        (r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$", "1http://x", false),
        // JS /i without u does not fold U+017F / U+212A onto s / k.
        (
            r"sample|example|placeholder|replace|change|foo|bar|test|fake|abcd",
            "\u{017F}ample",
            false,
        ),
        (r"sample|example|placeholder|replace|change|foo|bar|test|fake|abcd", "SAMPLE", true),
        (r"^(?:/[a-z0-9_.-]+){3,}$", "/a/b/\u{212A}", false),
        (r"^(?:/[a-z0-9_.-]+){3,}$", "/A/B/K", true),
        (r"^(?:/[a-z0-9_.-]+){3,}$", "/a/b", false),
    ];
    for &(pattern, input, want) in cases {
        assert_eq!(match_pattern(pattern, input), want, "{pattern:?} on {input:?}");
    }
}

#[test]
fn test_exact_match_uses_js_lower_case() {
    let cases: &[(&str, bool)] = &[
        ("TOKEN", true),
        ("Changeit", true),
        ("str\u{0130}ng", false),
        ("\u{212A}elvin", false),
        ("toKen", true),
        ("token ", false),
        ("", true), // "" is excluded by ^.{0,5}$
    ];
    for &(input, want) in cases {
        assert_eq!(
            is_excluded_secret_value(input),
            want,
            "is_excluded_secret_value({input:?})"
        );
    }
    // Exact set alone: U+0130 lower-cases to i + U+0307 in JS, not plain i.
    assert!(
        !is_exact_excluded_secret_value("str\u{0130}ng"),
        "U+0130 must not fold into the exact-match set"
    );
    assert!(
        !is_exact_excluded_secret_value("\u{212A}"),
        "single Kelvin sign is not an exact value"
    );
    assert!(
        is_exact_excluded_secret_value("to\u{212A}en"),
        "Kelvin sign must lower-case to k, so to\\u212aen equals token"
    );
}

#[test]
fn test_v8_log_matches_node() {
    for &(c, n, want_bits) in V8_LOG_RATIONAL_CASES {
        let got = v8_log(c / n);
        assert_eq!(
            got.to_bits(),
            want_bits,
            "v8_log({c}/{n}) = {got} ({:#018x}), Node {} ({want_bits:#018x})",
            got.to_bits(),
            f64::from_bits(want_bits),
        );
    }
    for &(x_bits, want_bits) in V8_LOG_EDGE_CASES {
        let x = f64::from_bits(x_bits);
        let got = v8_log(x);
        assert_eq!(
            got.to_bits(),
            want_bits,
            "v8_log({x}) = {got} ({:#018x}), Node {} ({want_bits:#018x})",
            got.to_bits(),
            f64::from_bits(want_bits),
        );
    }
    assert_eq!(v8_log(2.0).to_bits(), std::f64::consts::LN_2.to_bits());
    assert_eq!(v8_log(0.0).to_bits(), f64::NEG_INFINITY.to_bits());
    assert_eq!(v8_log(-0.0).to_bits(), f64::NEG_INFINITY.to_bits());
    assert!(v8_log(-1.0).is_nan());
    assert!(v8_log(f64::NAN).is_nan());
    assert_eq!(v8_log(f64::INFINITY).to_bits(), f64::INFINITY.to_bits());
}

#[test]
fn test_shannon_entropy_matches_node() {
    for &(input, want_bits) in SHANNON_ENTROPY_CASES {
        let got = shannon_entropy(input);
        assert_eq!(
            got.to_bits(),
            want_bits,
            "shannon_entropy({input:?}) = {got} ({:#018x}), Node {} ({want_bits:#018x})",
            got.to_bits(),
            f64::from_bits(want_bits),
        );
    }
}
