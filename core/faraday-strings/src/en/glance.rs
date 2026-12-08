//! Faraday's English words for the glance area.

macro_rules! words_glance {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- glance (faraday-core/src/glance/mod.rs) -----
    /// Text in `RECEIVE_WARNING`.
    glance_back_up_before: "Back up before you receive",
    /// Text in `checked_text`.
    glance_checked: "Checked · no date",
    /// Text in `age_text`.
    glance_age_today: "today",
    /// Text in `age_text`.
    glance_age_yesterday: "yesterday",
    /// Text in `age_text`. `{}`: the days.
    glance_age_days: "{} days ago",
    /// Text in `age_text`.
    glance_age_month: "1 month ago",
    /// Text in `age_text`. `{}`: the months.
    glance_age_months: "{} months ago",
    /// Text in `age_text`. `{}`: the years.
    glance_age_years: "{} years ago",
    /// Text in `NodeAge::line`. `{}`: an age or a date.
    glance_last_checked_n: "Last checked {}",
    /// Text in `NodeAge::line`.
    glance_never_checked: "Never checked",
    /// Text in `rows`, at a node's right when a copy there is due.
    glance_to_check: "To check",
    /// Text in `Interval::text`.
    glance_interval_months: "12 months",
    /// Text in `Interval::text`, for a margin of 1 day.
    glance_interval_day: "1 day",
    /// Text in `Interval::text`. `{}`: the days.
    glance_interval_days: "{} days",
    /// Text. `{}`: `k.number`, `k.fingerprint`.
    glance_key_fingerprint: "Key {} · {}",
    // ----- glance_sheet (faraday-core/src/glance/sheet.rs) -----
    /// Row in `view`.
    glance_sheet_public_files: "Public files",
    /// Text in `view`.
    glance_sheet_name_holder: "Name its holder",
    /// Text in `NodeAge::line` and `view`: a stick read from an older copy of its vault, in place of a date.
    glance_older_copy: "Older copy",
        }
    };
}
