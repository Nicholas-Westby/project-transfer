//! This computer's own settings, kept in `instance.json`. Fields added
//! after the first release read as their default when missing, and a value
//! this version doesn't know reads as the default too, so an older or newer
//! file never keeps the app from starting.

use super::{InstanceId, LastStarted, ProjectId};
use crate::input_types::CustomType;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::path::PathBuf;

/// Declares every theme once, in the order Settings offers them: the
/// choice, its name there, and which of Dark, Light and Match system it is
/// drawn from (`base`). The looks (`ui::theme::Look`), the picker, what the
/// activity strip says and every test that goes through the themes come
/// from `ThemeChoice::ALL`, so a theme added here is in all of them.
macro_rules! themes {
    ($($(#[$attr:meta])* $choice:ident: $name:literal from $base:ident,)+) => {
        /// The theme Settings shows chosen. Kept in `instance.json` as two
        /// keys (`theme_keys`), as copies from before the newer themes
        /// can't read them.
        #[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
        pub enum ThemeChoice {
            $($(#[$attr])* $choice,)+
        }

        impl ThemeChoice {
            /// Every choice, in the order Settings offers them.
            pub const ALL: [ThemeChoice; [$(ThemeChoice::$choice),+].len()] =
                [$(ThemeChoice::$choice),+];

            /// Its name, as Settings shows it.
            pub const fn name(self) -> &'static str {
                match self {
                    $(ThemeChoice::$choice => $name,)+
                }
            }

            /// Dark, Light or System: the one a choice is drawn from, which
            /// every copy of the app knows.
            pub const fn base(self) -> ThemeChoice {
                match self {
                    $(ThemeChoice::$choice => ThemeChoice::$base,)+
                }
            }
        }
    };
}

themes! {
    #[default]
    Dark: "Dark" from Dark,
    Light: "Light" from Light,
    System: "Match system" from System,
    HighContrast: "High contrast" from Dark,
    FutureNeon: "Future neon" from Dark,
    LegalPad: "Legal pad" from Light,
    Blueprint: "Blueprint" from Dark,
    GreenScreen: "Green screen" from Dark,
    Chalkboard: "Chalkboard" from Dark,
    Cartoon: "Cartoon" from Light,
    Whiteboard: "Whiteboard" from Light,
    Anime: "Anime" from Light,
    Denim: "Denim" from Dark,
    Nature: "Nature" from Light,
    Bubbles: "Bubbles" from Dark,
}

/// A copy of the app from before the newer themes reads `"theme"`
/// strictly, and one name it doesn't know would keep it from starting with
/// this computer's settings. Development builds and installed copies can
/// share a data home, so `"theme"` keeps a name every copy knows (the
/// choice's base) and `"look"` beside it names the choice, read first and
/// forgivingly: one this version doesn't know reads as `"theme"`.
mod theme_keys {
    use super::ThemeChoice;
    use serde::ser::SerializeStruct as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(choice: &ThemeChoice, s: S) -> Result<S::Ok, S::Error> {
        let mut keys = s.serialize_struct("ThemeKeys", 2)?;
        keys.serialize_field("theme", &choice.base())?;
        keys.serialize_field("look", choice)?;
        keys.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<ThemeChoice, D::Error> {
        #[derive(Deserialize)]
        struct Keys {
            #[serde(default)]
            theme: Option<serde_json::Value>,
            #[serde(default)]
            look: Option<serde_json::Value>,
        }
        let keys = Keys::deserialize(d)?;
        let read = |v: Option<serde_json::Value>| v.and_then(|v| serde_json::from_value(v).ok());
        Ok(read(keys.look).or(read(keys.theme)).unwrap_or_default())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct InstanceSettings {
    pub id: InstanceId,
    pub name: String,
    pub projects_folder: PathBuf,
    #[serde(default)]
    pub extra_ignores: Vec<String>,
    #[serde(default)]
    pub recovery: crate::recovery::Preferences,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditional_ignores: Vec<crate::ignore_rules::Conditional>,
    /// Local to this computer, like command groups. A backup keeps them
    /// with the projects even when it leaves out global settings.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub project_ignores: std::collections::BTreeMap<ProjectId, crate::ignore_rules::ProjectIgnores>,
    #[serde(default)]
    pub always_include: Vec<String>,
    #[serde(default)]
    pub removed_default_ignores: Vec<String>,
    #[serde(default)]
    pub last_peer: Option<InstanceId>,
    #[serde(flatten, with = "theme_keys")]
    pub theme: ThemeChoice,
    /// 0 means pick a free port at start-up.
    #[serde(default)]
    pub port: u16,
    /// The last transfer this computer's user confirmed, which the Dock
    /// menu offers again.
    #[serde(default, deserialize_with = "forgiving")]
    pub last_started: Option<LastStarted>,
    /// How the project list is sorted on this computer.
    #[serde(default, deserialize_with = "forgiving")]
    pub project_sort: ProjectSort,
    /// The order the projects were dragged into, for `ProjectSort::Manual`.
    #[serde(default)]
    pub project_order: Vec<ProjectId>,
    /// The groups of the project list, and the one it shows.
    #[serde(
        default,
        deserialize_with = "forgiving",
        skip_serializing_if = "super::project_groups::ProjectGroups::is_empty"
    )]
    pub project_groups: super::project_groups::ProjectGroups,
    #[serde(
        default,
        deserialize_with = "forgiving",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    pub command_order: std::collections::BTreeMap<ProjectId, super::groups::CommandOrder>,
    /// Whether the lists of commands show them in full or by name.
    #[serde(default, deserialize_with = "forgiving")]
    pub command_view: super::CommandView,
    /// Which projects this computer checks for changes by itself, and how
    /// often.
    #[serde(default, deserialize_with = "forgiving")]
    pub watch: Watch,
    /// How wide the project list is on this computer.
    #[serde(default, deserialize_with = "forgiving")]
    pub list_width: ListWidth,
    /// Whether other programs on this computer can use the control API.
    #[serde(default, deserialize_with = "forgiving")]
    pub control_api: ControlApi,
    /// Whether the control API pushes and pulls projects for a program.
    #[serde(default, deserialize_with = "forgiving")]
    pub control_transfers: ControlTransfers,
    #[serde(default, deserialize_with = "forgiving")]
    pub remote_timeout: super::RemoteTimeout,
    /// Whether paired computers may propose commands to this computer's
    /// user (`proposals`).
    #[serde(default, deserialize_with = "forgiving")]
    pub proposals: super::TakeProposals,
    /// How this computer's user likes proposed commands to be made, in
    /// their own words, which paired computers read for the programs there
    /// that propose them.
    #[serde(
        default,
        deserialize_with = "forgiving",
        skip_serializing_if = "String::is_empty"
    )]
    pub proposal_preferences: String,
    /// Whether the app makes sounds at all.
    #[serde(default, deserialize_with = "forgiving")]
    pub sounds: super::Sounds,
    /// Which of them it makes while its user works in another window.
    #[serde(default)]
    pub away_sounds: super::AwaySounds,
    /// What notifications this computer accepts and how they sound.
    #[serde(default)]
    pub notifications: crate::notifications::Preferences,
    #[serde(default)]
    pub block_scratchpad: bool,
    /// Whether the window leaves out its tours: the Tour buttons and the
    /// list of them in Help.
    #[serde(default, deserialize_with = "forgiving")]
    pub hide_tours: bool,
    /// The types of input this computer's user made, which any command's
    /// input can be held to (`input_types`).
    #[serde(default, deserialize_with = "each_that_reads")]
    pub input_types: Vec<CustomType>,
    /// How large the window draws everything, as Settings or the zoom keys
    /// left it.
    #[serde(default, deserialize_with = "forgiving")]
    pub text_size: TextSize,
    /// Whether two copies side by side have each line on one row, however
    /// long, as its user last left the box under them.
    #[serde(default, deserialize_with = "forgiving")]
    pub unwrapped: bool,
}

/// How large the window draws everything, in percent of the size it was
/// made for. Saved as a plain number, which a copy from before it passes
/// over as it does any field it doesn't know.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct TextSize(pub u16);

impl Default for TextSize {
    fn default() -> TextSize {
        TextSize(100)
    }
}

impl TextSize {
    /// As far as egui zooms either way.
    const LEAST: u16 = 20;
    const MOST: u16 = 500;

    /// The zoom factor it is.
    pub fn factor(self) -> f32 {
        f32::from(self.0.clamp(Self::LEAST, Self::MOST)) / 100.0
    }

    /// The size a zoom factor is, to the whole percent.
    pub fn of(factor: f32) -> TextSize {
        let percent = (factor * 100.0).round();
        let least = f32::from(Self::LEAST);
        // Within u16 once clamped.
        TextSize(percent.clamp(least, f32::from(Self::MOST)) as u16)
    }
}

/// The control API lets a program on this computer run the commands
/// paired computers keep for it (`control`). On unless turned off: it
/// answers only this computer, and only a program holding the token.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControlApi {
    #[default]
    On,
    Off,
}

/// Whether a program may have the control API push a project to a paired
/// computer or pull one from it, `Pull files` included, where that
/// computer lets this one. On unless turned off, as the control API is.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControlTransfers {
    #[default]
    On,
    Off,
}

