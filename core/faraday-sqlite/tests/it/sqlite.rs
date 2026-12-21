//! The reader against databases SQLite itself made (`make_fixtures.py`),
//! and against those databases with one thing changed.

use faraday_sqlite::{Database, Error, Row};
use faraday_text::Text;
use zeroize::Zeroizing;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name),
    )
    .unwrap()
}

fn key(i: usize) -> Vec<u8> {
    let mut k = (i as u32).to_be_bytes().to_vec();
    k.extend([b'k'; 20]);
    k
}

fn value(i: usize) -> Vec<u8> {
    (0..24).map(|j| ((i * 7 + j) % 256) as u8).collect()
}

fn blob(i: usize, n: usize) -> Vec<u8> {
    (0..n).map(|j| ((i * 31 + j) % 251) as u8).collect()
}

fn rows(bytes: &[u8]) -> Result<Vec<Row>, Error> {
    Database::open(bytes)?.rows("main")
}

/// Invariant: A database SQLite wrote at any page size reads as the rows SQLite put in it.
/// Regression: The page size of 65,536 (stored as 1) or the usable size of a page is worked out wrong, so a page size SQLite allows reads wrong or is refused.
/// Owner: domain
#[test]
fn every_page_size_reads_the_rows_sqlite_wrote() {
    let expected: Vec<_> = (0..300)
        .map(|i| (key(i), Zeroizing::new(value(i))))
        .collect();
    for ps in [512, 1024, 2048, 4096, 8192, 16384, 32768, 65536] {
        let bytes = fixture(&format!("ps{ps}.db"));
        let db = Database::open(&bytes).unwrap();
        assert_eq!(db.header().page_size, ps, "page size {ps}");
        assert_eq!(db.rows("main").unwrap(), expected, "page size {ps}");
        db.only_table_with_rows("main").unwrap();
    }
}

/// Invariant: The header gives the application id and user version SQLite wrote, which tell a Bitcoin Core wallet.
/// Regression: A field is read from the wrong offset of the header, so a Core wallet is not known as one.
/// Owner: domain
#[test]
fn the_header_gives_the_application_id_and_user_version_sqlite_wrote() {
    let bytes = fixture("ps512.db");
    let db = Database::open(&bytes).unwrap();
    let h = db.header();
    assert_eq!(h.application_id, 0xf9be_b4d9);
    assert_eq!(h.user_version, 7);
}

/// Invariant: A value that spills onto overflow pages reads whole, at every length around a page's local limit.
/// Regression: The local part of a payload is worked out one byte off, so a value just past the limit reads cut or with the chain's pointer in it.
/// Owner: domain
#[test]
fn values_that_spill_onto_overflow_pages_read_whole() {
    let sizes = [0, 1, 100, 400, 477, 478, 479, 480, 481, 1000, 2000, 5000];
    let expected: Vec<_> = sizes
        .iter()
        .enumerate()
        .map(|(i, &n)| (key(i), Zeroizing::new(blob(i, n))))
        .collect();
    assert_eq!(rows(&fixture("overflow.db")).unwrap(), expected);
}

/// Invariant: A file SQLite left after deleting rows reads as the rows still in it, its freed pages and free space inside pages read as nothing.
/// Regression: The cells of a page are read from its content area rather than its cell pointers, or a page's free space is held against it, so a deleted row comes back or the file is refused.
/// Owner: domain
#[test]
fn deleted_rows_are_not_returned() {
    let got = rows(&fixture("deleted.db")).unwrap();
    // Row ids are 1-based: odd ones remain, except 101..=159.
    let expected: Vec<_> = (1..=400usize)
        .filter(|r| r % 2 == 1 && !(*r > 100 && *r < 160))
        .map(|r| (key(r - 1), Zeroizing::new(blob(r - 1, 40 + (r - 1) % 90))))
        .collect();
    assert_eq!(got, expected);
}

/// Invariant: A database in which a table other than the wanted one holds a record is refused.
/// Regression: The walk over the other tables stops at their roots, so a record in a second table is not seen.
/// Owner: domain
#[test]
fn a_table_other_than_main_holding_records_is_refused() {
    let bytes = fixture("other_table.db");
    let db = Database::open(&bytes).unwrap();
    assert_eq!(
        db.only_table_with_rows("main"),
        Err(Error::OtherTable(Text::of("extra")))
    );
}

