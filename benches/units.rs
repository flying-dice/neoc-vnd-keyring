//! Unit benches: instructions per call of the module's own functions, counted by callgrind (gungraun), with Luau
//! embedded. Deterministic, so a change of 1% shows. The neoc module kit runs them (`kit units`, and
//! `-- --save-baseline=NAME` / `-- --baseline=NAME` to compare).
//!
//! The credentials are bench/workloads.lua's, the ones the kit's bench seeds a `mock()` store with: every call is on
//! an in-memory store, never a person's. Each bench builds its Lua state and store in a setup that is not counted,
//! and returns the state, so that dropping it is not counted either.

use std::hint::black_box;

use gungraun::prelude::*;
use keyring_core::Entry;
use neoc_module::mlua::prelude::*;

/// What a bench calls: its Lua state, a function of the module or of its objects, and the arguments.
type Call<A> = (Lua, LuaFunction, A);

/// A Lua state as neoc sets one up, the module's table in it, and bench/workloads.lua's table.
fn module() -> (Lua, LuaTable, LuaTable) {
    let lua = neoc_module::testing::lua();
    let exports = keyring::keyring(&lua).unwrap();
    let workloads: LuaTable = lua
        .load(include_str!("../bench/workloads.lua"))
        .eval()
        .expect("workloads.lua runs");
    (lua, exports, workloads)
}

/// A `mock()` store seeded as bench.lua seeds it: the credential the calls use (text and bytes) and `crowd` others.
/// Returns the state, the workloads, the store and the entry.
fn seeded() -> (Lua, LuaTable, LuaAnyUserData, LuaAnyUserData) {
    let (lua, exports, workloads) = module();
    let store: LuaAnyUserData = exports
        .get::<LuaFunction>("mock")
        .unwrap()
        .call(())
        .unwrap();
    let service: String = workloads.get("service").unwrap();
    let entry: LuaAnyUserData = store
        .call_method(
            "entry",
            (service.clone(), workloads.get::<String>("user").unwrap()),
        )
        .unwrap();
    let _: bool = entry
        .call_method("set_password", workloads.get::<String>("password").unwrap())
        .unwrap();
    let _: bool = entry
        .call_method("set_secret", workloads.get::<LuaString>("secret").unwrap())
        .unwrap();
    let crowd: usize = workloads.get("crowd").unwrap();
    let name: LuaFunction = workloads.get("name").unwrap();
    for i in 1..=crowd {
        let other: LuaAnyUserData = store
            .call_method("entry", (service.clone(), name.call::<String>(i).unwrap()))
            .unwrap();
        let _: bool = other.call_method("set_password", "x").unwrap();
    }
    (lua, workloads, store, entry)
}

fn method(object: &LuaAnyUserData, name: &str) -> LuaFunction {
    object.get(name).unwrap()
}

fn making_a_store() -> Call<()> {
    let (lua, exports, _workloads) = module();
    (lua, exports.get("mock").unwrap(), ())
}

fn making_an_entry() -> Call<(LuaAnyUserData, String, String)> {
    let (lua, workloads, store, _entry) = seeded();
    let (service, user) = (
        workloads.get("service").unwrap(),
        workloads.get("user").unwrap(),
    );
    (lua, method(&store, "entry"), (store, service, user))
}

fn reading_a_password() -> Call<LuaAnyUserData> {
    let (lua, _workloads, _store, entry) = seeded();
    (lua, method(&entry, "get_password"), entry)
}

fn setting_a_password() -> Call<(LuaAnyUserData, String)> {
    let (lua, workloads, _store, entry) = seeded();
    let password = workloads.get("password").unwrap();
    (lua, method(&entry, "set_password"), (entry, password))
}

fn reading_a_secret() -> Call<LuaAnyUserData> {
    let (lua, _workloads, _store, entry) = seeded();
    (lua, method(&entry, "get_secret"), entry)
}

fn setting_a_secret() -> Call<(LuaAnyUserData, LuaString)> {
    let (lua, workloads, _store, entry) = seeded();
    let secret = workloads.get("secret").unwrap();
    (lua, method(&entry, "set_secret"), (entry, secret))
}

fn searching(narrowed: bool) -> Call<(LuaAnyUserData, LuaValue)> {
    let (lua, workloads, store, _entry) = seeded();
    let spec = if narrowed {
        let spec = lua.create_table().unwrap();
        spec.set("service", workloads.get::<String>("service").unwrap())
            .unwrap();
        spec.set("user", workloads.get::<String>("user").unwrap())
            .unwrap();
        LuaValue::Table(spec)
    } else {
        LuaValue::Nil
    };
    (lua, method(&store, "search"), (store, spec))
}

/// One counted call: the result goes back out with the state, so that dropping neither is counted.
fn counted<A: IntoLuaMulti>((lua, function, args): Call<A>) -> (Lua, LuaFunction, LuaMultiValue) {
    let results: LuaMultiValue = black_box(&function).call(black_box(args)).unwrap();
    (lua, function, results)
}

// mock: a new in-memory store.
#[library_benchmark]
#[bench::new(setup = making_a_store)]
fn mock(call: Call<()>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

// Store:entry: an entry for a service and a user; nothing is read or written.
#[library_benchmark]
#[bench::one(setup = making_an_entry)]
fn entry(call: Call<(LuaAnyUserData, String, String)>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

// Entry:get_password: a text secret read back.
#[library_benchmark]
#[bench::one(setup = reading_a_password)]
fn get_password(call: Call<LuaAnyUserData>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

// Entry:set_password: a text secret replaced.
#[library_benchmark]
#[bench::one(setup = setting_a_password)]
fn set_password(call: Call<(LuaAnyUserData, String)>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

// Entry:get_secret: a secret of bytes read back.
#[library_benchmark]
#[bench::one(setup = reading_a_secret)]
fn get_secret(call: Call<LuaAnyUserData>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

// Entry:set_secret: a secret of bytes replaced.
#[library_benchmark]
#[bench::one(setup = setting_a_secret)]
fn set_secret(call: Call<(LuaAnyUserData, LuaString)>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

// Store:search: every credential of a store of 201, and the one of a service and user.
#[library_benchmark]
#[bench::all(args = (false), setup = searching)]
#[bench::one(args = (true), setup = searching)]
fn search(call: Call<(LuaAnyUserData, LuaValue)>) -> (Lua, LuaFunction, LuaMultiValue) {
    counted(call)
}

/// The mock store alone, with its one credential and no Lua around it.
fn floor() -> Entry {
    let store: std::sync::Arc<keyring_core::CredentialStore> =
        keyring_core::mock::Store::new().unwrap();
    let entry = Entry::new_in_store(&store, "example.com", "ada").unwrap();
    entry.set_password("correct horse battery staple").unwrap();
    entry
}

// keyring-core's mock store alone, reading a password: the floor `get_password` can approach.
#[library_benchmark]
#[bench::floor(setup = floor)]
fn floor_get_password(entry: Entry) -> (Entry, String) {
    let password = black_box(&entry).get_password().unwrap();
    (entry, password)
}

library_benchmark_group!(
    name = units,
    benchmarks = [
        mock,
        entry,
        get_password,
        set_password,
        get_secret,
        set_secret,
        search,
        floor_get_password
    ]
);
main!(library_benchmark_groups = units);
