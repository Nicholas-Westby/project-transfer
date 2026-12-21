//! What a text becomes for a program that reads it in this computer's
//! code page.
//!
//! Windows starts every program with its arguments in UTF-16. One that
//! asks for them in the code page, as a C program with a plain `main`
//! does, and Java's launcher among others, gets them converted, and the
//! conversion fits what it can: a character the code page lacks comes
//! out as one that looks like it. To such a program a full-width quote
//! is a quote and a full-width dot a dot, and it splits its arguments
//! and opens its paths by what it got. So what another computer chose is
//! read a second time, as those programs get it.
//!
//! A character with nothing like it arrives as a stand-in, mostly `?`:
//! that loses it, and gives its sender no choice of what arrives.

use crate::proposals::{hides, is_mark};

/// What a character becomes for such a program: see `ascii_for`.
pub type Fit = fn(char) -> Option<char>;

/// The ASCII character that `c`, which is not one, becomes for a program
/// that reads text in this computer's code page. None for a character
/// that stays what it is or is lost, and on every system but Windows.
pub fn ascii_for(c: char) -> Option<char> {
    match c.is_ascii() {
        true => None,
        false => fitted(c),
    }
}

#[cfg(not(windows))]
fn fitted(_: char) -> Option<char> {
    None
}

#[cfg(windows)]
fn fitted(c: char) -> Option<char> {
    // SAFETY: takes nothing and only reads a setting.
    fitted_in(unsafe { windows_sys::Win32::Globalization::GetACP() }, c)
}

/// `fitted` for the code page with this number.
#[cfg(windows)]
fn fitted_in(page: u32, c: char) -> Option<char> {
    use windows_sys::Win32::Globalization::{CP_UTF8, WideCharToMultiByte};
    // UTF-8 holds every character, and Windows takes no place to say
    // "lost" in with it.
    if page == CP_UTF8 {
        return None;
    }
    let mut units = [0u16; 2];
    let units = c.encode_utf16(&mut units);
    let mut bytes = [0u8; 8];
    let mut lost = 0;
    // SAFETY: both buffers are given with their own lengths, the stand-in
    // for a lost character is left to the code page, and `lost` outlives
    // the call.
    let count = unsafe {
        WideCharToMultiByte(
            page,
            0,
            units.as_ptr(),
            units.len() as i32,
            bytes.as_mut_ptr(),
            bytes.len() as i32,
            std::ptr::null(),
            &raw mut lost,
        )
    };
    // One byte, or it is a character of the code page's own that has a
    // byte in it which only looks like ASCII. No count is a call that
    // failed, which no code page a system can have makes it do.
    (count == 1 && lost == 0 && bytes[0].is_ascii()).then(|| char::from(bytes[0]))
}

/// A text as such a program gets it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The text, with each character that becomes an ASCII one as that.
    pub text: String,
    /// Each such character once, in the order they come, and what it
    /// becomes.
    pub fits: Vec<(char, char)>,
}

impl Reading {
    /// How such a program gets `text`, by what `fit` says a character
    /// becomes. None when it gets it as it is, but for what is lost.
    pub fn by(text: &str, fit: Fit) -> Option<Reading> {
        let mut fits: Vec<(char, char)> = Vec::new();
        let read = |c: char| match fit(c).filter(|_| !c.is_ascii()) {
            Some(to) => {
                if !fits.iter().any(|(from, _)| *from == c) {
                    fits.push((c, to));
                }
                to
            }
            None => c,
        };
        let text: String = text.chars().map(read).collect();
        (!fits.is_empty()).then_some(Reading { text, fits })
    }

    /// The first character that becomes one `to` picks.
    pub fn becomes(&self, to: impl Fn(char) -> bool) -> Option<char> {
        let found = self.fits.iter().find(|(_, became)| to(*became));
        found.map(|(from, _)| *from)
    }

    /// What became what, as words that follow "Windows hands them".
    pub fn said(&self) -> String {
        const MOST: usize = 3;
        let mut parts: Vec<String> = self.fits.iter().take(MOST).map(pair).collect();
        if self.fits.len() > MOST {
            parts.push(format!("{} more", self.fits.len() - MOST));
        }
        match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => parts.concat(),
        }
    }
}

fn pair((from, to): &(char, char)) -> String {
    format!("{} for {}", plain(*to), named(*from))
}

/// A character by its look and its number, or by its number alone where
/// it has no look to tell it by.
pub fn named(c: char) -> String {
    let code = u32::from(c);
    match hides(c) || is_mark(c) || c.is_whitespace() || c.is_control() {
        true => format!("the character U+{code:04X}"),
        false => format!("`{c}` (U+{code:04X})"),
    }
}

/// An ASCII character in words where its look would be missed.
pub fn plain(c: char) -> String {
    match c {
        '"' => "a double quote".into(),
        '\\' => "a backslash".into(),
        ' ' => "a space".into(),
        '\t' => "a tab".into(),
        c if c.is_control() => "a control character".into(),
        c => format!("`{c}`"),
    }
}

/// Whether a program ends an argument at `c` where no quotes hold it.
pub fn parts(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Whether Windows PowerShell 5.1 takes `c` for white space, as .NET
/// Framework does. It puts quotes around an argument that has any, so
/// a space that such a character becomes parts nothing. Written out, as
/// that list is settled and Unicode's own may grow.
pub fn powershell_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{D}'
            | ' '
            | '\u{85}'
            | '\u{A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

#[cfg(test)]
#[path = "code_page_tests.rs"]
pub(crate) mod tests;
