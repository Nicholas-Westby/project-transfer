use super::*;
use crate::version::git as run_git;

fn set<'a>(words: &[&'a str]) -> HashSet<&'a str> {
    words.iter().copied().collect()
}

/// The lines for commits that turn each of `steps` into the next.
fn changes(steps: &[&[&str]]) -> Vec<String> {
    let steps: Vec<_> = steps.iter().map(|s| set(s)).collect();
    let mut changes = Changes::default();
    for pair in steps.windows(2) {
        changes.step(&[&pair[0]], &pair[1]);
    }
    changes.lines()
}

#[test]
fn lists_added_and_removed_words_in_word_order() {
    let (before, after) = (["apple", "kiwi", "pear"], ["banana", "kiwi", "zucchini"]);
    let lines = changes(&[&before, &after]);
    assert_eq!(lines, ["-apple", "+banana", "-pear", "+zucchini"]);
    assert!(changes(&[&after, &after]).is_empty());
}

#[test]
fn orders_changes_alphabetically_whatever_the_case() {
    let lines = changes(&[&["kiwi"], &["Zebra", "macOS", "MacOS"]]);
    assert_eq!(lines, ["-kiwi", "+MacOS", "+macOS", "+Zebra"]);
}

#[test]
fn what_came_and_went_has_both_signs() {
    let lines = changes(&[&["kiwi"], &["kiwi", "pear"], &["fig"], &["fig", "kiwi"]]);
    assert_eq!(lines, ["+fig", "+kiwi", "-kiwi", "+pear", "-pear"]);
}

#[test]
fn a_merge_changes_only_what_is_new_to_both_sides_or_gone_from_both() {
    let (ours, theirs) = (set(&["fig", "kiwi", "plum"]), set(&["kiwi", "pear"]));
    let mut changes = Changes::default();
    changes.step(&[&ours, &theirs], &set(&["fig", "lime", "pear"]));
    assert_eq!(changes.lines(), ["-kiwi", "+lime"]);
    assert_eq!(changes.counts(), (1, 1));
}

#[test]
fn leaves_out_generated_files() {
    assert!(excluded("words.txt") && excluded("word-changes.txt") && excluded("Cargo.lock"));
    assert!(excluded("tts/Cargo.lock"));
    assert!(excluded("phrases.txt") && excluded("phrase-changes.txt"));
    assert!(!excluded("README.md") && !excluded("docs/words.txt"));
}

/// A git repository in a temporary folder.
struct Repo(tempfile::TempDir);

impl Repo {
    fn new() -> Repo {
        let repo = Repo(tempfile::tempdir().unwrap());
        repo.git("init -q -b main");
        repo.git("config user.email t@example.com");
        repo.git("config user.name t");
        // Whoever runs the tests may have hooks or signing on for all theirs.
        repo.git("config core.hooksPath none");
        repo.git("config commit.gpgsign false");
        repo
    }

    fn git(&self, args: &str) -> String {
        run_git(self.0.path(), &args.split(' ').collect::<Vec<_>>()).unwrap()
    }

    fn write(&self, file: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.0.path().join(file), text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.0.path().join(file)).unwrap()
    }

    /// Commits `text` as `a.md` the way the hook does, and gives the word
    /// changes in that commit, on one line.
    fn commit(&self, text: &str) -> String {
        self.write("a.md", text);
        self.git("add a.md");
        refresh(self.0.path()).unwrap();
        self.git("commit -q --allow-empty -m next");
        self.changes()
    }

    fn changes(&self) -> String {
        let changes = self.git("show HEAD:word-changes.txt");
        changes.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Merges `branch`, which stops for its conflicts.
    fn conflict(&self, branch: &str) {
        let merge = run_git(self.0.path(), &["merge", "-q", branch]);
        assert!(merge.is_err(), "no conflicts");
    }

    /// As a push leaves it: the remote has all there is.
    fn push(&self) {
        self.git("update-ref refs/remotes/origin/main HEAD");
    }
}

#[test]
fn reads_only_what_is_staged() {
    let repo = Repo::new();
    repo.write(".gitignore", "ignored.txt\n");
    repo.write("ignored.txt", "secretword");
    repo.write("untracked.md", "untrackedword");
    repo.write("a.md", "Hello one-time world");
    repo.write("b.bin", b"binaryword\x00");
    repo.git("add .gitignore a.md b.bin");
    // Unstaged edits are not part of the commit and must not count.
    repo.write("a.md", "Hello one-time world unstagedword");
    assert_eq!(refresh(repo.0.path()).unwrap().words, (5, 0));
    assert_eq!(repo.read(WORDS), "hello\nignored\none-time\ntxt\nworld\n");
    let staged = repo.git("diff --cached --name-only");
    let all =
        ".gitignore\na.md\nb.bin\nphrase-changes.txt\nphrases.txt\nword-changes.txt\nwords.txt\n";
    assert_eq!(staged, all);
}

