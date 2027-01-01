//! A proof for each claim that the texts of the tours stand on
//! (`src/ui/tour/claims`), as a test of the claim's own name. Each does what
//! the tour tells a user to, with the real app wherever more than the window
//! has a part in it, and looks at what came of it. A claim without a proof
//! doesn't build: `proof` matches on all of them.

// The very files of the app: it keeps them to itself.
#[path = "../../../src/ui/tour/claims/mod.rs"]
#[allow(dead_code, unused_imports, unused_macros)]
pub mod claims;

mod commands;
mod computers;
mod cores;
mod desk;
mod details;
mod editor;
mod folders;
mod preview;
mod runs;
mod scratchpad;
mod settings;
mod tour;
mod transfers;
mod window;

use claims::Claim;

/// Makes the test of each claim, and `proof`, which has to have them all.
macro_rules! proofs {
    ($($claim:ident => $file:ident::$proof:ident,)+) => {
        /// What proves `claim`.
        fn proof(claim: Claim) -> fn() {
            match claim {
                $(Claim::$claim => $file::$proof,)+
            }
        }

        const NAMES: &[(Claim, &str)] =
            &[$((Claim::$claim, stringify!($file::$proof))),+];

        $(
            #[test]
            #[allow(non_snake_case)]
            fn $claim() {
                proof(Claim::$claim)();
            }
        )+
    };
}

