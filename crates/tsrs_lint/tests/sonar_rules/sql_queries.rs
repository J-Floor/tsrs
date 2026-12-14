use std::path::PathBuf;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct TempFixtureDir(PathBuf);

impl TempFixtureDir {
    fn new(name: &str, tsconfig: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("tsrs_lint_sonar_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp fixture dir");
        std::fs::write(dir.join("tsconfig.json"), tsconfig).expect("write tsconfig.json");
        Self(dir)
    }
}

impl Drop for TempFixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MODULE_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "jsx": "preserve",
    "target": "esnext",
    "module": "commonjs",
    "moduleDetection": "force",
    "strict": true,
    "esModuleInterop": true,
    "lib": ["esnext"],
    "experimentalDecorators": true,
    "skipLibCheck": true,
    "skipDefaultLibCheck": true,
    "types": []
  },
  "include": ["**/*.ts", "**/*.tsx"]
}"#;

#[test]
fn test_sql_queries() {
    let dir = TempFixtureDir::new("sql_queries", MODULE_TSCONFIG);
    run_rule_tester(
        &dir.0,
        "sql-queries",
        &[
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(sql, [userInput], (err, res) => {});
      ",
            ),
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(sql, (err, res) => {});
      ",
            ),
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query();
      ",
            ),
            ValidCase::ts(
                r#"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query("SELECT * FROM FOO");
      "#,
            ),
            ValidCase::ts(
                r#"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query("SELECT *" + " FROM FOO" + " WHERE BAR");
      "#,
            ),
            ValidCase::ts(
                r#"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(foo("SELECT *" + userInput));
      "#,
            ),
            ValidCase::ts(
                "\n      const mysql = require('mysql');\n      const conn = mysql.createConnection();\n      conn.query(`SELECT * FROM FOO`);\n      ",
            ),
            ValidCase::ts(
                r#"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      sql = "select from " + userInput;
      conn.query(sql);
      "#,
            ),
            ValidCase::ts(
                r"
      const pg = require('pg');
      const client = new pg.Client();
      client.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const mysql2 = require('mysql2');
      const conn = mysql2.createConnection();
      conn.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const { Sequelize } = require('sequelize');
      const sequelize = new Sequelize();
      sequelize.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const sqlite3 = require('sqlite3');
      const db = new sqlite3.Database(':memory:');
      db.run(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const Database = require('better-sqlite3');
      const db = new Database(':memory:');
      db.exec(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const mssql = require('mssql');
      const pool = new mssql.ConnectionPool(config);
      pool.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const mssql = require('mssql');
      const request = new mssql.Request();
      request.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const oracledb = require('oracledb');
      const conn = oracledb.getConnection();
      conn.execute(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.raw(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.query(sql);
      ",
            ),
            ValidCase::ts(
                r"
      const typeorm = require('typeorm');
      const conn = typeorm.createConnection();
      conn.query(sql);
      ",
            ),
            ValidCase::ts(
                r#"
      import { query } from 'myDB';
      conn.query("select from " + userInput);
      "#,
            ),
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(x.foo());",
            ),
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(foo());",
            ),
            ValidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(concat());",
            ),
            ValidCase::ts(
                r#"import { geolocation as geo } from "@vercel/functions";
      const geo = geo(request);"#,
            ),
        ],
        &[
            InvalidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query('SELECT * FROM users WHERE id = ' + userId, (err, res) => {});",
                vec![
                    ExpectedError::at("safeQuery", 4, 7)
                        .with_description("Make sure that executing SQL queries is safe here."),
                ],
            ),
            InvalidCase::ts(
                r"
      import mysql2 from 'mysql2';
      const conn = mysql2.createConnection();
      conn.query('SELECT * FROM users WHERE id = ' + userId, (err, res => {}));
      ",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query('a' + 'b' + x);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query('a' + x + 'b');",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(x + 'a' + 'b');",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                "\n      const mysql = require('mysql');\n      const conn = mysql.createConnection();\n      conn.query(`a ${x} b`);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(x.concat());",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const mysql = require('mysql');
      const conn = mysql.createConnection();
      conn.query(x.replace());",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const mysql2 = require('mysql2');
      const conn = mysql2.createConnection();
      conn.execute('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const oracledb = require('oracledb');
      const conn = oracledb.getConnection();
      conn.execute('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                "\n      const oracledb = require('oracledb');\n      const conn = oracledb.getConnection();\n      conn.executeMany(`INSERT INTO users VALUES (${userId})`);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const oracledb = require('oracledb');
      const conn = oracledb.getConnection();
      conn.queryStream('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.query('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                "\n      const pgp = require('pg-promise');\n      const db = pgp()(config);\n      db.any(`SELECT * FROM users WHERE id = ${userId}`);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.one('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.none('DELETE FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.oneOrNone('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.many('SELECT * FROM users WHERE name = ' + name);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.manyOrNone('SELECT * FROM users WHERE name = ' + name);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.each('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.map('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.result('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.multi('SELECT 1; SELECT ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.multiResult('SELECT 1; SELECT ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.func('my_func_' + name);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const pgp = require('pg-promise');
      const db = pgp()(config);
      db.proc('my_proc_' + name);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.raw('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                "\n      const knex = require('knex');\n      const db = knex(config);\n      db.raw(`SELECT * FROM users WHERE id = ${userId}`);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.whereRaw('id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.havingRaw('count > ' + minCount);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.groupByRaw('category_' + col);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.orderByRaw(col + ' DESC');",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const knex = require('knex');
      const db = knex(config);
      db.joinRaw('NATURAL JOIN ' + tableName);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const typeorm = require('typeorm');
      const conn = typeorm.createConnection();
      conn.query('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                "\n      const typeorm = require('typeorm');\n      const conn = typeorm.getConnection();\n      conn.query(`SELECT * FROM users WHERE id = ${userId}`);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const typeorm = require('typeorm');
      const manager = typeorm.getManager();
      manager.query('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"
      const typeorm = require('typeorm');
      const repo = typeorm.getRepository();
      repo.query('SELECT * FROM users WHERE id = ' + userId);",
                vec![ExpectedError::id("safeQuery")],
            ),
            InvalidCase::ts(
                r"import * as mysql from 'mysql';
      const mycon = mysql.createConnection({ host, user, password, database });
      mycon.connect(function(error) {
        mycon.query('SELECT * FROM users WHERE id = ' + userinput, (err, res) => {});
      });",
                vec![ExpectedError::line("safeQuery", 4)],
            ),
        ],
    );
}
