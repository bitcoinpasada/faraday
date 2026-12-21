//! The mutation sweep of the database reader (docs/spec/07-tests.md §7.4).

use faraday_sqlite::{Database, refusing_siblings};
use faraday_test_support::sweep;

/// Invariant: No damaged copy of a database makes the reader panic or hang, and the same bytes read twice give the same rows.
/// Regression: A page number, cell pointer, varint or overflow pointer read from the file indexes past its page or the file.
/// Owner: domain
#[test]
fn hostile_sqlite() {
    sweep(
        "sqlite",
        // Seven pages SQLite made: a table and an index, a value on two
        // overflow pages and a freelist trunk with a leaf, small enough that
        // the cases a push runs take under a second.
        &[include_bytes!("../fixtures/sweep.db")],
        |data| {
            let Ok(db) = Database::open(data) else {
                return;
            };
            let _ = db.header();
            for table in db.tables() {
                let again = Database::open(data).expect("bytes that opened open again");
                assert_eq!(db.rows(&table.name), again.rows(&table.name));
                let _ = refusing_siblings(&table.name);
            }
            let _ = db.only_table_with_rows("main");
        },
    );
}
