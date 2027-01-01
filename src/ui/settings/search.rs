//! The search in Settings: which settings the words typed in it find, on
//! any of the tabs. People look for a setting by what another app calls it
//! as often as by its name here, so each has other names too.

use super::Section::{self, Advanced, General, Ignores};
use crate::ignore_rules::DEFAULT_IGNORES;
use crate::model::{InstanceSettings, ThemeChoice};

/// A setting, or a few that say something only together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Item {
    Name,
    Address,
    ProjectsFolder,
    Theme,
    TextSize,
    ListWidth,
    Updates,
    Checks,
    Backup,
    Proposals,
    Sounds,
    Notifications,
    Scratchpad,
    Patterns,
    BuiltIn,
    Conditional,
    Always,
    Recovery,
    Timeout,
    Secrets,
    Types,
    Logs,
    Tours,
    ControlApi,
}

/// Every setting in the order its tab shows it: the words of its heading,
/// labels and controls, then what else people call it. A test types the
/// name of every control on the tabs (tests/ui/settings_search.rs).
const ITEMS: [(Item, Section, &str, &str); 24] = [
    (
        Item::Name,
        General,
        "This computer: Name of this computer",
        "rename hostname host device machine pc mac laptop desktop nickname display alias label identity",
    ),
    (
        Item::Address,
        General,
        "This computer: Address",
        "ip network lan port host listen firewall wifi ethernet connect connection pair pairing",
    ),
    (
        Item::ProjectsFolder,
        General,
        "This computer: Projects folder. Choose folder",
        "directory directories path location destination default root workspace incoming receive \
         received download downloads go save store storage disk drive",
    ),
    (
        Item::Theme,
        General,
        "Appearance: Theme",
        "color colors colour colours background scheme palette skin look feel style mode \
         darkmode day night contrast display interface ui accessibility",
    ),
    (
        Item::TextSize,
        General,
        "Appearance: Text size 100% 125% 150% 200%",
        "font fonts zoom scale scaling dpi bigger larger smaller magnify enlarge letters reading \
         display interface ui accessibility",
    ),
    (
        Item::ListWidth,
        General,
        "Appearance: Project list width. Small Medium Fit content Resizable",
        "sidebar side bar panel pane column layout resize wide wider narrow narrower",
    ),
    (
        Item::Updates,
        General,
        "Updates: Check for updates. Update to",
        "upgrade version software latest newest newer release install installer github automatic",
    ),
    (
        Item::Checks,
        General,
        "Checks for changes: Check projects for changes. Every project in the group you show. \
         Starred projects only. Every 5 min 15 min 30 min 1 hour",
        "watch monitor poll polling refresh scan sync compare status interval frequency schedule \
         often minutes automatic background favorite favourite",
    ),
    (
        Item::Backup,
        General,
        "Backup and restore: Back up configuration. Restore configuration. Copy terminal command",
        "export import migrate move new computer archive save load reset copy command line cli \
         script schedule",
    ),
    (
        Item::Proposals,
        General,
        "Proposed commands: Let paired computers propose commands. How you like proposed commands",
        "proposals suggest suggestions ai assistant agent accept approve review requests allow \
         block permissions privacy security preferences instructions rules style naming prompt llm \
         guidance guidelines conventions",
    ),
    (
        Item::Sounds,
        General,
        "Sounds: Mute all sounds. While you use another window: Every sound, Urgent only, No sound",
        "audio volume silent silence quiet noise chimes beep bell ring alerts notifications \
         background minimized do not disturb dnd",
    ),
    (
        Item::Notifications,
        General,
        "Notifications: Let paired computers send notifications. Notification sound: Chimes, \
         Spoken labels, Silent. Preview: Info, Success, Urgent sound preview",
        "alerts messages notify popup pop-up toast banner voice speech speak audio mute do not \
         disturb dnd allow block permissions privacy",
    ),
    (
        Item::Scratchpad,
        General,
        "Scratchpad: Let paired computers send scratchpad notes",
        "scratch pad clipboard paste snippets memo text messages share receive allow block \
         permissions privacy",
    ),
    (
        Item::Patterns,
        Ignores,
        "Your patterns: New pattern. Add pattern. Add condition. Remove, alongside. Explain a \
         path. Pattern guide",
        "exclude excluded exclusions skip skipped omit leave out hide ignored gitignore glob \
         wildcard filter rules extension blacklist blocklist files folders directory directories",
    ),
    (
        Item::BuiltIn,
        Ignores,
        "Built-in patterns",
        "default exclude excluded exclusions skip skipped ignored gitignore hidden system \
         temporary lock swap office word dependencies files folders",
    ),
    (
        Item::Conditional,
        Ignores,
        "Conditional defaults: alongside",
        "condition exclude excluded exclusions skip skipped ignored",
    ),
    (
        Item::Always,
        Ignores,
        "Always include: New always include pattern. Add to always include. Remove",
        "exceptions whitelist allowlist keep copy force override unignore never",
    ),
    (
        Item::Recovery,
        Advanced,
        "File recovery: Keep files that transfers replace or delete here. Size limit in MB. \
         Recovery history",
        "undo rollback roll back revert restore recover deleted undelete trash recycle bin \
         versions snapshots previous old lost overwritten backup copies retention disk space \
         storage quota maximum gb megabytes gigabytes",
    ),
    (
        Item::Timeout,
        Advanced,
        "Remote commands: Timeout in minutes",
        "time out limit deadline wait waiting expire expiry approvals approve requests duration",
    ),
    (
        Item::Secrets,
        Advanced,
        "Shared secrets: Add a secret. Edit the secret. Delete the secret",
        "password passwords passphrase credential credentials token tokens api key keys env \
         environment variable variables value values vault private config configuration",
    ),
    (
        Item::Types,
        Advanced,
        "Input types: Add a type. The app's own types. Edit the type. Remove the type",
        "validation validate variables parameters arguments prompts questions regex format fields \
         values custom",
    ),
    (
        Item::Logs,
        Advanced,
        "Logs: Open log folder",
        "logfile file logging debug debugging diagnostics troubleshoot troubleshooting errors \
         problems crash support",
    ),
    (
        Item::Tours,
        Advanced,
        "Tours: Show tours. Watch Project Transfer highlights",
        "tutorials walkthrough introduction onboarding guided help tips voice narration robot \
         learn hide replay video intro wow watch welcome",
    ),
    (
        Item::ControlApi,
        Advanced,
        "Control API: Let programs on this computer use the control API. Let programs push and \
         pull projects",
        "token port localhost http server endpoint cli integrations automation automate scripts \
         scripting ai assistants agents mcp plugins external access allow block permissions \
         security transfer",
    ),
];

