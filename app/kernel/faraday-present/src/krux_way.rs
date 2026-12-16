//! The two ways to a Krux code a key form draws (`docs/KEF.md` §15.2, `main`'s `read_rows`):
//! **Scan a Krux code** and **From Files**. One place says which files are offered, so no page
//! keeps a list of its own; a press goes up as the page's own and opens the code's sheet.

use faraday_kernel::{KruxFrom, Show, View};
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, Offered, Pressed, Shown, Style};
use faraday_text::Text;

/// The ways: the scan, then a button for each held file that may be a code, or **From Files**
/// dimmed where there is none. `offer` is the page's gate over its own press.
#[must_use]
pub fn ways<'s, P: Pressed>(
    view: &View<'_>,
    show: &Show<'_>,
    offer: impl Fn(KruxFrom) -> Offered<P>,
) -> Block<'s, P> {
    let s = show.strings();
    let mut ways = vec![ButtonModel::new(
        Shown::plain(s.kef_read_scan),
        Style::Tonal,
        offer(KruxFrom::Scan),
    )];
    let files = view.session.inbox().iter();
    ways.extend(files.filter(|f| f.kind.may_be_krux()).map(|f| {
        ButtonModel::new(
            Shown::made(Text::fill(s.kef_read_file, &[&f.name])),
            Style::Tonal,
            offer(KruxFrom::File(f.id)),
        )
    }));
    if ways.len() == 1 {
        ways.push(ButtonModel::new(
            Shown::plain(s.kef_read_files),
            Style::Tonal,
            Offered::No,
        ));
    }
    Block::Buttons(ways)
}