/// Invariant: A row of the key/value table that is not two blobs, a text value or a third column, is refused.
/// Regression: The serial type's blob test lets text through, or a record of three columns is read as its first two.
/// Owner: domain
#[test]
fn a_column_that_is_not_a_blob_or_a_third_column_is_refused() {
    assert_eq!(rows(&fixture("text_value.db")), Err(Error::NotBlob));
    assert_eq!(rows(&fixture("three_columns.db")), Err(Error::Columns));
}

/// Invariant: A table whose `CREATE` text is not Bitcoin Core's statement is refused, though SQLite made it.
/// Regression: The statement is matched by its start or by its column types alone, so a table whose columns Core would not find is read.
/// Owner: domain
#[test]
fn a_table_whose_statement_is_not_cores_is_refused() {
    // A renamed column: SQLite and Core refuse it, so Faraday does.
    assert_eq!(
        rows(&fixture("statement_column.db")),
        Err(Error::Statement(Text::of("main")))
    );
}

/// Invariant: A database in the write-ahead-log form is refused as that form, whose committed rows may be in a file beside it.
/// Regression: The WAL check comes after the version check or is dropped, so the file is refused as a bad header field or read without its log.
/// Owner: domain
#[test]
fn the_wal_form_is_refused() {
    assert_eq!(rows(&fixture("wal.db")), Err(Error::Wal));
}

/// Invariant: A page size SQLite does not allow, one not a power of two or below 512, is refused.
/// Regression: The power-of-two or range half of the page size's test is dropped, so pages are cut at a size SQLite never writes.
/// Owner: domain
#[test]
fn a_page_size_sqlite_does_not_allow_is_refused() {
    let base = fixture("ps512.db");
    let change = |at: usize, to: &[u8]| {
        let mut b = base.clone();
        b[at..at + to.len()].copy_from_slice(to);
        rows(&b)
    };
    assert_eq!(change(16, &[2, 0xff]), Err(Error::PageSize)); // not a power of two
    assert_eq!(change(16, &[0x01, 0x00]), Err(Error::PageSize)); // 256
}

/// Invariant: The header's page count is held against the file's length only when its change counter says it is current, as SQLite does.
/// Regression: The version-valid-for check is dropped, so a stale count an older writer left refuses a good file, or a current count that disagrees is let through.
/// Owner: domain
#[test]
fn the_page_count_is_held_against_the_file_only_when_the_header_vouches_for_it() {
    let base = fixture("ps512.db");
    let pages = base.len() / 512;
    let counter = u32::from_be_bytes(base[24..28].try_into().unwrap());
    let mut b = base.clone();
    b[28..32].copy_from_slice(&(pages as u32 + 1).to_be_bytes());
    b[92..96].copy_from_slice(&counter.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::FileSize));
    b[92..96].copy_from_slice(&counter.wrapping_add(1).to_be_bytes());
    assert_eq!(rows(&b).unwrap().len(), 300);
}

/// Invariant: A freelist whose count in the header is not the pages its chain holds is refused.
/// Regression: The count is checked only while the chain is walked, or only at its end, so a count one over or one under passes.
/// Owner: domain
#[test]
fn a_freelist_whose_count_is_not_its_chains_is_refused() {
    let free = fixture("freelist.db");
    let n = u32::from_be_bytes(free[36..40].try_into().unwrap());
    let mut b = free.clone();
    b[36..40].copy_from_slice(&(n - 1).to_be_bytes());
    assert_eq!(rows(&b), Err(Error::Freelist));
    let mut b = free.clone();
    b[36..40].copy_from_slice(&(n + 1).to_be_bytes());
    assert_eq!(rows(&b), Err(Error::Freelist));
}

/// The page of the file at `n` (1-based) of a 512-byte database.
fn at(n: usize) -> usize {
    (n - 1) * 512
}

