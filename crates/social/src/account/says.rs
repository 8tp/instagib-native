//! What went wrong, in the web game's words. `src/screens/signin-words.ts`, `AccountEmail.tsx`,
//! `ForgotPassword.tsx`, `live/DeleteAccount.tsx`.

use ig_desk::Trouble;

/// The field it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Name,
    Password,
    Again,
    Email,
    /// None of them: it is said on top of the page.
    All,
}

pub type Says = (At, &'static str);

pub const BAD_NAME: Says = (At::Name, "3 to 20 letters, numbers or _");
pub const BAD_PASSWORD: Says = (At::Password, "At least 6 characters");
pub const BAD_EMAIL: Says = (At::Email, "Check the address");
pub const DIFFER: Says = (At::Again, "Not the same");
pub const NO_PASSWORD: Says = (At::Password, "Your password");

const LATER: &str = "Try again in a moment";

pub fn sign_in(why: &Trouble) -> Says {
    match why.error.as_str() {
        _ if why.no_line() => (At::All, "No connection"),
        "bad_username" => BAD_NAME,
        "taken" => (At::Name, "Taken"),
        "reserved" | "profane" => (At::Name, "Pick another name"),
        "bad_email" => BAD_EMAIL,
        "bad_password" => BAD_PASSWORD,
        "invalid" => (At::Password, "Wrong name or password"),
        "rate_limited" => (At::All, "Too many tries. Wait a minute."),
        _ => (At::All, LATER),
    }
}

pub fn email(why: &Trouble) -> Says {
    match why.error.as_str() {
        _ if why.no_line() => (At::Password, "No connection"),
        "bad_email" => BAD_EMAIL,
        "wrong_password" => (At::Password, "Wrong password"),
        "rate_limited" => (At::Password, "Too many tries. Wait 10 minutes."),
        "login_required" => (At::Password, "Sign in again"),
        _ => (At::Password, LATER),
    }
}

/// None: this server cannot send mail.
pub fn forgot(why: &Trouble) -> Option<&'static str> {
    match why.error.as_str() {
        "no_mail" => None,
        "rate_limited" => Some("Too many tries. Wait an hour."),
        _ => Some("No connection"),
    }
}

pub fn delete(why: &Trouble) -> &'static str {
    match why.error.as_str() {
        _ if why.no_line() => "No connection. Try again.",
        "wrong_password" => "Wrong password",
        "login_required" => "Sign in again",
        "last_admin" => "Make somebody else an admin first",
        "rate_limited" => "Too many tries. Wait 10 minutes.",
        _ => LATER,
    }
}

/// Could somebody be called this? The server knows more, as whether somebody is.
pub fn name_fits(name: &str) -> bool {
    (3..=20).contains(&name.len()) && name.chars().all(in_name)
}

pub fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
