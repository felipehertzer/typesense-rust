//! v31 `test/tsconfig_test.cpp`, ported (see `src/lib.rs`): v31's `Config` is the Rust server's
//! (`ts_server::config::Config`), loaded from an environment of the test's own and a command line parsed as
//! `cmdline::parser` does.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use ts_server::config::Config;
use ts_v31_tests::*;

/// Where the `.ini` files the tests read are (`ROOT_DIR`: v31's checkout there, its copies here).
const ROOT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/");

thread_local! {
    /// The test's environment: `putenv` / `setenv` / `unsetenv` change it, `load_config_env` reads it. Each
    /// test runs on its own thread, so one test's variables do not reach another (in v31 they leak in gtest's
    /// order; no test depends on that).
    static ENV: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());
}

fn putenv(kv: impl AsRef<str>) {
    if let Some((k, v)) = kv.as_ref().split_once('=') {
        ENV.with(|e| e.borrow_mut().insert(k.to_string(), v.to_string()));
    }
}

fn setenv(k: impl AsRef<str>, v: impl AsRef<str>, _overwrite: i32) {
    ENV.with(|e| e.borrow_mut().insert(k.as_ref().to_string(), v.as_ref().to_string()));
}

fn unsetenv(k: impl AsRef<str>) {
    ENV.with(|e| e.borrow_mut().remove(k.as_ref()));
}

/// A `std::vector<std::string>` of literals and built strings.
macro_rules! svec {
    ($($x:expr),* $(,)?) => { vec![$(($x).to_string()),*] };
}

/// v31 `get_argv(args)`: the arguments and a trailing null (`argv.size() - 1` is the count).
fn get_argv(args: &[String]) -> Vec<String> {
    let mut v = args.to_vec();
    v.push(String::new());
    v
}

/// `cmdline::parser`: the arguments after the program name.
#[derive(Debug, Clone, Default)]
struct Parser {
    args: Vec<String>,
}

impl Parser {
    fn parse(&mut self, argc: usize, argv: &[String]) -> bool {
        self.args = argv.iter().take(argc).skip(1).cloned().collect();
        true
    }
}

/// v31 `init_cmdline_options`: the options are the server's own list.
fn init_cmdline_options(_options: &mut Parser, _argc: usize, _argv: &[String]) {}

/// v31 `Config` as the tests drive it: the first load error is kept for `is_valid` (v31 keeps
/// `config_file_validity` and reports it first).
struct ConfigImpl {
    c: Config,
    err: Option<String>,
}

impl ConfigImpl {
    fn new() -> Self {
        ConfigImpl { c: Config::defaults(), err: None }
    }
    fn keep(&mut self, r: Result<(), String>) {
        if let Err(e) = r {
            self.err.get_or_insert(e);
        }
    }
    fn load_config_env(&mut self) {
        let env = ENV.with(|e| e.borrow().clone());
        let r = self.c.load_env(|k| env.get(k).cloned());
        self.keep(r);
    }
    fn load_config_file(&mut self, options: &Parser) {
        let r = self.c.load_file(&options.args);
        self.keep(r);
    }
    fn load_config_cmd_args(&mut self, options: &Parser) {
        let r = self.c.load_cmd_args(&options.args);
        self.keep(r);
    }
    fn is_valid(&self) -> Op<bool> {
        match self.err.clone().map_or_else(|| self.c.validate(), Err) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(500, e),
        }
    }
    fn update_config(&mut self, v: Value) -> Op<bool> {
        match self.c.update_config(&v) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(400, e),
        }
    }
    fn set_api_key(&mut self, k: impl AsRef<str>) {
        let r = self.c.load_cmd_args(&[format!("--api-key={}", k.as_ref())]);
        self.keep(r);
    }
    fn set_data_dir(&mut self, d: impl AsRef<str>) {
        let r = self.c.load_cmd_args(&[format!("--data-dir={}", d.as_ref())]);
        self.keep(r);
    }
    fn get_api_key(&self) -> String {
        self.c.str("api-key").to_string()
    }
    fn get_data_dir(&self) -> String {
        self.c.str("data-dir").to_string()
    }
    fn get_log_dir(&self) -> String {
        self.c.str("log-dir").to_string()
    }
    fn get_api_address(&self) -> String {
        self.c.api_address().to_string()
    }
    fn get_http_client_ca_certificate(&self) -> String {
        self.c.str("http-client-ca-certificate").to_string()
    }
    fn get_api_port(&self) -> i64 {
        self.c.api_port()
    }
    fn get_enable_cors(&self) -> bool {
        self.c.bool("enable-cors")
    }
    /// v31 `cors_domains`: the server's reading of `cors-domains`.
    fn get_cors_domains(&self) -> BTreeSet<String> {
        ts_server::http::Cors::new(self.c.str("cors-domains")).domains().clone()
    }
    fn get_max_per_page(&self) -> i64 {
        self.c.int("max-per-page")
    }
    fn get_max_group_limit(&self) -> i64 {
        self.c.int("max-group-limit")
    }
    fn get_max_query_len(&self) -> u64 {
        self.c.u64("max-query-len")
    }
    fn get_write_priority_max_percentage(&self) -> i64 {
        self.c.int("write-priority-max-percentage")
    }
}

/// A file of the test's own (v31 writes it under `/tmp`).
fn test_file(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("ts-v31-tsconfig-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir.join(name).to_string_lossy().into_owned()
}

