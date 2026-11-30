"""Hand edits of the raft_server_test draft: every test ported by hand over `ts_cluster` (the batched indexer's
state restores are n/a, see not_applicable.tsv)."""
EDITS = []

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

_port("DecompressesHighlyCompressibleGzipAcrossChunks", r'''
    let payload = vec![b'a'; 1024 * 1024];
    let compressed = gzip_compress(&payload);
    let mut req = GzipStream::default();
    let mut result = req.push(&compressed[..compressed.len() / 2], false).unwrap();
    result.extend(req.push(&compressed[compressed.len() / 2..], true).unwrap());
    assert_eq!(payload, result);
''')

_port("RejectsTruncatedGzipStreamWhenLastChunkCarriesRemainingBytes", r'''
    let compressed = gzip_compress(&vec![b'a'; 1024 * 1024]);
    // drop the 8-byte gzip trailer (CRC32 + ISIZE), so the stream never reaches its end
    let truncated = &compressed[..compressed.len() - 8];
    let mut req = GzipStream::default();
    assert!(req.push(&truncated[..truncated.len() / 2], false).is_ok());
    assert!(req.initialized());
    let res = req.push(&truncated[truncated.len() / 2..], true);
    assert_eq!(Err((400, "Incomplete gzip stream.".to_string())), res);
    assert!(!req.initialized());
''')

_port("RejectsTruncatedGzipStreamWhenLastChunkIsEmpty", r'''
    let compressed = gzip_compress(&vec![b'a'; 1024 * 1024]);
    let mut req = GzipStream::default();
    assert!(req.push(&compressed[..compressed.len() / 2], false).is_ok());
    assert!(req.initialized());
    let res = req.push(b"", true);
    assert_eq!(Err((400, "Incomplete gzip stream.".to_string())), res);
    assert!(!req.initialized());
''')

_port("SnapshotLoadGateBlocksReadinessAndCatchupRefresh", r'''
    let rt = rt();
    let dir = test_tmp_path("/raft_snapshot_gate");
    let replication_state = Cluster::new(options("127.0.0.1:18137:18138", &dir, ""));
    replication_state.set_caught_up(true, true);
    replication_state.gate().blocks.store(true, Ordering::Release);
    assert!(!replication_state.is_read_caught_up());
    assert!(!replication_state.is_write_caught_up());

    let snapshot_load_lock = replication_state.gate().lock.blocking_write();
    replication_state.gate().blocks.store(false, Ordering::Release);
    let (tx, rx) = std::sync::mpsc::channel();
    let rs = replication_state.clone();
    rt.spawn(async move {
        rs.refresh_catchup_status(false).await;
        let _ = tx.send(());
    });
    assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
    drop(snapshot_load_lock);
    assert!(rx.recv_timeout(Duration::from_secs(1)).is_ok());
    assert!(!replication_state.is_read_caught_up());
    assert!(!replication_state.is_write_caught_up());
''')

_port("ResolveNodesConfigWithHostNames", r'''
    assert_eq!("127.0.0.1:8107:8108,127.0.0.1:7107:7108,127.0.0.1:6107:6108",
               resolve_node_hosts("127.0.0.1:8107:8108,127.0.0.1:7107:7108,127.0.0.1:6107:6108"));

    // Test localhost resolution - should accept either IPv4 or IPv6
    let localhost_result1 = resolve_node_hosts("localhost:8107:8108,localhost:7107:7108,localhost:6107:6108");
    assert!(matches_either_ip_version(
        &localhost_result1,
        "127.0.0.1:8107:8108,127.0.0.1:7107:7108,127.0.0.1:6107:6108",
        "[::1]:8107:8108,[::1]:7107:7108,[::1]:6107:6108"
    ), "Result was: {localhost_result1}");

    let localhost_result2 = resolve_node_hosts("localhost:8107:8108localhost:7107:7108,localhost:6107:6108");
    assert!(matches_either_ip_version(
        &localhost_result2,
        "localhost:8107:8108localhost:7107:7108,127.0.0.1:6107:6108",
        "localhost:8107:8108localhost:7107:7108,[::1]:6107:6108"
    ), "Result was: {localhost_result2}");

    // hostname must be less than 64 chars
    assert_eq!("", resolve_node_hosts("typesense-node-2.typesense-service.typesense-namespace.svc.cluster.local:6107:6108"));
''')

