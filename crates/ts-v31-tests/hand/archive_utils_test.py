"""Hand edits of the archive_utils_test draft: every test ported by hand over `ts_embed::archive`."""
EDITS = []

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n    let fx = Fixture::new(\"" + name + "\");\n" + body.strip("\n") + "\n}\n"))

_port("ExtractTarGzFromFile", r'''
    let archive_path = fx.create_test_tar_gz();
    let extract_path = fx.temp_dir.join("extract");
    std::fs::create_dir_all(&extract_path).unwrap();
    assert!(extract_tar_gz_from_file(&archive_path, &extract_path));
    let extracted_file = extract_path.join("test.txt");
    assert!(extracted_file.exists());
    assert_eq!(std::fs::read_to_string(extracted_file).unwrap(), "This is a test file content.");
''')

_port("ExtractTarGzFromMemory", r'''
    let archive_path = fx.create_test_tar_gz();
    let extract_path = fx.temp_dir.join("extract_memory");
    std::fs::create_dir_all(&extract_path).unwrap();
    let archive_content = std::fs::read(&archive_path).unwrap();
    assert!(ts_embed::archive::extract(&archive_content, &extract_path).is_ok());
    let extracted_file = extract_path.join("test.txt");
    assert!(extracted_file.exists());
    assert_eq!(std::fs::read_to_string(extracted_file).unwrap(), "This is a test file content.");
''')

_port("ExtractTarGzFromFileInvalidPath", r'''
    let invalid_path = fx.temp_dir.join("nonexistent.tar.gz");
    let extract_path = fx.temp_dir.join("extract_invalid");
    std::fs::create_dir_all(&extract_path).unwrap();
    assert!(!extract_tar_gz_from_file(&invalid_path, &extract_path));
''')

_port("ExtractTarGzFromMemoryInvalidContent", r'''
    let extract_path = fx.temp_dir.join("extract_invalid_memory");
    std::fs::create_dir_all(&extract_path).unwrap();
    assert!(ts_embed::archive::extract(b"This is not a valid tar.gz content", &extract_path).is_err());
''')

_port("VerifyTarGzArchive", r'''
    let archive_path = fx.create_test_tar_gz();
    let archive_content = std::fs::read(&archive_path).unwrap();
    assert!(ts_embed::archive::verify(&archive_content));
''')

_port("VerifyTarGzArchiveInvalid", r'''
    assert!(!ts_embed::archive::verify(b"This is not a valid tar.gz content"));
''')
