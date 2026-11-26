use std::panic;
use bumpalo::Bump;
use reifydb_rql_frontend::ast;

#[test]
fn hunt_parser_inputs() {
	for source in ["TAKE 10", "TAKE -1", "TAKE 1.5", "TAKE 9223372036854775808", "TAKE true", "TAKE {1 + 1}", "CREATE banana", "CREATE DEFERRED TABLE foo { id: int4 }", "CREATE TRANSACTIONAL TABLE foo { id: int4 }"] {
		let result = panic::catch_unwind(|| {
			let bump = Bump::new();
			match ast::parse_str(&bump, source) {
				Ok(_) => "OK".to_string(),
				Err(error) => format!("ERROR {}", error.code),
			}
		});
		println!("{source:?}: {result:?}");
	}
}
