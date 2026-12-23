//! Write: the stick of public files never takes a secret file.

use faraday_app_test::TestView;
use faraday_text::Text;

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk};
use crate::sticks::Problem;

/// Invariant: A stick that carries the key's public files is refused at Write where its write would also carry a secret file, naming that file, and nothing is written to it.
/// Regression: A backup plan's public files shared a stick with a seed file (main af03eebe9).
/// Owner: app
#[test]
fn public_files_never_share_a_stick_with_a_secret() {
    let mut stick = Fixture::fat("s1", "PLACE1", &[]);
    let v = TestView::device()
        .with_outbox_vault(VAULT)
        .with_outbox_named("key.asc")
        .with_outbox_named("seed.txt")
        .with_secret_file("seed.txt")
        .with_sticks(vec![stick.info()]);
    let cx = v.ctx();
    let mut f = at_write(1, BYTES, &[Some("PLACE1")]);
    f.public = vec![Text::of("key.asc")];
    f.slots[0].files = vec![Text::of("key.asc"), Text::of("seed.txt")];
    let mut d = desk(stick);
    d.outbox.push(("key.asc", b"a public key".to_vec()));
    d.outbox.push(("seed.txt", b"a seed".to_vec()));
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the stick is read");
    assert_eq!(r.problem, Some(Problem::PublicSecret(Text::of("seed.txt"))));
    assert!(d.stick.writes.is_empty());
}