#[test]
fn each_commit_lists_the_changes_since_the_last_push() {
    let repo = Repo::new();
    repo.commit("apple pear");
    repo.push();
    assert_eq!(repo.commit("apple pear fig"), "+fig");
    assert_eq!(repo.commit("apple fig kiwi"), "+fig +kiwi -pear");
    // Gone again, and still in the history that a push publishes.
    assert_eq!(repo.commit("apple kiwi"), "+fig -fig +kiwi -pear");
    assert_eq!(repo.commit("apple kiwi"), "+fig -fig +kiwi -pear");
    repo.push();
    assert_eq!(repo.commit("apple kiwi plum"), "+plum");
}

#[test]
fn a_commit_that_changes_no_word_lists_none_of_what_was_pushed() {
    let repo = Repo::new();
    repo.commit("apple OnePhrase");
    repo.push();
    assert_eq!(repo.commit("OnePhrase apple"), "");
    assert_eq!(repo.read(PHRASE_CHANGES), "");
    assert_eq!(repo.read(PHRASES), "OnePhrase\n");
}

#[test]
fn without_a_remote_a_commit_lists_its_own_changes() {
    let repo = Repo::new();
    repo.commit("apple pear");
    assert_eq!(repo.commit("apple fig"), "+fig -pear");
    assert_eq!(repo.commit("apple"), "-fig");
}

/// Its own lists don't tell what it holds.
#[test]
fn a_word_of_a_commit_made_without_the_hook_counts_too() {
    let repo = Repo::new();
    repo.commit("apple");
    repo.push();
    repo.write("a.md", "apple hunter2");
    repo.git("commit -q -a -m unhooked");
    assert_eq!(repo.changes(), "+apple");
    assert_eq!(repo.commit("apple"), "+hunter2 -hunter2");
}

#[test]
fn the_words_of_a_merged_branch_count_too() {
    let repo = Repo::new();
    repo.commit("apple");
    repo.push();
    repo.git("checkout -q -b side");
    repo.commit("apple fig");
    repo.commit("apple lime");
    repo.git("checkout -q main");
    repo.write("b.md", "pear");
    repo.git("add b.md");
    repo.git("commit -q -m pear");
    repo.git("merge -q --no-edit -X ours side");
    assert_eq!(repo.commit("apple lime"), "+fig -fig +lime +pear");
}

/// The hook runs before git makes it a merge: until then only a note says
/// what is merged in.
#[test]
fn the_words_of_a_branch_merged_with_conflicts_count_too() {
    let repo = Repo::new();
    repo.commit("apple");
    repo.push();
    repo.git("checkout -q -b side");
    repo.commit("apple hunter2");
    repo.commit("apple lime");
    repo.git("checkout -q main");
    repo.commit("apple pear");
    repo.conflict("side");
    let all = "+hunter2 -hunter2 +lime +pear";
    assert_eq!(repo.commit("apple lime pear"), all);
    assert_eq!(
        repo.git("rev-list --no-walk --parents HEAD")
            .split(' ')
            .count(),
        3
    );
    assert_eq!(repo.commit("apple lime pear"), all);
}

#[test]
fn merging_what_the_remote_has_lists_none_of_it() {
    let repo = Repo::new();
    repo.commit("apple");
    repo.push();
    repo.git("checkout -q -b theirs");
    repo.commit("apple lime");
    repo.push();
    repo.git("checkout -q main");
    assert_eq!(repo.commit("apple fig"), "+fig");
    repo.conflict("theirs");
    assert_eq!(repo.commit("apple fig lime"), "+fig");
}

#[test]
fn a_word_is_gone_once_no_file_has_it() {
    let repo = Repo::new();
    repo.write("b.md", "fig");
    repo.git("add b.md");
    repo.commit("apple fig");
    repo.push();
    assert_eq!(repo.commit("apple"), "");
    repo.git("mv b.md c.md");
    assert_eq!(repo.commit("apple"), "");
    repo.git("rm -q c.md");
    assert_eq!(repo.commit("apple"), "-fig");
    assert_eq!(repo.commit("apple"), "-fig");
}

#[test]
fn every_word_of_a_commit_without_parents_counts() {
    let repo = Repo::new();
    repo.commit("apple");
    repo.push();
    repo.git("checkout -q --orphan other");
    assert_eq!(repo.commit("apple fig"), "+apple +fig");
    assert_eq!(repo.commit("fig"), "+apple -apple +fig");
}

#[test]
fn lists_phrases_and_their_changes() {
    let repo = Repo::new();
    // History from before the phrase list existed, as in this repository.
    repo.write("a.md", "Hello");
    repo.git("add a.md");
    repo.git("commit -q -m first");
    repo.push();
    repo.commit("WorldPeeps on macOS");
    assert_eq!(repo.read(PHRASES), "macOS\nWorldPeeps\n");
    assert_eq!(repo.read(PHRASE_CHANGES), "+macOS\n+WorldPeeps\n");
    repo.commit("Hello");
    assert_eq!(repo.read(PHRASES), "");
    let both = "+macOS\n-macOS\n+WorldPeeps\n-WorldPeeps\n";
    assert_eq!(repo.read(PHRASE_CHANGES), both);
}
