//! Unit tests of the API in lib.rs, run with Luau embedded (`cargo test --lib --no-default-features`); kept out of
//! lib.rs so that coverage measures the module, not its tests. `neoc_module::module!` adds the declarations and
//! doc-example tests.
//!
//! Every test runs against `keyring-core`'s mock store, in memory: none reaches the credential store of whoever runs
//! it. The one that opens the platform's store runs only where that cannot find one (see
//! `the_platform_store_is_no_store_without_a_secret_service`), and none reads or writes a credential of it.

use std::sync::Arc;

use neoc_module::mlua::prelude::*;

use crate::api::{Error, MOCK, chosen_store, new_mock, platform_store, platform_store_in};

/// A Lua state as neoc sets one up, with `require` returning the module's table.
fn engine() -> Lua {
    let lua = neoc_module::testing::lua();
    let module = crate::keyring(&lua).unwrap();
    let require = lua
        .create_function(move |_, _: String| Ok(module.clone()))
        .unwrap();
    lua.globals().set("require", require).unwrap();
    lua
}

/// Run `script` in a new engine.
fn run<R: FromLuaMulti>(script: &str) -> R {
    engine()
        .load(script)
        .call(())
        .unwrap_or_else(|e| panic!("the script failed: {e}"))
}

#[test]
fn a_password_is_kept_replaced_and_deleted() {
    let (first, second, deleted, after): (String, String, bool, LuaValue) = run(r#"
        local entry = assert(require("keyring").mock():entry("example.com", "ada"))
        assert(entry:set_password("first") == true)
        local first = assert(entry:get_password())
        assert(entry:set_password("second"))
        local second = assert(entry:get_password())
        local deleted = assert(entry:delete_credential())
        return first, second, deleted, (entry:get_password())
        "#);
    assert_eq!(first, "first");
    assert_eq!(second, "second");
    assert!(deleted);
    assert!(after.is_nil());
}

#[test]
fn no_credential_is_an_answer_and_not_an_error() {
    let (password, password_err, secret, secret_err, deleted, delete_err): (
        LuaValue,
        LuaValue,
        LuaValue,
        LuaValue,
        bool,
        LuaValue,
    ) = run(r#"
        local entry = assert(require("keyring").mock():entry("example.com", "nobody"))
        local password, password_err = entry:get_password()
        local secret, secret_err = entry:get_secret()
        local deleted, delete_err = entry:delete_credential()
        return password, password_err, secret, secret_err, deleted, delete_err
        "#);
    assert!(password.is_nil() && password_err.is_nil());
    assert!(secret.is_nil() && secret_err.is_nil());
    assert!(!deleted, "there was nothing to delete");
    assert!(delete_err.is_nil());
}

#[test]
fn a_secret_is_the_bytes_that_were_stored() {
    // the engine outlives the string it returned
    let lua = engine();
    let (secret, kind, text): (LuaString, String, String) = lua
        .load(
            r#"
            local entry = assert(require("keyring").mock():entry("example.com", "key"))
            assert(entry:set_secret("\0\255binary\0") == true)
            local secret = assert(entry:get_secret())
            local password, err = entry:get_password()
            assert(password == nil)
            return secret, err.kind, tostring(err)
            "#,
        )
        .call(())
        .expect("the script");
    assert_eq!(&*secret.as_bytes(), b"\0\xffbinary\0");
    assert_eq!(kind, "bad_encoding");
    assert!(
        text.starts_with("keyring.Entry:get_password: bad_encoding: "),
        "{text}"
    );
    assert!(!text.contains("binary"), "the secret is in the error");
}

#[test]
fn a_secret_may_be_a_buffer() {
    // the engine outlives the string it returned
    let lua = engine();
    let secret: LuaString = lua
        .load(
            r#"
            local entry = assert(require("keyring").mock():entry("example.com", "buffer"))
            assert(entry:set_secret(buffer.fromstring("raw\0bytes")))
            return assert(entry:get_secret())
            "#,
        )
        .call(())
        .expect("the script");
    assert_eq!(&*secret.as_bytes(), b"raw\0bytes");
}

#[test]
fn two_entries_of_one_name_are_one_credential_and_stores_are_apart() {
    let (through_other, in_other_store): (String, LuaValue) = run(r#"
        local keyring = require("keyring")
        local store = keyring.mock()
        assert(assert(store:entry("example.com", "ada")):set_password("shared"))
        local through_other = assert(assert(store:entry("example.com", "ada")):get_password())
        local elsewhere = assert(keyring.mock():entry("example.com", "ada"))
        return through_other, (elsewhere:get_password())
        "#);
    assert_eq!(through_other, "shared");
    assert!(in_other_store.is_nil(), "a mock store is its own");
}

#[test]
fn an_entry_says_what_it_was_made_from() {
    let (service, user): (String, String) = run(
        r#"return assert(require("keyring").mock():entry("example.com", "ada")):get_specifiers()"#,
    );
    assert_eq!((service.as_str(), user.as_str()), ("example.com", "ada"));
}

#[test]
fn search_returns_the_entries_that_match() {
    let (all, of_ada, password): (usize, usize, String) = run(r#"
        local store = require("keyring").mock()
        assert(assert(store:entry("example.com", "ada")):set_password("a"))
        assert(assert(store:entry("example.com", "grace")):set_password("g"))
        assert(assert(store:entry("other.org", "ada")):set_password("o"))
        local all = assert(store:search())
        local of_ada = assert(store:search({ service = "example", user = "ada" }))
        return #all, #of_ada, assert(of_ada[1]:get_password())
        "#);
    assert_eq!(all, 3);
    assert_eq!(of_ada, 1);
    assert_eq!(password, "a");
}

#[test]
fn an_argument_that_is_not_text_is_refused_before_the_store() {
    let (service, password, spec): (String, String, String) = run(r#"
        local keyring = require("keyring")
        local store = keyring.mock()
        local entry = assert(store:entry("example.com", "ada"))
        local ok_service, service = pcall(store.entry, store, "\255", "ada")
        local ok_password, password = pcall(entry.set_password, entry, "\255")
        local ok_spec, spec = pcall(store.search, store, { service = 1 })
        assert(not ok_service and not ok_password and not ok_spec)
        -- nothing was stored
        assert(entry:get_password() == nil)
        return tostring(service), tostring(password), tostring(spec)
        "#);
    assert!(
        service.contains("keyring.Store:entry: argument #1 'service': expected UTF-8 text"),
        "{service}"
    );
    assert!(
        password
            .contains("keyring.Entry:set_password: argument #1 'password': expected UTF-8 text"),
        "{password}"
    );
    assert!(
        spec.contains("keyring.Store:search: argument #1 'spec'"),
        "{spec}"
    );
}

#[test]
fn a_store_error_maps_to_its_kind() {
    use keyring_core::Error as Store;
    assert!(matches!(
        Error::from(Store::Invalid("service".into(), "is empty".into())),
        Error::InvalidInput { .. }
    ));
    assert!(matches!(
        Error::from(Store::TooLong("user".into(), 255)),
        Error::InvalidInput { .. }
    ));
    assert!(matches!(
        Error::from(Store::NoDefaultStore),
        Error::NoStore { .. }
    ));
    assert!(matches!(
        Error::from(Store::NoStorageAccess("locked".into())),
        Error::NoAccess { .. }
    ));
    assert!(matches!(Error::from(Store::NoEntry), Error::NotFound));
    assert!(matches!(
        Error::from(Store::Ambiguous(Vec::new())),
        Error::Ambiguous { matches: 0 }
    ));
    assert!(matches!(
        Error::from(Store::BadStoreFormat("truncated".into())),
        Error::BadData { .. }
    ));
    assert!(matches!(
        Error::from(Store::NotSupportedByStore("no search".into())),
        Error::Unsupported { .. }
    ));
    assert!(matches!(
        Error::from(Store::PlatformFailure("-25300".into())),
        Error::Platform { .. }
    ));
    assert!(matches!(
        Error::from(Store::NoStorageAccess("denied".into())),
        Error::NoAccess { reason } if reason == "denied"
    ));
}

#[test]
fn every_kind_is_snake_case_and_declared() {
    let declared = mlua_ir_gen_file();
    let errors = [
        Error::InvalidInput {
            reason: String::new(),
        },
        Error::NoStore {
            reason: String::new(),
        },
        Error::NoAccess {
            reason: String::new(),
        },
        Error::NotFound,
        Error::Ambiguous { matches: 2 },
        Error::BadEncoding,
        Error::BadData {
            reason: String::new(),
        },
        Error::Unsupported {
            reason: String::new(),
        },
        Error::Platform {
            reason: String::new(),
        },
        Error::Other {
            reason: String::new(),
        },
    ];
    let kinds: Vec<String> = errors
        .iter()
        .map(|error| {
            serde_json::to_value(error).unwrap()["kind"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "invalid_input",
            "no_store",
            "no_access",
            "not_found",
            "ambiguous",
            "bad_encoding",
            "bad_data",
            "unsupported",
            "platform",
            "other"
        ]
    );
    let line = declared
        .lines()
        .find(|line| line.starts_with("export type keyring_ErrorKind ="))
        .expect("the kinds");
    for kind in &kinds {
        assert!(
            line.contains(&format!("\"{kind}\"")),
            "`{kind}` is not declared: {line}"
        );
    }
}

/// The declarations the schema generates, as `types/keyring.d.luau` holds them.
fn mlua_ir_gen_file() -> String {
    neoc_module::testing::declarations(&crate::schema())
}

#[test]
fn an_error_says_what_a_script_reads() {
    let (kind, message, op): (String, String, String) = run(r#"
        local entry = assert(require("keyring").mock():entry("example.com", "ada"))
        assert(entry:set_secret("\255"))
        local password, err = entry:get_password()
        assert(password == nil)
        return err.kind, err.message, err.op
        "#);
    assert_eq!(kind, "bad_encoding");
    assert_eq!(
        message,
        "the secret is not UTF-8 text: read it with `get_secret`"
    );
    assert_eq!(op, "keyring.Entry:get_password");
    assert_eq!(
        Error::Ambiguous { matches: 3 }.to_string(),
        "3 credentials in the store match this service and user"
    );
    assert_eq!(
        Error::NotFound.to_string(),
        "the credential is no longer in the store"
    );
    assert_eq!(
        Error::NoAccess {
            reason: "locked".into()
        }
        .to_string(),
        "the credential store would not give access: locked"
    );
    assert_eq!(
        Error::from(keyring_core::Error::TooLong("user".into(), 255)).to_string(),
        "`user` is longer than the 255 characters this store keeps"
    );
}

#[test]
fn a_secret_that_came_with_an_error_is_not_in_the_error() {
    let secret = b"hunter2-not-utf8-\xff".to_vec();
    let not_text = Error::from(keyring_core::Error::BadEncoding(secret.clone()));
    assert!(matches!(not_text, Error::BadEncoding));
    assert!(!not_text.to_string().contains("hunter2"));
    assert!(
        !serde_json::to_string(&not_text)
            .unwrap()
            .contains("hunter2")
    );

    let malformed = Error::from(keyring_core::Error::BadDataFormat(
        secret,
        "bad padding".into(),
    ));
    assert!(matches!(malformed, Error::BadData { .. }));
    assert!(!malformed.to_string().contains("hunter2"));
    assert!(
        !serde_json::to_string(&malformed)
            .unwrap()
            .contains("hunter2")
    );
    assert!(malformed.to_string().contains("bad padding"));
}

#[test]
fn the_environment_chooses_the_process_mock_and_refuses_anything_else() {
    let first = chosen_store(Some(MOCK)).expect("a mock store");
    let again = chosen_store(Some(MOCK)).expect("a mock store");
    assert!(
        Arc::ptr_eq(&first.inner, &again.inner),
        "one mock store for the process"
    );
    assert_eq!(
        first.inner.vendor(),
        new_mock().expect("mock").inner.vendor()
    );
    assert!(
        !Arc::ptr_eq(&first.inner, &new_mock().expect("mock").inner),
        "`mock()` is a store of its own"
    );

    let refused = chosen_store(Some("memory")).err().expect("an error");
    assert!(matches!(refused, Error::InvalidInput { .. }));
    assert_eq!(
        refused.to_string(),
        "NEOC_KEYRING is `memory`: the one value it takes is `mock`"
    );
}

#[test]
fn the_platform_store_is_what_the_keyring_crate_opened() {
    // The status and the default store are the crate's own, given here by hand: nothing reaches a platform store.
    let opened = platform_store_in(&Ok(()), || new_mock().ok().map(|store| store.inner))
        .expect("a store, when the crate opened one");
    assert_eq!(opened.inner.vendor(), new_mock().unwrap().inner.vendor());

    let none_set = platform_store_in(&Ok(()), || None).err().expect("an error");
    assert!(matches!(none_set, Error::NoStore { .. }));

    let refused = platform_store_in(&Err(keyring_core::Error::NoDefaultStore), || None)
        .err()
        .expect("an error");
    assert!(
        matches!(&refused, Error::NoStore { reason } if reason.starts_with("this machine has no credential store that can be used: ")),
        "{refused}"
    );
}

/// Opening the platform's store, on a machine that cannot have one: Linux with no session bus for the Secret Service
/// (the neoc module kit's container is one). Elsewhere, or where a session bus is reachable, the call would find a
/// person's real store, so the test does not make it. It reads and writes no credential in any case.
#[test]
fn the_platform_store_is_no_store_without_a_secret_service() {
    let without_bus = cfg!(target_os = "linux")
        && std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none()
        && std::env::var_os("XDG_RUNTIME_DIR").is_none();
    if !without_bus {
        eprintln!("skipped: a platform store may be reachable here");
        return;
    }
    let refused = platform_store().err().expect("no Secret Service here");
    assert!(matches!(refused, Error::NoStore { .. }), "{refused}");
}