/// Invariant: A page that a tree reaches a second time is refused, so no page is read as two parts of the file.
/// Regression: The record of the pages seen is dropped or kept per tree, so a child named twice is read twice and its rows counted twice.
/// Owner: domain
#[test]
fn a_page_reached_twice_is_refused() {
    let base = fixture("ps512.db");
    let db = Database::open(&base).unwrap();
    let root = db.tables()[0].root_page as usize;
    assert_eq!(
        base[at(root)],
        0x05,
        "the 512-byte table has interior pages"
    );
    // The first cell's child pointer is made the right-most pointer too.
    let first_cell = u16::from_be_bytes([base[at(root) + 12], base[at(root) + 13]]) as usize;
    let child = base[at(root) + first_cell..at(root) + first_cell + 4].to_vec();
    let mut b = base.clone();
    b[at(root) + 8..at(root) + 12].copy_from_slice(&child);
    assert!(
        matches!(rows(&b), Err(Error::PageRepeated(_))),
        "{:?}",
        rows(&b)
    );
}

/// Invariant: A page number of 0 or past the file's last page is refused.
/// Regression: The check of a page number lets 0 through, so page 0 is read at an offset before the file, or a number past the end indexes outside it.
/// Owner: domain
#[test]
fn a_page_number_of_zero_or_past_the_file_is_refused() {
    let base = fixture("ps512.db");
    let pages = (base.len() / 512) as u32;
    let root = Database::open(&base).unwrap().tables()[0].root_page as usize;
    let mut b = base.clone();
    b[at(root) + 8..at(root) + 12].copy_from_slice(&(pages + 1).to_be_bytes());
    assert_eq!(rows(&b), Err(Error::PageOutOfFile(pages + 1)));
    let mut b = base.clone();
    b[at(root) + 8..at(root) + 12].copy_from_slice(&0u32.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::PageOutOfFile(0)));
}

/// Invariant: A cell whose pointer leaves no room for it before the page's end is refused.
/// Regression: The cell's extent is checked against the whole page rather than its usable part, or not at all, so a cell is read across the page's end.
/// Owner: domain
#[test]
fn a_cell_past_its_page_is_refused() {
    let base = fixture("ps512.db");
    let db = Database::open(&base).unwrap();
    // Page 1's first leaf: find a leaf by walking down the first children.
    let mut page = db.tables()[0].root_page as usize;
    while base[at(page)] == 0x05 {
        let cell = u16::from_be_bytes([base[at(page) + 12], base[at(page) + 13]]) as usize;
        page = u32::from_be_bytes(
            base[at(page) + cell..at(page) + cell + 4]
                .try_into()
                .unwrap(),
        ) as usize;
    }
    let ptr = at(page) + 8;
    let mut b = base.clone();
    b[ptr..ptr + 2].copy_from_slice(&511u16.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::CellOutside(page as u32)));
}

/// Invariant: A table cell that lies on another cell's bytes is refused, though its row id is in order.
/// Regression: The extents are compared unsorted or end to end with the wrong bound, so two cells sharing bytes both read.
/// Owner: domain
#[test]
fn a_cell_overlapping_another_is_refused() {
    // The last cell of a one-leaf table is moved to start one byte into
    // the first: read from there it is a cell of a larger row id, so the
    // order holds and only its extent is wrong.
    let base = fixture("small.db");
    let leaf = at_n(
        Database::open(&base).unwrap().tables()[0].root_page as usize,
        512,
    );
    let ptr = |i: usize| leaf + 8 + 2 * i;
    let first = u16::from_be_bytes([base[ptr(0)], base[ptr(0) + 1]]) as usize;
    let mut b = base.clone();
    assert_eq!(b[leaf + 3..leaf + 5], [0, 5], "five rows");
    b[leaf + first + 2] = 100; // what is read as the moved cell's row id
    b[ptr(4)..ptr(4) + 2].copy_from_slice(&(first as u16 + 1).to_be_bytes());
    assert_eq!(
        Database::open(&b).unwrap_err(),
        Error::CellOutside(leaf as u32 / 512 + 1)
    );
}

