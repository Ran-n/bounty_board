<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:30:42.109599
+ Revised: 	2026/12/27 12:27:42.996915
-->

# Parity sign-off

The evidence that the Rust build does what the Python app 0.19 does (its code is on branch `python`)
([`rust-rewrite.md`](rust-rewrite.md), "Parity checklist"): every paragraph of the user guide, every alert kind on every
channel, every TCG+ refusal in every language, every setting, every thread and shutdown step, and the start-up time and
memory. Each line names its evidence after ` ⇒ `: a test (its function name; `crates/app/bounty-board/tests/parity.rs`
fails when one named here doesn't exist), a reviewed baseline, or why there is nothing of the app's to test. Batch S of
phase 4 wrote it (2026-12-21); what it found missing is in [Gaps found and fixed](#7-gaps-found-and-fixed).

The data hand-over and the bridge from a real 0.19 copy are built and green (batch H, 2026-12-21; rust-rewrite.md, "Data
hand-over" and "Bridge from the Python updater"). On every run: the settings file of every 0.x since 0.15 read as Python
reads it, `golden_the_settings_file_of_every_0x_since_0_15_loads_as_the_python_app_reads_it`; the data folder the last
0.x leaves wired row by row as Python left it, `golden_a_0x_data_folder_is_wired_as_the_python_app_left_it`; an older
revision refused with nothing changed, `entry_point_a_person_run_refuses_a_0x_database_at_an_older_revision_and_changes_nothing`.
Opt-in, green on 2026-12-22 on this branch's release build, and run again on the build that ships (the release workflow
runs the first three on every tag, the maintainer the two of a real 0.19, green again on 2026-12-23 on the shipped
v1.0.0 with a 0.19 test build from branch `python`):
a person's run taking the folder over, `release_a_persons_run_takes_over_the_data_folder_of_every_0x_since_0_15`, and
opening it as its own the next time, `release_the_next_run_on_a_folder_taken_over_opens_it_as_its_own`; the box asking
to update 0.x first, `release_a_persons_run_on_an_older_0x_revision_asks_in_a_box_to_update_0x_first`; a real 0.19
(built at `fd6a6c2`, the test key trusted in place of the release key) updating itself through the bridge from a fake on
127.0.0.1, `entry_point_a_0_19_install_updates_itself_through_the_bridge_and_this_app_takes_its_data_over`, and the 1.0
setup upgrading its install, `entry_point_the_release_setup_upgrades_a_real_0_19_install_and_takes_its_data_over`.

Left to the release gate, as the plan says (rust-rewrite.md, "Parity checklist", the list under it): the live tests
(through Tor or a proxy), the `desktop_real` group on the runner (`.github/workflows/desktop-real.yml`), the release
first look (the Map screenshot retaken with real tiles among it), and a
build tried on a copy of the user's data.

## 1. The user guide

One line per paragraph, list item and table row of [`user-guide.md`](user-guide.md), with its bold terms, written at the
sign-off by `scripts/rust_port.py checklist` (at tag `v1.0.0`, gone from `main` with the Python app). It is a fixed record
now: a paragraph added to the user guide later gets its line here by hand, ticked with its evidence.

<!-- generated: checklist -->
- [x] Running it: **Windows protected your PC**, **More info**, **Run anyway**, **Bounty Board** — Run `bounty-board-X.Y.Z-windows-x86_64-setup.exe` from the [latest release](https://github.com/Ra… ⇒ `test_it_installs_for_all_users_unless_told_and_an_update_keeps_the_mode`, `test_an_install_puts_the_app_below_its_uninstaller_and_registers_it` (Windows' SmartScreen words are Windows', not the app's)
- [x] Running it: **The installer**, **Quit** — The installer speaks the app's languages, asks first whether to install for all users (the recommended c… ⇒ `test_the_installer_speaks_every_language_the_app_does`, `test_it_installs_for_all_users_unless_told_and_an_update_keeps_the_mode`, `test_setup_refuses_while_the_app_is_running`
- [x] Running it: **A newer installer** — A newer installer run over an installed app replaces it, a 0.x one included, keeping its place un… ⇒ `unit_installing_over_a_0_19_install_upgrades_it_in_place_and_keeps_its_start_at_logon`, `test_installing_again_replaces_an_updated_app_with_a_clean_folder`, `test_an_update_from_inside_the_app_keeps_the_uninstaller_and_shows_the_new_version`
- [x] Running it: **To uninstall**, **Settings → Apps → Installed apps** — To uninstall, use Settings → Apps → Installed apps in Windows. It removes the app, its shortcuts,… ⇒ `test_uninstalling_removes_the_updated_app_its_entry_and_its_start_at_logon`, `test_uninstalling_deletes_its_app_user_model_id_key_and_never_the_real_apps`, `test_uninstalling_keeps_the_start_at_logon_of_a_copy_elsewhere`
- [x] Running it: **Without the installer:**, **Start at logon** — Without the installer: put `bounty-board-X.Y.Z-windows-x86_64-portable.exe` anywhere you can writ… ⇒ `entry_point_the_program_runs_alone_from_an_empty_folder`, `test_start_at_logon_when_packaged_starts_the_executable_minimized_without_arguments`, `unit_an_update_from_a_0x_copy_through_the_bridge_keeps_the_uninstaller_and_shows_the_new_version`
- [x] Running it: From the source (see [Setup](development.md#setup) for what it… ⇒ a heading for the commands below it; `test_minimized_starts_hidden`
- [x] Running it: **Closing the window**, **Settings → System → Keep running in the tray when I close the window**, **Open**, **Check now**, **Quit** — Closing the window quits Bounty Board. To keep it running in the tray instead (so alerts keep com… ⇒ `lifecycle_closing_the_window_quits_and_runs_the_shutdown`, `test_closing_the_window_hides_it_and_keeps_the_app_running`, `test_the_hide_button_hides_the_window_with_the_tray_setting_off`, `test_the_tray_menu_offers_open_check_now_and_quit`
- [x] Running it: **It remembers where you left off:** — It remembers where you left off: the open tab, every tab's filters and search, the panels you lef… ⇒ `rendered_the_tab_the_theme_and_the_language_are_there_after_a_restart`, `rendered_the_tournaments_filters_are_there_after_a_restart`, `rendered_a_cards_panels_open_in_place_and_are_there_after_a_restart`, `rendered_a_pin_opens_its_panel_and_the_stores_chip_is_there_after_a_restart`, `test_view_state_survives_a_restart`
- [x] Running it: **Starting it again** — Starting it again while it's already running just brings the window back. ⇒ `lifecycle_a_second_launch_shows_the_first_window_and_ends`, `release_a_second_person_run_hands_over_and_the_first_still_quits`
- [x] Licence: **Activate** — Bounty Board needs a licence key, which looks like `BRN-XXXX-XXXX-XXXX-XXXX`. The first time it s… ⇒ `test_the_window_opens_on_the_licence_screen_and_checks_nothing`, `release_a_persons_run_started_for_the_tray_shows_the_licence_screen`, `property_any_key_formats_and_reads_back_however_it_is_typed`, `test_a_good_key_unlocks`
- [x] Licence: **One key, one computer.** — One key, one computer. The key works on the first computer it's activated on. On a new computer (… ⇒ `test_the_key_is_sent_in_its_canonical_form_with_this_device`, `test_the_device_key_never_changes`, `rendered_a_new_computer_asks_for_the_key_and_a_good_one_unlocks`
- [x] Licence: **Offline for up to 30 days.**, **Settings → Licence**, **Check now** — Offline for up to 30 days. It confirms the licence online once a day, in the background, and keep… ⇒ `test_a_check_is_due_daily`, `test_it_runs_offline_for_thirty_days_then_needs_a_check`, `test_a_clock_set_back_needs_a_check`, `test_settings_warn_when_the_offline_days_are_running_out`
- [x] Licence: **When it stops.** — When it stops. If the licence is cancelled, ends, or this computer is freed from it, the licence… ⇒ `test_a_licence_revoked_while_running_brings_the_screen_back`, `test_a_licence_revoked_while_in_the_tray_shows_the_window`, `test_an_expired_licence_says_when_and_unlocks_once_extended`
- [x] Licence: **Help:** — Help: write to ran.hash@proton.me. ⇒ the licence screen's own words: `rendered_a_new_computer_asks_for_the_key_and_a_good_one_unlocks`
- [x] Tabs: **Tournaments**, **Someone's going**, **Going:**, **Register**, **Who's going**, **Going**, **Map**, **Prizes**, **Add to calendar**, **Event page**, **History**, **Export .ics** — Tournaments | Upcoming Regionals, Treasure Cups and Extra Grand Battles grouped by month. Filter… ⇒ `rendered_the_tournaments_tab_lists_the_tournaments`, `rendered_a_cards_panels_open_in_place_and_are_there_after_a_restart`, `test_going_filter_keeps_someones_or_one_players_tournaments_and_is_remembered`, `test_card_map_button_opens_the_map_tab_on_that_event`, `rendered_the_export_button_saves_the_listed_tournaments_and_a_card_saves_just_its_own`
- [x] Tabs: **Stores**, **Register on TCG+:**, **Open in TCG+**, **Details**, **Map**, **Website**, **Add to favourite stores**, **Type**, **Favourites only**, **Show past**, **Within 25 km**, **Anyone registered**, **All** — Stores | Store events near your home from Bandai TCG+ (store tournaments, Store Championships, Ex… ⇒ `rendered_the_stores_tab_lists_the_store_events_by_day`, `rendered_a_stores_page_opens_in_place_and_is_there_after_a_restart`, `rendered_the_stores_filters_are_there_after_a_restart`, `rendered_type_menu_rows_stay_open_and_are_changed_in_place`, `test_the_radius_slider_filters_the_list_as_it_moves`, `test_register_and_cancel_one_player`
- [x] Tabs: **All events**, **Soon to happen**, **Coming up**, **On now**, **Over**, **No date**, **Recently published**, **Local store**, **Official Shop**, **Regional**, **Major**, **Convention**, **Other**, **Show removed**, **Removed** — All events | Every event page on the official site. Click a card to open it. The order button swi… ⇒ `rendered_the_events_tab_lists_the_official_events`, `rendered_the_events_filters_order_and_search_are_there_after_a_restart`, `test_soon_to_happen_groups_by_date`, `test_recently_published_puts_the_newest_first_seen_first`, `test_level_chips_offer_the_levels_present_and_narrow_the_list`, `test_removed_pages_come_last_in_their_own_group`
- [x] Tabs: **Products**, **Coming soon first**, **Recently announced**, **Upcoming only**, **Close**, **Product page**, **Check products** — Products | The official product list: boosters, decks and other goods (sleeves, playmats, premium… ⇒ `rendered_the_products_tab_shows_the_product_list`, `rendered_a_products_page_is_read_from_the_site_and_is_there_after_a_restart`, `rendered_the_products_filters_are_saved_and_check_products_reads_the_list_again`, `test_coming_soon_first_then_out_now_newest_first`, `test_clicking_a_tile_opens_its_page_with_details_and_pictures`
- [x] Tabs: **Map**, **Store events**, **Add to favourite stores**, **Open in TCG+**, **Details**, **Who's going** — Map | Upcoming tournaments, with type and region chips, plus your home. Switch on the Store event… ⇒ `rendered_the_map_tab_shows_the_tournaments_where_they_are`, `rendered_a_pin_opens_its_panel_and_the_stores_chip_is_there_after_a_restart`, `rendered_map_pins`, `rendered_map_store_panel`, `rendered_map_shared_spot`, `rendered_map_credits`
- [x] Tabs: **Players**, **Email alerts**, **Telegram alerts**, **Alert email**, **Telegram chat ID**, **Send test** — Players | You and anyone you register for. Each card shows the player's initials, name, username… ⇒ `rendered_the_players_tab_shows_both_players_and_who_is_signed_in`, `test_alert_fields_show_only_while_their_switch_is_on`, `test_alert_email_starts_as_the_players_email_and_follows_it`, `test_send_test_shows_while_a_channel_is_on_and_names_what_is_missing`, `test_a_player_added_named_and_deleted_is_kept_in_the_database`
- [x] Tabs: **Alerts**, **Send test notification** — Alerts | Everything Bounty Board has told you, with whether each channel delivered it. Send test… ⇒ `rendered_the_alerts_tab_lists_the_alerts_sent`, `rendered_an_alert_opens_in_place`, `rendered_mark_all_read_clears_the_badge_and_a_test_alert_is_sent`
- [x] Tabs: **Settings** — Settings | Everything below. Changes save as you go: press Enter or click away from a field. ⇒ `test_a_word_typed_then_the_window_closed_is_saved`, `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed`
- [x] Tabs: **Badges:** — Badges: ⇒ a heading for the table below it
- [x] Tabs: NEW | first seen in the last 7 days (for a product: announced in the last 7 days) ⇒ `test_new_changed_and_removed_badges`, `unit_a_product_is_badged_by_news_countdown_category_and_tags`
- [x] Tabs: CHANGED | something changed in the last 7 days ⇒ `test_new_changed_and_removed_badges`, `unit_a_change_long_ago_shows_no_changed_badge`
- [x] Tabs: ON NOW | happening today ⇒ `unit_on_now_from_its_first_day_to_its_last_and_nothing_once_over`
- [x] Tabs: in 12d | days until it starts ⇒ `unit_badges_come_type_removed_new_changed_when_then_registration`, `unit_the_countdown_is_soon_up_to_the_days_reminders_are_sent`
- [x] Tabs: Registration opens … | when registration opens, from the event's note ⇒ `unit_badges_come_type_removed_new_changed_when_then_registration`, `test_registration_opening_window`
- [x] Tabs: €38 entry | entry price read from the ticket page; shown only when one was found ⇒ `unit_a_price_badge_shows_only_a_price_that_is_known`, `test_find_ticket_price`
- [x] Tabs: 422 km | distance from your home ⇒ `test_known_distance`, `unit_the_distance_limits_only_with_a_home_to_measure_from`
- [x] Tabs: REMOVED | gone from the official site (or from TCG+, for a store event) ⇒ `test_new_changed_and_removed_badges`, `rendered_stores_cancelled_removed_and_a_favourite`
- [x] Tabs: CANCELLED | the store cancelled the event on TCG+ ⇒ `unit_a_gone_or_cancelled_card_says_so_and_a_past_one_has_no_countdown`, `rendered_stores_cancelled_removed_and_a_favourite`
- [x] Tabs: Free · €7 entry | store event entry fee ⇒ `unit_a_card_shows_the_fee_the_places_and_the_lottery`, `test_free_entry_fee_in_the_language_in_use`
- [x] Tabs: 16 places | how many players the store takes ⇒ `unit_a_card_shows_the_fee_the_places_and_the_lottery`
- [x] Tabs: LOTTERY | places are drawn among those who apply, instead of first come, first served ⇒ `unit_a_card_shows_the_fee_the_places_and_the_lottery`, `test_lottery_hidden_capacity_and_store_only_entry`
- [x] Settings: **Pick on map**, **Cancel** — Home location | A town or city, for distances, the map and the store event search. Or click Pick… ⇒ `test_a_found_place_becomes_home`, `test_pick_on_map_opens_the_map_and_a_click_sets_home`, `rendered_pick_on_map_asks_for_the_map`
- [x] Settings: Following | Regions to follow (or all), and keywords that new event pages must contain to alert y… ⇒ `test_following_a_region_adds_it_and_unfollowing_removes_it`, `test_the_all_regions_chip_follows_everything_and_a_second_click_goes_back_to_europe`, `test_a_word_typed_then_the_window_closed_is_saved`
- [x] Settings: **Search within**, **Alert within** — Store events | Turn store events on or off; Search within (1–500 km of home, 25 by default; the S… ⇒ `test_settings_section_saves_radii_and_lists_favourites`, `test_settings_switches_save`, `test_a_new_radius_in_settings_is_the_stores_tabs_again`
- [x] Settings: **Events that ended** — Alerts | Which tournament types alert you (Regionals only by default; Treasure Cups and Extra Gra… ⇒ `test_settings_tournament_type_chips_choose_what_alerts`, `test_settings_store_event_type_chips_toggle_alerts`, `test_every_alert_switch_is_saved_off_and_on`, `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed`, `test_ended_switch_is_off_by_default`
- [x] Settings: Notifications | Windows notifications, email and Telegram. All enabled channels receive every ale… ⇒ `unit_each_channel_has_its_switch`, `test_a_per_alert_channel_gets_one_message_per_alert`, `test_new_event_alert_reaches_windows` (docs/parity.md, "Alerts on every channel")
- [x] Settings: **Language** ("System" left the list in 1.3.0) — Appearance | Language: English, Español, Galego, Français, Deutsch, Italiano or 日本語, each with it… ⇒ `test_a_language_picked_is_saved_or_the_refusal_told`, `unit_every_language_is_listed_by_its_own_name_with_its_flag`, `test_the_language_menu_relabels_the_window_and_the_tray`, `test_settings_theme_swatch_and_switch_save`
- [x] Settings: Licence | Whether the licence is active (or a test licence), whether it's permanent or until when… ⇒ `test_settings_show_a_permanent_licence_and_how_long_it_runs_offline`, `test_settings_show_a_test_licence_until_its_date`, `test_settings_say_when_the_licence_doesnt_hold`
- [x] Settings: **Detailed log (for troubleshooting)**, **Open logs folder**, **Save diagnostics…** — System | Keep running in the tray when the window closes; start with Windows; which browser opens… ⇒ `test_settings_close_to_tray_switch_saves`, `test_the_start_at_logon_switch_is_saved`, `test_picking_a_browser_saves_it_and_the_default_saves_empty`, `rendered_debug_log_switch_disabled_under_log_level_env`, `rendered_the_folders_open`, `test_zip_holds_logs_about_and_masked_settings_only`
- [x] Settings: **Check for new versions**, **Check now**, **Release notes**, **Skip this version**, **Don't skip**, **Install**, **Restart to update** — Updates | The version you run; Check for new versions (on by default: at every start and every hour… ⇒ `test_the_switch_saves_the_setting`, `test_check_now_works_with_the_switch_off`, `test_skip_saves_the_version_and_hides_the_offer`, `test_dont_skip_clears_the_setting_and_offers_it_again`, `rendered_a_new_version_that_can_be_installed`
- [x] Settings: **Source code**, **Releases**, **Changes**, **Report a problem**, **Third-party licences** — About | What Bounty Board is, its version and build, who makes it and its licence, then links to… ⇒ `unit_the_version_says_which_build_it_is`, `unit_the_links_open_pages_of_the_repository`, `rendered_what_the_app_is_and_who_makes_it`, `unit_every_credit_has_its_licence_to_read`, `unit_the_file_holds_every_work_and_its_licences`, `test_the_third_party_licences_are_written_in_the_data_folder_and_opened_once`
- [x] Email (Gmail): Turn on 2-step verification for your Google account. ⇒ an instruction for the user's Google account, nothing of the app's
- [x] Email (Gmail): Create an [app password](https://myaccount.google.com/apppasswords). ⇒ an instruction for the user's Google account, nothing of the app's
- [x] Email (Gmail): **From**, **To**, **App password**, **Email** — In Settings → Notifications, fill in From (your Gmail address), To and App password, then switch… ⇒ `test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed`, `test_secret_fields_show_the_saved_secret_masked_and_save_a_new_one`, `test_new_event_alert_reaches_email`
- [x] Telegram: Create a bot with [@BotFather](https://t.me/BotFather) and copy its token. ⇒ an instruction for Telegram, nothing of the app's
- [x] Telegram: **Bot token** — Paste the token into Bot token in Settings. ⇒ `test_secret_fields_show_the_saved_secret_masked_and_save_a_new_one`
- [x] Telegram: Send your bot any message. ⇒ an instruction for Telegram, nothing of the app's
- [x] Telegram: **Detect from last message**, **Telegram** — Press Detect from last message, then switch Telegram on. ⇒ `test_detecting_the_chat_fills_and_saves_it`, `rendered_the_telegram_chat_is_found_and_filled_in`, `unit_each_channel_has_its_switch`
- [x] Telegram: On Telegram each alert is its own message. Product alerts come as the product's picture, and tour… ⇒ `test_a_per_alert_channel_gets_one_message_per_alert`, `test_new_product_alert_reaches_telegram`, `test_telegram_sends_a_picture_as_a_photo_with_the_text_as_caption`, `test_telegram_text_too_long_for_a_caption_follows_the_photo`, `test_telegram_sends_the_text_alone_when_the_picture_fails`, `test_a_page_without_a_matching_prize_shows_its_first_picture`
- [x] Telegram: Passwords and tokens (including your TCG+ session) are stored in Windows Credential Manager, neve… ⇒ `rendered_a_secret_is_masked_until_its_eye_is_clicked`, `test_secret_fields_show_the_saved_secret_masked_and_save_a_new_one`, `test_zip_holds_logs_about_and_masked_settings_only`
- [x] Alerts for each player: Each player can get the alerts about their own events (reminders, changes, cancellations, registr… ⇒ `test_a_player_going_gets_its_alert_by_email_and_telegram`, `test_only_their_own_events_and_only_players_who_asked`, `test_a_store_event_goes_to_the_players_entered_in_it`
- [x] Alerts for each player: **Email:**, **Email alerts**, **Alert email**, **Email** — Email: switch on Email alerts on the player's card. They go to the address in Alert email, which… ⇒ `test_alert_email_starts_as_the_players_email_and_follows_it`, `test_another_alert_email_replaces_the_players_own`
- [x] Alerts for each player: **Telegram:**, **Telegram alerts**, **Telegram chat ID** — Telegram: switch on Telegram alerts on the player's card, have the player send your bot any messa… ⇒ `test_alert_fields_show_only_while_their_switch_is_on`, `test_a_player_going_gets_its_alert_by_email_and_telegram`
- [x] Alerts for each player: Players sharing an address (say, one family chat) get the alerts about any of their events once (… ⇒ `test_players_sharing_a_chat_get_one_message_with_both_their_events`, `test_a_shared_chat_on_a_per_alert_channel_gets_each_alert_once_on_its_own`, `test_channel_label_translates_the_channel_and_keeps_where_it_went`
- [x] Updating: **Install X.Y.Z**, **Version X.Y.Z is out**, **Settings → Updates**, **Version X.Y.Z is out, but has no build for this system yet** — When a new version is out, the top of the window shows Install X.Y.Z (from the source code: Versi… ⇒ `test_the_header_offers_install`, `test_an_unsigned_version_is_never_offered`, `rendered_a_new_version_without_a_build`
- [x] Updating: **Install** — Install first checks that Bounty Board can write to its own folder. The installed app always can.… ⇒ `test_an_app_folder_that_cant_be_written_fails_before_downloading`, `test_preparing_goes_from_the_folder_check_through_the_download_to_ready`
- [x] Updating: **This update isn't signed by Bounty Board, so it wasn't installed.**, **Install** — It checks the release against Bounty Board's signature before it downloads anything. A release th… ⇒ `test_an_unsigned_new_version_leaves_the_header_empty`, `test_install_downloads_with_progress_then_offers_restart`, `unit_a_build_that_isnt_what_its_proof_says_is_damaged`, `test_a_download_stopped_by_quitting_is_not_told`
- [x] Updating: **Restart to update** — The button becomes Restart to update. Nothing restarts by itself, so a registration in progress i… ⇒ `test_install_downloads_with_progress_then_offers_restart`, `test_the_next_start_offers_restart_without_downloading_again`
- [x] Updating: **Restart to update**, **Updated to X.Y.Z** — Restart to update closes Bounty Board the usual way, puts the new version in its folder and start… ⇒ `test_restart_to_update_starts_the_helper_and_quits_cleanly`, `lifecycle_restart_to_update_runs_every_shutdown_step`, `test_the_first_start_after_an_update_says_updated_to`
- [x] Updating: **Restart to update**, **Start at logon** — If the swap fails (most often an antivirus holding the new program, or a folder that can no longe… ⇒ `test_an_app_that_never_quits_leaves_everything_and_starts_the_old_version`, `entry_point_an_update_that_cant_be_finished_puts_the_old_version_back_and_says_why`, `test_start_at_logon_when_packaged_starts_the_executable_minimized_without_arguments`
- [x] Prizes and entry prices: **Prizes**, **Open in browser**, **History** — Prizes come from the official tournament page. They are the same for every event on that page, fr… ⇒ `rendered_card_prizes_enlarge_the_picture_in_place`, `rendered_saved_prize_pictures_show_from_disk_and_still_open_online`, `test_changed_prizes_are_kept_in_the_history`, `test_fill_missing_saves_every_picture_once`
- [x] Prizes and entry prices: **Entry prices** — Entry prices are read from each tournament's ticket page after every check, including the price d… ⇒ `test_refresh_reads_each_upcoming_ticket_page`, `test_linked_eventbrite_pages_are_read_when_the_page_has_no_offers`, `test_a_page_behind_a_bot_wall_is_read_in_the_page_window`, `golden_ticket_prices_are_picked_as_python_picks_them`
- [x] Registering: **Register**, **Players** — Press Register on a tournament: the registration page opens in your browser and the card (or map… ⇒ `test_map_panel_register_shows_players`, `rendered_the_tournaments_tab_lists_the_tournaments`
- [x] Registering: **Who's going**, **Going**, **Going:**, **Someone's going** — Not everyone who tries gets a ticket. Once you know who did, click Who's going on the card (or in… ⇒ `test_going_filter_keeps_someones_or_one_players_tournaments_and_is_remembered`, `rendered_a_cards_panels_open_in_place_and_are_there_after_a_restart`
- [x] How alerts work: The first check sends a single summary instead of one alert per event. ⇒ `test_first_run_sends_one_summary`, `test_first_run_summary_lists_only_types_that_alert`
- [x] How alerts work: After that, everything a check finds goes out as one message per channel; on Telegram, one messag… ⇒ `test_compose_many_batches`, `test_a_per_alert_channel_gets_one_message_per_alert`
- [x] How alerts work: A reminder is sent once per date. If the date changes, you get a new reminder for the new date. ⇒ `test_reminder_inside_window_sent_once`, `test_date_change_rearms_reminder`, `test_reminder_is_sent_once_per_start_time`
- [x] How alerts work: **Remind only for events I'm going to or entered in** — With Remind only for events I'm going to or entered in (Settings → Alerts, off by default), tourn… ⇒ `test_entered_only_reminds_just_the_tournaments_a_player_is_going_to`, `test_entered_only_reminds_just_the_events_a_signed_in_player_is_entered_in`, `test_settings_entered_only_reminders_switch_saves`
- [x] How alerts work: Registration alerts are sent once. If the PC was off at the time, you still get the alert up to 1… ⇒ `test_registration_opening_window`, `test_registration_opening_too_late_is_skipped`, `test_registration_opening_alert_inside_its_window_only`
- [x] How alerts work: If the official site stops listing any events (usually a redesign), you get a warning instead of… ⇒ `test_site_layout_change_alerts_and_fails_run`, `test_empty_regionals_page_never_wipes_known_events`, `test_site_warning_alert_reaches_windows`
- [x] How alerts work: **ENDED**, **Events that ended**, **REMOVED** — When an event or tournament leaves the site, the alert says why. ENDED means its dates are over,… ⇒ `test_event_gone_after_its_last_day_is_said_ended`, `test_tournament_gone_before_its_dates_is_said_removed_with_why`, `test_ended_switch_is_off_by_default`, `test_page_on_its_last_day_follows_the_removals_switch_not_the_ended_one`
- [x] How alerts work: New products alert you once announced, with their category, release date, price and where they're… ⇒ `test_new_product_alert_gives_release_price_and_shops`, `test_a_product_put_up_since_the_previous_read_is_news_even_if_out`, `test_an_old_product_turning_up_late_is_stored_quietly`
- [x] How alerts work: **Product releases** — Product releases: a reminder a set number of days before a product comes out (the day before, by… ⇒ `test_reminder_before_release_then_alert_on_the_day_each_sent_once`, `test_a_new_release_date_gets_its_own_reminder`, `test_timed_alerts_include_product_releases`
- [x] How alerts work: Store events alert you when their type is switched on under Settings → Alerts and they are at a f… ⇒ `test_only_favourites_and_events_within_the_alert_radius_alert`, `test_first_search_stores_quietly_and_drops_far_events`
- [x] Registering for store events: **Players**, **Sign in to TCG+**, **Cancel** — Every player signs in to their own TCG+ account, at the top right of their card in the Players ta… ⇒ `test_the_sign_in_window_signs_the_player_in`, `test_a_sign_in_window_closed_first_signs_nobody_in`, `test_cancel_closes_the_sign_in_window`
- [x] Registering for store events: The window is the real TCG+ website, so the app never sees your password: it only reads the sessi… ⇒ `lifecycle_the_real_window_signs_in_turns_the_banner_down_and_leaves_no_session` (opt-in, the real WebView2; not run in batch S, which never signs in)
- [x] Registering for store events: **Use a token** — Use a token is the fallback, for when the window can't open: sign in on the [TCG+ website](https:… ⇒ `test_pasted_token`, `test_a_token_being_typed_survives_another_players_sign_in`
- [x] Registering for store events: **Sign out** — The app keeps only the token, per player, in Windows Credential Manager, and renews it when TCG+… ⇒ `test_sign_out_forgets_only_that_player`, `test_saved_sessions_are_found_after_a_restart`
- [x] Registering for store events: Each player needs their own Bandai Namco ID. Sign a player in with an account another saved playe… ⇒ `test_a_token_for_another_players_account_is_refused`, `test_the_sign_in_window_refuses_another_players_account`, `test_pasted_token_of_another_player`
- [x] Registering for store events: **Register on TCG+:** — On a store event (Stores tab or a store's map panel), the Register on TCG+: row has a chip for ev… ⇒ `test_one_chip_per_signed_in_player`, `test_register_and_cancel_one_player`, `test_a_click_before_the_entries_are_read_finds_the_player_already_in`
- [x] Registering for store events: the store takes entries itself, not through TCG+; ⇒ `test_every_outcome_a_store_entry_can_end_in_is_worded_in_every_language` (the `at_store` outcome), `test_lottery_hidden_capacity_and_store_only_entry`
- [x] Registering for store events: registration hasn't opened yet, or is closed or full for that player's account; ⇒ `test_every_outcome_a_store_entry_can_end_in_is_worded_in_every_language` (`not_open`, `closed`), `test_every_code_with_the_apps_own_words_is_worded_in_every_language` (`full`)
- [x] Registering for store events: the event needs a step only the TCG+ website can do (a questionnaire with a kind of question the… ⇒ `test_a_questionnaire_the_app_cant_show_opens_the_event_on_tcg_plus`, `test_a_questionnaire_the_app_can_show_doesnt_block`
- [x] Registering for store events: **Previous**, **Next**, **\**, **Register**, **Back** — Some events ask a short questionnaire before entering (for example "Have you played One Piece Car… ⇒ `test_a_questionnaire_opens_on_its_first_question`, `test_picking_a_choice_moves_to_the_next_question`, `test_next_and_previous_keep_the_answers`, `test_register_stays_dimmed_until_every_required_question_is_answered`, `rendered_the_questionnaire_one_question_at_a_time`
- [x] Registering for store events: **Cancel entry**, **Keep entry**, **Register** — A full event puts the player on the waiting list, and the message says so. TCG+ takes one entry p… ⇒ `test_the_waiting_list_counts_as_entered`, `test_a_clash_names_the_entry_within_two_hours`, `rendered_the_question_before_an_entry_is_withdrawn`, `test_a_cancellation_tcg_plus_wont_take_is_done_on_its_page_in_the_app`, `test_a_tcg_plus_window_that_cannot_open_falls_back_to_the_browser`, `test_nobody_signed_in_register_says_where_to_sign_in`
- [x] Registering for store events: **Entering at the opening second.**, **AUTO-ENTRY** — Entering at the opening second. Popular events fill within seconds of registration opening. Befor… ⇒ `test_arm_then_entered_at_the_opening`, `test_before_the_opening_the_chip_is_an_alarm`, `test_a_click_arms_and_one_more_disarms_in_place`, `test_an_event_asking_questions_is_refused_with_the_reason`, `test_a_questionnaire_appearing_before_the_opening_drops_the_arm`, `test_auto_entry_alert_reaches_telegram`
- [x] Registering for store events: **Entering automatically, every week.**, **Enter automatically**, **Add rule**, **Favourite stores**, **Within 10 km**, **Details**, **, which adds (or ticks the day on) that player's rule for that store. After every check and every change of a rule, each event a signed-in player's rules match, whose registration hasn't opened yet, is armed for them, exactly as if you had clicked its ⏰ chip; events that can't be armed (a questionnaire, entries at the store) are skipped. Disarming an event by hand wins: no rule arms it again, and the next week's event is still armed. TCG+ takes one entry per 2-hour slot, so of two matching events that close, the one from the more specific rule (a store, then favourites, then the radius) is armed, then the earlier one. ** — Entering automatically, every week. Each player's card on the Players tab has an Enter automatica… ⇒ `test_the_weekly_shortcut_adds_a_rule_that_arms_the_event`, `test_a_monday_habit_arms_the_monday_events_of_that_store_only`, `test_a_hand_disarm_is_never_rearmed_and_the_next_week_still_is`, `test_a_signed_out_player_gets_nothing_and_keeps_the_rules`, `test_the_store_shortcut_adds_a_weekly_rule`
- [x] Store event details: **Details** — Details on a store event (Stores tab or the Map tab's store panel) unfolds the event's page as th… ⇒ `test_details_opened_on_the_stores_tab_show_on_the_map_too`, `rendered_the_details_in_two_steps`
- [x] Store event details: **Details** — Details shows what decides whether to go: ⇒ `test_first_step_shows_players_in_big_and_the_key_facts`
- [x] Store event details: **players in**, **12 / 16** — players in, in big numbers, out of the places (e.g. 12 / 16), over a bar that fills up as players… ⇒ `test_first_step_shows_players_in_big_and_the_key_facts`, `test_a_full_event_shows_its_count_in_the_removed_colour`, `test_more_players_than_places_fills_the_bar_no_further`
- [x] Store event details: **Registration open**, **Registration closed**, **Lottery drawn**, **Under way**, **Finished**, **FULL** — where it stands: Registration open, Registration closed, Lottery drawn, Under way or Finished, FU… ⇒ `unit_every_status_has_the_python_value`, `test_first_step_shows_players_in_big_and_the_key_facts`
- [x] Store event details: **Entry** — Entry: first come, first served, a lottery among those who apply, or entry at the store only; ⇒ `test_lottery_hidden_capacity_and_store_only_entry`
- [x] Store event details: **Registration** — Registration: when it opens and closes, in your time; ⇒ `test_first_step_shows_players_in_big_and_the_key_facts`
- [x] Store event details: **Format** — Format (e.g. Constructed : Standard Regulation). ⇒ `test_first_step_shows_players_in_big_and_the_key_facts`
- [x] Store event details: **More details** — More details, under that, adds the rest: ⇒ `test_second_step_shows_everything_else`
- [x] Store event details: the event's banner (click it to enlarge it in place); ⇒ `test_banner_enlarges_in_place_and_closes_again`, `rendered_the_banner_enlarged_in_place`
- [x] Store event details: **Teams**, **Identity check**, **Store phone** — Teams when it's a team event, Identity check when players must prove who they are, and the Store… ⇒ `test_second_step_shows_everything_else`
- [x] Store event details: **Conditions**, **Store notes**, **About the event** — the store's Conditions (e.g. which leaders a themed battle allows), its Store notes, and About th… ⇒ `test_second_step_shows_everything_else`
- [x] Store event details: **Changes logged by TCG+** — Changes logged by TCG+: what the store changed and when, as TCG+ recorded it. ⇒ `test_second_step_shows_everything_else`
- [x] Store event details: **Fewer details**, **Hide details**, **Refresh**, **Try again** — Fewer details goes back to the first step; Hide details closes both. Under the buttons it says wh… ⇒ `test_hiding_the_details_closes_both_steps`, `test_refresh_reads_tcg_plus_again`, `test_a_failed_read_says_why_and_retries`, `test_reopening_soon_after_costs_no_request`, `test_details_left_open_are_read_again_on_start`
- [x] Your data: Everything lives in `%LOCALAPPDATA%\bounty_board\`. Set the `BOUNTY_BOARD_HOME` environment varia… ⇒ `test_local_app_data_on_windows`, `test_the_override_wins`
- [x] Your data: `bounty_board.db` | events, store events and their stores, products, change history (including pr… ⇒ `golden_the_python_app_s_database_is_taken_over_row_for_row`, `golden_the_backup_holds_the_python_app_s_database_row_for_row`, `test_a_player_added_named_and_deleted_is_kept_in_the_database`
- [x] Your data: `prize_pictures\` | saved copies of the prize pictures ⇒ `test_fill_missing_saves_every_picture_once`, `test_background_lookups_save_prize_pictures`
- [x] Your data: `product_pictures\` | saved copies of the product pictures: every product's picture, plus the pic… ⇒ `test_a_product_page_is_read_in_the_background`, `test_a_saved_webp_in_either_folder_becomes_a_jpeg_without_fetching_again`
- [x] Your data: `tcg_plus_window\` | the TCG+ window's browser profile (sign-in and cancelling on TCG+): the TCG+… ⇒ `lifecycle_the_real_window_signs_in_turns_the_banner_down_and_leaves_no_session`, `test_the_sign_in_flag_only_runs_the_sign_in_window`
- [x] Your data: `page_window\` | the hidden page window's browser profile: cached files and the cookies ticket sh… ⇒ `test_the_page_window_is_wired_into_the_ticket_pages`, `test_a_page_behind_a_bot_wall_is_read_in_the_page_window`
- [x] Your data: `licence.dat` | the licence on this computer (activation, the server's last answer, the device ke… ⇒ `test_the_licence_is_clavrens_kept_in_the_data_folder`, `test_only_protected_bytes_reach_the_disk_and_they_read_back`, `test_a_file_that_cant_be_unprotected_is_an_error`
- [x] Your data: `settings.json` | your settings, plus the open tab, filters and window placement. If it becomes u… ⇒ `test_every_setting_survives_a_restart`, `test_corrupt_file_is_moved_aside_and_reported`, `test_a_file_locked_for_good_is_reported_to_the_failure_listeners`
- [x] Your data: **Detailed log** — `logs\` | `bounty_board.log` (everything) and `bounty_board-errors.log` (problems only); `sign-in… ⇒ `test_the_main_log_rotates_and_keeps_a_few_old_files`, `test_header_names_version_build_and_data_folder`, `regression_the_header_names_the_windows_version`, `rendered_the_detailed_log_setting_goes_on_and_off`
- [x] Reporting a problem: **Save diagnostics…** — Settings → System → Save diagnostics… saves one zip (`bounty_board-diagnostics-<date>_<time>.zip`… ⇒ `test_zip_holds_logs_about_and_masked_settings_only`, `test_the_diagnostics_zip_is_built_off_the_ui_with_the_button_dimmed`, `unit_the_diagnostics_are_named_after_the_minute_they_were_saved`
- [x] Reporting a problem: `logs/`: every log file, as it is; ⇒ `unit_the_logs_are_in_the_zip_in_windows_order_then_about_and_the_settings`, `test_an_unreadable_log_is_skipped_and_noted`
- [x] Reporting a problem: `about.txt`: the version, the build and Windows, the theme, language and Detailed log setting, an… ⇒ `test_zip_holds_logs_about_and_masked_settings_only`, `regression_the_header_names_the_windows_version`
- [x] Reporting a problem: `settings.json`: your settings, with your email addresses, Telegram chat and home location shown… ⇒ `test_personal_settings_are_masked`, `unit_a_setting_to_mask_that_is_gone_is_an_error_not_a_leak`
- [x] Reporting a problem: **Detailed log** — It leaves out the database (it holds your players' names, emails, phones and dates of birth) and… ⇒ `test_zip_holds_logs_about_and_masked_settings_only`
- [x] Reporting a problem: If the app can't start at all, a message box says so and names the log folder; the reason is in `… ⇒ `test_the_box_is_an_error_box_titled_with_the_app`, `regression_a_database_from_a_newer_version_is_said_in_a_box`, `regression_a_persons_database_from_a_newer_version_is_told_as_such`
- [x] Reporting a problem: Messages about something that went wrong say what kind of problem it was and what to do, in your… ⇒ `unit_the_shared_translator_words_failures_too`, `test_a_failure_no_source_explains_is_the_vault_or_a_bug`, `unit_a_page_that_cannot_be_read_says_why_in_words`
- [x] Where the data comes from: **Events, prizes and prize pictures:**, **Couldn't read N venues**, **some pages failed** — Events, prizes and prize pictures: the official English site. There is no API, so pages are read… ⇒ `test_missed_venues_warn_once_per_page_and_fail_every_run`, `test_missed_venues_warning_points_at_the_page`, `test_unreadable_location_still_alerts_the_new_page`, `test_country_comes_from_geocoding_else_the_address`
- [x] Where the data comes from: **Products:** — Products: the official site's product list, all its pages (about 18), once per check; a product's… ⇒ `test_a_product_page_is_read_once_per_session`, `unit_page_pictures_are_listed_in_the_order_the_pages_were_read`
- [x] Where the data comes from: **Entry prices:** — Entry prices: each Regional's ticket page, read once per check while the event is upcoming. ⇒ `test_refresh_reads_each_upcoming_ticket_page`
- [x] Where the data comes from: **Store events:**, **Details** — Store events: the public event search of [Bandai TCG+](https://www.bandai-tcg-plus.com/), the sam… ⇒ `test_search_sends_the_area_and_dates`, `test_reopening_soon_after_costs_no_request`, `test_register_enters_that_player_with_their_own_account`
- [x] Where the data comes from: **Licence:** — Licence: Clavren (`clavren.breren.com`), the licence server: the key when activating, then once a… ⇒ `test_a_check_is_due_daily`, `test_a_check_proves_the_device_and_renews_the_token`, `unit_a_device_name_is_cut_by_characters_not_bytes`
- [x] Where the data comes from: **Locations:** — Locations: [OpenStreetMap Nominatim](https://nominatim.org/), one request per second, each venue… ⇒ `unit_the_real_geocoder_asks_nominatim_a_second_apart`, `test_waits_out_the_minimum_interval_between_requests`, `unit_fill_missing_caches_hits_and_misses_once_each`
- [x] Where the data comes from: **Map tiles:** — Map tiles: Esri Light/Dark Gray Canvas (© Esri, HERE, Garmin, © OpenStreetMap contributors and th… ⇒ `golden_tiles`, `rendered_map_credits`, `test_map_tiles_follow_the_theme_and_credits_hide_behind_a_button`
- [x] Known limitations: Alerts only arrive while your PC is on and Bounty Board is running. Missed reminders catch up at… ⇒ `test_reminder_inside_window_sent_once`, `regression_a_release_day_missed_because_the_pc_was_off_is_announced_late`
- [x] Known limitations: One user, one PC: a licence key works on one computer at a time. ⇒ `test_the_device_key_never_changes`, `test_the_key_is_sent_in_its_canonical_form_with_this_device`
- [x] Known limitations: It needs the internet to activate a key, and at least once every 30 days after that. ⇒ `test_it_runs_offline_for_thirty_days_then_needs_a_check`
- [x] Known limitations: Store events come from TCG+'s website search, which isn't a published API: Bandai can change or b… ⇒ `test_unexpected_response_shape_is_an_error`, `rendered_the_stores_tab_lists_the_store_events_by_day`
- [x] Known limitations: **Open in TCG+** — Registering for store events uses the TCG+ website's own calls, which aren't a published API eith… ⇒ `test_register_enters_that_player_with_their_own_account`, `test_a_tcg_plus_window_that_cannot_open_falls_back_to_the_browser`
- [x] Known limitations: Store events are searched up to 500 km from home and 60 days ahead. Online events are left out. ⇒ `test_search_sends_the_area_and_dates`, `test_skips_online_and_unreadable_events`, `test_settings_section_saves_radii_and_lists_favourites`
- [x] Known limitations: The official product list shifts while it's being read, so any one check can miss a few products.… ⇒ `test_an_old_product_turning_up_late_is_stored_quietly`, `test_a_product_put_up_since_the_previous_read_is_news_even_if_out`
- [x] Known limitations: **Map**, **Directions** — A venue that still can't be placed on the map opens in Google Maps from the card's Map button ins… ⇒ `test_map_button_on_an_unlocated_venue_falls_back_to_google_maps`, `test_store_without_coordinates_falls_back_to_google_maps`
- [x] Known limitations: Entry prices are a best guess from the ticket page. Check the page before buying. ⇒ `golden_ticket_prices_are_picked_as_python_picks_them`, `unit_a_price_badge_shows_only_a_price_that_is_known`
- [x] Known limitations: **Use a token** — The TCG+ window needs Microsoft Edge WebView2, which comes with Windows 10 and 11. Without it, us… ⇒ `test_a_tcg_plus_window_that_cannot_open_falls_back_to_the_browser`, `test_pasted_token`
- [x] Known limitations: The TCG+ website downloads about 8 MB the first time the sign-in window opens, which can take 15… ⇒ a fact about TCG+'s site, nothing of the app's to test; the window's wait for it is `lifecycle_the_real_window_signs_in_turns_the_banner_down_and_leaves_no_session`
<!-- end generated: checklist -->

## 2. Alerts on every channel

Every kind of `domain/alerts.py`'s `AlertKind` (the Rust `AlertKind::ALL`), built by the model's own words, sent through the
model's dispatcher (on an in-memory store, with stand-in pictures and players) and the real notifiers, and checked where each channel hands it over: the toast's XML (headline, link to
open), the e-mail's letter (details and link, decoded from its transfer encoding) and the Bot API's request (the words and
link; a product's alert as its saved picture with the alert as the caption). `crates/app/bounty-board/tests/alert_channels.rs`;
a kind added to the model fails to compile there until it has an alert. A real toast on this PC is the opt-in
`desktop_real` test `test_a_toast_shows_under_the_apps_own_id`; real SMTP and Telegram are the platform crate's tests on
local servers (`crates/platform/notify`).

| Kind | Windows | E-mail | Telegram |
|---|---|---|---|
| `new_event` | `test_new_event_alert_reaches_windows` | `test_new_event_alert_reaches_email` | `test_new_event_alert_reaches_telegram` |
| `event_changed` | `test_event_changed_alert_reaches_windows` | `test_event_changed_alert_reaches_email` | `test_event_changed_alert_reaches_telegram` |
| `event_removed` | `test_event_removed_alert_reaches_windows` | `test_event_removed_alert_reaches_email` | `test_event_removed_alert_reaches_telegram` |
| `new_regional` | `test_new_regional_alert_reaches_windows` | `test_new_regional_alert_reaches_email` | `test_new_regional_alert_reaches_telegram` |
| `regional_changed` | `test_regional_changed_alert_reaches_windows` | `test_regional_changed_alert_reaches_email` | `test_regional_changed_alert_reaches_telegram` |
| `regional_removed` | `test_regional_removed_alert_reaches_windows` | `test_regional_removed_alert_reaches_email` | `test_regional_removed_alert_reaches_telegram` |
| `reminder` | `test_reminder_alert_reaches_windows` | `test_reminder_alert_reaches_email` | `test_reminder_alert_reaches_telegram` |
| `registration_opening` | `test_registration_opening_alert_reaches_windows` | `test_registration_opening_alert_reaches_email` | `test_registration_opening_alert_reaches_telegram` |
| `new_store_event` | `test_new_store_event_alert_reaches_windows` | `test_new_store_event_alert_reaches_email` | `test_new_store_event_alert_reaches_telegram` |
| `store_event_changed` | `test_store_event_changed_alert_reaches_windows` | `test_store_event_changed_alert_reaches_email` | `test_store_event_changed_alert_reaches_telegram` |
| `store_event_cancelled` | `test_store_event_cancelled_alert_reaches_windows` | `test_store_event_cancelled_alert_reaches_email` | `test_store_event_cancelled_alert_reaches_telegram` |
| `store_event_removed` | `test_store_event_removed_alert_reaches_windows` | `test_store_event_removed_alert_reaches_email` | `test_store_event_removed_alert_reaches_telegram` |
| `store_reminder` | `test_store_reminder_alert_reaches_windows` | `test_store_reminder_alert_reaches_email` | `test_store_reminder_alert_reaches_telegram` |
| `store_registration_opening` | `test_store_registration_opening_alert_reaches_windows` | `test_store_registration_opening_alert_reaches_email` | `test_store_registration_opening_alert_reaches_telegram` |
| `auto_entry` | `test_auto_entry_alert_reaches_windows` | `test_auto_entry_alert_reaches_email` | `test_auto_entry_alert_reaches_telegram` |
| `new_product` | `test_new_product_alert_reaches_windows` | `test_new_product_alert_reaches_email` | `test_new_product_alert_reaches_telegram` |
| `product_changed` | `test_product_changed_alert_reaches_windows` | `test_product_changed_alert_reaches_email` | `test_product_changed_alert_reaches_telegram` |
| `product_release_soon` | `test_product_release_soon_alert_reaches_windows` | `test_product_release_soon_alert_reaches_email` | `test_product_release_soon_alert_reaches_telegram` |
| `product_released` | `test_product_released_alert_reaches_windows` | `test_product_released_alert_reaches_email` | `test_product_released_alert_reaches_telegram` |
| `summary` | `test_summary_alert_reaches_windows` | `test_summary_alert_reaches_email` | `test_summary_alert_reaches_telegram` |
| `site_warning` | `test_site_warning_alert_reaches_windows` | `test_site_warning_alert_reaches_email` | `test_site_warning_alert_reaches_telegram` |
| `test` | `test_test_alert_reaches_windows` | `test_test_alert_reaches_email` | `test_test_alert_reaches_telegram` |

## 3. TCG+ refusals in every language

Every code of `adapters/tcg_plus/refusals.py` (65, the same in `crates/platform/tcg-plus/src/refusals.rs`), in each of the
7 languages, read from that language's own catalog: never the English fallback, never a placeholder left, never the bare
code. The codes with the app's own words are proven by
`test_every_code_with_the_apps_own_words_is_worded_in_every_language`, those that mean an outcome of their own (worded
by `entry.outcome.*`) by `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language`, and a code or a status
the app has no words for by `test_a_code_or_status_without_words_is_worded_in_every_language`
(`crates/platform/tcg-plus/src/tests/refusal_languages.rs`). TCG+'s own texts for the codes the app doesn't know are
`test_tcg_plus_texts_show_only_in_the_language_in_use`.

| Code | Words (`tcg_plus_refusal.*` or `entry.outcome.*`) | en es gl fr de it ja |
|---|---|---|
| `penaltyUserMessage` | `tcg_plus_refusal.suspended` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventOnTheDayReception005` | `tcg_plus_refusal.suspended` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply024` | `tcg_plus_refusal.suspended` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply015` | `tcg_plus_refusal.account_closed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVAgeLowerLimit001` | `tcg_plus_refusal.age` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply011` | `tcg_plus_refusal.full` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventOnTheDayReception002` | `tcg_plus_refusal.full` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventOnTheDayReception004` | `tcg_plus_refusal.ended` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply004` | `tcg_plus_refusal.series_limit` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply005` | `tcg_plus_refusal.series_limit` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventSeries001` | `tcg_plus_refusal.series_limit` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVEventClass003` | `tcg_plus_refusal.series_limit` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply025` | `tcg_plus_refusal.monthly_limit` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply023` | `tcg_plus_refusal.ask_store` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply014` | `tcg_plus_refusal.deck` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply032` | `tcg_plus_refusal.deck` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply017` | `tcg_plus_refusal.face_review` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply018` | `tcg_plus_refusal.face_rejected` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ESEventAppply001` | `tcg_plus_refusal.try_later` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventCancel001` | `tcg_plus_refusal.no_cancel` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EEEventCancel002` | `tcg_plus_refusal.no_cancel` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EEEventCancel001` | `tcg_plus_refusal.too_late_to_cancel` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EFEventCancelType001` | `tcg_plus_refusal.too_late_to_cancel` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVPreQuestionnaire001` | `tcg_plus_refusal.answers_missing` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVQuestionnaireFilledIn004` | `tcg_plus_refusal.answers_missing` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVQuestionnaireFilledIn005` | `tcg_plus_refusal.answers_missing` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply034` | `tcg_plus_refusal.answers_missing` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EEEventQuestionnaireResult003` | `tcg_plus_refusal.answers_missing` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVQuestionnaireFilledIn002` | `tcg_plus_refusal.answer_too_long` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVQuestionnaireFilledIn008` | `tcg_plus_refusal.answer_too_long` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EEEventQuestionnaireResult004` | `tcg_plus_refusal.answer_too_long` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVQuestionnaireFilledIn006` | `tcg_plus_refusal.answer_number` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVQuestionnaireFilledIn001` | `tcg_plus_refusal.questions_closed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventQuestionnaire002` | `tcg_plus_refusal.questions_closed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventQuestionnaire003` | `tcg_plus_refusal.questions_closed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply027` | `tcg_plus_refusal.judge` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `ECEventApply012` | `tcg_plus_refusal.not_accepted` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `errAlertMessage` | `tcg_plus_refusal.not_accepted` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `requestNotAllowedMessage` | `tcg_plus_refusal.not_allowed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `forbiddenErrorMessage` | `tcg_plus_refusal.not_allowed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `unauthorizedErrorMessage` | `tcg_plus_refusal.not_allowed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `unexpectedAccessMessage` | `tcg_plus_refusal.not_allowed` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `notFoundMessage` | `tcg_plus_refusal.not_found` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `requestIsConflictMessage` | `tcg_plus_refusal.try_later` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `requestTimeoutMessage` | `tcg_plus_refusal.try_later` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `requestFailedMessage` | `tcg_plus_refusal.server` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `serverErrorMessage` | `tcg_plus_refusal.server` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `internalServerErrorMessage` | `tcg_plus_refusal.server` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `programErrorMessage` | `tcg_plus_refusal.server` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `unknownErrorMessage` | `tcg_plus_refusal.server` | `test_every_code_with_the_apps_own_words_is_worded_in_every_language` |
| `EVEventAppliedUser001` | `entry.outcome.already_entered` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply002` | `entry.outcome.already_entered` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply003` | `entry.outcome.already_entered` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `EVEventAppliedUser002` | `entry.outcome.time_clash` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `EVAppliableEvent001` | `entry.outcome.closed` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply006` | `entry.outcome.closed` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply019` | `entry.outcome.closed` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventOnTheDayReception003` | `entry.outcome.event_cancelled` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ESUserAgree001` | `entry.outcome.needs_site` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ESUserAgree002` | `entry.outcome.needs_site` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply016` | `entry.outcome.needs_site` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply031` | `entry.outcome.needs_site` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply033` | `entry.outcome.needs_site` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `EVUserCheckinCode002` | `entry.outcome.not_entered` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
| `ECEventApply013` | `entry.outcome.needs_site` | `test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language` |
## 4. Settings

Every setting of `domain/preferences.py` (the Rust `Settings`, whose JSON is the Python app's to the byte). **Read**: every
file the Python app wrote since 0.12 loads as it loads it (`golden_every_saved_file_loads_as_the_python_app_loads_it`,
`golden_every_saved_file_is_written_back_as_the_python_app_writes_it`). **Remembered**: every setting, each away from its
default, is written to `settings.json` and read back by the next start (`test_every_setting_in_the_proof_is_away_from_its_default`,
`test_every_setting_survives_a_restart`). **Shown and saved**: the Settings tab's test that shows each one as saved and
saves it as changed, below. The UI state kept with them (`view`: the open tab, every tab's filters and open panels, the
map's camera, the window's place) is section 1's "It remembers where you left off" and `test_view_state_survives_a_restart`.

| Setting | Shown and saved |
|---|---|
| `regions` | `test_following_a_region_adds_it_and_unfollowing_removes_it`, `test_the_all_regions_chip_follows_everything_and_a_second_click_goes_back_to_europe` |
| `event_keywords` | `test_a_word_typed_then_the_window_closed_is_saved`, `test_a_word_typed_then_the_session_ended_is_saved` |
| `remind_days_before` | `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed` |
| `release_remind_days_before` | `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed` |
| `check_interval_hours` | `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed` |
| `registration_lead_minutes` | `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed` |
| `toast_enabled` | `unit_each_channel_has_its_switch` |
| `alerts.new_events` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.new_regionals` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.changes` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.removals` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.ended` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.reminders` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.reminders_entered_only` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.registration_opening` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.new_store_events` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.new_products` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.product_releases` | `test_every_alert_switch_is_saved_off_and_on`, `rendered_what_alerts_and_how` |
| `alerts.tournament_types` | `test_settings_tournament_type_chips_choose_what_alerts` |
| `email.enabled` | `unit_each_channel_has_its_switch` |
| `email.sender` | `test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed` |
| `email.recipient` | `test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed` |
| `email.smtp_host` | `test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed` |
| `email.smtp_port` | `test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed` |
| `telegram.enabled` | `unit_each_channel_has_its_switch` |
| `telegram.chat_id` | `test_a_typed_chat_id_is_saved_trimmed`, `test_detecting_the_chat_fills_and_saves_it` |
| `home.label` | `test_a_found_place_becomes_home`, `unit_opening_the_tab_again_shows_the_home_that_is_saved` |
| `home.latitude` | `test_a_found_place_becomes_home`, `test_pick_on_map_opens_the_map_and_a_click_sets_home` |
| `home.longitude` | `test_a_found_place_becomes_home`, `test_pick_on_map_opens_the_map_and_a_click_sets_home` |
| `stores.enabled` | `test_settings_switches_save` |
| `stores.radius_km` | `test_settings_section_saves_radii_and_lists_favourites`, `unit_opening_the_tab_again_shows_what_is_saved` |
| `stores.alert_radius_km` | `test_settings_section_saves_radii_and_lists_favourites` |
| `stores.favourite_stores` | `test_settings_section_saves_radii_and_lists_favourites`, `test_settings_remove_favourite_works` |
| `stores.remind_days_before` | `test_settings_section_saves_radii_and_lists_favourites` |
| `stores.alert_kinds` | `test_settings_store_event_type_chips_toggle_alerts` |
| `stores.known_kinds` | not shown, as in Python: the types known when the file was saved, set to every type at each load (`test_a_file_written_by_0_18_0_alerts_for_heroines_battle_as_it_did_under_other`) |
| `start_at_logon` | `test_the_start_at_logon_switch_is_saved`, `test_start_at_logon_switched_on` |
| `close_to_tray` | `test_settings_close_to_tray_switch_saves` |
| `theme` | `test_settings_theme_swatch_and_switch_save`, `rendered_a_theme_is_picked_by_its_card` |
| `language` | `test_a_language_picked_is_saved_or_the_refusal_told` |
| `browser` | `test_picking_a_browser_saves_it_and_the_default_saves_empty` |
| `debug_log` | `test_the_detailed_log_switch_is_saved`, `test_the_detailed_log_switch_survives_a_restart` |
| `updates.check` | `test_the_switch_saves_the_setting` |
| `updates.skipped` | `test_skip_saves_the_version_and_hides_the_offer`, `test_skip_hides_the_notice_and_it_stays_hidden_after_a_restart` |
## 5. Threads and shutdown

Every thread of [`architecture.md`](architecture.md)'s table as the Python app had it, and its Rust counterpart (the
section there now describes the Rust app). Threads keep the Python names, so a log reads the same.

| Python thread | Rust counterpart | Evidence |
|---|---|---|
| Flet event loop | gpui's window thread (`ui/workspace`); work reaches it through `ui/shared`'s `background` | `test_the_diagnostics_zip_is_built_off_the_ui_with_the_button_dimmed` |
| `bounty-board-scheduler` | `model/check`'s `Scheduler` worker, the same name; also the Products and Stores tabs' own reads | `test_check_due_rules`, `test_check_now_in_the_tray_menu_runs_a_check` |
| `bounty-board-auto-entry` | `model/entries`' `AutoEntries` (`arming::THREAD`), the same passes, warm-up and retries | `test_arm_then_entered_at_the_opening` |
| `bounty-board-licence` | `model/licence`'s `LicenceChecks`, the same name | `test_a_check_is_due_daily`, `test_a_licence_revoked_while_running_brings_the_screen_back` |
| `bounty-board-licence-activation`, `-check` | `ui/licence`'s screen, the same names | `test_a_good_key_unlocks` |
| `bounty-board-lookups` | `model/check`'s lookups, the same name, one round after another, `bounty-board-lookup_*` side by side | `test_lookups_already_running_are_not_started_twice` |
| `site-check_*`, `tournament-page_*`, … `alert-channel_*`, `player-alert_*` | `model/core`'s `fan_out`, the same caps and names (`<name>_<n>`) | `test_a_per_alert_channel_keeps_its_messages_in_order_while_others_send` |
| `bounty-board-alerts-test`, `-player-test`, `-telegram-detect`, `-geocode-home`, `-sign-in-token` | the same names in `ui/alerts`, `ui/players`, `ui/shared` (`telegram_chat`), `ui/settings` | `test_detecting_the_chat_asks_telegram_off_the_ui_with_the_button_dimmed`, `test_set_home_looks_the_place_up_off_the_ui_with_the_button_dimmed` |
| `bounty-board-update-check` | `ui/settings`, the same name; each forge read on `bounty-board-update-<forge>` | `test_while_a_check_runs_check_now_is_dimmed` |
| `bounty-board-update-download` | `model/update`'s `DOWNLOAD_THREAD` | `test_install_downloads_with_progress_then_offers_restart`, `test_a_download_stopped_by_quitting_is_not_told` |
| `bounty-board-update-cleanup` | `model/update`'s `CLEANUP_THREAD` | `test_updates_go_in_the_data_folder_and_install_only_from_a_built_app` |
| `bounty-board-sign-in-window`, `-sign-in-close` | `ui/players`' account, the same names | `test_cancel_closes_the_sign_in_window` |
| `bounty-board-calendar-write` | `ui/tournaments`' export, the same name | `rendered_the_export_button_saves_the_listed_tournaments_and_a_card_saves_just_its_own` |
| `bounty-board-entry`, `-cancel-window` | `ui/shared`'s store event requests, the same names | `test_register_and_cancel_one_player`, `test_a_cancellation_tcg_plus_wont_take_is_done_on_its_page_in_the_app` |
| `bounty-board-store-event` | `ui/shared`'s details, the same name, at most 4 at once | `test_reopening_soon_after_costs_no_request` |
| `bounty-board-product-page`, `-product-pictures` | `ui/products`, the same names | `test_a_product_page_is_read_in_the_background` |
| `bounty-board-diagnostics` | `ui/settings`, the same name | `test_the_diagnostics_zip_is_built_off_the_ui_with_the_button_dimmed` |
| `bounty-board-load` | `ui/shared`'s `loader` (`LOAD_THREAD`), one read at a time per view | `test_background_refresh_leaves_the_players_tab_alone` |
| `bounty-board-settings-writer` | `model/settings`' `SettingsWriter` (`WRITER_THREAD`), joined at shutdown | `test_settings_are_on_disk_before_they_replace_the_old_file` |
| `bounty-board-rule-save`, `-going`, `-player-save`, `-player-switch`, `-player-add`, `-player-delete`, `-sign-out` | the same names in `ui/players` and `ui/shared` | `test_a_player_added_named_and_deleted_is_kept_in_the_database` |
| `bounty-board-alerts-read`, `-start-at-logon` | `ui/alerts`, `ui/settings`, the same names | `rendered_mark_all_read_clears_the_badge_and_a_test_alert_is_sent`, `test_start_at_logon_switched_on` |
| `bounty-board-tray` | `platform/windows`' `TrayIcon` (`tray::THREAD`) | `test_the_tray_menu_offers_open_check_now_and_quit` |
| `bounty-board-ipc` | `app/bounty-board`'s `instance`, the same name, waited for at most 3 s | `lifecycle_a_second_launch_shows_the_first_window_and_ends` |
| (none: Flet fetched tiles) | `bounty-board-tiles` (`ui/map`), the map's tiles off the window | `regression_failed_tiles_say_so_once_and_log_one_warning` |
| (none: pywebview's own) | `bounty-board-window-work`, `-window-reader` (`platform/sign-in`), the web window's child process and its pipe | `lifecycle_the_real_window_signs_in_turns_the_banner_down_and_leaves_no_session` |
| (none) | `bounty-board-picture` (`ui/shared`), a picture not saved yet; `-save-secret`, `-open-folder`, `-update-restart`, `-update-result` (`ui/settings`): what Python ran on the loop or on `run_off_ui` without a name of its own | `test_secret_fields_show_the_saved_secret_masked_and_save_a_new_one`, `rendered_the_folders_open` |

The shutdown, in the Python app's order (`start::hold_in_order`, `composition::running::close`), each step logged at debug
level as it is done and each run even when one before it failed (`regression_a_step_that_fails_while_stopping_does_not_skip_the_rest`):

| Python step | Rust step |
|---|---|
| 1. stop the tray | `tray` |
| 2. close the TCG+ window and the page window | `services` → `sign-in window`, then `page window` (a person's run; the demo has none) |
| 3. stop the waits between read retries, then the scheduler and lookups, the automatic entries, the licence checks, an update download | `read retries` (a person's run), `scheduler`, `auto entries`, `licence checks`, `update download`; before them, `saves under way` (a save to the vault or the database a click began, up to `scheduler::STOP_TIMEOUT`) |
| 4. write out the settings still queued, close the HTTP client and the database | `settings`; the client's waits are stopped at `read retries` (`test_close_releases_everything_and_can_run_twice` checks its stopper). A difference: the Rust client and database have no close of their own, so their connections end with their last clone, when the process ends; every database write is committed when it is made, so nothing is left to write (`test_closing_stops_an_update_download_before_the_http_client`) |
| 5. release the instance lock, then the installer's mark | `instance lock` (stops the second-launch listener), `running mark` |

Every quit path runs every step, once, in that order:

| Quit path | Evidence |
|---|---|
| the window's cross | `lifecycle_closing_the_window_runs_every_shutdown_step`, `lifecycle_closing_the_window_quits_and_runs_the_shutdown` |
| the end of the session (sign-out, Windows shutting down) | `lifecycle_the_end_of_the_session_runs_every_shutdown_step`, `lifecycle_the_end_of_the_session_runs_the_shutdown_before_answering` |
| the tray's Quit | `lifecycle_quit_in_the_tray_runs_every_shutdown_step_the_tray_first`, `test_quit_in_the_tray_menu_ends_the_app_cleanly` |
| Restart to update | `lifecycle_restart_to_update_runs_every_shutdown_step`, `test_restart_to_update_quits_the_way_the_tray_does` |
| Ctrl+C, Ctrl+Break and the console closed (a development build's console) | `lifecycle_ctrl_c_asks_the_window_to_quit_and_a_closing_console_waits_for_the_steps`, `lifecycle_every_console_way_out_is_a_quit`, `regression_stop_signals_quit_the_app_like_the_tray_does` |
| a failed shutdown step, a quit before the window opened, a failed start | `regression_a_step_that_fails_while_stopping_does_not_skip_the_rest`, `unit_a_late_window_waits_for_a_quit_asked_for` |
| a fatal error (a panic in the window, or before it opened) | `test_a_fatal_error_is_logged_cleaned_up_and_raised`, `regression_a_bug_before_the_window_is_told_released_and_raised` |
| the page window and the read retries, between the sign-in window and the scheduler | `test_close_releases_everything_and_can_run_twice`, `regression_close_stops_the_read_retries_and_build_allows_them_again` |
| a person's run of the release build | `release_a_persons_run_shows_the_licence_screen_and_its_cross_quits`, `release_a_persons_run_quits_from_the_tray`, `release_a_persons_run_quits_when_the_session_ends` (opt-in: they need the release build; green on 2026-12-22 on this branch's, and run by the release workflow on every tag) |

## 6. Start-up time and memory

Measured on 2026-12-21 on this PC (Windows 10 22H2, under the CPU load of another session's tests), on the same data: the
Python app's last database (the C1 fixture, `crates/platform/database/fixtures/python_0015.db`, at the last Alembic
revision) and no settings file, a fresh copy for each run under `%PUBLIC%\bounty-board-tests`, `BOUNTY_BOARD_HOME` set to
it and `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY` at `http://127.0.0.1:9`, so nothing left the PC. Both open on the licence
screen (no licence is in the copy). Five rounds, the two apps alternating which went first; each round started each app
on a fresh copy (for the Rust app, its take-over of the 0.x database included) and again on the same folder.

- **0.19**: the Python app at 0.19.0 run from this checkout (`.venv\Scripts\python.exe -m bounty_board`, with Flet's
  desktop client), not the packaged 0.19: that one keeps Flet's files in the installed app's `%APPDATA%\Ran#\Bounty Board`
  and `%LOCALAPPDATA%\Ran#\Bounty Board`, which a run here must not touch.
- **Rust**: `cargo build --release -p bounty-board` with `BOUNTY_BOARD_RELEASE_TARGET=windows-x86_64`, the program
  `bounty-board-package` ships.
- **Time**: from the process's start to its window on screen and the log's `window ready` line, whichever came last.
- **Memory**: 5 s later, the working set and the private bytes of the process and every child (for 0.19: Python and the
  Flet client; the console host of a source run left out).

| Median of 5 | Window ready | Working set | Private bytes |
|---|---:|---:|---:|
| 0.19, first start | 4.45 s (2.38–8.47) | 208 MB | 216 MB |
| Rust, first start (taking the 0.x database over) | 1.84 s (0.69–2.62) | 65 MB | 85 MB |
| 0.19, started again | 2.74 s (2.49–8.44) | 209 MB | 216 MB |
| Rust, started again | 1.05 s (0.60–1.60) | 58 MB | 84 MB |

The Rust app is not worse: it opens in about a third of the time and holds about a third of the memory. Every run ended
by its window's close, with no process left.

## 7. Gaps found and fixed

- **No test sent every alert kind through every channel.** The channels were tested on one made-up message each. Now 66
  tests, one per kind and channel, run each kind's real alert through the model's dispatcher and the real notifiers
  (`tests/alert_channels.rs`).
- **The TCG+ codes that mean an outcome were not held to every language**, nor the texts for a code or status the app has
  no words for: only the codes with the app's own words were. Now all 65 codes and those texts are, each from the
  language's own catalog (`refusal_languages.rs`).
- **Four alert timings and the mail account's four fields had no test of the Settings tab showing and saving them**, and
  the alert switches were saved one or two at a time. Now `test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed`,
  `test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed` and `test_every_alert_switch_is_saved_off_and_on`.
- **No test wrote every setting and read it back after a restart**: the goldens pin the format with a few values
  changed. Now `test_every_setting_survives_a_restart`, on settings written out field by field.
- **No test held every shutdown step to every quit path**: the tests looked for one or two of the steps' lines. Now one
  test per path asserts each step and each release once, in order (`tests/desktop/shutdown_steps.rs`).
- **The log's header did not name the Windows version**, which Python's did (`windows 10.0.19045`), and so did the
  diagnostics' `about.txt`, which copies the header. Now `platform/windows`' `windows_version` (read with `RtlGetVersion`)
  is a line of the header (`regression_the_header_names_the_windows_version`).
- **The user guide still described the Python app** in places: running from the source with `uv`, the header's and
  `about.txt`'s Python and Flet, "Python errors", toasts under "Windows PowerShell", updates checked on GitHub only, the
  app "from the zip"; and it had no row for the About section and its Credits page. Updated, and the screenshots in
  `docs/screenshots` retaken from the demo at 100 % scale (`docs_screenshots_of_the_demo`), but the Map's: the demo's
  tiles are made up, and real ones would have to be fetched from Esri.
