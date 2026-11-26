// Scratch probe (hunt worker): confirm parser/planner panics reach the engine API.
// Not for commit.

use std::panic::{AssertUnwindSafe, catch_unwind};

use reifydb_test_harness::engine::TestEngine;

fn probe(t: &TestEngine, label: &str, kind: &str, rql: &str) {
	let outcome = catch_unwind(AssertUnwindSafe(|| match kind {
		"query" => t.query_err(rql),
		"admin" => t.admin_err(rql),
		_ => t.command_err(rql),
	}));
	match outcome {
		Ok(diag) => println!("{label}: DIAGNOSTIC {}", diag.lines().next().unwrap_or("")),
		Err(_) => println!("{label}: PANIC"),
	}
}

#[test]
fn hunt_engine_probe() {
	let t = TestEngine::new();
	t.admin("CREATE NAMESPACE test");
	t.admin("CREATE TABLE test::t { id: int4 }");
	t.command("INSERT test::t [{ id: 1 }, { id: 2 }]");

	probe(&t, "take float", "query", "FROM test::t TAKE 1.5");
	probe(&t, "take overflow", "query", "FROM test::t TAKE 9223372036854775808");
	probe(&t, "take bool", "query", "FROM test::t TAKE true");
	probe(&t, "take expr", "query", "FROM test::t TAKE {1 + 1}");
	probe(&t, "create unknown", "admin", "CREATE banana");
	probe(&t, "take undefined var", "query", "FROM test::t TAKE $nope");
	probe(&t, "take negative var", "query", "LET $n = 0 - 1; FROM test::t TAKE $n");
	probe(&t, "take text var", "query", "LET $n = \"hi\"; FROM test::t TAKE $n");
	t.admin("CREATE TRANSACTIONAL VIEW test::v { id: int4 } AS { FROM test::t }");
	probe(&t, "view index hint", "query", "FROM test::v USING some_index");
	probe(&t, "table bad index hint", "query", "FROM test::t USING no_such_index");
	probe(&t, "view with assert", "admin",
		"CREATE TRANSACTIONAL VIEW test::va { id: int4 } AS { FROM test::t | ASSERT { id > 0 } }");
	probe(&t, "view with patch", "admin",
		"CREATE TRANSACTIONAL VIEW test::vp { id: int4 } AS { FROM test::t | PATCH { id: 1 } }");
	probe(&t, "create deferred table", "admin", "CREATE DEFERRED TABLE test::d { id: int4 }");
	probe(&t, "create transactional table", "admin", "CREATE TRANSACTIONAL TABLE test::d { id: int4 }");
}
