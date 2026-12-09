//! `require("@keyring")`: the operating system's credential store as a native neoc module. It is the linked
//! `vnd:keyring` module (the `_legacy` crate, in git history) on the same crates (`keyring` and `keyring-core`), with
//! the same functions, objects, typed errors and the same `NEOC_KEYRING=mock` switch.
//!
//! ```lua
//! local keyring = require("@keyring")
//!
//! local store = assert(keyring.store())
//! local entry = assert(store:entry("example.com", "ada"))
//! assert(entry:set_password("correct horse battery staple"))
//! print(entry:get_password())        --> correct horse battery staple
//! assert(entry:delete_credential())
//! print(entry:get_password())        --> nil nil
//! ```
//!
//! Which store: `store()` is the platform's own, chosen by the `keyring` crate: Keychain Services on macOS (the
//! login keychain), the Credential Manager on Windows, the Secret Service on Linux and the other Unixes (GNOME
//! Keyring, KWallet). A machine without one (a headless Linux box with no Secret Service) answers `no_store`.
//! `mock()` is `keyring-core`'s mock store: in memory, gone with the process, for tests. With `NEOC_KEYRING=mock`
//! in the environment `store()` is one mock store shared by the whole process, so a program can be run without it
//! touching the real store.
//!
//! Entries: a credential is named by a `service` and a `user`, both text. `Store:entry` makes an `Entry` for that
//! pair and touches nothing: the credential need not exist. Its secret is text (`get_password`, `set_password`) or
//! bytes (`get_secret`, `set_secret`). Reading a credential that is not there is `(nil, nil)`, and deleting one is
//! `false`: neither is an error.
//!
//! Errors: a call returns `(value, nil)` or `(nil, err)`, where `err.kind` is stable and `err.message` is the
//! store's own wording where it answered (for a log; it differs between platforms and versions). No error holds a
//! secret: the bytes a store hands back with an error are dropped.
//!
//! **What differs from the linked module.** A native module cannot yield, so every call that reaches the store
//! **blocks the script until the store answers**: the platform may ask the person (macOS shows a dialog before it
//! hands a credential made by another program to this one) and the call takes as long as they do. Other coroutines
//! of the same script do not run meanwhile. The linked module ran each call on a blocking pool and let other
//! coroutines run; the calls, their results and their errors are otherwise the same. The module has no runtime, thread
//! or background task of its own: a store, an entry and a call hold nothing but what the `keyring` crate keeps for the
//! platform (the Secret Service connection on Linux), which lives as long as the process.
//!
//! What reaching the store means: a native module has the process's full power, so it is granted by its library name
//! (`--allow keyring`, or `{ "allow": ["keyring"] }` in `neoc.json`), and a script that holds the grant reads and
//! replaces any credential the platform lets this process have, which on most machines is every credential of the
//! user it runs as. Nothing here narrows that, as nothing narrows `@lute/fs`: a script that is given this module is
//! trusted with the user's secrets. Give it to the apps that need it, and no others.
//!
//! The API's rules:
//! - A failure is the typed `Error` (`invalid_input`, `no_store`, `no_access`, `not_found`, `ambiguous`,
//!   `bad_encoding`, `bad_data`, `unsupported`, `platform`, `other`): a script reads `err.kind` and `err.message`.
//!   `ambiguous` says how many `matches`.
//! - A service, a user or a password that is not UTF-8 text, and a `spec` that is not text under text, are refused as
//!   arguments.
//! - `set_password` and `set_secret` answer `true`; `mock()` raises the typed error in the (unseen) case that the mock
//!   store cannot be made.

// What mlua-ir's macros imply for the module below: a script's value is read before the call, so a function takes it
// owned (`needless_pass_by_value`); a module is named after what it exposes (`module_inception`).
#![allow(clippy::needless_pass_by_value, clippy::module_inception)]

use neoc_module::mlua_ir;

/// The operating system's credential store for neoc, over the `keyring` and `keyring-core` crates.
#[mlua_ir::module("keyring")]
mod api {
    use std::collections::HashMap;
    use std::sync::{Arc, OnceLock};

    use super::mlua_ir;
    use keyring_core::{CredentialStore, Entry as Credential};
    use mlua_ir::{Bytes, LuaError, Object, Raise};
    use serde::Serialize;

    /// The environment variable that makes `store()` a mock store ([`MOCK`] is its one value).
    const CHOICE: &str = "NEOC_KEYRING";
    pub(super) const MOCK: &str = "mock";