/// Invariant: A table holding two rows of one key is refused, as which one Bitcoin Core reads is not known.
/// Regression: The repeat check compares neighbours before sorting, or is dropped since SQLite's index is not read, so the second row of a key is read beside the first.
/// Owner: domain
#[test]
fn a_key_held_by_two_rows_is_refused() {
    let base = fixture("small.db");
    let leaf = at_n(
        Database::open(&base).unwrap().tables()[0].root_page as usize,
        512,
    );
    let cell = |i: usize| {
        let p = leaf + 8 + 2 * i;
        leaf + u16::from_be_bytes([base[p], base[p + 1]]) as usize
    };
    // Each cell is size, row id, a 3-byte record header, then the key.
    let (a, c) = (cell(0) + 5, cell(1) + 5);
    let mut b = base.clone();
    assert_eq!(rows(&b).unwrap().len(), 5);
    b.copy_within(a..a + 24, c);
    assert_eq!(rows(&b), Err(Error::KeyRepeated));
}

/// Invariant: Two tables whose names differ only in ASCII case are refused, as SQLite takes them for one name.
/// Regression: The names are compared exactly, so `MaIn` beside `main` is read as a second table and either may be the one read.
/// Owner: domain
#[test]
fn a_table_name_held_twice_is_refused_whatever_its_case() {
    let base = fixture("twin_tables.db");
    let at = base.windows(9).position(|w| w == b"tablembin").unwrap();
    assert_eq!(rows(&base).unwrap().len(), 1);
    let mut b = base.clone();
    b[at + 5..at + 9].copy_from_slice(b"MaIn");
    assert_eq!(rows(&b), Err(Error::TableRepeated(Text::of("MaIn"))));
}

/// Invariant: An overflow chain that ends before the payload's bytes are all read, or goes on after, is refused.
/// Regression: The chain's walk stops at its byte count without looking at the next pointer, or reads a 0 pointer as a page, so a cut or a longer chain reads.
/// Owner: domain
#[test]
fn an_overflow_chain_that_ends_early_or_late_is_refused() {
    let base = fixture("overflow.db");
    let db = Database::open(&base).unwrap();
    drop(db);
    let root = leaf_of(&base, 512, true);
    // The 5,000-byte blob is the last row, so the first cell in content
    // order. Its overflow page number is the 4 bytes after its local part.
    let cells = u16::from_be_bytes([base[at(root) + 3], base[at(root) + 4]]) as usize;
    let mut chains = Vec::new();
    for i in 0..cells {
        let off =
            u16::from_be_bytes([base[at(root) + 8 + 2 * i], base[at(root) + 9 + 2 * i]]) as usize;
        chains.push(off);
    }
    let big = chains[cells - 1];
    // A payload size of 5,028 is a two-byte varint, the row id one byte.
    let local = {
        let u = 512usize;
        let (x, m) = (u - 35, (u - 12) * 32 / 255 - 23);
        let size = 4 + 24 + 5000;
        let k = m + (size - m) % (u - 4);
        if k <= x { k } else { m }
    };
    let ptr_at = at(root) + big + 2 + 1 + local;
    let first = u32::from_be_bytes(base[ptr_at..ptr_at + 4].try_into().unwrap()) as usize;
    assert!(first > 1 && first * 512 <= base.len());
    assert_eq!(rows(&base).unwrap().len(), 12);
    // Chain cut at the first page.
    let mut b = base.clone();
    b[at(first)..at(first) + 4].copy_from_slice(&0u32.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::Overflow));
    // Chain continuing past the last page it needs.
    let mut last = first;
    loop {
        let n = u32::from_be_bytes(base[at(last)..at(last) + 4].try_into().unwrap()) as usize;
        if n == 0 {
            break;
        }
        last = n;
    }
    let mut b = base.clone();
    b[at(last)..at(last) + 4].copy_from_slice(&(first as u32 + 100).to_be_bytes());
    assert_eq!(rows(&b), Err(Error::Overflow));
}

