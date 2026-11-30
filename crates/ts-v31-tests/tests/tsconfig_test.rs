//! v31 `test/tsconfig_test.cpp`, ported (see `src/lib.rs`): v31's `Config` is the Rust server's
//! (`ts_server::config::Config`), loaded from an environment of the test's own and a command line parsed as
//! `cmdline::parser` does.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    non_camel_case_types,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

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

#[test]
fn LoadCmdLineArguments() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();

    let mut args: Vec<String> = strs(&[
        "./typesense-server",
        "--data-dir=/tmp/data",
        "--api-key=abcd",
        "--listen-port=8080",
        "--max-per-page=250",
    ]);

    let mut argv = get_argv(&args);

    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    options.parse(argv.size() - 1, &argv);

    let mut config = ConfigImpl::new();
    config.load_config_cmd_args(&options);

    assert_eq!("abcd", config.get_api_key());
    assert_eq!(8080, config.get_api_port());
    assert_eq!("/tmp/data", config.get_data_dir());
    assert_eq!(true, config.get_enable_cors());
}

#[test]
fn LoadEnvVars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();
    putenv("TYPESENSE_DATA_DIR=/tmp/ts");
    putenv("TYPESENSE_LISTEN_PORT=9090");
    let mut config = ConfigImpl::new();
    config.load_config_env();

    assert_eq!("/tmp/ts", config.get_data_dir());
    assert_eq!(9090, config.get_api_port());
}

#[test]
fn BadConfigurationReturnsError() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut config1 = ConfigImpl::new();
    config1.set_api_key("abcd");
    let mut validation = config1.is_valid();

    assert_eq!(false, validation.ok());
    assert_eq!("Data directory is not specified.", validation.error());

    let mut config2 = ConfigImpl::new();
    config2.set_data_dir("/tmp/ts");
    validation = config2.is_valid();

    assert_eq!(false, validation.ok());
    assert_eq!("API key is not specified.", validation.error());
}

#[test]
fn LoadConfigFile() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();

    let mut args: Vec<String> =
        svec!["./typesense-server", format!("{}{}{}", "--config=", (ROOT_DIR).to_string(), "test/valid_config.ini")];
    let mut argv = get_argv(&args);
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    options.parse(argv.size() - 1, &argv);

    let mut config = ConfigImpl::new();
    config.load_config_file(&options);

    let mut validation = config.is_valid();
    assert_eq!(true, validation.ok());

    assert_eq!("/tmp/ts", config.get_data_dir());
    assert_eq!("1234", config.get_api_key());
    assert_eq!("/tmp/logs", config.get_log_dir());
    assert_eq!(9090, config.get_api_port());
    assert_eq!(true, config.get_enable_cors());
    assert_eq!("/tmp/ca.pem", config.get_http_client_ca_certificate());
    assert_eq!(100, config.get_max_query_len());
}

#[test]
fn LoadIncompleteConfigFile() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();

    let mut args: Vec<String> = svec![
        "./typesense-server",
        format!("{}{}{}", "--config=", (ROOT_DIR).to_string(), "test/valid_sparse_config.ini")
    ];
    let mut argv = get_argv(&args);
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    options.parse(argv.size() - 1, &argv);

    let mut config = ConfigImpl::new();

    let mut validation = config.is_valid();

    assert_eq!(false, validation.ok());
    assert_eq!("Data directory is not specified.", validation.error());
}

#[test]
fn LoadBadConfigFile() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();

    let mut args: Vec<String> =
        svec!["./typesense-server", format!("{}{}{}", "--config=", (ROOT_DIR).to_string(), "test/bad_config.ini")];
    let mut argv = get_argv(&args);
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    options.parse(argv.size() - 1, &argv);

    let mut config = ConfigImpl::new();
    config.load_config_file(&options);

    let mut validation = config.is_valid();
    assert_eq!(false, validation.ok());
    assert_eq!("Error parsing the configuration file.", validation.error());
}