    /// Why a call on the credential store failed. No field holds a secret.
    #[derive(Debug, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum Error {
        /// The store refused an argument: a service or user it does not accept, a value longer than it keeps.
        #[error("{reason}")]
        InvalidInput {
            /// What was refused, and why.
            reason: String,
        },
        /// This machine has no credential store that can be used: the platform has none, or it could not be
        /// opened (a Linux machine with no Secret Service running, say).
        #[error("{reason}")]
        NoStore {
            /// Why there is none.
            reason: String,
        },
        /// The store is there and would not give access: it is locked, or the person refused.
        #[error("the credential store would not give access: {reason}")]
        NoAccess {
            /// What the store said.
            reason: String,
        },
        /// The credential an entry stands for is gone. Only an entry that `search` returned says this (it is one
        /// credential): for an entry made from a service and a user, "no credential" is an answer, not an error.
        #[error("the credential is no longer in the store")]
        NotFound,
        /// More than one credential in the store matches the entry's service and user.
        #[error("{matches} credentials in the store match this service and user")]
        Ambiguous {
            /// How many match.
            matches: u32,
        },
        /// The credential's secret is not UTF-8 text: read it with `get_secret`.
        #[error("the secret is not UTF-8 text: read it with `get_secret`")]
        BadEncoding,
        /// What the store holds could not be read: the secret, or the store itself, is not in the store's format.
        #[error("{reason}")]
        BadData {
            /// What could not be read, and why.
            reason: String,
        },
        /// The store does not do what was asked (`search`, on a store that has none).
        #[error("{reason}")]
        Unsupported {
            /// What the store said.
            reason: String,
        },
        /// The platform's store failed.
        #[error("{reason}")]
        Platform {
            /// The platform's own words.
            reason: String,
        },
        /// Anything else, reported and never hidden.
        #[error("{reason}")]
        Other {
            /// What went wrong.
            reason: String,
        },
    }

    impl Error {
        /// The platform's store could not be opened, and why.
        pub(super) fn no_store(why: &keyring_core::Error) -> Self {
            Error::NoStore {
                reason: format!("this machine has no credential store that can be used: {why}"),
            }
        }
    }

    impl From<keyring_core::Error> for Error {
        fn from(error: keyring_core::Error) -> Self {
            use keyring_core::Error as Store;
            match error {
                Store::Invalid(what, why) => Error::InvalidInput {
                    reason: format!("`{what}` {why}"),
                },
                Store::TooLong(what, limit) => Error::InvalidInput {
                    reason: format!(
                        "`{what}` is longer than the {limit} characters this store keeps"
                    ),
                },
                Store::NoDefaultStore => Error::NoStore {
                    reason: "this machine has no credential store that can be used".to_owned(),
                },
                Store::NoStorageAccess(why) => Error::NoAccess {
                    reason: why.to_string(),
                },
                Store::NoEntry => Error::NotFound,
                // the entries are left out: their `Debug` is the store's, and names what the script already knows
                Store::Ambiguous(matches) => Error::Ambiguous {
                    matches: u32::try_from(matches.len()).unwrap_or(u32::MAX),
                },
                // the bytes that came with these two are the secret: dropped
                Store::BadEncoding(_) => Error::BadEncoding,
                Store::BadDataFormat(_, why) => Error::BadData {
                    reason: format!("the secret is not in the store's format: {why}"),
                },
                Store::BadStoreFormat(why) => Error::BadData {
                    reason: format!("the credential store could not be read: {why}"),
                },
                Store::NotSupportedByStore(why) => Error::Unsupported { reason: why },
                Store::PlatformFailure(why) => Error::Platform {
                    reason: why.to_string(),
                },
                other => Error::Other {
                    reason: other.to_string(),
                },
            }
        }
    }

    /// A credential store: the platform's, or a mock.
    #[derive(Clone, Object)]
    pub struct Store {
        pub(super) inner: Arc<CredentialStore>,
    }

    /// A credential's name in a store (or, from `search`, one credential of it).
    #[derive(Clone, Object)]
    pub struct Entry {
        inner: Arc<Credential>,
    }

    /// The store `store()` hands out for a value of [`CHOICE`] (`None` when it is not set): the platform's, or
    /// the process's mock when the environment asks for one.
    pub(super) fn chosen_store(choice: Option<&str>) -> Result<Store, Error> {
        match choice {
            None | Some("") => platform_store(),
            Some(MOCK) => process_mock(),
            Some(other) => Err(Error::InvalidInput {
                reason: format!("{CHOICE} is `{other}`: the one value it takes is `{MOCK}`"),
            }),
        }
    }

    /// The platform's store. The `keyring` crate opens it once per process and keeps the outcome, so a machine
    /// whose store could not be opened (no Secret Service was running) says so until the process is restarted.
    pub(super) fn platform_store() -> Result<Store, Error> {
        platform_store_in(
            platform::Entry::store_status(),
            keyring_core::get_default_store,
        )
    }

    /// What the `keyring` crate said about opening the platform's store (`status`), and the store it set as
    /// `keyring-core`'s default (`default`).
    pub(super) fn platform_store_in(
        status: &keyring_core::Result<()>,
        default: fn() -> Option<Arc<CredentialStore>>,
    ) -> Result<Store, Error> {
        match status {
            // the crate sets the store it opened as `keyring-core`'s default; nothing here sets another
            Ok(()) => default()
                .map(|inner| Store { inner })
                .ok_or_else(|| Error::from(keyring_core::Error::NoDefaultStore)),
            Err(why) => Err(Error::no_store(why)),
        }
    }

    /// The one mock store `NEOC_KEYRING=mock` gives every script of the process.
    fn process_mock() -> Result<Store, Error> {
        static SHARED: OnceLock<Store> = OnceLock::new();
        if let Some(store) = SHARED.get() {
            return Ok(store.clone());
        }
        let made = new_mock()?;
        Ok(SHARED.get_or_init(|| made).clone())
    }

    pub(super) fn new_mock() -> Result<Store, Error> {
        let inner: Arc<CredentialStore> = keyring_core::mock::Store::new()?;
        Ok(Store { inner })
    }

    /// A read for which "the store has no such credential" is the answer `nil`.
    fn found<R>(read: Result<R, keyring_core::Error>) -> Result<Option<R>, Error> {
        match read {
            Ok(value) => Ok(Some(value)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// The operating system's credential store: Keychain Services on macOS (the login keychain), the Credential
    /// Manager on Windows, the Secret Service on Linux and the other Unixes. A machine that has none, or whose
    /// store cannot be opened, is `no_store`. With `NEOC_KEYRING=mock` in the environment it is a mock store
    /// instead, one for the whole process (see `mock`); any other value of it is `invalid_input`. A script given
    /// this module is trusted with the secrets of the user it runs as. The call blocks the script until the store
    /// is open.
    ///
    /// ```luau
    /// -- The platform's store is the user's own, so this example only checks that the function is there: a script
    /// -- calls `keyring.store()` for the real store, and `keyring.mock()` (below) for one that is in memory.
    /// assert(typeof(keyring.store) == "function")
    /// ```
    pub fn store() -> Result<Store, Error> {
        chosen_store(std::env::var(CHOICE).ok().as_deref())
    }

    /// A new mock store, for tests: in memory, its own, and gone with the process. It takes any service and
    /// user, and `search` matches `service` and `user` as substrings.
    ///
    /// ```luau
    /// local entry = assert(keyring.mock():entry("example.com", "ada"))
    /// assert(entry:set_password("secret"))
    /// assert(entry:get_password() == "secret")
    /// assert(entry:delete_credential() == true)
    /// assert(entry:get_password() == nil)
    /// ```
    pub fn mock() -> Result<Store, Raise<Error>> {
        new_mock().map_err(Raise)
    }

    #[mlua_ir::object]
    impl Store {
        /// The entry for a service and a user in this store. Nothing is read or written: the credential need not
        /// exist. What a store accepts as a service or a user is its own (`invalid_input`).
        pub fn entry(&self, service: String, user: String) -> Result<Entry, Error> {
            Ok(Entry {
                inner: Arc::new(Credential::new_in_store(&self.inner, &service, &user)?),
            })
        }

        /// The entries of the credentials that match `spec`, whose keys are the store's own: macOS takes
        /// `service` and `user` (exact, and every generic password of the login keychain without them), the
        /// Secret Service takes any attribute (`service`, `username`, ...), a mock store matches `service` and
        /// `user` as substrings. A store with no search (the Windows Credential Manager) is `unsupported`. On the
        /// Secret Service a search may ask the person to unlock, and the call waits for them.
        pub fn search(&self, spec: Option<HashMap<String, String>>) -> Result<Vec<Entry>, Error> {
            let spec = spec.unwrap_or_default();
            let spec: HashMap<&str, &str> = spec
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect();
            let entries = Credential::search_in_store(&self.inner, &spec)?;
            Ok(entries
                .into_iter()
                .map(|entry| Entry {
                    inner: Arc::new(entry),
                })
                .collect())
        }
    }

    #[mlua_ir::object]
    impl Entry {
        /// The credential's secret as text, or `(nil, nil)` when the store has no such credential. A secret that
        /// is not UTF-8 is `bad_encoding` (read it with `get_secret`). The platform may ask the person first, and
        /// the call waits for them.
        pub fn get_password(&self) -> Result<Option<String>, Error> {
            found(self.inner.get_password())
        }

        /// Store text as the credential's secret: the credential is made, or its secret replaced.
        pub fn set_password(&self, password: String) -> Result<(), Error> {
            Ok(self.inner.set_password(&password)?)
        }

        /// The credential's secret as the bytes the store holds (a string of bytes), or `(nil, nil)` when the
        /// store has no such credential.
        pub fn get_secret(&self) -> Result<Option<Bytes>, Error> {
            found(self.inner.get_secret().map(Bytes))
        }

        /// Store bytes (a string of bytes) as the credential's secret: the credential is made, or its secret
        /// replaced.
        pub fn set_secret(&self, secret: Bytes) -> Result<(), Error> {
            Ok(self.inner.set_secret(&secret.0)?)
        }

        /// Delete the credential from the store: `true`, or `false` when the store had no such credential.
        pub fn delete_credential(&self) -> Result<bool, Error> {
            match self.inner.delete_credential() {
                Ok(()) => Ok(true),
                Err(keyring_core::Error::NoEntry) => Ok(false),
                Err(e) => Err(e.into()),
            }
        }

        /// The service and the user this entry was made from, or `nil, nil` for an entry from `search` whose
        /// store does not say.
        pub fn get_specifiers(&self) -> (Option<String>, Option<String>) {
            self.inner.get_specifiers().unzip()
        }
    }
}

neoc_module::module!(keyring, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