/// Invariant: A record whose header disagrees with its body, or names a reserved serial type, is refused.
/// Regression: A column's end is not held against the payload, or the body's end is not held against the payload's, so a record reads bytes it does not have or leaves some unread.
/// Owner: domain
#[test]
fn a_record_whose_header_disagrees_with_its_body_is_refused() {
    let base = fixture("ps4096.db");
    let leaf = leaf_of(&base, 4096, false);
    // The first cell in pointer order: size varint, rowid varint, then the
    // record's header size and two serial types.
    let off = u16::from_be_bytes([base[at_n(leaf, 4096) + 8], base[at_n(leaf, 4096) + 9]]) as usize;
    let rec = at_n(leaf, 4096) + off + 2;
    assert_eq!(base[rec], 3);
    // A serial type of a longer key than the record holds.
    let mut b = base.clone();
    b[rec + 1] += 2;
    assert_eq!(rows(&b), Err(Error::Record));
    // A header size past the payload.
    let mut b = base.clone();
    b[rec] = 100;
    assert_eq!(rows(&b), Err(Error::Record));
    // A reserved serial type.
    let mut b = base.clone();
    b[rec + 1] = 10;
    assert_eq!(rows(&b), Err(Error::Record));
    // A header size that ends inside a type's varint.
    let mut b = base.clone();
    b[rec] = 2;
    assert_eq!(rows(&b), Err(Error::Record));
}

fn at_n(n: usize, page: usize) -> usize {
    (n - 1) * page
}

/// The first leaf (`right` false) or last leaf of a table's tree.
fn leaf_of(base: &[u8], page_size: usize, right: bool) -> usize {
    let mut page = Database::open(base).unwrap().tables()[0].root_page as usize;
    while base[at_n(page, page_size)] == 0x05 {
        let p = at_n(page, page_size);
        let at = if right {
            p + 8
        } else {
            let cell = u16::from_be_bytes([base[p + 12], base[p + 13]]) as usize;
            p + cell
        };
        page = u32::from_be_bytes(base[at..at + 4].try_into().unwrap()) as usize;
    }
    page
}

/// Invariant: Row ids on a leaf that do not increase are refused.
/// Regression: The order check compares each row id with the lower bound of the page rather than the row before it, so a row id that goes back passes.
/// Owner: domain
#[test]
fn row_ids_out_of_order_are_refused() {
    let base = fixture("ps4096.db");
    let leaf = at_n(leaf_of(&base, 4096, false), 4096);
    let off =
        |i: usize| u16::from_be_bytes([base[leaf + 8 + 2 * i], base[leaf + 9 + 2 * i]]) as usize;
    // The rowid of cell 5 made 1: the cells are no longer increasing.
    let o = off(5);
    let mut b = base.clone();
    assert_eq!(b[leaf + o + 1], 6, "row id 6 follows a one-byte size");
    b[leaf + o + 1] = 1;
    assert_eq!(rows(&b), Err(Error::RowOrder));
}

/// Invariant: A row id on a leaf above the bound its parent's key sets for that leaf is refused.
/// Regression: The bounds handed down to a child are the parent's own rather than the keys on each side of it, so a row filed under the wrong key reads.
/// Owner: domain
#[test]
fn a_row_id_above_its_parents_bound_is_refused() {
    let base = fixture("ps4096.db");
    let leaf = at_n(leaf_of(&base, 4096, false), 4096);
    let cells = u16::from_be_bytes([base[leaf + 3], base[leaf + 4]]) as usize;
    let last =
        u16::from_be_bytes([base[leaf + 6 + 2 * cells], base[leaf + 7 + 2 * cells]]) as usize;
    // The first leaf holds row ids 1 to `cells`, its parent's key is the
    // last of them, and 127 is still a one-byte varint.
    assert!(cells < 127);
    let mut b = base.clone();
    assert_eq!(b[leaf + last + 1] as usize, cells, "the leaf's last row id");
    b[leaf + last + 1] = 127;
    assert_eq!(rows(&b), Err(Error::RowOrder));
}

/// Invariant: A page below a tree's root that holds no cell, or a root interior page other than page 1 that holds none, is refused, as SQLite refuses it, so the rows its cells held are never dropped from what a wallet file reads as.
/// Regression: A wallet file with one changed byte, the cell count of a leaf under the root, read as that leaf empty, its rows missing, where SQLite calls the file malformed (cross-check sqlite, seed rec-d, case mutation:3715)
/// Owner: domain
#[test]
fn a_page_under_the_root_with_no_cells_is_refused() {
    let base = fixture("ps512.db");
    let root = Database::open(&base).unwrap().tables()[0].root_page as usize;
    assert_eq!(base[at(root)], 0x05, "main's root is an interior page");
    let leaf = leaf_of(&base, 512, false);
    let mut b = base.clone();
    b[at(leaf) + 3..at(leaf) + 5].copy_from_slice(&0u16.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::BadPage(leaf as u32)));
    let mut b = base.clone();
    b[at(root) + 3..at(root) + 5].copy_from_slice(&0u16.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::BadPage(root as u32)));
    // An empty table is a root leaf of no cells, and reads.
    assert_eq!(rows(&fixture("empty.db")), Ok(Vec::new()));
}