#[test]
fn CmdLineArgsOverrideConfigFileAndEnvVars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();

    let mut args: Vec<String> = svec![
        "./typesense-server",
        "--data-dir=/tmp/data",
        "--api-key=abcd",
        "--listen-address=192.168.10.10",
        "--cors-domains=http://localhost:8108",
        "--max-per-page=250",
        format!("{}{}{}", "--config=", (ROOT_DIR).to_string(), "test/valid_sparse_config.ini")
    ];

    putenv("TYPESENSE_DATA_DIR=/tmp/ts");
    putenv("TYPESENSE_LOG_DIR=/tmp/ts_log");
    putenv("TYPESENSE_LISTEN_PORT=9090");
    putenv("TYPESENSE_LISTEN_ADDRESS=127.0.0.1");
    putenv("TYPESENSE_ENABLE_CORS=TRUE");
    putenv("TYPESENSE_CORS_DOMAINS=http://localhost:7108");

    let mut argv = get_argv(&args);
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    options.parse(argv.size() - 1, &argv);

    let mut config = ConfigImpl::new();
    config.load_config_env();
    config.load_config_file(&options);
    config.load_config_cmd_args(&options);

    assert_eq!("abcd", config.get_api_key());
    assert_eq!("/tmp/data", config.get_data_dir());
    assert_eq!("/tmp/ts_log", config.get_log_dir());
    assert_eq!(9090, config.get_api_port());
    assert_eq!(true, config.get_enable_cors());
    assert_eq!("192.168.10.10", config.get_api_address());
    assert_eq!("abcd", config.get_api_key()); // cli parameter curations file config
    assert_eq!(1 as usize, config.get_cors_domains().size()); // cli parameter curations file config
    assert_eq!("http://localhost:8108", *config.get_cors_domains().iter().next().unwrap());
    assert_eq!(250, config.get_max_per_page());
    assert_eq!(99, config.get_max_group_limit());
}

#[test]
fn CorsDefaults() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut options = Parser::default();

    let mut args: Vec<String> = svec![
        "./typesense-server",
        "--data-dir=/tmp/data",
        "--api-key=abcd",
        "--listen-address=192.168.10.10",
        "--max-per-page=250",
        format!("{}{}{}", "--config=", (ROOT_DIR).to_string(), "test/valid_sparse_config.ini")
    ];

    let mut argv = get_argv(&args);
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    options.parse(argv.size() - 1, &argv);

    let mut config = ConfigImpl::new();
    config.load_config_cmd_args(&options);

    assert_eq!(true, config.get_enable_cors());
    assert_eq!(0 as usize, config.get_cors_domains().size());

    unsetenv("TYPESENSE_ENABLE_CORS");
    unsetenv("TYPESENSE_CORS_DOMAINS");

    let mut config2 = ConfigImpl::new();
    config2.load_config_env();

    assert_eq!(true, config2.get_enable_cors());
    assert_eq!(0 as usize, config2.get_cors_domains().size());

    let mut config3 = ConfigImpl::new();
    config3.load_config_file(&options);

    assert_eq!(true, config3.get_enable_cors());
    assert_eq!(1 as usize, config3.get_cors_domains().size());
}

