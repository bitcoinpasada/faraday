use faraday_organisms::FieldEdit;

use crate::check::Check;

/// What the page draws of the text: the field's window round the caret, and the caret and the
/// selection in it, as the part worked them out when the field last changed.
pub(crate) fn drawn(state: &Check) -> (&str, FieldEdit) {
    let r = state.field().read(0);
    let e = r.window_edit();
    (
        r.window(),
        FieldEdit {
            first: r.first(),
            caret: e.caret,
            anchor: e.anchor,
        },
    )
}
