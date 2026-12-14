//! Port of `SonarJS` rule `sql-queries` (S2077) from `internal/rules/sql_queries`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const SQL_QUERY_SIGNATURES: &[&str] = &[
    "pg.Client.query",
    "pg.Pool.query",
    "mysql.createConnection.query",
    "mysql.createPool.query",
    "mysql.createPoolCluster.query",
    "mysql2.createConnection.query",
    "mysql2.createPool.query",
    "mysql2.createPoolCluster.query",
    "sequelize.Sequelize.query",
    "sqlite3.Database.run",
    "sqlite3.Database.get",
    "sqlite3.Database.all",
    "sqlite3.Database.each",
    "sqlite3.Database.exec",
    "better-sqlite3.exec",
    "better-sqlite3.prepare",
    "mssql.ConnectionPool.query",
    "mssql.Request.query",
    "mssql.Request.batch",
    "mssql.Request.execute",
    "mysql2.createConnection.execute",
    "oracledb.getConnection.execute",
    "oracledb.getConnection.executeMany",
    "oracledb.getConnection.queryStream",
    "pg-promise.any",
    "pg-promise.each",
    "pg-promise.func",
    "pg-promise.many",
    "pg-promise.manyOrNone",
    "pg-promise.map",
    "pg-promise.multi",
    "pg-promise.multiResult",
    "pg-promise.none",
    "pg-promise.one",
    "pg-promise.oneOrNone",
    "pg-promise.proc",
    "pg-promise.query",
    "pg-promise.result",
    "knex.raw",
    "knex.whereRaw",
    "knex.havingRaw",
    "knex.groupByRaw",
    "knex.orderByRaw",
    "knex.joinRaw",
    "typeorm.createConnection.query",
    "typeorm.getConnection.query",
    "typeorm.getManager.query",
    "typeorm.getRepository.query",
];

fn build_safe_query_message() -> RuleMessage {
    RuleMessage {
        id: "safeQuery".into(),
        description: "Make sure that executing SQL queries is safe here.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct SqlQueries;

impl Rule for SqlQueries {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let has_type_information = sonar::is_required_parser_services(ctx);
        if is_import_expression(node) {
            return;
        }
        let fqn = if has_type_information {
            sonar::get_fully_qualified_name_ts(ctx, node)
        } else {
            sonar::callee(node).and_then(|c| sonar::get_fully_qualified_name(ctx, c))
        };
        let first_argument = node.arguments().first().copied().map(sonar::unparen);
        if let Some(fqn) = fqn
            && !fqn.is_empty()
            && SQL_QUERY_SIGNATURES.contains(&fqn.as_str())
            && is_questionable(first_argument)
            && let Some(callee) = sonar::callee(node)
        {
            ctx.report_node(callee, build_safe_query_message());
        }
    }
}

fn is_import_expression(node: P<Node>) -> bool {
    node.kind() == Kind::CallExpression
        && node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
}

fn is_estree_call_expression(node: P<Node>) -> bool {
    node.kind() == Kind::CallExpression
        && !is_import_expression(node)
        && !sonar::has_chain_expression_parent(node)
}

fn is_questionable(sql_query: Option<P<Node>>) -> bool {
    let Some(sql_query) = sql_query else {
        return false;
    };
    if is_template_with_var(sql_query) {
        return true;
    }
    if is_concatenation(sql_query) {
        return is_variable_concat(sql_query);
    }
    if !is_estree_call_expression(sql_query) {
        return false;
    }
    let Some(callee) = sonar::callee(sql_query) else {
        return false;
    };
    !sonar::has_chain_expression_parent(callee)
        && sonar::is_member_with_property(callee, &["concat", "replace"])
}

fn is_variable_concat(node: P<Node>) -> bool {
    let binary = node.as_binary_expression();
    let left = sonar::unparen(binary.left);
    let right = sonar::unparen(binary.right());
    if !is_hardcoded_literal(right) {
        return true;
    }
    if is_concatenation(left) {
        return is_variable_concat(left);
    }
    !is_hardcoded_literal(left)
}

fn is_template_with_var(node: P<Node>) -> bool {
    node.kind() == Kind::TemplateExpression
}

fn is_template_without_var(node: P<Node>) -> bool {
    node.kind() == Kind::NoSubstitutionTemplateLiteral
}

fn is_concatenation(node: P<Node>) -> bool {
    sonar::is_binary_plus(node)
}

fn is_hardcoded_literal(node: P<Node>) -> bool {
    sonar::is_literal(node) || is_template_without_var(node)
}