/// A file whose `sqlite_schema` tree is `levels` pages deep: page 1 and
/// the interior pages under it each hold one cell, whose left child is a
/// leaf holding one view's row and whose right-most child is the next
/// level, the last a leaf of the last view's row. Every page holds a cell,
/// as SQLite requires of a page below a root, so only the depth is wrong
/// at 21.
fn chain(levels: usize) -> Vec<u8> {
    let pages = 2 * levels - 1;
    let mut b = vec![0u8; 512 * pages];
    b[..16].copy_from_slice(b"SQLite format 3\0");
    b[16..18].copy_from_slice(&512u16.to_be_bytes());
    b[18] = 1;
    b[19] = 1;
    b[21] = 64;
    b[22] = 32;
    b[23] = 32;
    b[28..32].copy_from_slice(&(pages as u32).to_be_bytes());
    b[44..48].copy_from_slice(&4u32.to_be_bytes());
    b[56..60].copy_from_slice(&1u32.to_be_bytes());
    // Interior pages 1 to levels - 1; view k's row on page levels + k - 1.
    let leaf = |k: usize| levels + k - 1;
    for n in 1..levels {
        let h = if n == 1 { 100 } else { 0 };
        let p = (n - 1) * 512;
        let right = if n + 1 < levels { n + 1 } else { leaf(levels) };
        let mut cell = (leaf(n) as u32).to_be_bytes().to_vec();
        cell.push(n as u8);
        let off = 512 - cell.len();
        b[p + h] = 0x05;
        b[p + h + 3..p + h + 5].copy_from_slice(&1u16.to_be_bytes());
        b[p + h + 5..p + h + 7].copy_from_slice(&(off as u16).to_be_bytes());
        b[p + h + 8..p + h + 12].copy_from_slice(&(right as u32).to_be_bytes());
        b[p + h + 12..p + h + 14].copy_from_slice(&(off as u16).to_be_bytes());
        b[p + off..p + 512].copy_from_slice(&cell);
    }
    for k in 1..=levels {
        let name = format!("v{k}");
        let sql = format!("CREATE VIEW v{k} AS SELECT {k}");
        let texts = [
            &b"view"[..],
            name.as_bytes(),
            name.as_bytes(),
            sql.as_bytes(),
        ];
        // type, name, tbl_name, root page 0 (serial type 8), sql.
        let mut record = vec![6u8];
        for t in &texts[..3] {
            record.push((13 + 2 * t.len()) as u8);
        }
        record.push(8);
        record.push((13 + 2 * texts[3].len()) as u8);
        for t in texts {
            record.extend_from_slice(t);
        }
        let mut cell = vec![record.len() as u8, k as u8];
        cell.extend(record);
        let p = (leaf(k) - 1) * 512;
        let off = 512 - cell.len();
        b[p] = 0x0d;
        b[p + 3..p + 5].copy_from_slice(&1u16.to_be_bytes());
        b[p + 5..p + 7].copy_from_slice(&(off as u16).to_be_bytes());
        b[p + 8..p + 10].copy_from_slice(&(off as u16).to_be_bytes());
        b[p + off..p + 512].copy_from_slice(&cell);
    }
    b
}

/// Invariant: A b-tree of twenty levels reads and one of twenty-one is refused, as SQLite reads them.
/// Regression: The deep tree this was checked on had pages of no cells, which SQLite refuses whatever the depth
/// Owner: domain
#[test]
fn a_tree_of_more_than_twenty_levels_is_refused() {
    // SQLite reads twenty levels and calls twenty-one corrupt.
    Database::open(&chain(20)).unwrap();
    assert_eq!(Database::open(&chain(21)).unwrap_err(), Error::TooDeep);
}