_port("ResolveNodesConfigFailsWhenAnyHostIsUnresolved", r'''
    // a partial peer list must not be returned, regardless of the position of the unresolved host
    assert_eq!("", resolve_node_hosts("non.existent.hostname.invalid:8107:8108,127.0.0.1:7107:7108,127.0.0.1:6107:6108"));
    assert_eq!("", resolve_node_hosts("127.0.0.1:8107:8108,non.existent.hostname.invalid:7107:7108,127.0.0.1:6107:6108"));
    assert_eq!("", resolve_node_hosts("127.0.0.1:8107:8108,127.0.0.1:7107:7108,non.existent.hostname.invalid:6107:6108"));

    assert_eq!("", to_nodes_config("127.0.0.1", 8107, 8108, "127.0.0.1:8107:8108,non.existent.hostname.invalid:7107:7108"));
''')

_port("PersistedRaftState", r'''
    let raft_dir = test_tmp_path("/raft_persisted_state");
    let snapshot_dir = format!("{raft_dir}/snapshot");
    let _ = std::fs::remove_dir_all(&raft_dir);

    // fresh node
    assert!(!has_persisted_raft_state(Path::new(&raft_dir)));

    // unfinished snapshot is neither a snapshot nor persisted state
    std::fs::create_dir_all(format!("{snapshot_dir}/temp-1")).unwrap();
    // DEV: `has_completed_snapshot` takes the state dir (v31: its `snapshot` directory).
    assert!(!has_completed_snapshot(Path::new(&raft_dir)));
    assert!(!has_persisted_raft_state(Path::new(&raft_dir)));

    // log with an unfinished snapshot: start() must still initialize the db, since raft won't load a snapshot
    append_configuration_entry(&format!("{raft_dir}/log"), "127.0.0.1:8107:8108");
    assert!(!has_completed_snapshot(Path::new(&raft_dir)));
    assert!(has_persisted_raft_state(Path::new(&raft_dir)));

    // completed snapshot without log
    let _ = std::fs::remove_dir_all(&raft_dir);
    save_snapshot(&raft_dir, "127.0.0.1:8107:8108");
    assert!(has_completed_snapshot(Path::new(&raft_dir)));
    assert!(has_persisted_raft_state(Path::new(&raft_dir)));

    let _ = std::fs::remove_dir_all(&raft_dir);
''')

_port("LogBackedMembershipIsRecoveredWithoutInitialConf", r'''
    let raft_dir = test_tmp_path("/raft_log_membership");
    let peer = "127.0.0.1:18107:18108";
    let _ = std::fs::remove_dir_all(&raft_dir);

    append_configuration_entry(&format!("{raft_dir}/log"), peer);
    // an interrupted snapshot must not get in the way of recovery from the log
    std::fs::create_dir_all(format!("{raft_dir}/snapshot/temp-1")).unwrap();
    assert!(has_persisted_raft_state(Path::new(&raft_dir)));

    {
        let mut raft_node = TestRaftNode::new();
        assert_eq!(0, raft_node.start(peer, &raft_dir));
        assert!(raft_node.wait_for_leader());
        assert_eq!(vec![peer.to_string()], raft_node.peers());
    }

    let _ = std::fs::remove_dir_all(&raft_dir);
''')

_port("SnapshotBackedMembershipIsRecoveredWithoutInitialConf", r'''
    let raft_dir = test_tmp_path("/raft_snapshot_membership");
    let peer = "127.0.0.1:18117:18118";
    let _ = std::fs::remove_dir_all(&raft_dir);

    save_snapshot(&raft_dir, peer);
    assert!(has_persisted_raft_state(Path::new(&raft_dir)));

    {
        let mut raft_node = TestRaftNode::new();
        assert_eq!(0, raft_node.start(peer, &raft_dir));
        assert!(raft_node.wait_for_leader());
        assert_eq!(vec![peer.to_string()], raft_node.peers());
    }

    let _ = std::fs::remove_dir_all(&raft_dir);
''')

_port("FailedPeerRefreshPreservesLiveMembership", r'''
    let raft_dir = test_tmp_path("/raft_refresh_membership");
    let peer = "127.0.0.1:18127:18128";
    let _ = std::fs::remove_dir_all(&raft_dir);

    append_configuration_entry(&format!("{raft_dir}/log"), peer);

    let mut raft_node = TestRaftNode::new();
    assert_eq!(0, raft_node.start(peer, &raft_dir));
    assert!(raft_node.wait_for_leader());

    // v31 points a second ReplicationState at the node; here the node's own state is used.
    let replication_state = raft_node.node().clone();
    let reset_peers_on_error = true;

    // unresolved host
    raft_node.rt.block_on(replication_state.refresh_nodes(
        &to_nodes_config("127.0.0.1", 18127, 18128, &format!("{peer},non.existent.hostname.invalid:7107:7108")), 1, reset_peers_on_error));
    // a malformed config's valid prefix must not be applied: that would remove this node from the cluster
    raft_node.rt.block_on(replication_state.refresh_nodes("127.0.0.1:19107:19108,bad:peer:entry:here", 1, reset_peers_on_error));

    std::thread::sleep(Duration::from_millis(500));

    assert!(raft_node.node().is_leader());
    assert_eq!(vec![peer.to_string()], raft_node.peers());

    drop(raft_node);
    let _ = std::fs::remove_dir_all(&raft_dir);
''')