/// How wide the project list is. Whatever is chosen, the window keeps room
/// for the project beside it.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum ListWidth {
    #[default]
    Small,
    Medium,
    /// As wide as the longest name needs.
    FitContent,
    /// As dragged, in points.
    Resizable(f32),
}

/// Projects are compared with the selected computer every so often, so the
/// window can show which have changes waiting on either side.
/// Kept on this computer only.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Watch {
    /// Off, nothing is checked and the window shows nothing about checks.
    pub on: bool,
    /// Minutes between checks.
    pub every_min: u32,
    /// Checked whichever group of projects the list shows.
    pub starred: Vec<ProjectId>,
    /// Every project of the group the list shows is checked too.
    pub shown_group: bool,
}

impl InstanceSettings {
    /// Whether checks for changes cover `project`: it is starred, or in the
    /// group of projects the list shows.
    pub fn checks(&self, project: ProjectId) -> bool {
        let w = &self.watch;
        let shown = w.shown_group && self.project_groups.lists(project);
        w.on && (shown || w.starred.contains(&project))
    }
}

impl Default for Watch {
    fn default() -> Watch {
        Watch {
            on: true,
            every_min: 15,
            starred: Vec::new(),
            shown_group: true,
        }
    }
}

/// A value this version can't read, such as a kind of transfer or a sort
/// added later, is forgotten rather than keeping the app from starting.
fn forgiving<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// The types of input that still read, each on its own: one this version
/// can't read, such as one a newer version gave another rule, costs only
/// itself.
fn each_that_reads<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<CustomType>, D::Error> {
    let serde_json::Value::Array(all) = serde_json::Value::deserialize(d)? else {
        return Ok(Vec::new());
    };
    let read = |one| serde_json::from_value(one).ok();
    Ok(all.into_iter().filter_map(read).collect())
}

/// How the project list is ordered.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProjectSort {
    /// As dragged in the list; projects never dragged follow in the order
    /// added.
    #[default]
    Manual,
    /// As created here or first pulled.
    Added,
    /// By name, whatever the case.
    Name,
    /// The latest transfer either way first; never transferred last.
    Transferred,
}