/// Words that say nothing about which setting is meant, as in "turn off
/// the sounds".
const FILLERS: [&str; 31] = [
    "a", "an", "and", "change", "choose", "disable", "do", "enable", "for", "how", "i", "in", "is",
    "me", "my", "of", "off", "on", "set", "setting", "settings", "show", "switch", "the", "this",
    "to", "turn", "use", "where", "you", "your",
];

impl Item {
    pub(super) fn tab(self) -> Section {
        let own = ITEMS.iter().find(|(item, ..)| *item == self);
        own.map(|(_, tab, ..)| *tab).unwrap_or_default()
    }

    /// Words of its that this computer's user chose, as saved: a pattern
    /// removed while the search shows it takes nothing else out of sight.
    fn chosen(self, me: &InstanceSettings) -> Vec<&str> {
        match self {
            Item::Theme => ThemeChoice::ALL.map(ThemeChoice::name).to_vec(),
            Item::BuiltIn => DEFAULT_IGNORES.to_vec(),
            Item::Patterns => {
                let own = me.conditional_ignores.iter().filter(|c| !c.built_in());
                let both = own.flat_map(|c| [c.pattern.as_str(), c.alongside.as_str()]);
                me.extra_ignores
                    .iter()
                    .map(String::as_str)
                    .chain(both)
                    .collect()
            }
            Item::Conditional => {
                let all = crate::ignore_rules::CONDITIONAL_DEFAULTS.iter();
                all.flat_map(|&(pattern, name)| [pattern, name]).collect()
            }
            Item::Always => me.always_include.iter().map(String::as_str).collect(),
            Item::Types => me.input_types.iter().map(|t| t.name.as_str()).collect(),
            _ => Vec::new(),
        }
    }
}

/// Each setting for the search of the whole app: its first label, the
/// heading it stands under and every word that finds it.
pub(in crate::ui) fn titles() -> impl Iterator<Item = (&'static str, &'static str, String)> {
    ITEMS.iter().map(|(_, _, shown, others)| {
        let (heading, labels) = shown.split_once(": ").unwrap_or((shown, ""));
        let ends = |c: char| c == '.' || c == ':' || c.is_ascii_digit();
        let first = labels.split(ends).next().unwrap_or_default().trim();
        // "alongside" and the like are part of a row, not its label.
        let own = first.starts_with(char::is_uppercase);
        let title = if own { first } else { heading };
        (title, heading, format!("{shown} {others}").to_lowercase())
    })
}

/// All that `tab` shows.
pub(super) fn on(tab: Section) -> Vec<Item> {
    let own = ITEMS.iter().filter(|(_, t, ..)| *t == tab);
    own.map(|(item, ..)| *item).collect()
}

/// The words of `text`, without the signs round and between them.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// `word` without what a plural or a form of a verb ends with.
fn stem(word: &str) -> &str {
    let ends = ["ies", "ing", "es", "ed", "s", "e"];
    let mut stems = ends.iter().filter_map(|end| word.strip_suffix(end));
    stems.find(|s| s.chars().count() > 2).unwrap_or(word)
}

/// The settings that `query`, in lower case, finds, in the order of the
/// tabs: those that have the most of its words, each as the start of one of
/// theirs. A word that none has, such as "stop" in "stop sounds", leaves the
/// others to go by. `updates` says whether this copy has any, as it shows
/// nothing about them else.
pub(super) fn find(query: &str, me: &InstanceSettings, updates: bool) -> Vec<Item> {
    let texts: Vec<(Item, String)> = ITEMS
        .iter()
        .filter(|(item, ..)| updates || *item != Item::Updates)
        .map(|(item, tab, shown, others)| {
            let chosen = item.chosen(me).join(" ");
            let text = format!("{} {shown} {others} {chosen}", tab.label());
            (*item, text.to_lowercase())
        })
        .collect();
    let has = |text: &str, start: &str| words(text).any(|w| w.starts_with(start));
    let known = |word: &str| texts.iter().any(|(_, text)| has(text, word));
    let typed: Vec<&str> = words(query).collect();
    let telling = typed.iter().copied().filter(|w| !FILLERS.contains(w));
    let telling: Vec<&str> = telling.collect();
    let sought = if telling.is_empty() { &typed } else { &telling };
    let sought = sought.iter().map(|w| if known(w) { w } else { stem(w) });
    let sought: Vec<&str> = sought.collect();
    let held = |text: &str| sought.iter().filter(|w| has(text, w)).count();
    let most = texts.iter().map(|(_, text)| held(text)).max().unwrap_or(0);
    // Only the start of a question so far, such as "turn off", hides nothing.
    let begun = telling.is_empty() && most < typed.len().max(1);
    let found = texts
        .iter()
        .filter(|(_, text)| begun || (most > 0 && held(text) == most));
    found.map(|(item, _)| *item).collect()
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