#[test]
fn MaxQueryLengthDefaultsAndPrecedence() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    unsetenv("TYPESENSE_MAX_QUERY_LEN");
    let mut config = ConfigImpl::new();
    config.load_config_env();
    assert_eq!(0, config.get_max_query_len());
    setenv("TYPESENSE_MAX_QUERY_LEN", "200", 1);
    config.load_config_env();
    assert_eq!(200, config.get_max_query_len());

    let mut args: Vec<String> = svec![
        "./typesense-server",
        "--data-dir=/tmp/ts",
        "--api-key=abcd",
        "--shutdown-delay-seconds=0",
        "--max-query-len=0",
        format!("{}{}{}", "--config=", ROOT_DIR, "test/valid_config.ini")
    ];
    let mut argv = get_argv(&args);
    let mut options = Parser::default();
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    assert!(options.parse(argv.size() - 1, &argv));
    config.load_config_file(&options);
    assert_eq!(100, config.get_max_query_len());
    config.load_config_cmd_args(&options);
    assert_eq!(0, config.get_max_query_len());
    assert!(config.is_valid().ok());

    // An absent higher-priority value must not replace the environment setting.
    args = svec![
        "./typesense-server",
        "--data-dir=/tmp/ts",
        "--api-key=abcd",
        "--shutdown-delay-seconds=0",
        format!("{}{}{}", "--config=", ROOT_DIR, "test/valid_sparse_config.ini")
    ];
    argv = get_argv(&args);
    let mut sparse_options = Parser::default();
    init_cmdline_options(&mut sparse_options, argv.size() - 1, &argv);
    assert!(sparse_options.parse(argv.size() - 1, &argv));
    config.load_config_env();
    config.load_config_file(&sparse_options);
    config.load_config_cmd_args(&sparse_options);
    assert_eq!(200, config.get_max_query_len());
}

#[test]
fn MaxQueryLengthRejectsMalformedEnvironmentAndCliValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    for value in ["", "-1", "+1", " 1", "1 ", "1.5", "1x", "18446744073709551616"] {
        setenv("TYPESENSE_MAX_QUERY_LEN", value, 1);
        let mut config = ConfigImpl::new();
        config.load_config_env();
        let mut validation = config.is_valid();
        assert!(!validation.ok());
        assert_eq!("Invalid value for `max-query-len`; expected a non-negative integer.", validation.error());

        let mut args: Vec<String> = svec![
            "./typesense-server",
            "--data-dir=/tmp/ts",
            "--api-key=abcd",
            "--shutdown-delay-seconds=0",
            format!("{}{}", "--max-query-len=", value)
        ];
        let mut argv = get_argv(&args);
        let mut options = Parser::default();
        init_cmdline_options(&mut options, argv.size() - 1, &argv);
        assert!(options.parse(argv.size() - 1, &argv));
        let mut cli_config = ConfigImpl::new();
        cli_config.load_config_cmd_args(&options);
        validation = cli_config.is_valid();
        assert!(!validation.ok());
        assert_eq!("Invalid value for `max-query-len`; expected a non-negative integer.", validation.error());
    }
}

#[test]
fn MaxQueryLengthValidOverrideAndUint64Boundary() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setenv("TYPESENSE_MAX_QUERY_LEN", "invalid", 1);
    let mut config = ConfigImpl::new();
    config.load_config_env();
    assert!(!config.is_valid().ok());
    let mut args: Vec<String> = svec![
        "./typesense-server",
        "--data-dir=/tmp/ts",
        "--api-key=abcd",
        "--shutdown-delay-seconds=0",
        "--max-query-len=18446744073709551615",
        format!("{}{}{}", "--config=", ROOT_DIR, "test/valid_config.ini")
    ];
    let mut argv = get_argv(&args);
    let mut options = Parser::default();
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    assert!(options.parse(argv.size() - 1, &argv));
    config.load_config_file(&options);
    assert!(config.is_valid().ok());
    assert_eq!(100, config.get_max_query_len());
    config.load_config_cmd_args(&options);
    assert!(config.is_valid().ok());
    assert_eq!(u64::MAX, config.get_max_query_len());
    // Unknown runtime settings are ignored by the existing update endpoint.
    assert!(config.update_config(json!({"max-query-len": 1})).ok());
    assert_eq!(u64::MAX, config.get_max_query_len());
}

