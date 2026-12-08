//! Faraday's English words for the common area.

macro_rules! words_common {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- name (faraday-core/src/lib.rs) -----
    /// Text in `name`.
    name_faraday_starter_app: "Faraday Starter",
    /// The Starter's name in `--version` before F16, still recognised.
    name_faraday_starter_app_old: "Faraday hub app",
    /// The Starter's name in `--version` as "Faraday Hub" (the code's
    /// working name before the F16 rename), still recognised.
    name_faraday_starter_app_old2: "Faraday Hub",
    /// Text in `name`.
    name_faraday_desktop: "Faraday Demo",
    /// The desktop app's name in `--version` before F16, still recognised.
    name_faraday_desktop_old: "Faraday desktop app",
    /// The desktop app's name in `--version` before it became Faraday Demo, still recognised.
    name_faraday_desktop_old2: "Faraday Desktop",
    // ----- version_label (faraday-core/src/lib.rs) -----
    /// Text in `version_label`. `{}`: `VERSION`.
    version_label_local: "{} (local build)",
    // ----- stick_kind (faraday-core/src/lib.rs) -----
    /// Text in `stick_kind`.
    stick_kind_psbt: "PSBT",
    /// Text in `stick_kind`.
    stick_kind_text: "Text",
    /// Text in `stick_kind`.
    stick_kind_transaction: "Transaction",
    /// Text in `stick_kind`.
    stick_kind_print_sheet: "Sheet for printing",
    /// Text in `stick_kind`.
    stick_kind_vault: "Vault",
    /// Text in `stick_kind`.
    stick_kind_efi_image: "EFI image",
    /// Text in `stick_kind`.
    stick_kind_qr_codes: "QR codes in a PNG",
    /// Text in `stick_kind`.
    stick_kind_file: "File",
    // ----- of (faraday-core/src/lib.rs) -----
    /// Text in `of`.
    of_ur_crypto_psbt_one: "ur:crypto-psbt · one code",
    /// Text in `of`. `{}`: `frames.len()`.
    of_ur_crypto_psbt_frames: "ur:crypto-psbt · {} frames, shown in turn",
    /// Text in `of`.
    of_text_one_code: "Text · one code",
    /// Text in `of`.
    of_ur_crypto_account: "ur:crypto-account · one code",
    /// Text in `of`.
    of_key_one_code: "Key · one code",
    /// Text in `of`.
    of_file_ur_bytes: "File · ur:bytes",
    // ----- parts_frames (faraday-core/src/lib.rs) -----
    /// Text in `parts_frames`.
    parts_frames_text_one: "Text · one code",
    /// Text in `parts_frames`. `{}`: `frames.len()`.
    parts_frames_numbered: "Numbered parts · {} frames, shown in turn",
    // ----- bbqr_frames (faraday-core/src/lib.rs) -----
    /// Error in `bbqr_frames`.
    bbqr_frames_too_large: "Too large for BBQr",
    /// Error in `send_error`: the codec made no code of it.
    qr_send_code_failed: "No QR code could be made of it",
    /// Text in `bbqr_frames`. `{}`: `t`.
    bbqr_frames_bbqr_one: "BBQr {} · one code",
    /// Text in `bbqr_frames`. `{}`: `t`, `frames.len()`.
    bbqr_frames_bbqr_frames: "BBQr {} · {} frames, shown in turn",
    // ----- ur_bytes_frames (faraday-core/src/lib.rs) -----
    /// Text in `ur_bytes_frames`. `{}`: `what`.
    ur_bytes_frames_one: "{} · one code",
    /// Text in `ur_bytes_frames`. `{}`: `what`, `frames.len()`.
    ur_bytes_frames_frames: "{} · {} frames, shown in turn",
    // ----- part_note (faraday-core/src/lib.rs) -----
    /// Text in `part_note`. `{}`: `what`, `have`, `total`, `list` joined by ", ", `more`.
    part_note_of_missing: "{}: {} of {} · missing {}{}",
    /// `what` in `part_note` for Specter's numbered text parts.
    part_note_numbered: "numbered parts",
    // ----- secret_text (faraday-core/src/lib.rs) -----
    /// Text in `secret_text`.
    secret_text_those_are: "Those are a seed's words. Seeds go in through Add a key, not Files",
    /// Text in `secret_text`.
    secret_text_private_key: "That is a private key. Faraday takes keys as words or a SeedQR, in Add a key",
    /// Text in `secret_text`.
    secret_text_file_holds: "That file holds a seed or a private key. Those go in through Add a key, not Files",
    /// Scanner note in `secret_text`: a Nostr secret key (`nsec1…`) read.
    secret_text_nostr: "That is a Nostr secret key. Faraday does not take one",
    /// Scanner note in `secret_text`: 12 to 24 words of a BIP-39 list that are no English BIP-39 seed.
    secret_text_not_a_seed: "Those are seed words, but not an English BIP-39 seed: the checksum fails",
    /// Scanner note in `secret_text`: 24 words that are an LND aezeed by its own checksum.
    secret_text_aezeed: "That is an LND aezeed. Lightning takes it",
    /// Scanner note in `secret_text`: 12 English words whose BIP-39 checksum fails that are an Electrum seed.
    secret_text_electrum: "Those are Electrum seed words. Add a key takes them typed, as Electrum seed words",
    // ----- app (faraday-core/src/lib.rs) -----
    /// Text in `NOT_A_KEY`.
    app_not_wallet_key: "Not a key of this wallet: check the words or the passphrase",
    // ----- heading (faraday-core/src/lib.rs) -----
    /// Text in `heading`. `{}`: `self.label`, `vault::time_of_day(vault::local_sec…`.
    heading_written_to_time: "Written to {} at {}",
    /// Text in `heading`. `{}`: `self.label`.
    heading_written_to_label: "Written to {}",
    // ----- storage_event (faraday-core/src/lib.rs) -----
    /// Text in `storage_event`. `{}`: `name`.
    storage_event_seed_not_copied: "{}: reads as a secret, not copied",
    /// Text in `storage_event`. `{}`: `name`.
    storage_event_wrote_read: "Wrote {}, read back and matched",
    /// Text in `storage_event`. `{}`: `name`, `wrote_as`.
    storage_event_wrote: "Wrote {} as {}, read back and matched",
    /// A visit's line: a file came in under a name Files already holds.
    /// `{}`: its name on the stick, then the name it is kept under.
    storage_event_kept_as: "{} is in Files already: this one kept as {}",
    /// Files' line when the words and passphrase files are too many to
    /// pair. `{}`: how many pairs were left, then how many were tried.
    inbox_pairs_untried: "{} words and passphrase file pairs not tried, past the first {}",
    /// Text in `storage_event`. `{}`: `self.medium.for_the()`.
    storage_event_it_still: "It still waits {}",
    /// Text in `storage_event`. `{}`: `name`, `reason`, `stays`.
    storage_event_not_written: "{} not written: {}. {}",
    /// Text in `storage_event`.
    storage_event_too_fine: "Too fine for this camera: show it as an animated code with smaller parts, bring it closer, or carry it as a file",
    // ----- sticks_changed (faraday-core/src/lib.rs) -----
    /// Text in `sticks_changed`. `{}`: `self.medium.cap()`.
    sticks_changed_removed_only: "{} removed",
    /// Text in `sticks_changed`. `{}`: `self.medium.cap()`, `loaded`, `if loaded == 1 { EN.sticks_changed_ke…`.
    sticks_changed_removed: "{} removed · {} {} loaded",
    /// Text in `sticks_changed`.
    sticks_changed_key: "key",
    /// Text in `sticks_changed`.
    sticks_changed_keys: "keys",
    // ----- toast_out (faraday-core/src/lib.rs) -----
    /// Text in `toast_out`: one file. `{}`: its name, `self.medium.for_the()`.
    toast_out_waits: "{} waits {}",
    /// Text in `toast_out_files`: more than one file. `{}`: how many, `self.medium.for_the()`.
    toast_out_files_wait: "{} files wait {}",
    // ----- pull_what (faraday-core/src/lib.rs) -----
    /// Text in `pull_what`.
    pull_what_load_samples: "load the samples",
    /// The Lock sheet's last section when the lock is a mode change.
    lock_mode_keeps_nothing: "A mode change keeps nothing but the mode: Files, For the stick, keys and wallets are emptied.",
    // ----- start_spend (faraday-core/src/lib.rs) -----
    /// Toast in `start_spend`.
    start_spend_not_a_psbt: "Not a PSBT",
    /// Toast in `start_spend` for a PSBT with silent payment fields.
    start_spend_silent_payments: "Not signed: this PSBT sends to silent payments, which this device does not sign",
    // ----- act (faraday-core/src/lib.rs) -----
    /// Toast in `act`. `{}`: `self.medium.noun()`.
    act_remove_the_first: "Remove the {} first",
    /// Text in `wallet`: the name of a wallet whose file named it a secret.
    wallet_default_name: "Wallet",
    // ----- place_name (faraday-core/src/lib.rs) -----
    /// Text in `place_name`. `{}`: `p + 1`.
    place_name_place: "Place {}",
    // ----- plan_store (faraday-core/src/lib.rs) -----
    /// Text in `plan_store`. `{}`: `p + 1`.
    plan_store_place: "Place {}",
    /// Text in `plan_store`. `{}`: `self.medium.cap()`.
    plan_store_of_files: "{} of files",
    /// Text in `plan_store`.
    plan_store_watch_only: "Watch-only software",
    /// Text in `plan_store`.
    plan_store_on_its_own: "On its own device",
    /// Text in `plan_store`.
    plan_store_other_key_order: "The shares plan kept for this wallet has its keys in another order. Load the wallet with its keys in that order to change the plan.",
    // ----- public_pictures (faraday-core/src/lib.rs) -----
    /// Text in `public_pictures`. `{}`: `j + 1`, `k`.
    public_pictures_part: "Part {} of {}",
    /// Text in `public_pictures`.
    public_pictures_key: "Key",
    /// Text in `public_pictures`.
    public_pictures_keys: "Keys",
    /// Text in `public_pictures`. `{}`: `sum`.
    public_pictures_descriptor: "Descriptor checksum {}",
    /// Text in `public_pictures`.
    public_pictures_public_watch: "Public: watch only, spends nothing",
    /// Text in `public_pictures`. `{}`: `i + 1`, `plan.len()`, `m`.
    public_pictures_share: "Share {} of {} · any {} rebuild the wallet",
    /// Text in `public_pictures`. `{}`: `held` joined by " · ".
    public_pictures_holds: "Holds {}",
    /// Text in `public_pictures`. `{}`: `off` joined by " · ".
    public_pictures_leaves: "Leaves off {}",
    /// Text in `public_pictures`.
    public_pictures_not_wallet: "Not a wallet on its own",
    /// Text in `public_pictures`.
    public_pictures_public: "Public: spends nothing",
    // ----- public_out (faraday-core/src/lib.rs) -----
    /// Toast in `public_made` and a vault's save: the split sheets,
    /// rebuilt as Restore rebuilds them, give other addresses than the
    /// wallet's; none is written.
    backup_sheets_rebuild_another: "These split sheets rebuild another wallet: none written",
    /// Toast in `public_made`: the same for the multisig config.
    backup_config_rebuilds_another: "This multisig config rebuilds another wallet: not written",
    // ----- public_made (faraday-core/src/lib.rs) -----
    /// Toast in `public_made`. `{}`: `e`.
    public_made_no_pdf: "No PDF: {}",
    // ----- wallet_key (faraday-core/src/lib.rs) -----
    /// Error in `wallet_key`.
    wallet_key_that_key: "That key is not held here",
    // ----- restore_refusal (faraday-core/src/lib.rs) -----
    /// Text in `restore_refusal`.
    restore_refusal_every: "Every slot is filled",
    // ----- restore_described_make (faraday-core/src/lib.rs) -----
    /// Text in `restore_described_make`. `{}`: `open`, `if open == 1 { EN.restore_described_m…`.
    restore_described_make_still: "{} {} still empty",
    /// Text in `restore_described_make`.
    restore_described_make_slot: "slot",
    /// Text in `restore_described_make`.
    restore_described_make_slots: "slots",
    // ----- create_make (faraday-core/src/lib.rs) -----
    /// Head of `screens::create::child_notice`, after a wallet is made with
    /// a key recorded as a BIP-85 child seed.
    create_child_head: "A BIP-85 child seed",
    /// Text in `child_notice`. `{}`: the key's fingerprint.
    create_child_body: "Faraday records that {} is a BIP-85 child seed only inside a vault. Nothing written for its backup says where it came from. To remember that, write it down yourself.",
    /// Action in `child_notice`.
    create_child_ok: "OK",
    // ----- scanned (faraday-core/src/lib.rs) -----
    /// Toast in `spend_backup_arrived`. `{}`: the file's name.
    spend_backup_psbt_not_this_spend: "{} is for another transaction. Cancel this spend to sign it; the file is in Files",
    // ----- read_code (faraday-core/src/lib.rs) -----
    /// Text in `read_code`.
    read_code_is_seedqr: "That is a SeedQR. Seeds go in through Add a key, not Files",
    /// Text in `read_code`.
    read_code_that_may: "That may be a CompactSeedQR. Seeds go in through Add a key, not Files",
    /// Text in `read_code`: a paperkey read, filed nowhere.
    read_code_is_paperkey: "That is a paperkey. Restore a GPG key takes it at Type the paperkey, not Files",
    /// Text in `read_code`. `{}`: `ur_type`.
    read_code_ur_unknown: "ur:{} is not a kind this build reads",
    // ----- ur_feed (faraday-core/src/lib.rs) -----
    /// Note in `ur_feed`: a part of another UR message started it again.
    ur_feed_new_qr: "A new QR started; reading it from the start",
    /// Note in `ur_feed`: a part no decoder reads.
    ur_feed_not_a_part: "That QR is not a readable UR part",
    // ----- address_note (faraday-core/src/lib.rs) -----
    /// Text in `address_note`.
    address_note_that_address_fails: "That address fails its checksum: a character in it is wrong",
    /// Text in `address_note`. `{}`: the address's network, then the wallet's, each as `wallet::network_name` names it, in lower case.
    address_note_wrong_network: "A {} address; this wallet is {}",
    /// Text in `address_note`.
    address_note_change: "change",
    /// Text in `address_note`.
    address_note_receive: "receive",
    /// Text in `address_note`: a `bitcoin:` link with a `req-` parameter.
    address_note_uri_required: "That payment link needs something this device does not read",
    /// Text in `address_note`: a `bitcoin:` link that is not well formed.
    address_note_uri_malformed: "That payment link is not well formed",
    /// Title of Check an address's page.
    address_check_title: "Check an address",
    /// Label of Check an address's field.
    address_check_field: "Address",
    /// Button on Check an address: scan the address.
    address_check_scan: "Scan",
    /// Under Check an address's field: the text is no Bitcoin address.
    address_check_not_bitcoin: "Not a Bitcoin address",
    /// Result line of the address check when the address is one of a loaded wallet's. `{}`: the wallet's name.
    address_check_found: "Found in {}",
    /// Result line of the address check when the address is one of a loaded key's standard accounts. `{}`: the key's name.
    address_check_found_key: "Found in key {}",
    /// Result line of the address check when the address is not found.
    address_check_missed: "Not found",
    /// The address check's page with neither a key nor a wallet loaded.
    address_check_load_first: "Load a key or a wallet first",
    /// The address check's result: the address's label.
    address_check_address: "Address",
    /// The address check's result: the place's label.
    address_check_place: "Place",
    /// The address check's result: a receive address. `{}`: the index.
    address_check_receive: "Receive · index {}",
    /// The address check's result: a change address. `{}`: the index.
    address_check_change: "Change · index {}",
    /// The address check's result: the wallet's shape label.
    address_check_wallet: "Wallet",
    /// The address check's result: a key account's label.
    address_check_account: "Account",
    /// The address check's result: a key account. `{}`: the script's name, the account number.
    address_check_account_value: "{} · account {}",
    /// The address check's result: the path's label.
    address_check_path: "Path",
    /// The address check's result: a multisig wallet's keys' label.
    address_check_keys: "Keys",
    /// The address check's result: a key and its path to the address. `{}`: a fingerprint, a path.
    address_check_key_path: "{} · {}",
    /// The address check's result: how far a miss looked, label.
    address_check_searched: "Searched",
    /// The address check's result: how far a miss looked. `{}`: the depth, a wallet's name or a count below.
    address_check_searched_value: "The first {} receive and change addresses of {}",
    /// The address check's result: how many wallets were searched. `{}`: the count.
    address_check_wallets: "{} wallets",
    /// The address check's result: one wallet searched among key accounts.
    address_check_wallet_one: "1 wallet",
    /// The address check's result: how many key accounts were searched. `{}`: the count.
    address_check_accounts: "{} key accounts",
    /// The address check's result: one key account searched.
    address_check_account_one: "1 key account",
    /// The address check's result: wallets and key accounts searched. `{}`: the wallets, the key accounts, each as counted above.
    address_check_wallets_accounts: "{} and {}",
    /// Check an address's button that opens the menu of text files in Files, and that menu's title.
    address_check_file: "From a file",
    /// Check an address's menu in place of a file that is empty, over 64 KiB or not text.
    address_check_not_text: "Not a text file",
    /// Check an address's line for a file that holds a descriptor.
    address_check_descriptor: "A descriptor, not an address",
    /// Check an address's line for a text file that holds no address.
    address_check_none_in_file: "No address in the file",
    /// Check an address's count over the list of a file's addresses. `{}`: how many are listed, then how many the file holds.
    address_check_read_count: "{} of {} addresses read",
    /// Button on the read card of an address not found. `{}`: the depth, in indices of each chain.
    read_look_further: "Look further: {}",
    /// Button on the read card while it looks further.
    read_look_stop: "Stop",
    /// Line on the read card while it looks further. `{}`: the index reached, the depth.
    read_look_progress: "Looking: {} of {}",
    // ----- open_qr (faraday-core/src/lib.rs) -----
    /// Toast in `open_qr`. `{}`: `e`.
    open_qr_cannot_make: "Cannot make a code: {}",
    // ----- code_view (faraday-core/src/lib.rs) -----
    /// Text in `code_view`. `{}`: `sum`.
    code_view_descriptor: "Descriptor checksum {}",
    /// Text in `code_view`. `{}`: `w.name`.
    code_view_wallet_descriptor: "{} · wallet descriptor",
    /// Text in `code_view`. `{}`: `w.name`.
    code_view_multisig: "{} · multisig config",
    /// Text in `code_view`. `{}`: `w.name`.
    code_view_bsms_descriptor: "{} · BSMS descriptor record",
    /// Text in `code_view`.
    code_view_public_watch: "Public: watch only, spends nothing",
    // ----- wallet_label (faraday-core/src/lib.rs) -----
    /// Text in `wallet_label`.
    wallet_label_key: "Key",
    /// Text in `wallet_label`.
    wallet_label_keys: "Keys",
    // ----- entry_add (faraday-core/src/lib.rs) -----
    /// Toast in `entry_add`. `{}`: `fp_text(fp)`.
    entry_add_key_added: "Key {} added",
    // ----- qr_read (faraday-core/src/lib.rs) -----
    /// Title of the sheet for a picture whose code reads as a seed or as text. `{}`: the file's name.
    text_seed_title: "{} reads as a seed or as text",
    /// Action of that sheet.
    text_seed_load: "Load as a key",
    /// Action of that sheet.
    text_seed_leave: "Leave as a file",
    // ----- sign_here (faraday-core/src/lib.rs) -----
    /// Text in `sign_here`. `{}`: `waiting` joined by ", ".
    sign_here_backup_first: "{} waits for its backup: finish the backup first",
    /// Text in `sign_here`.
    sign_here_this_transaction: "This transaction was signed here before with other amounts for its inputs. It is refused.",
    // ----- collect (faraday-core/src/lib.rs) -----
    /// Error in `collect`. `{}`: `name`.
    collect_has_nothing: "{} has nothing this copy lacks",
    /// Error in `collect`.
    // ----- primary (faraday-core/src/lib.rs) -----
    /// Error in `primary`. `{}`: `pos + 1`.
    primary_finish_step: "Finish step {} first",
    // ----- codes (faraday-core/src/codes/mod.rs) -----
    /// Text in `codes_rows`.
    codes_entry: "Entry",
    // ----- codes (faraday-core/src/codes/screen.rs) -----
    /// Text in `now_row`. `{}`: `crate::vault::tz_offset_text(app.tz_…`.
    codes_now_utc: "Now · UTC{}",
    /// Text in `now_row`.
    codes_not_known: "Not known",
    /// Button in `now_row`.
    codes_set_the_time: "Set the time",
    /// Text in `code_row`.
    codes_unreadable: "Unreadable",
    /// A TOTP row's badge while the clock is not known.
    codes_set_the_time_first: "Set the time first",
    /// Title in `draw`.
    codes_totp_codes: "TOTP codes",
    /// Line in `compact`.
    codes_no_totp_entries: "No entries with a TOTP secret",
    /// Line in place of the rows while the device check has not cleared the codes.
    /// Button asking the device check for the codes.
    codes_show_the_codes: "Show the codes",
    codes_waiting_for_the_check: "Codes wait for the device check",
    /// The codes screen's search bar's placeholder.
    codes_search: "Search codes",
    /// Line in place of the rows when no entry's title holds what the search bar holds.
    codes_search_none: "No codes match",
    /// Button in `compact`.
    codes_add_an_entry: "Add an entry",
    // ----- flow (faraday-core/src/flow.rs) -----
    /// Text in `flow::container`. `{}`: `i + 1`, the step count.
    flow_step_count: "Step {} of {}",
    /// Text in `flow::container` where the step count can change. `{}`: `i + 1`.
    flow_step_number: "Step {}",
    /// Text in `flow::container` of a flow that has a page title of its own. `{}`: the title,
    /// the step count.
    flow_titled_step: "{}: {}",
    /// Heading of a flow's Your choices (`flow::choices`).
    flow_your_choices: "Your choices",
    /// Button closing the sheet of a flow's Your choices (`flow::compact`).
    flow_choices_close: "Close",
    /// A row of Your choices that has no answer yet (`flow::choices`).
    flow_not_chosen_yet: "Not chosen yet",
    /// Button in `compact`: leaves the flow for good (F51).
    flow_cancel: "Cancel",
    /// Button on the Cancel sheet (`in_progress::cancel_sheet`).
    flow_cancel_the_flow: "Cancel the flow",
    /// Button on the Cancel sheet (`in_progress::cancel_sheet`).
    flow_keep_going: "Keep going",
    /// Title of the Cancel dialog over a key flow opened from Make a new
    /// wallet (`in_progress::cancel_key_sheet`).
    flow_cancel_key_title: "Discard this key?",
    /// Title of the Cancel sheet over Make a new wallet.
    flow_cancel_create: "Cancel making this wallet?",
    /// Title of the Cancel sheet over a wallet's backup.
    flow_cancel_backup: "Cancel this backup?",
    // ----- inbox (faraday-core/src/inbox.rs) -----
    /// Text in `found_in`.
    inbox_slip_39_seed: "SLIP-39 seed",
    /// Text in `found_in`. `{}`: `ks.len()`, `need`.
    inbox_slip_39_shares: "SLIP-39 shares · {} of {} in Files",
    /// Text in `found_in`.
    inbox_codex32_seed: "codex32 seed",
    /// Text in `found_in`. `{}`: `ks.len()`, `need`.
    inbox_codex32_shares_inline: "codex32 shares · {} of {} in Files",
    // ----- inputs (faraday-core/src/inputs.rs) -----
    /// Toast in `input_new`, a pointer or touchscreen held until it is used. `{}`: `d.name`.
    inputs_new_device_held: "New device: {}",
    /// Notice in `keyboard_notice`, keyboards held until a key is typed.
    /// `{}`: their names, with commas.
    inputs_keyboard_attached: "Keyboard attached: {}. To use it, type any key on it.",
    /// Toast in `input_boot_usb`, the external USB devices plugged in at
    /// start. `{}`: their names, with commas.
    inputs_plugged_in_at_start: "Plugged in: {}. Only your keyboard and mouse should be plugged in. Unplug anything else.",
    /// The name of a USB device that gave none, in that toast.
    inputs_usb_device_unnamed: "USB device",
    /// Toast in `input_believe`, a keyboard. `{}`: `d.name`.
    inputs_keyboard_in_use: "Keyboard in use: {}",
    /// Toast in `input_believe`, a pointer. `{}`: `d.name`.
    inputs_pointer_in_use: "Pointer in use: {}",
    /// Toast in `input_believe`, a device that is both. `{}`: `d.name`.
    inputs_keyboard_pointer_in_use: "Keyboard and pointer in use: {}",
    /// Toast in `input_believe`, a touchscreen. `{}`: `d.name`.
    inputs_touchscreen_in_use: "Touchscreen in use: {}",
    /// Toast in `input_typed`. `{}`: `name`.
    inputs_wrong_code: "{} typed the wrong code. Unplug it to try again.",
    /// Toast in `input_tapped`. `{}`: `name`.
    inputs_wrong_taps: "{} tapped beside the target. Unplug it to try again.",
    /// Toast in `input_tapped`. `{}`: `name`.
    inputs_wrong_presses: "{} pressed beside the target. Unplug it to try again.",
    /// Toast in `toast_ignored`, with no input trusted.
    inputs_new_devices_ignored: "New keyboards, pointers and touchscreens are ignored until Faraday starts again.",
    /// Toast in `toast_ignored`.
    inputs_new_keyboards_ignored: "New keyboards and touchscreens are ignored until Faraday starts again.",
    // ----- notices (faraday-core/src/screens/mod.rs) -----
    /// Text in `notices`. `{}`: `app.medium.noun()`.
    notices_remove_medium: "Remove the {} to keep working",
    // ----- nav (faraday-core/src/nav/screen.rs) -----
    /// The rail's foot and the ⋮ menu's row: power off.
    nav_power_off: "Power off",
    /// Title of the top app bar's ⋮ menu on a compact window.
    nav_more: "More",
    /// The ⋮ menu's way out.
    nav_close: "Close",
    /// The overflow menu of a compact top app bar too full for its ?:
    /// what the ? opens, named as the ?'s tooltip names it.
    bar_menu_guide: "Guide",
    /// A destination's badge past 999 things waiting (Material's most).
    nav_badge_many: "999+",
    // ----- Check (faraday-core/src/check/screen.rs) -----
    /// A group on Check.
    check_group_wallet: "The wallet",
    /// A group on Check.
    check_group_signing: "Signing",
    /// A group on Check.
    check_group_setup: "Setup and backups",
    /// A group on Check.
    check_group_messages: "Messages and keys",
    /// The mark on a Check row that works from the seed.
    check_seed: "Seed",
    /// A Check row's line.
    check_seed_line: "Its words, its passphrase and the wallet app",
    /// A Check row's line.
    check_multisig_line: "The wallet's descriptor or setup file",
    /// A Check row's line.
    check_address_line: "The address and the wallet loaded here",
    /// A Check row's line.
    check_transaction_line: "The PSBT, as a file or a QR code",
    /// A Check row's line.
    check_signed_line: "The PSBT sent and the one returned",
    /// A Check row's line.
    check_signatures_line: "A signed PSBT or transaction",
    /// A Check row's line.
    check_dice_line: "The rolls and the words made from them",
    /// A Check row's line.
    check_backup_line: "Shares, parts, a SeedQR, codex32 or a Krux code",
    /// A Check row's line.
    check_message_line: "The message, its signature and the address",
    /// A Check row's line.
    check_child_line: "The parent seed and the child's index",
    /// A Check row's line.
    check_xpub_line: "An extended public key in any spelling",
    /// The SeedQR way of Check's backup menu.
    check_menu_seedqr: "SeedQR",
    // ----- start (faraday-core/src/screens/wallets_start.rs) -----
    /// Title in `start`.
    start_wallets: "Wallets",
    /// Section label in `start`.
    start_your_wallets: "Your wallets",
    /// Text in `start`.
    start_make_a_new_wallet: "Make a new wallet",
    /// Text in `start`.
    start_create_line: "Single key or multisig",
    /// Text in `start`.
    start_restore_an_existing: "Restore an existing wallet",
    /// Text in `start`.
    start_from_its_backups: "From its backups",
    /// Text in `start`.
    start_spend_backup: "Spend from a backup, step by step",
    /// Text in `start`.
    start_a_stick_words: "A stick, words, or paper",
    /// Text in `start`.
    start_add_a_key: "Add a key",
    /// Text in `start`.
    start_keys_first_wallets: "Keys first, wallets later",
    // ----- wallet_rows (faraday-core/src/screens/wallets_start.rs) -----
    /// Text in `wallet_rows`. `{}`: `here`, `m`.
    wallet_rows_can_spend: "Can spend · {} of {}",
    /// Text in `wallet_rows`. `{}`: `here`, `m`.
    wallet_rows_of_here: "{} of {} here",
    /// Text in `wallet_rows`.
    wallet_rows_watch_only: "Watch only",
    /// Text in `wallet_rows`. `{}`: `total - shown`.
    wallet_rows_more: "+ {} more",
    // ----- nonce check of a transaction brought in (faraday-core/src/screens/nonce_check.rs) -----
    /// Title of `Screen::NonceCheck`.
    nonce_screen_title: "Nonce check",
    /// The card of `Screen::NonceCheck` with nothing to check yet.
    nonce_screen_none: "No signed transaction waits",
    /// Question heading the pane of `Screen::NonceCheck` as the flow's one card (`decode/nonce_flow.rs`).
    nonce_pane_question: "Choose an input",
    /// Heading of the pane's group holding the file or scan the check opened from.
    nonce_pane_file: "Checked",
    /// Heading of the pane's group of inputs.
    nonce_pane_inputs: "Inputs",
    /// First row of the pane: every input's signatures.
    nonce_pane_all: "All inputs",
    /// Second line of a pane row. `{}`: the number of signatures on the input, `{}`: its verdict.
    nonce_pane_line: "{} · {}",
    /// Pane row's signatures: one.
    nonce_pane_one_signature: "1 signature",
    /// Pane row's signatures: not one. `{}`: how many.
    nonce_pane_signatures: "{} signatures",
    /// Second line of an input row with no signature.
    nonce_pane_no_signature: "No signature",
    /// Verdict of a pane row whose input shares a nonce with another input.
    nonce_pane_reused: "Nonce reused",
    /// Verdict of a pane row whose input's nonce was used before, on another transaction.
    nonce_pane_used_before: "Nonce used before",
    /// Verdict of a pane row whose input does not match the output it spends.
    nonce_pane_mismatch: "Does not match",
    /// The card's line when the chosen input has no signature.
    nonce_card_input_none: "No signature on this input",
    /// Line in `Screen::NonceCheck` for a PSBT that is not finished.
    nonce_screen_more_wanted: "Not finished: more signatures are wanted",
    /// Line in `Screen::NonceCheck` when a signature is wrong.
    nonce_screen_refused: "Not finished: a signature is wrong",
    /// Line in `Screen::NonceCheck` when a key's nonce was used before on another transaction.
    nonce_screen_refused_used: "Not finished: a nonce was used before",
    /// Why Spend has no finished transaction, nothing to save or show as a code: a signature reuses a nonce, in this transaction or held in an open vault.
    spend_nonce_held: "Not finished: a signature reuses a nonce",
    /// Line in `Screen::NonceCheck` when a PSBT has an input, final or not, whose output cannot be read or is stated falsely.
    nonce_screen_refused_unread: "Not finished: an input's output cannot be read",
    /// Line in `Screen::NonceCheck` when a PSBT has an input, final or not, whose `witness_utxo` and previous transaction state different outputs.
    nonce_screen_refused_disagree: "Not finished: an input states an output its previous transaction does not",
    /// The nonce check's refusal line when only the final fields of inputs fail the script they spend.
    nonce_screen_refused_fields: "Not finished: final fields do not satisfy the script they spend",
    /// The nonce check's refusal line when only signing data (a `scriptSig` or witness) does not match its output.
    nonce_screen_refused_witness: "Not finished: signing data does not match its output",
    /// Headline of `nonce_check` when some signatures could not be checked. `{}`: how many were not checked, how many there are, `nonce_check_signature(s)`.
    nonce_unchecked_head: "Nonce check · {} of {} {} not checked",
    // ----- catalog (faraday-core/src/screens/catalog.rs) -----
    /// Text in `catalog_screen`.
    // ----- app (faraday-core/src/screens/) -----
    /// Text in `FROM_KEY`.
    app_wallet_from_key: "Make a wallet from this key",
    /// Text in `STEPS`.
    app_wallet: "Wallet",
    /// Text in `STEPS`.
    app_transaction: "Transaction",
    /// Text in `STEPS`.
    app_transaction_id: "Transaction id",
    /// Text in `STEPS`.
    app_signers: "Signers",
    /// Text in `STEPS`.
    app_sign: "Sign",
    /// Text in `STEPS`.
    app_step_signatures: "Signatures for this transaction",
    /// Text in `STEPS`.
    app_finish: "Finish",
    /// Text in `STEPS`.
    app_path: "Path",
    /// Text in `STEPS`.
    app_nonces: "Nonces",
    /// Text in `SOFTWARE_ROWS`.
    app_sparrow: "Sparrow",
    /// Text in `SOFTWARE_ROWS`.
    app_coldcard_keystone: "Coldcard, Keystone, Passport",
    /// Text in `SOFTWARE_ROWS`.
    app_nunchuk: "Nunchuk",
    /// Text in `SOFTWARE_ROWS`.
    app_bitcoin_core: "Bitcoin Core",
    /// Text in `SOFTWARE_ROWS`.
    app_not_sure: "Not sure",
    /// Text in `MSTEPS`.
    app_address: "Address",
    /// Text in `MSTEPS`.
    app_message: "Message",
    /// Text in `MSTEPS`.
    app_format: "Format",
    /// Text in `MSTEPS`.
    app_signature: "Signature",
    /// Text in `RSTEPS`.
    app_kind: "Kind",
    /// Text in `RSTEPS`.
    app_quorum: "Quorum",
    /// Text in `RSTEPS`.
    app_description: "Description",
    /// Text in `RSTEPS`.
    app_keys: "Keys",
    /// Text in `RSTEPS`.
    app_check: "Check",
    /// Text in `RSTEPS`.
    app_done: "Done",
    /// Text in `PANIC_KEY`.
    app_panic_key_hint: "Super + S held 2 s: power off at once",
    // ----- message (faraday-core/src/screens/message.rs) -----
    /// Text in `message_screen`.
    message_none_chosen: "None chosen",
    /// Text in `message_screen`.
    message_not_written: "Not written yet",
    /// Question over the wallets in `MessageSteps::pick`.
    message_which_wallet: "Which wallet signs?",
    /// Reason of a dimmed row in `MessageSteps::pick`: a multisig wallet.
    message_single_key_only: "Single-key wallets only",
    /// Reason of a dimmed row in `MessageSteps::pick`: its key is not loaded.
    message_key_not_held: "Its key is not loaded",
    /// Sign a message refused, and its wallet's dimmed row: the key's backup is
    /// not done.
    message_waits_backup: "Its key waits for its backup",
    /// Text in `message_body`. `{}`: `m.index`.
    message_receive_address: "Receive address 0/{}",
    /// Text in `Session::sign_message_at`: the key cannot derive the found
    /// address's path. `{}`: the key's fingerprint.
    message_key_cannot_derive: "Key {} cannot derive this path",
    /// Text in `Session::sign_message_at`: the key gives another address at
    /// the path. `{}`: the key's fingerprint.
    message_key_not_this_address: "Key {} does not give this address at its path",
    /// Button in `message_body`: a QR code of the message.
    message_scan: "Scan",
    /// Sign a message's scanner.
    message_scan_title: "Scan the message",
    /// Text in `message_body`. `{}`: `m.text.chars().count()`.
    message_characters: "{} characters",
    /// Button in `message_body`.
    message_continue: "Continue",
    /// Button in `message_body`.
    message_sign_the_message: "Sign the message",
    /// Line in `message_body`.
    message_signature: "Signature",
    /// The button that shows a file, a message, a code or a key as a QR code, wherever one is offered.
    show_as_qr: "Show as QR",
    // ----- check (faraday-core/src/screens/check_message.rs) -----
    /// Text in `check_screen`.
    check_a_valid_signature: "A valid signature proves that whoever holds this address's key signed exactly this text. It says nothing about who is showing it to you, or when it was signed.",
    /// Line in `check_screen`.
    check_no_signed_message: "No signed message chosen",
    /// Text in `check_screen`. `{}`: `app.session.network().name()`.
    check_not_a_signed: "Not a signed message for a {} address",
    /// Text in `check_screen`. `{}`: `if *f == faraday_psbt::message::Format::B…`.
    check_signature_valid: "The signature is valid ({})",
    /// Error in `check_screen`. `{}`: `e`.
    /// Check a message's verdict, or Sign a message's error: the signature does not hold.
    message_error_invalid: "The signature does not verify for this address and this message",
    /// The same: not base64, or not a signature of its format.
    message_error_malformed: "The signature is not base64 or not a signature of its format",
    /// The same: a script address (multisig, P2WSH) or a future witness version.
    message_error_unsupported_address: "Messages for this kind of address are not signed or checked here",
    /// The same: the format cannot express this address form.
    message_error_unsupported_format: "This format cannot sign for this kind of address",
    /// The same: a BIP-322 full-variant signature.
    message_error_unsupported_variant: "Faraday does not check this kind of signature",
    /// Text in `check_screen`.
    check_file: "File",
    /// Text in `check_screen`.
    check_address: "Address",
    /// Text in `check_screen`.
    check_wallet: "Wallet",
    /// Text in `check_screen`.
    check_change: "change",
    /// Text in `check_screen`.
    check_receive: "receive",
    /// Text in `check_screen`.
    check_not_an_address: "Not an address of a loaded wallet",
    /// Line in `check_screen`.
    check_message: "Message",
    // ----- set_time (faraday-core/src/screens/set_time.rs) -----
    /// Title in `set_time_screen`.
    set_time_set_the_time: "Set the time",
    /// Text in `set_time_compact`.
    set_time_now: "Now",
    /// Section label in `set_time_compact`.
    set_time_date: "Date",
    /// Section label in `set_time_compact`.
    set_time_time: "Local time",
    /// Value of the Time zone row while no zone is chosen.
    set_time_zone_not_set: "Not set",
    /// Label of the offset steppers under the list of zones.
    set_time_other_offset: "Other offset",
    /// The result of Set both ways. `{}`: the local date and time, the
    /// zone's offset, the date and time in UTC.
    set_time_result: "{} UTC{} is {} UTC",
    /// Text in `set_time_compact`.
    set_time_set: "Set",
    /// Text in `set_time_compact`.
    set_time_keep_button: "Keep this time",
    // ----- secrets (faraday-core/src/secrets.rs) -----
    /// Toast in `secret_to_vault`.
    secrets_no_vault_open: "No vault is open",
    /// Text in `secret_unprotected`. `{}`: `name`, `self.medium.for_the()`.
    secrets_waits_unprotected: "{} waits {}, unprotected",
    /// Text in `vault_stick_save_write`: more than one file, one of them a seed. `{}`: how many, `self.medium.for_the()`.
    secrets_wait_unprotected: "{} files wait {}, unprotected",
    // ----- secureboot (faraday-core/src/secure_boot/mod.rs) -----
    /// Toast in `sb_enrol`.
    secureboot_this_computer: "This computer's clock is not known",
    /// A Secure Boot key could not be made, read or used.
    secureboot_error_key: "The key could not be made or read",
    /// A file to sign or check is not a PE image.
    secureboot_error_image: "Not an EFI image this build reads",
    /// A file to sign is not the boot program a release's sums list.
    secureboot_error_not_release: "Not the boot program the release's sums list",
    /// Toast in `sb_enrol`. `{}`: `n`, `self.medium.for_the()`.
    secureboot_enrolment: "{} enrolment files wait {}",
    /// Toast in `sb_sign`. `{}`: `name`, `self.medium.for_the()`.
    secureboot_signed: "{}, signed, waits {}",
    /// Text in `sb_check`.
    secureboot_signed_by_vault: "Signed by this vault's db key",
    /// Text in `sb_check`.
    secureboot_signed_by_other: "Signed by another key",
    /// Text in `sb_check`.
    secureboot_changed: "Changed since it was signed",
    /// Text in `sb_check`.
    secureboot_not_signed: "Not signed",
    /// Text in `sb_check`.
    secureboot_its_signature: "Its signature could not be read",
    /// Text in `sb_check`: a signature by an algorithm or with signers this check does not read.
    secureboot_signed_not_read: "Signed in a way this check does not read",
    /// Line in `images_panel` and toast in `sb_sign`: the release's `SHA256SUMS` or `SHA256SUMS.asc` is not in the Inbox (F134).
    secureboot_no_release_sums: "No signed sums from a Faraday release are beside this file",
    /// Line in `images_panel` and toast in `sb_sign`: the sums' signature does not verify with a release key (F134).
    secureboot_sums_not_signed: "The release's sums are not signed by Faraday's release key",
    /// Line in `images_panel` and toast in `sb_sign` (F134). `{}`: the release's version.
    secureboot_not_release_boot: "This file is not the boot program of release {}",
    /// Line in `images_panel`: the file is the release's own (F134). `{}`: the release's version.
    secureboot_release_boot: "The boot program of release {}, checked against its signed sums",
    /// Line in `images_panel` and toast in `sb_sign`: the file does not read as an EFI image (F134).
    secureboot_not_an_image: "This file is not an EFI image",
    /// Line in `images_panel` and toast in `sb_sign`: a genuine release older than the Faraday running (F134). `{}`: the release's version, then this Faraday's.
    secureboot_older_release: "Release {} is older than this Faraday ({}); sign a release at least as new",
    /// Line in the Sign page and toast at the hold: this build has no release version yet, so no boot program is signed.
    secureboot_no_running_version: "This Faraday has no release version yet; no boot program is signed",
    // ----- set_time (faraday-core/src/set_time.rs) -----
    /// Text in `now_local_text`.
    set_time_not_known: "Not known",
    /// Under Set the time's Now, while the shell gives no clock reading.
    set_time_no_reading: "No clock reading",
    /// Under Set the time's Now, once a time is set with no clock reading.
    set_time_counted_from_set: "Counted from Set: no clock reading",
    // ----- ui (faraday-core/src/ui.rs) -----
    /// Settings' Appearance row of the ten themes (`docs/THEMES.md` §12).
    ui_theme_row: "Theme",
    /// Settings' Appearance row of Light and Dark.
    ui_mode_row: "Mode",
    /// Settings' Appearance row of the contrast levels.
    ui_contrast_row: "Contrast",
    /// A mode, in Mode's segmented button.
    ui_light: "Light",
    /// A mode, in Mode's segmented button.
    ui_dark: "Dark",
    /// A contrast level, in Contrast's segmented button.
    ui_contrast_standard: "Standard",
    /// A contrast level, in Contrast's segmented button.
    ui_contrast_medium: "Medium",
    /// A contrast level, in Contrast's segmented button.
    ui_contrast_high: "High",
    /// A theme's name, on its chip.
    ui_cobalt: "Cobalt",
    /// A theme's name, on its chip.
    ui_bitcoin_orange: "Bitcoin Orange",
    /// A theme's name, on its chip.
    ui_lamplight: "Lamplight",
    /// A theme's name, on its chip.
    ui_mars: "Mars",
    /// A theme's name, on its chip.
    ui_forest: "Forest",
    /// A theme's name, on its chip.
    ui_frost: "Frost",
    /// A theme's name, on its chip.
    ui_dusk: "Dusk",
    /// A theme's name, on its chip.
    ui_lavender: "Lavender",
    /// A theme's name, on its chip.
    ui_rose: "Rose",
    /// A theme's name, on its chip.
    ui_monochrome: "Monochrome",
    /// Mark on the chip of the theme a first start is in.
    ui_default_theme: "Default",
    // ----- visit_taken (faraday-core/src/stick/visit_taken.rs) -----
    /// Text in `line`. `{}`: `self.name`, `keep_as`.
    visit_taken_keep_both_n: "{} · Keep both: {}",
    /// Text in `taken_sheet`. `{}`: `app.medium.on_the()`.
    visit_taken_already: "Already {}",
    /// Text in `taken_sheet`.
    visit_taken_replace: "Replace",
    /// Text in `taken_sheet`.
    visit_taken_keep_both: "Keep both",
    /// Text in `taken_sheet`.
    visit_taken_cancel: "Cancel",
    /// Why a vault was not written, in the visit's receipt: the person
    /// answered the name-taken sheet with Cancel.
    visit_taken_name_taken: "its name is taken",
    // ----- modes (faraday-core/src/modes/mod.rs) -----
    /// Text in `Mode::name`.
    mode_demo: "Practice",
    /// What a press on an action Practice refuses answers, and a tile that needs a private key there.
    practice_refused: "Not available in Practice: this is an online computer",
    /// Title of the mode sheet.
    mode_sheet_title: "Mode",
    /// Button in the mode sheet.
    mode_not_now: "Not now",
    /// Title of the sheet that asks before a mode change; the mode pressed.
    mode_change_title: "Change to {}?",
    /// The button of that sheet that locks into the mode pressed.
    mode_lock_and_use: "Lock and use {}",
    /// The scanner's tile, and the step's button, that hands over the
    /// sample transaction.
    scan_sample_psbt: "Load sample PSBT",
    /// Check a signer's scanners' second tile, which hands over a sample signed by a key that is not loaded.
    scan_sample_signed_elsewhere: "Load sample PSBT, signed elsewhere",
    // ----- The shells: window titles and the labels they give (faraday/shells) -----
    /// The desktop app's window title.
    desktop_title: "Faraday",
    /// The desktop app's window title at a panel size: `{}` the diagonal in
    /// inches.
    desktop_title_panel: "Faraday · {} in panel",
    /// The pill of the boot stick, Stick 1, across the top of the window.
    stick_pill_boot: "Boot stick",
    /// A pill's state: the stick is in.
    stick_pill_inserted: "in",
    /// A pill's state: the stick is out.
    stick_pill_out: "out",
    /// A pill's label and its state: `{}` the label, then the state.
    stick_pill_state: "{} · {}",
    /// Faraday Demo's top bar: the pill the sticks that do not fit
    /// fold into, which opens the Sticks menu. `{}` how many it holds.
    stick_pill_more: "Sticks · {}",

    // ----- A ⋮ on every file; Rename; Details (docs/FLOWS.md decision 61), faraday-core -----
    /// A file's ⋮ menu: the popup to rename it.
    file_menu_rename: "Rename",
    /// A file's ⋮ menu: the sheet of its name, kind, size and SHA-256.
    file_menu_details: "Details",
    /// A file on the stick visited: its ⋮ menu's way to the Delete files
    /// sheet with it alone chosen. `{}`: "stick", "card or stick".
    file_menu_delete_from_medium: "Delete from the {}",
    /// The ⋮ menu's way out on the small panel, where it is a sheet.
    file_menu_cancel: "Cancel",
    /// The Rename popup's title. `{}`: the file's name.
    rename_title: "Rename {}",
    /// The Rename popup's button.
    rename_button: "Rename",
    /// The Rename popup's way out.
    rename_cancel: "Cancel",
    /// Rename refused: nothing typed.
    rename_empty: "Type a name",
    /// Rename refused: the name starts with a dot.
    rename_dot: "A name cannot start with a dot",
    /// Rename refused: a character a stick's names cannot hold.
    rename_character: "A name cannot hold / \\ : * ? \" < > | or a control character",
    /// Rename refused: the name with its extension is over 255 characters.
    rename_long: "A name is at most 255 characters with its extension",
    /// Rename refused: another file For the stick has the name, ignoring
    /// case. `{}`: "for the stick", the name.
    rename_taken_outbox: "Another file {} is named {}",
    // ----- Rename stick: the data partition's name (docs/STICK-IDENTITY.md §6), faraday-core -----
    /// Refused, here and by the disk process: a boot partition's name.
    stick_name_boot: "EFI, bootfs and FARADAYBOOT are boot partitions' names",
    // ----- Files: the medium the device started from (docs/STICK-IDENTITY.md §5.2), faraday-core -----
    /// The Details sheet's labels.
    details_name: "Name",
    /// The Details sheet's label for the row's kind line.
    details_kind: "Kind",
    /// The Details sheet's label for the size.
    details_size: "Size",
    /// The size in bytes. `{}`: the number.
    details_bytes: "{} bytes",
    /// The Details sheet's label for the hash.
    details_sha: "SHA-256",
    /// The hash while the stick is read for it.
    details_reading: "Reading…",
    /// The hash not read. `{}`: why.
    details_not_read: "Not read: {}",
    /// The Details sheet's one button.
    details_close: "Close",
    /// The Delete files sheet's button when a vault is chosen: a hold
    /// (`docs/FLOWS.md` decision 4). `{}`: the count, "file" or "files".
    stick_wipe_hold_delete: "Hold to delete {} {} with zeros",
    /// The Delete files sheet's button when only a vault's key file is
    /// chosen: a hold.
    stick_wipe_hold_delete_key_file: "Hold to delete a vault's key file",
    /// The Delete sheet's hold for the free space (F131).
    stick_wipe_hold_zero_free: "Hold to zero the free space",
    /// The Delete sheet's hold for the whole partition (F131).
    stick_wipe_hold_zero_partition: "Hold to zero the whole partition",
    // ----- Plain tooltips on icon-only controls (docs/DESIGN.md §4.12), faraday-ui and faraday-core -----
    /// Tooltip on the way back, an icon alone.
    tip_back: "Back",
    /// The top app bar's line under the page's name: where its way back
    /// lands (DESIGN §4.1, F104, F146). `{}`: that page's or step's
    /// name, shown alone where this would be cut.
    bar_back_to: "Back to {}",
    /// Tooltip on the top app bar's ?.
    tip_guide: "Guide",
    /// Tooltip on the ⋮ that opens a menu.
    tip_more: "More",
    /// Tooltip on the top app bar's power button, and its menu's title.
    tip_power: "Power",
    /// Tooltip on the keyboard icon.
    tip_keyboard: "Keyboard",
    /// Tooltip on an eye that shows what is hidden.
    tip_show: "Show",
    /// Tooltip on an eye that hides what is shown.
    tip_hide: "Hide",
    /// Tooltip on a stepper's −.
    tip_decrease: "Decrease",
    /// Tooltip on a stepper's +.
    tip_increase: "Increase",
    // ----- What faraday-storage refuses, worded here (docs/STRUCTURE-PASS.md §7) -----
    /// Reading a computer file on a device with none.
    storage_no_host_read: "this device does not read this computer's files",
    /// The disk process gave no answer in time.
    storage_disk_silent: "the disk process does not answer",
    /// A request made while a vault is being written or read, which the
    /// disk process would answer only after it.
    storage_stick_busy: "the stick is busy",
    /// The disk process answered with bytes that do not decode.
    storage_answer_malformed: "a malformed answer",
    /// The note after a lock whose carry could not be kept: what the scope carried is lost.
    lock_keep_lost: "What the lock carried over was lost.",
    /// Done button the step-flow container draws on a flow's last step.
    flow_done: "Done",
    /// Continue button the step-flow container draws where a step names no word of its own.
    flow_continue: "Continue",
    /// Question on the Cancel sheet of a flow that words none of its own.
    flow_cancel_this: "Cancel this flow?",
    /// Title of the Cancel sheet over a Krux key's flow.
    flow_cancel_krux: "Cancel this Krux key?",
    /// Line on a step flow's Cancel sheet: what the cancel loses. `{}`: the loss's words.
    flow_cancel_loses_line: "Cancelling loses {}.",
    /// The note when a step flow's Back, Open or Cancel is pressed while its step is working.
    flow_refused_running: "Wait until this step is done",
    /// The note when a step flow's Back or Open would reach a step it cannot return to.
    flow_refused_back_stop: "This step cannot be reopened",
    /// The note when a step flow's row of Your choices cannot be opened from the open step.
    flow_refused_not_open: "This step cannot be opened now",
    /// A loss, in the Cancel dialog and on the Lock sheet: a key held nowhere else.
    flow_loss_key_nowhere: "a key kept nowhere",
    /// A loss: a vault with changes not yet sealed.
    flow_loss_vault_changes: "a vault with changes",
    /// A loss: what was typed in Make a key.
    flow_loss_keygen_entries: "the entries typed for this key",
    /// A loss: what was typed in the Krux flow.
    flow_loss_krux_typed: "what was typed for the Krux key",
    /// A loss: what was typed in Make a wallet.
    flow_loss_create_entries: "the entries typed for this wallet",
    /// A loss: what was answered in Make a wallet.
    flow_loss_create_answers: "the answers given for this wallet",
    /// A loss: the spend in progress.
    flow_loss_spend: "the spend in progress",
    /// A loss: a key made in a backup and not yet written.
    flow_loss_backup_key: "a key made and not yet written",
    /// A loss: the passphrases typed in Make a new vault.
    flow_loss_vault_typed: "the passphrases typed for this vault",
    /// One line of the Lock sheet. `{}`: what the lock would lose.
    lock_sheet_loses: "Lock loses {}",
    /// The note when a step flow's Cancel is pressed where the flow offers none.
    flow_refused_not_offered: "This cannot be cancelled",
        }
    };
}