proofs! {
    HomeShowsWhatDiffers => window::home_shows_what_differs,
    FindGoesByName => window::find_goes_by_name,
    InboxHoldsWhatComes => window::inbox_holds_what_comes,
    NewProjectTakesAFolder => window::new_project_takes_a_folder,
    ProjectNameTravels => window::project_name_travels,
    ListOpensProjects => window::list_opens_projects,
    ListTakesDrags => window::list_takes_drags,
    ComputerMenuLeadsToPairing => window::computer_menu_leads_to_pairing,
    BothShowTheCode => window::both_show_the_code,
    SettingsHasTheIgnoreList => window::settings_has_the_ignore_list,
    IgnoresHoldEverywhere => window::ignores_hold_everywhere,
    QuestionMarkOpensHelp => window::question_mark_opens_help,
    HelpGuideIsSearched => window::help_guide_is_searched,
    HelpListsEveryTour => window::help_lists_every_tour,
    TourOnlyPoints => tour::tour_only_points,
    StepsCanBeRead => tour::steps_can_be_read,
    ToursAreInTheWindow => tour::tours_are_in_the_window,
    FilmPlaysThrough => tour::film_plays_through,

    ProjectNameIsEdited => folders::project_name_is_edited,
    DescriptionUnderTheName => folders::description_under_the_name,
    StarredIsAlwaysChecked => folders::starred_is_always_checked,
    FolderRowHasBothPlaces => folders::folder_row_has_both_places,
    FoldersMayLieApart => folders::folders_may_lie_apart,
    ProjectTakesMoreFolders => folders::project_takes_more_folders,
    TransferTakesEveryFolder => folders::transfer_takes_every_folder,

    PushSends => transfers::push_sends,
    PushLeavesUnticked => transfers::push_leaves_unticked,
    PullBrings => transfers::pull_brings,
    PullListsWhatGoes => transfers::pull_lists_what_goes,
    SyncGoesOneWay => transfers::sync_goes_one_way,
    SyncSaysWhichWay => transfers::sync_says_which_way,
    EverythingSendsIgnored => transfers::everything_sends_ignored,
    EverythingHoldsOnce => transfers::everything_holds_once,
    IgnoredStaysBehind => transfers::ignored_stays_behind,
    DetailsGoBothWays => details::details_go_both_ways,
    DetailsMoveNoFile => details::details_move_no_file,

    PreviewMovesNothing => preview::preview_moves_nothing,
    PreviewCounts => preview::preview_counts,
    UntickedStaysThisTime => preview::unticked_stays_this_time,
    ChangedFileShowsBothCopies => preview::changed_file_shows_both_copies,
    IgnoreFilesHoldsOn => preview::ignore_files_holds_on,
    ExplainSaysWhy => preview::explain_says_why,
    GoStarts => preview::go_starts,
    CancelChangesNothing => preview::cancel_changes_nothing,

    AddCommandSaves => commands::add_command_saves,
    RunsInPrimaryFolder => commands::runs_in_primary_folder,
    NameRunsHere => commands::name_runs_here,
    OwnRunShowsOutput => runs::own_run_shows_output,
    OthersRunStaysFolded => runs::others_run_stays_folded,
    StatusShowsOutput => runs::status_shows_output,
    HistoryKeepsOutput => runs::history_keeps_output,
    HistoryShowsEarlierRuns => runs::history_shows_earlier_runs,
    OrganizeMakesGroups => commands::organize_makes_groups,
    GroupsMoveToTheTop => commands::groups_move_to_the_top,
    SearchNarrows => commands::search_narrows,
    EnterGoesToTheFirst => commands::enter_goes_to_the_first,
    CompactShowsNames => commands::compact_shows_names,
    CompactNameOpens => commands::compact_name_opens,

    KindsAreNewOrBuiltIn => editor::kinds_are_new_or_built_in,
    ChainRunsInTurn => editor::chain_runs_in_turn,
    ScriptIsTheShells => editor::script_is_the_shells,
    LinesRunAsOneScript => editor::lines_run_as_one_script,
    InputsAreAskedEachTime => editor::inputs_are_asked_each_time,
    NoteShowsHowToAsk => editor::note_shows_how_to_ask,
    SharedCommandIsOffered => editor::shared_command_is_offered,
    LinkedCopiesChangeTogether => editor::linked_copies_change_together,
    TickedComputerRuns => editor::ticked_computer_runs,
    EachRunCanNeedApproval => editor::each_run_can_need_approval,

    FoundComputersShow => computers::found_computers_show,
    PairStarts => computers::pair_starts,
    AddressReaches => computers::address_reaches,
    SettingsShowTheAddress => computers::settings_show_the_address,
    BoxesLetPushAndPull => computers::boxes_let_push_and_pull,
    PushReplacesAndDeletes => computers::push_replaces_and_deletes,
    PullOnlyReads => computers::pull_only_reads,

    SettingsAreOnThreeTabs => settings::settings_are_on_three_tabs,
    SettingsSearchCoversAll => settings::settings_search_covers_all,
    ArrivalsGoToProjectsFolder => settings::arrivals_go_to_projects_folder,
    ProjectsFolderChanges => settings::projects_folder_changes,
    ThemeAndTextSizeAreChosen => settings::theme_and_text_size_are_chosen,
    LookShowsAtOnce => settings::look_shows_at_once,
    ShownProjectsAreChecked => settings::shown_projects_are_checked,
    ChecksComeAsOftenAsSet => settings::checks_come_as_often_as_set,
    SaveKeepsChanges => settings::save_keeps_changes,
    CancelDropsChanges => settings::cancel_drops_changes,

    NoteTakesText => scratchpad::note_takes_text,
    NotesStayInMemory => scratchpad::notes_stay_in_memory,
    NotesGoWithTheApp => scratchpad::notes_go_with_the_app,
    SavedNoteReopens => scratchpad::saved_note_reopens,
    CopyTextTakesAll => scratchpad::copy_text_takes_all,
    NoteCopyArrives => scratchpad::note_copy_arrives,
    SentNoteStays => scratchpad::sent_note_stays,
}

/// A claim that leans on another one's proof has none of its own.
#[test]
fn no_proof_stands_for_two_claims() {
    for (i, (claim, proof)) in NAMES.iter().enumerate() {
        let other = NAMES[..i].iter().find(|(_, p)| p == proof);
        assert_eq!(other, None, "{claim:?}");
    }
    assert_eq!(NAMES.len(), Claim::ALL.len());
}