_port("FreshNodeWaitsForUnresolvedHostsUntilQuit", r'''
    let raft_dir = test_tmp_path("/raft_fresh_node");
    let _ = std::fs::remove_dir_all(&raft_dir);
    std::fs::create_dir_all(&raft_dir).unwrap();
    // DEV: the nodes configuration comes from its file (v31's `start` takes the text).
    let nodes = format!("{raft_dir}/nodes");
    std::fs::write(&nodes, "127.0.0.1:8107:8108,non.existent.hostname.invalid:7107:7108").unwrap();

    let rt = rt();
    let replication_state = Cluster::new(options("127.0.0.1:8107:8108", &raft_dir, &nodes));
    let quit_abruptly = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();
    let (rs, quit) = (replication_state.clone(), quit_abruptly.clone());
    rt.spawn(async move {
        let r = rs.start(Arc::new(NoopStateMachine::default()), &quit).await;
        let _ = tx.send(r);
    });

    // must not start with a partial peer list
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());

    quit_abruptly.store(true, Ordering::Release);
    let start = rx.recv_timeout(Duration::from_secs(3)).expect("start returns once asked to quit");
    assert!(start.is_err());
    assert!(replication_state.raft().is_none());

    let _ = std::fs::remove_dir_all(&raft_dir);
''')

_port("ResolveNodesConfigWithIPv6", r'''
    // Basic IPv6 addresses
    assert_eq!("[2001:db8::1]:8107:8108,[2001:db8::2]:7107:7108", resolve_node_hosts("[2001:db8::1]:8107:8108,[2001:db8::2]:7107:7108"));

    // IPv6 with IPv4 mixed
    assert_eq!("[2001:db8::1]:8107:8108,127.0.0.1:7107:7108", resolve_node_hosts("[2001:db8::1]:8107:8108,127.0.0.1:7107:7108"));

    // IPv6 localhost
    assert_eq!("[::1]:8107:8108", resolve_node_hosts("[::1]:8107:8108"));

    // Malformed IPv6 inputs should be passed through unchanged
    assert_eq!("[2001:db8::1:8107:8108", resolve_node_hosts("[2001:db8::1:8107:8108"));

    // IPv6 with zone index
    assert_eq!("[fe80::1%eth0]:8107:8108", resolve_node_hosts("[fe80::1%eth0]:8107:8108"));

    // Test with real IPv6 hostname resolution - need to skip if resolution fails
    let ipv6_result = resolve_node_hosts("ipv6.test-ipv6.com:8107:8108");
    if !ipv6_result.is_empty() {
        assert!(ipv6_result.starts_with('['));
        assert!(ipv6_result.contains("]:8107:8108"));
    }
''')

_port("IPAddresses", r'''
    // Test IPv4 addresses - should return unchanged
    assert_eq!("127.0.0.1", hostname2ipstr("127.0.0.1"));
    assert_eq!("192.168.1.1", hostname2ipstr("192.168.1.1"));

    // Test IPv6 addresses - should return unchanged if already in brackets
    assert_eq!("[::1]", hostname2ipstr("[::1]"));
    assert_eq!("[2001:db8::1]", hostname2ipstr("[2001:db8::1]"));
''')

_port("Localhost", r'''
    let result = hostname2ipstr("localhost");
    // Should resolve to either 127.0.0.1 or [::1]
    assert!(result == "127.0.0.1" || result == "[::1]", "localhost resolved to: {result}");
''')

_port("InvalidHostnames", r'''
    // Test hostname that's too long (>64 chars)
    let long_hostname = "a".repeat(65);
    assert_eq!("", hostname2ipstr(&long_hostname));

    // Test non-existent hostname
    assert_eq!("", hostname2ipstr("non.existent.hostname.local"));
''')

_port("PublicHostnames", r'''
    // Test IPv6-only hostname resolution
    let ipv6_result = hostname2ipstr("ipv6.test-ipv6.com");
    if !ipv6_result.is_empty() && ipv6_result != "ipv6.test-ipv6.com" {
        assert!(is_ipv6_with_brackets(&ipv6_result), "ipv6.test-ipv6.com did not resolve to IPv6: {ipv6_result}");
    }

    // Test IPv4-only hostname resolution
    let ipv4_result = hostname2ipstr("ipv4.test-ipv6.com");
    if !ipv4_result.is_empty() && ipv4_result != "ipv4.test-ipv6.com" {
        assert!(is_ipv4(&ipv4_result), "ipv4.test-ipv6.com did not resolve to IPv4: {ipv4_result}");
    }
''')
