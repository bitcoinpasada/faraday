//! Faraday's English words for the keygen area.

macro_rules! words_keygen {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- keygen (faraday-core/src/keygen/mod.rs) -----
    /// Text in `procedure_name`.
    keygen_words_chosen: "Words chosen by the dice",
    /// Note in `die_flip`.
    keygen_a_die_has_six: "A die has six faces",
    /// Note in `type_char`.
    keygen_no_more_are: "No more are needed",
    /// Text in `card`.
    keygen_card_already_drawn: "That card is already out of this deck",
    /// Note in `take_frame`.
    keygen_no_camera_picture: "No picture from the camera yet",
    /// Note in `take_frame`.
    keygen_too_little_variation: "Too little variation in that picture",
    /// Note in `finish_entry`. `{}`: `have`, `need`.
    keygen_entry_count: "{} of {}",
    /// Line under the second of two passphrases entered, and the note when the action is pressed with them differing.
    pass_pair_differ: "The two passphrases differ",
    /// The result card's next step.
    keygen_result_wallet: "Make a wallet with this key",
    // ----- keygen (faraday-core/src/keygen/screen.rs) -----
    /// Text in `TITLES`.
    keygen_words: "Words",
    /// New key's Start card.
    keygen_make_a_new_key: "Make a new key",
    /// New key's Start card.
    keygen_scan_a_seedqr: "Scan a SeedQR",
    /// Text in `entries_title`.
    keygen_generator: "Generator",
    /// Text in `entries_title`.
    keygen_entries: "Entries",
    /// Text in `summary`.
    keygen_not_chosen: "Not chosen",
    /// Text in `summary`.
    keygen_not_yet: "Not yet",
    /// Label in `read_only`.
    keygen_length: "Length",
    /// Label in `read_only`.
    keygen_randomness: "Randomness",
    /// Text in `key_card`.
    keygen_lock_button: "Lock in",
    /// Text in `key_card` and `handed_line`. `{}`: the word, how many times
    /// it is repeated.
    sample_words: "{} ×{}",
    /// Label in `key_card`.
    keygen_key: "Key",
    /// Text in `length_counts`. `{}`: `n`.
    keygen_words_n: "{} words",
    /// Text in `way_name`. `{}`: `source_name(Source::Dice)`.
    keygen_flip_mode: "{} · Flip mode",
    /// Text in `entries`. `{}`: `k.cards.deck()`, `k.cards.in_deck()`.
    keygen_deck_status: "Deck {} · {} drawn from it",
    /// Text in `entries`. `{}`: `st.distinct`.
    keygen_luma_values: "{} luma values in the last picture",
    /// Text in `entries`.
    keygen_camera_active: "Camera on",
    /// Text in `entries`.
    keygen_waiting_camera: "Waiting for the camera",
    /// Text in `entries`.
    keygen_make_the_words: "Make the words",
    /// Text in `entries`.
    keygen_undo: "Undo",
    /// Text in `entries`.
    keygen_clear: "Clear",
    /// Text in `entries`.
    keygen_type_the_rank: "Type the rank (A 2–9 T J Q K), then the suit (S H D C)",
    /// Text in `entry_style`.
    keygen_typed: "Typed",
    /// Text in `entry_style`.
    keygen_buttons: "Buttons",
    /// Text in `typed_box`.
    keygen_dice_faces_caption: "Faces 1 to 6, as rolled",
    /// Text in `check`.
    keygen_continue: "Continue",
    /// Line in `words`.
    keygen_not_made_yet: "Not made yet",
    /// Text in `words`.
    keygen_hide_words: "Hide words",
    /// Text in `words`.
    keygen_show_words: "Show words",
    /// Text in `words`.
    keygen_i_wrote_them: "I wrote them down",
    /// Line in `quiz`: Lock in refused while a passphrase typed with hardware keys has not been shown.
    keygen_show_the_passphrase_first: "Show the passphrase first",
    /// Label in `quiz`.
    keygen_fingerprint: "Fingerprint",
    /// Text in `quiz`.
    keygen_quiz_skipped: "Skipped: the copy is not checked",
    /// Label in `quiz`.
    keygen_quiz: "Quiz",
    /// Text in `quiz`.
    keygen_done: "Done",
    /// Text in `quiz`. `{}`: `q.position() + 1`.
    keygen_which_is_word: "Which is word {}?",
    /// Line in `quiz`.
    keygen_not_that_one: "Not that one. Check your copy against the words",
    /// Button in `quiz`.
    keygen_ask_it_again: "Ask it again",
    /// Line in `quiz`.
    keygen_quiz_skip_warning: "Without the quiz, a word copied wrongly is found only when the backup is needed",
    /// Button in `quiz`.
    keygen_skip_the_quiz: "Skip the quiz",
        }
    };
}