#[test]
fn WritePriorityMaxPercentageOutsideZeroToHundredIsRejected() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut config = ConfigImpl::new();
    assert!(config.update_config(json!({"write-priority-max-percentage": 0})).ok());
    assert!(config.update_config(json!({"write-priority-max-percentage": 100})).ok());

    for value in [json!(-1), json!(101), json!(4294967297i64), json!(2.5), json!("25")].iter() {
        let mut update = config.update_config(json!({"write-priority-max-percentage": value}));
        assert!(!update.ok());
        assert_eq!(400, update.code());
        assert_eq!(
            "Configuration `write-priority-max-percentage` must be an integer between 0 and 100.",
            update.error()
        );
    }

    // Startup rejects the same values from the command line and the environment.
    let mut args: Vec<String> = strs(&[
        "./typesense-server",
        "--data-dir=/tmp/ts",
        "--api-key=abcd",
        "--shutdown-delay-seconds=0",
        "--write-priority-max-percentage=101",
    ]);
    let mut argv = get_argv(&args);
    let mut options = Parser::default();
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    assert!(options.parse(argv.size() - 1, &argv));
    let mut cli_config = ConfigImpl::new();
    cli_config.load_config_cmd_args(&options);
    let mut validation = cli_config.is_valid();
    assert!(!validation.ok());
    assert_eq!(
        "Invalid value for `write-priority-max-percentage`; expected an integer between 0 and 100.",
        validation.error()
    );

    for value in ["-1", "101", "abc", "2.5"] {
        setenv("TYPESENSE_WRITE_PRIORITY_MAX_PERCENTAGE", value, 1);
        let mut env_config = ConfigImpl::new();
        env_config.load_config_env();
        unsetenv("TYPESENSE_WRITE_PRIORITY_MAX_PERCENTAGE");
        validation = env_config.is_valid();
        assert!(!validation.ok());
        assert_eq!(
            "Invalid value for `write-priority-max-percentage`; expected an integer between 0 and 100.",
            validation.error()
        );
    }

    let mut ini_path = test_file("typesense_write_priority_config.ini");
    std::fs::write(&ini_path, "[server]\nwrite-priority-max-percentage = abc\n").unwrap();
    args = svec![
        "./typesense-server",
        "--data-dir=/tmp/ts",
        "--api-key=abcd",
        "--shutdown-delay-seconds=0",
        format!("{}{}", "--config=", ini_path)
    ];
    argv = get_argv(&args);
    let mut ini_options = Parser::default();
    init_cmdline_options(&mut ini_options, argv.size() - 1, &argv);
    assert!(ini_options.parse(argv.size() - 1, &argv));
    let mut ini_config = ConfigImpl::new();
    ini_config.load_config_file(&ini_options);
    validation = ini_config.is_valid();
    assert!(!validation.ok());
    assert_eq!(
        "Invalid value for `write-priority-max-percentage`; expected an integer between 0 and 100.",
        validation.error()
    );
}

#[test]
fn WritePriorityMaxPercentageDefaultsAndOverrides() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut config = ConfigImpl::new();
    assert_eq!(25, config.get_write_priority_max_percentage());

    setenv("TYPESENSE_WRITE_PRIORITY_MAX_PERCENTAGE", "10", 1);
    config.load_config_env();
    unsetenv("TYPESENSE_WRITE_PRIORITY_MAX_PERCENTAGE");
    assert_eq!(10, config.get_write_priority_max_percentage());

    let mut args: Vec<String> = svec![
        "./typesense-server",
        "--data-dir=/tmp/ts",
        "--api-key=abcd",
        "--shutdown-delay-seconds=0",
        "--write-priority-max-percentage=0",
        format!("{}{}{}", "--config=", ROOT_DIR, "test/valid_config.ini")
    ];
    let mut argv = get_argv(&args);
    let mut options = Parser::default();
    init_cmdline_options(&mut options, argv.size() - 1, &argv);
    assert!(options.parse(argv.size() - 1, &argv));
    config.load_config_file(&options);
    assert_eq!(40, config.get_write_priority_max_percentage());
    config.load_config_cmd_args(&options);
    assert_eq!(0, config.get_write_priority_max_percentage());

    assert!(config.update_config(json!({"write-priority-max-percentage": 60})).ok());
    assert_eq!(60, config.get_write_priority_max_percentage());
}