/// Invariant: A page that no tree, overflow chain or the freelist reaches is refused, and every page of a file SQLite made, its index and freelist pages included, is reached.
/// Regression: The index trees or the freelist are not walked, so a file SQLite made is refused, or the unreached check is dropped, so bytes hidden in a page no tree names pass unseen.
/// Owner: domain
#[test]
fn a_page_that_nothing_reaches_is_refused() {
    // A page added to the end and counted in the header, which no tree,
    // overflow chain or the freelist reaches.
    let base = fixture("ps4096.db");
    let mut b = base.clone();
    b.extend(vec![0u8; 4096]);
    let pages = (b.len() / 4096) as u32;
    b[28..32].copy_from_slice(&pages.to_be_bytes());
    assert_eq!(rows(&b), Err(Error::PageUnreached(pages)));
    // The databases SQLite made, indexes included, have every page reached.
    for name in ["ps512.db", "freelist.db", "overflow.db", "deleted.db"] {
        assert!(rows(&fixture(name)).is_ok(), "{name}");
    }
}

/// A varint of a value under 16,384.
fn put(out: &mut Vec<u8>, v: usize) {
    if v < 128 {
        out.push(v as u8);
    } else {
        out.push(0x80 | (v >> 7) as u8);
        out.push((v & 0x7f) as u8);
    }
}

/// A database of `pages` pages of 32,768 bytes made in memory, whose
/// `sqlite_schema` holds a `(kind, name, root page)` row for each entry
/// and every other page is empty.
fn schema_db(rows: &[(&str, String, u8)], pages: usize) -> Vec<u8> {
    const PAGE: usize = 32_768;
    let mut b = vec![0u8; PAGE * pages];
    b[..16].copy_from_slice(b"SQLite format 3\0");
    b[16..18].copy_from_slice(&0x8000u16.to_be_bytes());
    b[18] = 1;
    b[19] = 1;
    b[21..24].copy_from_slice(&[64, 32, 32]);
    b[44..48].copy_from_slice(&1u32.to_be_bytes());
    b[56..60].copy_from_slice(&1u32.to_be_bytes());
    b[100] = 0x0d;
    b[103..105].copy_from_slice(&(rows.len() as u16).to_be_bytes());
    let mut end = PAGE;
    for (i, (kind, name, root)) in rows.iter().enumerate() {
        let mut record = vec![];
        let serials = [13 + 2 * kind.len(), 13 + 2 * name.len(), 13, 1, 0];
        let mut header = vec![];
        for s in serials {
            put(&mut header, s);
        }
        put(&mut record, header.len() + 1);
        record.extend(header);
        record.extend(kind.as_bytes());
        record.extend(name.as_bytes());
        record.push(*root);
        let mut cell = vec![];
        put(&mut cell, record.len());
        put(&mut cell, i + 1);
        cell.extend(record);
        end -= cell.len();
        b[end..end + cell.len()].copy_from_slice(&cell);
        b[108 + 2 * i..110 + 2 * i].copy_from_slice(&(end as u16).to_be_bytes());
    }
    b[105..107].copy_from_slice(&(end as u16).to_be_bytes());
    b
}

/// Invariant: A page named the root of two entries of the schema, a table and an index, is refused.
/// Regression: The roots are checked only among the tables, as an index's root is kept apart, so one page is read as a table and walked as an index.
/// Owner: domain
#[test]
fn one_page_named_the_root_of_a_table_and_an_index_is_refused() {
    let index_too = [
        ("table", "main".to_string(), 2),
        ("index", "sqlite_autoindex_main_1".to_string(), 2),
    ];
    assert_eq!(
        Database::open(&schema_db(&index_too, 3)).err(),
        Some(Error::RootRepeated(2))
    );
}

/// Invariant: Two cells of an index page on the same bytes are refused, as SQLite's integrity check refuses them.
/// Regression: The index walker's extents check is dropped, as no index entry is read, so an index page SQLite calls corrupt passes.
/// Owner: domain
#[test]
fn two_index_cells_on_the_same_bytes_are_refused() {
    let base = fixture("small.db");
    assert_eq!(base[at(3)], 0x0a);
    let mut b = base.clone();
    let first = [b[at(3) + 8], b[at(3) + 9]];
    b[at(3) + 10..at(3) + 12].copy_from_slice(&first);
    assert_eq!(rows(&b), Err(Error::CellOutside(3)));
}
