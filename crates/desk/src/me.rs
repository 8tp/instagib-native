//! Who we are: an account, a guest the server remembers, or nobody yet.

use serde::{Deserialize, Serialize};

use crate::{Desk, Method, Ticket, Trouble};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub username: String,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub has_password: bool,
}

/// What `standing()` of `server/auth.ts` adds, as the server wrote it.
pub type Standing = serde_json::Map<String, serde_json::Value>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    /// Somebody with an account.
    pub user: Option<User>,
    /// Without one, but with something the server keeps for them.
    #[serde(default)]
    pub guest: bool,
    pub guest_name: Option<String>,
    #[serde(flatten)]
    pub standing: Standing,
    /// The server has said so. Until then all of it is a guess.
    #[serde(skip)]
    pub known: bool,
    #[serde(skip)]
    pub trouble: Option<Trouble>,
}

impl Me {
    pub fn name(&self) -> Option<&str> {
        self.user.as_ref().map(|u| u.username.as_str()).or(self.guest_name.as_deref())
    }

    pub fn signed_in(&self) -> bool {
        self.user.is_some()
    }
}

/// What somebody writes to sign in or up.
#[derive(Clone, Default, Serialize)]
pub struct Sign {
    pub username: String,
    pub password: String,
    /// To get back in without the password. Not asked for when signing in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

impl Desk {
    /// [`Desk::answer`] with a `serde_json::Value` says whether it worked. If so, [`Desk::me`] and
    /// everything else follows by itself.
    pub fn sign_in(&mut self, with: &Sign) -> Ticket {
        self.send::<serde_json::Value>(Method::Post, "/auth/login", with)
    }

    /// A guest keeps what they have.
    pub fn sign_up(&mut self, with: &Sign) -> Ticket {
        self.send::<serde_json::Value>(Method::Post, "/auth/register", with)
    }

    /// On this computer at once, whatever becomes of the word to the server.
    pub fn sign_out(&mut self) {
        self.send::<serde_json::Value>(Method::Post, "/auth/logout", &serde_json::json!({}));
        self.forget_us();
    }

    /// For somebody without an account who is about to own something. Not for a mere visit.
    pub fn be_guest(&mut self, name: &str) -> Ticket {
        self.send::<serde_json::Value>(Method::Post, "/auth/guest", &serde_json::json!({ "username": name }))
    }
}
