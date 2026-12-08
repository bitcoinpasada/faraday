use faraday_organisms::FieldEdit;

use crate::check::Check;

/// What the page draws of the text: all of it, with the caret and the selection in it. The
/// address field wraps onto the lines it needs, so it has no window.
pub(crate) fn drawn(state: &Check) -> (&str, FieldEdit) {
    whole(&state.field().read(0))
}

/// All of a field's text, with its caret and selection counted from the start.
pub(crate) fn whole<'s>(r: &faraday_text_field::Read<'s>) -> (&'s str, FieldEdit) {
    let e = r.edit();
    (
        r.text(),
        FieldEdit {
            first: 0,
            caret: e.caret,
            anchor: e.anchor,
        },
    )
}
