use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::super::*;
use super::helpers::*;
use crate::external_storage::{
    ExternalStoragePolicy, ExternalStorageRuntimeAccess, READ_EXTERNAL_STORAGE,
    WRITE_EXTERNAL_STORAGE,
};
use crate::framework::java::io::impls::file_path_from_value;

#[test]
fn libcore_file_parent_child_constructor_appends_an_absolute_child() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/io/File;".to_owned(), "Ljava/lang/String;".to_owned()],
        },
    };
    let get_parent_file = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "getParentFile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/io/File;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let file = program.allocate_object_descriptor("Ljava/io/File;");
    let parent = file_value(&program, "/data/user/0/com.example/cache");
    let path_field = DexFieldId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                file.clone(),
                parent,
                DexValue::String(std::rc::Rc::from("/room.db"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&file, &path_field),
        Some(DexValue::String(std::rc::Rc::from(
            "/data/user/0/com.example/cache/room.db"
        )))
    );
    assert_eq!(
        file_path(
            &program,
            program.invoke_method(&get_parent_file, Some(&test_invocation(vec![file])))
        ),
        "/data/user/0/com.example/cache"
    );
}

#[test]
fn libcore_file_single_string_constructor_normalizes_pathname() {
    // cite: libcore File.java#File
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let get_absolute_path = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "getAbsolutePath".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let file = program.allocate_object_descriptor("Ljava/io/File;");
    let path_field = DexFieldId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                file.clone(),
                DexValue::String(std::rc::Rc::from(
                    "/storage/emulated/0/Download//report.pdf"
                )),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&file, &path_field),
        Some(DexValue::String(std::rc::Rc::from(
            "/storage/emulated/0/Download/report.pdf"
        )))
    );
    assert_eq!(
        program.invoke_method(&get_absolute_path, Some(&test_invocation(vec![file]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("/storage/emulated/0/Download/report.pdf")
        )))
    );
}

#[test]
fn libcore_file_is_hidden_checks_leading_dot_in_name() {
    // cite: libcore File.java#isHidden
    // cite: libcore UnixFileSystem.java#getBooleanAttributes
    let program = DexProgram::new(Vec::new());
    let is_hidden = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "isHidden".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let hidden = file_value(&program, "/storage/emulated/0/.nomedia");
    let visible = file_value(&program, "/storage/emulated/0/Download");

    assert_eq!(
        program.invoke_method(&is_hidden, Some(&test_invocation(vec![hidden]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_hidden, Some(&test_invocation(vec![visible]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn libcore_file_get_name_returns_last_path_component() {
    let program = DexProgram::new(Vec::new());
    let get_name = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "getName".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let reference = file_value(&program, "/data/user/0/com.example/files");
    let object = program.allocate_object_descriptor("Ljava/io/File;");
    let path_field = DexFieldId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    };

    assert!(program.write_stored_instance_field(
        &object,
        &path_field,
        DexValue::String(std::rc::Rc::from("/data/user/0/com.example/cache/room.db",)),
    ));
    assert_eq!(
        program.invoke_method(&get_name, Some(&test_invocation(vec![reference]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("files")
        )))
    );
    assert_eq!(
        program.invoke_method(&get_name, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("room.db")
        )))
    );
}

#[test]
fn libcore_file_get_absolute_file_uses_android_root_for_relative_paths() {
    let program = DexProgram::new(Vec::new());
    let get_absolute_file = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "getAbsoluteFile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/io/File;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let absolute = file_value(&program, "/data/user/0/com.example/files");
    let relative = file_value(&program, "relative.db");

    assert_eq!(
        file_path(
            &program,
            program.invoke_method(&get_absolute_file, Some(&test_invocation(vec![absolute])))
        ),
        "/data/user/0/com.example/files"
    );

    assert_eq!(
        file_path(
            &program,
            program.invoke_method(&get_absolute_file, Some(&test_invocation(vec![relative])))
        ),
        "/relative.db"
    );
}

#[test]
fn libcore_file_get_absolute_path_never_exposes_the_host_working_directory() {
    let program = DexProgram::new(Vec::new());
    let get_absolute_path = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "getAbsolutePath".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let relative = file_value(&program, "relative.db");

    assert_eq!(
        program.invoke_method(&get_absolute_path, Some(&test_invocation(vec![relative]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("/relative.db")
        )))
    );
}

#[test]
fn libcore_file_get_canonical_file_returns_only_a_guest_path() {
    let fixture = GuestIoFixture::new("canonical");
    fs::create_dir_all(fixture.private.join("cache"))
        .expect("canonical test directory should exist");
    let program = fixture.program();
    let get_canonical_file = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "getCanonicalFile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/io/File;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let file = file_value(&program, "/data/user/0/com.example/files/../cache");
    let missing_file = file_value(
        &program,
        "/data/user/0/com.example/files/../cache/missing.db",
    );

    assert_eq!(
        file_path(
            &program,
            program.invoke_method(&get_canonical_file, Some(&test_invocation(vec![file])))
        ),
        "/data/user/0/com.example/cache"
    );
    assert_eq!(
        file_path(
            &program,
            program.invoke_method(
                &get_canonical_file,
                Some(&test_invocation(vec![missing_file]))
            )
        ),
        "/data/user/0/com.example/cache/missing.db"
    );
}

#[test]
fn builtin_stat_fs_reports_positive_volume_stats_for_a_guest_path() {
    // cite: frameworks-base StatFs.java#StatFs, getBlockSizeLong, getBlockCountLong
    let fixture = GuestIoFixture::new("statfs");
    let program = fixture.program();
    let constructor = DexMethodId {
        class_descriptor: "Landroid/os/StatFs;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let stat_fs = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/os/StatFs;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                stat_fs.clone(),
                DexValue::String(std::rc::Rc::from("/data/user/0/com.example/files")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );

    let getters = [
        "getBlockSizeLong",
        "getBlockCountLong",
        "getFreeBlocksLong",
        "getFreeBytes",
        "getAvailableBlocksLong",
        "getAvailableBytes",
        "getTotalBytes",
    ];
    for name in getters {
        let method = DexMethodId {
            class_descriptor: "Landroid/os/StatFs;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "J".to_owned(),
                return_type: "J".to_owned(),
                parameters: Vec::new(),
            },
        };
        let Some(DexExecutionResult::Value(DexValue::Long(value))) =
            program.invoke_method(&method, Some(&test_invocation(vec![stat_fs.clone()])))
        else {
            panic!("{name} should return a long value");
        };
        assert!(value > 0, "{name} should be positive, got {value}");
    }
}

// cite: libcore FileWriter.java#FileWriter
// cite: libcore BufferedReader.java#readLine
#[test]
fn text_written_to_a_file_is_read_back_line_by_line() {
    let fixture = GuestIoFixture::new("text_file");
    let program = fixture.program();
    let path = [string_value("/data/user/0/com.example/note.txt")];
    let writer = construct(
        &program,
        "Ljava/io/FileWriter;",
        &["Ljava/lang/String;"],
        &path,
    );
    let text = string_value("bl\u{e5}b\u{e6}r\r\nto \u{1f600}");
    call(
        &program,
        &writer,
        "write",
        &["Ljava/lang/String;"],
        "V",
        &[text],
    );
    call(&program, &writer, "close", &[], "V", &[]);

    let file_reader = construct(
        &program,
        "Ljava/io/FileReader;",
        &["Ljava/lang/String;"],
        &path,
    );
    let reader = construct(
        &program,
        "Ljava/io/BufferedReader;",
        &["Ljava/io/Reader;"],
        &[file_reader],
    );
    let lines = [(); 3].map(|()| {
        call(
            &program,
            &reader,
            "readLine",
            &[],
            "Ljava/lang/String;",
            &[],
        )
    });
    assert_eq!(
        lines,
        [
            string_value("bl\u{e5}b\u{e6}r"),
            string_value("to \u{1f600}"),
            DexValue::Null
        ]
    );
}

#[test]
fn builtin_stat_fs_constructor_throws_for_a_path_outside_the_guest_mount() {
    // cite: frameworks-base StatFs.java#StatFs
    let fixture = GuestIoFixture::new("statfs_invalid");
    let program = fixture.program();
    let constructor = DexMethodId {
        class_descriptor: "Landroid/os/StatFs;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let stat_fs = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/os/StatFs;"),
    });

    let Some(DexExecutionResult::Throw(exception)) = program.invoke_method(
        &constructor,
        Some(&test_invocation(vec![
            stat_fs,
            DexValue::String(std::rc::Rc::from("/etc/passwd")),
        ])),
    ) else {
        panic!("StatFs(String) should throw for a path outside the guest mount");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/IllegalArgumentException;")
    );
}

#[test]
fn libcore_file_mkdirs_creates_only_inside_the_guest_mount() {
    let fixture = GuestIoFixture::new("mkdirs");
    let program = fixture.program();
    let mkdirs = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "mkdirs".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_directory = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "isDirectory".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let path = fixture.private.join("files/nested");
    let file = file_value(&program, "/data/user/0/com.example/files/nested");

    assert_eq!(
        program.invoke_method(&mkdirs, Some(&test_invocation(vec![file.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert!(path.is_dir());
    assert_eq!(
        program.invoke_method(&is_directory, Some(&test_invocation(vec![file]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn libcore_file_create_temp_file_creates_unique_files_in_directory() {
    // cite: libcore File.java#createTempFile
    let fixture = GuestIoFixture::new("temp-file");
    let program = fixture.program();
    let create_temp_file = java_io_method(
        "Ljava/io/File;",
        "createTempFile",
        "Ljava/io/File;",
        &["Ljava/lang/String;", "Ljava/lang/String;", "Ljava/io/File;"],
    );
    let host_cache = fixture.private.join("cache");
    fs::create_dir_all(&host_cache).expect("cache directory should exist");
    let directory = file_value(&program, "/data/user/0/com.example/cache");

    let mut created = Vec::new();
    for suffix in [DexValue::Null, DexValue::String(std::rc::Rc::from(".jar"))] {
        let created_file = program.invoke_method(
            &create_temp_file,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("repo")),
                suffix.clone(),
                directory.clone(),
            ])),
        );
        let path = file_path(&program, created_file)
            .strip_prefix("/data/user/0/com.example/cache/repo")
            .expect("temp file lives in the requested directory with the prefix")
            .to_owned();
        let expected_suffix = if suffix == DexValue::Null {
            ".tmp"
        } else {
            ".jar"
        };
        assert!(path.ends_with(expected_suffix));
        let name = format!("repo{path}");
        assert!(host_cache.join(&name).is_file());
        created.push(name);
    }
    assert_ne!(created[0], created[1]);

    let Some(DexExecutionResult::Throw(exception)) = program.invoke_method(
        &create_temp_file,
        Some(&test_invocation(vec![
            DexValue::String(std::rc::Rc::from("ab")),
            DexValue::Null,
            directory,
        ])),
    ) else {
        panic!("a two character prefix should throw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/IllegalArgumentException;")
    );
}

#[test]
fn libcore_file_exists_reports_guest_filesystem_presence() {
    let fixture = GuestIoFixture::new("exists");
    let program = fixture.program();
    let exists = DexMethodId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        name: "exists".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let path = fixture.private.join("files/preferences.preferences_pb");
    let file = file_value(
        &program,
        "/data/user/0/com.example/files/preferences.preferences_pb",
    );

    assert_eq!(
        program.invoke_method(&exists, Some(&test_invocation(vec![file.clone()]))),
        Some(DexExecutionResult::Int(0))
    );

    fs::create_dir_all(path.parent().expect("test path should have a parent"))
        .expect("exists test directory should be created");
    fs::write(&path, b"datastore").expect("exists test file should be written");

    assert_eq!(
        program.invoke_method(&exists, Some(&test_invocation(vec![file]))),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base AndroidManifest.xml#READ_EXTERNAL_STORAGE, WRITE_EXTERNAL_STORAGE
// cite: frameworks-base Environment.java#isExternalStorageLegacy
#[test]
fn aosp_legacy_external_storage_read_and_write_grants_remain_independent_in_java_io() {
    let fixture = GuestIoFixture::new("legacy_external_access_modes");
    let directory = fixture.shared.join("Documents");
    fs::create_dir_all(&directory).expect("public documents directory should exist");
    fs::write(directory.join("readable.txt"), b"readable").expect("public test file should exist");
    let exists = java_io_method("Ljava/io/File;", "exists", "Z", &[]);
    const INPUT: &str = "Ljava/io/FileInputStream;";
    const OUTPUT: &str = "Ljava/io/FileOutputStream;";
    const READABLE: &str = "/storage/emulated/0/Documents/readable.txt";
    const WRITABLE: &str = "/storage/emulated/0/Documents/writable.txt";

    let read_policy = ExternalStoragePolicy::new(
        28,
        28,
        vec![READ_EXTERNAL_STORAGE.to_owned()],
        ExternalStorageRuntimeAccess::with_legacy_file_access(
            vec![READ_EXTERNAL_STORAGE.to_owned()],
            true,
            true,
            false,
        ),
    );
    let read_program = fixture.program_with_external_storage_policy(read_policy);
    assert_eq!(
        read_program.invoke_method(
            &exists,
            Some(&test_invocation(vec![file_value(&read_program, READABLE)])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert!(open_stream(&read_program, INPUT, READABLE).is_ok());
    assert!(matches!(
        open_stream(&read_program, OUTPUT, WRITABLE),
        Err(DexExecutionResult::Throw(_))
    ));
    assert!(!directory.join("writable.txt").exists());

    let write_policy = ExternalStoragePolicy::new(
        28,
        28,
        vec![WRITE_EXTERNAL_STORAGE.to_owned()],
        ExternalStorageRuntimeAccess::with_legacy_file_access(
            vec![WRITE_EXTERNAL_STORAGE.to_owned()],
            true,
            false,
            true,
        ),
    );
    let write_program = fixture.program_with_external_storage_policy(write_policy);
    assert_eq!(
        write_program.invoke_method(
            &exists,
            Some(&test_invocation(vec![file_value(&write_program, READABLE)])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert!(matches!(
        open_stream(&write_program, INPUT, READABLE),
        Err(DexExecutionResult::Throw(_))
    ));
    assert!(open_stream(&write_program, OUTPUT, WRITABLE).is_ok());
    assert!(directory.join("writable.txt").is_file());
}

#[cfg(unix)]
#[test]
fn unix_filesystem_check_access_uses_read_and_write_modes() {
    use std::os::unix::fs::PermissionsExt;

    if unsafe { libc::geteuid() } == 0 {
        return;
    }

    let fixture = GuestIoFixture::new("access_modes");
    fs::create_dir_all(fixture.private.join("files")).expect("guest files directory should exist");
    let host_path = fixture.private.join("files/mode.txt");
    fs::write(&host_path, b"mode").expect("guest file should exist");
    let file = file_value(&program, "/data/user/0/com.example/files/mode.txt");
    let program = fixture.program();
    let can_read = java_io_method("Ljava/io/File;", "canRead", "Z", &[]);
    let can_write = java_io_method("Ljava/io/File;", "canWrite", "Z", &[]);

    fs::set_permissions(&host_path, fs::Permissions::from_mode(0o200))
        .expect("write-only permissions should apply");
    assert_eq!(
        program.invoke_method(&can_read, Some(&test_invocation(vec![file.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&can_write, Some(&test_invocation(vec![file.clone()]))),
        Some(DexExecutionResult::Int(1))
    );

    fs::set_permissions(&host_path, fs::Permissions::from_mode(0o400))
        .expect("read-only permissions should apply");
    assert_eq!(
        program.invoke_method(&can_read, Some(&test_invocation(vec![file.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&can_write, Some(&test_invocation(vec![file]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn file_streams_write_a_guest_file_and_read_it_back() {
    let fixture = GuestIoFixture::new("file_streams");
    let program = fixture.program();
    let path = fixture.private.join("files/out.db");
    fs::create_dir_all(path.parent().expect("test path should have a parent"))
        .expect("output stream parent should exist");
    let guest_path = "/data/user/0/com.example/files/out.db";
    const CHANNEL: &str = "Ljava/nio/channels/FileChannel;";
    let bytes = |bytes: &[u8]| {
        let values = bytes.iter().map(|byte| DexValue::Int((*byte as i8).into()));
        program.allocate_filled_array("[B".to_owned(), values.collect())
    };

    let output = open_stream(&program, "Ljava/io/FileOutputStream;", guest_path)
        .expect("a file in the app folder opens");
    assert!(path.is_file());
    let data = [bytes(b"datastore"), DexValue::Int(0), DexValue::Int(9)];
    call(&program, &output, "write", &["[B", "I", "I"], "V", &data);
    let channel = call(&program, &output, "getChannel", &[], CHANNEL, &[]);
    let lock = call(
        &program,
        &channel,
        "lock",
        &[],
        "Ljava/nio/channels/FileLock;",
        &[],
    );
    assert_ne!(lock, DexValue::Null);
    call(&program, &output, "close", &[], "V", &[]);
    assert_eq!(fs::read(&path).expect("written file"), b"datastore");

    let input = open_stream(&program, "Ljava/io/FileInputStream;", guest_path)
        .expect("the file opens for reading");
    assert_eq!(
        call(&program, &input, "available", &[], "I", &[]),
        DexValue::Int(9)
    );
    let skipped = call(&program, &input, "skip", &["J"], "J", &[DexValue::Long(4)]);
    assert_eq!(skipped, DexValue::Long(4));
    let rest = call(&program, &input, "readAllBytes", &[], "[B", &[]);
    let rest = program.array_to_vec(&rest).expect("bytes");
    assert_eq!(rest.len(), 5);
    call(&program, &input, "close", &[], "V", &[]);
}

#[test]
fn file_input_stream_reads_from_the_start_of_a_guest_file() {
    let fixture = GuestIoFixture::new("input_stream");
    let program = fixture.program();
    let path = fixture.private.join("files/preferences.preferences_pb");
    fs::create_dir_all(path.parent().expect("test file should have a parent"))
        .expect("test input stream directory should be created");
    fs::write(&path, b"datastore").expect("test input stream file should be written");
    let guest_path = "/data/user/0/com.example/files/preferences.preferences_pb";

    let input = open_stream(&program, "Ljava/io/FileInputStream;", guest_path)
        .expect("the file opens for reading");
    assert_eq!(
        call(&program, &input, "read", &[], "I", &[]),
        DexValue::Int(i32::from(b'd'))
    );
    assert_eq!(
        call(&program, &input, "available", &[], "I", &[]),
        DexValue::Int(8)
    );
}

#[test]
fn libcore_file_input_stream_throws_for_a_missing_guest_file() {
    let fixture = GuestIoFixture::new("missing_input");
    let program = fixture.program();
    let guest_path = "/data/user/0/com.example/files/missing.preferences_pb";
    let message_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };

    let Err(DexExecutionResult::Throw(exception)) =
        open_stream(&program, "Ljava/io/FileInputStream;", guest_path)
    else {
        panic!("missing file should throw FileNotFoundException");
    };

    assert!(program.value_matches_type(&exception, "Ljava/io/FileNotFoundException;"));
    assert!(program.value_matches_type(&exception, "Ljava/io/IOException;"));
    assert!(program.value_matches_type(&exception, "Ljava/lang/Exception;"));
    let Some(DexValue::String(message)) =
        program.read_stored_instance_field(&exception, &message_field)
    else {
        panic!("FileNotFoundException should contain a detail message");
    };
    assert!(message.starts_with(guest_path));
    assert!(message.contains("No such file or directory"));
}

#[test]
fn libcore_file_list_files_returns_guest_paths_instead_of_host_paths() {
    let fixture = GuestIoFixture::new("list_files");
    let directory = fixture.private.join("files");
    fs::create_dir_all(&directory).expect("guest directory should exist");
    fs::write(directory.join("entry.txt"), b"entry").expect("guest file should exist");
    let program = fixture.program();
    let list_files = java_io_method("Ljava/io/File;", "listFiles", "[Ljava/io/File;", &[]);

    let Some(DexExecutionResult::Value(array)) = program.invoke_method(
        &list_files,
        Some(&test_invocation(vec![file_value(
            &program,
            "/data/user/0/com.example/files",
        )])),
    ) else {
        panic!("listFiles should return a guest array");
    };

    let entry = program.fw().read_array_value(&array, 0);
    assert_eq!(
        file_path(&program, entry.map(DexExecutionResult::Value)),
        "/data/user/0/com.example/files/entry.txt"
    );
}

#[test]
fn environment_sdcard_alias_and_primary_path_share_a_rename_mount() {
    let fixture = GuestIoFixture::new("shared_rename");
    let directory = fixture.shared.join("Android/data/com.example/files");
    fs::create_dir_all(&directory).expect("app external directory should exist");
    fs::write(directory.join("source.txt"), b"source").expect("shared source should exist");
    let program = fixture.program();
    let rename = java_io_method("Ljava/io/File;", "renameTo", "Z", &["Ljava/io/File;"]);

    assert_eq!(
        program.invoke_method(
            &rename,
            Some(&test_invocation(vec![
                file_value(
                    &program,
                    "/sdcard/Android/data/com.example/files/source.txt"
                ),
                file_value(
                    &program,
                    "/storage/emulated/0/Android/data/com.example/files/destination.txt",
                ),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        fs::read(directory.join("destination.txt")).expect("renamed shared file should exist"),
        b"source"
    );
}

#[test]
fn libcore_file_dot_components_preserve_os_resolution_failures() {
    let fixture = GuestIoFixture::new("dot_resolution");
    fs::create_dir_all(fixture.private.join("files")).expect("guest files directory should exist");
    let victim = fixture.private.join("files/victim.txt");
    fs::write(&victim, b"victim").expect("victim should exist");
    fs::write(fixture.private.join("files/regular"), b"regular")
        .expect("regular component should exist");
    let program = fixture.program();
    let delete = java_io_method("Ljava/io/File;", "delete", "Z", &[]);

    for path in [
        "/data/user/0/com.example/files/missing/../victim.txt",
        "/data/user/0/com.example/files/regular/../victim.txt",
    ] {
        assert_eq!(
            program.invoke_method(
                &delete,
                Some(&test_invocation(vec![file_value(&program, path)])),
            ),
            Some(DexExecutionResult::Int(0))
        );
        assert!(matches!(
            open_stream(&program, "Ljava/io/FileOutputStream;", path),
            Err(DexExecutionResult::Throw(_))
        ));
        assert_eq!(fs::read(&victim).expect("victim should remain"), b"victim");
    }
}

#[test]
fn guest_mount_roots_cannot_be_deleted_or_renamed() {
    let fixture = GuestIoFixture::new("mount_roots");
    let program = fixture.program();
    let delete = java_io_method("Ljava/io/File;", "delete", "Z", &[]);
    let rename = java_io_method("Ljava/io/File;", "renameTo", "Z", &["Ljava/io/File;"]);

    for path in [
        "/data/user/0/com.example",
        "/data/user_de/0/com.example",
        "/storage/emulated/0",
        "/sdcard",
    ] {
        assert_eq!(
            program.invoke_method(
                &delete,
                Some(&test_invocation(vec![file_value(&program, path)])),
            ),
            Some(DexExecutionResult::Int(0))
        );
    }
    assert_eq!(
        program.invoke_method(
            &rename,
            Some(&test_invocation(vec![
                file_value(&program, "/data/user/0/com.example"),
                file_value(&program, "/storage/emulated/0/moved-private"),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert!(fixture.private.is_dir());
    assert!(fixture.device_private.is_dir());
    assert!(fixture.shared.is_dir());
    assert!(!fixture.shared.join("moved-private").exists());
}

#[test]
fn android_external_privacy_ancestor_cannot_be_renamed() {
    let fixture = GuestIoFixture::new("android_privacy_root");
    fs::create_dir_all(fixture.shared.join("Android/data/com.other/files"))
        .expect("other app directory should exist on the host");
    fs::write(
        fixture
            .shared
            .join("Android/data/com.other/files/secret.txt"),
        b"secret",
    )
    .expect("other app file should exist on the host");
    let program = fixture.program();
    let rename = java_io_method("Ljava/io/File;", "renameTo", "Z", &["Ljava/io/File;"]);
    let exists = java_io_method("Ljava/io/File;", "exists", "Z", &[]);

    assert_eq!(
        program.invoke_method(
            &rename,
            Some(&test_invocation(vec![
                file_value(&program, "/storage/emulated/0/Android"),
                file_value(&program, "/storage/emulated/0/moved"),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &exists,
            Some(&test_invocation(vec![file_value(
                &program,
                "/storage/emulated/0/moved/data/com.other/files/secret.txt",
            )])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert!(fixture.shared.join("Android").is_dir());
    assert!(!fixture.shared.join("moved").exists());
}

#[cfg(unix)]
#[test]
fn guest_filesystem_boundary_blocks_host_and_symlink_entrypoints() {
    let fixture = GuestIoFixture::new("boundary");
    let outside = fixture.root.join("outside");
    fs::create_dir_all(&outside).expect("outside directory should exist");
    let secret = outside.join("secret.txt");
    fs::write(&secret, b"unchanged").expect("outside file should exist");
    fs::create_dir_all(fixture.private.join("files")).expect("guest files directory should exist");
    std::os::unix::fs::symlink(&outside, fixture.private.join("files/escape"))
        .expect("test symlink should exist");
    let source = fixture.private.join("files/source.txt");
    fs::write(&source, b"source").expect("rename source should exist");
    let program = fixture.program();
    let direct_host = file_value(&program, &secret.to_string_lossy());
    let escaped = file_value(&program, "/data/user/0/com.example/files/escape/secret.txt");
    let other_app = file_value(&program, "/data/user/0/com.other/files/secret.txt");

    let exists = java_io_method("Ljava/io/File;", "exists", "Z", &[]);
    let length = java_io_method("Ljava/io/File;", "length", "J", &[]);
    let list_files = java_io_method("Ljava/io/File;", "listFiles", "[Ljava/io/File;", &[]);
    let delete = java_io_method("Ljava/io/File;", "delete", "Z", &[]);
    let rename = java_io_method("Ljava/io/File;", "renameTo", "Z", &["Ljava/io/File;"]);
    let input = java_io_method(
        "Ljava/io/FileInputStream;",
        "<init>",
        "V",
        &["Ljava/io/File;"],
    );
    let reader = java_io_method("Ljava/io/FileReader;", "<init>", "V", &["Ljava/io/File;"]);
    let output = java_io_method(
        "Ljava/io/FileOutputStream;",
        "<init>",
        "V",
        &["Ljava/io/File;"],
    );
    let writer = java_io_method("Ljava/io/FileWriter;", "<init>", "V", &["Ljava/io/File;"]);

    for file in [direct_host.clone(), escaped.clone(), other_app] {
        assert_eq!(
            program.invoke_method(&exists, Some(&test_invocation(vec![file.clone()]))),
            Some(DexExecutionResult::Int(0))
        );
        assert_eq!(
            program.invoke_method(&length, Some(&test_invocation(vec![file.clone()]))),
            Some(DexExecutionResult::Value(DexValue::Long(0)))
        );
        assert_eq!(
            program.invoke_method(&delete, Some(&test_invocation(vec![file.clone()]))),
            Some(DexExecutionResult::Int(0))
        );
        assert_eq!(
            program.invoke_method(&list_files, Some(&test_invocation(vec![file]))),
            Some(DexExecutionResult::Value(DexValue::Null))
        );
    }
    assert_eq!(
        program.invoke_method(
            &list_files,
            Some(&test_invocation(vec![file_value(
                &program,
                &outside.to_string_lossy()
            )])),
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );

    for (path_index, file) in [direct_host, escaped.clone()].into_iter().enumerate() {
        for (method, class, id) in [
            (&input, "Ljava/io/FileInputStream;", 100),
            (&reader, "Ljava/io/FileReader;", 101),
            (&output, "Ljava/io/FileOutputStream;", 102),
            (&writer, "Ljava/io/FileWriter;", 103),
        ] {
            assert!(matches!(
                program.invoke_method(
                    method,
                    Some(&test_invocation(vec![
                        object_value(id + path_index as u64 * 10, class),
                        file.clone()
                    ])),
                ),
                Some(DexExecutionResult::Throw(_))
            ));
        }
    }

    assert_eq!(
        program.invoke_method(
            &rename,
            Some(&test_invocation(vec![
                file_value(&program, "/data/user/0/com.example/files/source.txt"),
                file_value(&program, "/data/user/0/com.example/files/escape/moved.txt"),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &rename,
            Some(&test_invocation(vec![
                file_value(&program, "/data/user/0/com.example/files/source.txt"),
                file_value(&program, "/storage/emulated/0/moved.txt"),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );

    assert_eq!(
        fs::read(&secret).expect("outside file should remain"),
        b"unchanged"
    );
    assert!(source.is_file());
    assert!(!outside.join("moved.txt").exists());
    assert!(!fixture.shared.join("moved.txt").exists());
}

fn java_io_method(
    class_descriptor: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
) -> DexMethodId {
    DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: String::new(),
            return_type: return_type.to_owned(),
            parameters: parameters
                .iter()
                .map(|parameter| (*parameter).to_owned())
                .collect(),
        },
    }
}

fn file_value(program: &DexProgram, path: &str) -> DexValue {
    program.fw().new_file(path)
}

pub(super) fn file_path(program: &DexProgram, outcome: Option<DexExecutionResult>) -> String {
    let Some(DexExecutionResult::Value(file)) = outcome else {
        panic!("not a file: {outcome:?}");
    };
    file_path_from_value(program.fw(), &file).expect("a java.io.File")
}

fn open_stream(
    program: &DexProgram,
    class: &str,
    path: &str,
) -> std::result::Result<DexValue, DexExecutionResult> {
    program
        .fw()
        .try_new_java_object(class, &["Ljava/io/File;"], &[file_value(program, path)], 0)
        .expect("no engine error")
}

struct GuestIoFixture {
    root: PathBuf,
    private: PathBuf,
    device_private: PathBuf,
    shared: PathBuf,
}

impl GuestIoFixture {
    fn new(name: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "aesopfenestra-java-io-{name}-{}-{id}",
            std::process::id()
        ));
        let private = root.join("apps/com.example/data");
        let device_private = root.join("apps/com.example/data_de");
        let shared = root.join("storage");
        fs::create_dir_all(&private).expect("private directory should exist");
        fs::create_dir_all(&device_private).expect("device private directory should exist");
        fs::create_dir_all(&shared).expect("shared directory should exist");

        Self {
            root,
            private,
            device_private,
            shared,
        }
    }

    pub(crate) fn program(&self) -> DexProgram {
        DexProgram::with_guest_filesystem(
            Vec::new(),
            "com.example",
            self.private.clone(),
            self.shared.clone(),
        )
        .expect("guest filesystem program should initialize")
    }

    fn program_with_external_storage_policy(
        &self,
        external_storage_policy: ExternalStoragePolicy,
    ) -> DexProgram {
        DexProgram::with_guest_filesystem_and_external_storage_policy(
            Vec::new(),
            "com.example",
            self.private.clone(),
            self.shared.clone(),
            external_storage_policy,
        )
        .expect("guest filesystem program should initialize")
    }
}

#[test]
fn builtin_data_input_stream_reads_big_endian_int_and_long_then_throws_eof() {
    // cite: libcore DataInputStream.java#readInt, readLong, readFully
    let program = DexProgram::new(Vec::new());
    let bytes = [
        0x00_i32, 0x00, 0x01, 0x02, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0xff, 0xfe,
    ];
    let buffer = program.allocate_filled_array(
        "[B".to_owned(),
        bytes
            .iter()
            .map(|byte| DexValue::Int(i32::from(*byte as i8)))
            .collect(),
    );
    let source = program.allocate_object("Ljava/io/ByteArrayInputStream;".to_owned());
    let data_stream = program.allocate_object("Ljava/io/DataInputStream;".to_owned());
    assert_eq!(
        program.invoke_method(
            &test_method("Ljava/io/ByteArrayInputStream;", "<init>", "V", &["[B"]),
            Some(&test_invocation(vec![source.clone(), buffer]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Ljava/io/DataInputStream;",
                "<init>",
                "V",
                &["Ljava/io/InputStream;"]
            ),
            Some(&test_invocation(vec![data_stream.clone(), source]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &test_method("Ljava/io/DataInputStream;", "readInt", "I", &[]),
            Some(&test_invocation(vec![data_stream.clone()]))
        ),
        Some(DexExecutionResult::Int(0x0102))
    );
    assert_eq!(
        program.invoke_method(
            &test_method("Ljava/io/DataInputStream;", "readLong", "J", &[]),
            Some(&test_invocation(vec![data_stream.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(i64::MIN | 5)))
    );
    let Some(DexExecutionResult::Throw(exception)) = program.invoke_method(
        &test_method("Ljava/io/DataInputStream;", "readInt", "I", &[]),
        Some(&test_invocation(vec![data_stream])),
    ) else {
        panic!("readInt on a two byte remainder should throw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/io/EOFException;")
    );
}

impl Drop for GuestIoFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).ok();
    }
}

#[test]
fn libcore_file_output_stream_append_flag_keeps_or_truncates_existing_content() {
    // cite: libcore FileOutputStream.java#FileOutputStream
    let fixture = GuestIoFixture::new("output_stream_append");
    let program = fixture.program();
    let files = fixture.private.join("files");
    fs::create_dir_all(&files).expect("files directory should exist");
    fs::write(files.join("kept.txt"), b"abc").expect("existing file");
    fs::write(files.join("cut.txt"), b"abc").expect("existing file");
    let open = |name: &str, append: i32| {
        let file = file_value(&program, &format!("/data/user/0/com.example/files/{name}"));
        let opened = program.fw().try_new_java_object(
            "Ljava/io/FileOutputStream;",
            &["Ljava/io/File;", "Z"],
            &[file, DexValue::Int(append)],
            0,
        );
        assert!(opened.expect("no engine error").is_ok());
    };

    open("kept.txt", 1);
    open("created.txt", 1);
    open("cut.txt", 0);
    assert_eq!(fs::read(files.join("kept.txt")).expect("kept"), b"abc");
    assert!(files.join("created.txt").is_file());
    assert_eq!(fs::read(files.join("cut.txt")).expect("cut"), b"");
}

#[test]
fn libcore_jar_file_with_verify_returns_the_signing_certificate_of_a_signed_entry() {
    // cite: libcore JarFile.java#JarFile, getEntry, getInputStream
    // cite: libcore JarEntry.java#getCodeSigners
    let fixture = GuestIoFixture::new("jar_file");
    let program = fixture.program();
    let files = fixture.private.join("files");
    fs::create_dir_all(&files).expect("files directory should exist");
    fs::write(
        files.join("entry.jar"),
        include_bytes!("fixtures/jar/entry.jar"),
    )
    .expect("jar fixture");
    let jar = program.allocate_object_descriptor("Ljava/util/jar/JarFile;");
    let construct = java_io_method(
        "Ljava/util/jar/JarFile;",
        "<init>",
        "V",
        &["Ljava/io/File;", "Z"],
    );
    let get_entry = java_io_method(
        "Ljava/util/jar/JarFile;",
        "getEntry",
        "Ljava/util/zip/ZipEntry;",
        &["Ljava/lang/String;"],
    );
    let get_signers = java_io_method(
        "Ljava/util/jar/JarEntry;",
        "getCodeSigners",
        "[Ljava/security/CodeSigner;",
        &[],
    );
    assert_eq!(
        program.invoke_method(
            &construct,
            Some(&test_invocation(vec![
                jar.clone(),
                file_value(&program, "/data/user/0/com.example/files/entry.jar"),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let entry_type = "Ljava/util/zip/ZipEntry;";
    let absent = [string_value("absent.json")];
    let missing = call(&program, &jar, "getEntry", &[STRING], entry_type, &absent);
    assert_eq!(missing, DexValue::Null);
    let Some(DexExecutionResult::Value(entry)) = program.invoke_method(
        &get_entry,
        Some(&test_invocation(vec![
            jar,
            DexValue::String(std::rc::Rc::from("entry.json")),
        ])),
    ) else {
        panic!("entry.json should be found");
    };
    let Some(DexExecutionResult::Value(signers)) =
        program.invoke_method(&get_signers, Some(&test_invocation(vec![entry])))
    else {
        panic!("getCodeSigners should return a value");
    };
    assert_eq!(program.array_len(&signers), Some(1));
}

// cite: libcore FileOutputStream.java#FileOutputStream
// cite: libcore File.java#getCanonicalPath
#[test]
fn file_output_stream_opened_by_name_appends_only_when_asked() {
    let fixture = GuestIoFixture::new("output_stream_by_name");
    let program = fixture.program();
    let class = "Ljava/io/FileOutputStream;";
    let path = fixture.private.join("files/log.txt");
    fs::create_dir_all(path.parent().expect("test path should have a parent"))
        .expect("output stream parent should exist");
    let guest_path = "/data/user/0/com.example/files/log.txt";
    for (parameters, flags, byte, expected) in [
        (vec![STRING], vec![], b'a', "a"),
        (vec![STRING, "Z"], vec![DexValue::Int(1)], b'b', "ab"),
        (vec![STRING, "Z"], vec![DexValue::Int(0)], b'c', "c"),
    ] {
        let mut arguments = vec![string_value(guest_path)];
        arguments.extend(flags);
        let stream = construct(&program, class, &parameters, &arguments);
        call(
            &program,
            &stream,
            "write",
            &["I"],
            "V",
            &[DexValue::Int(i32::from(byte))],
        );
        call(&program, &stream, "close", &[], "V", &[]);
        assert_eq!(fs::read_to_string(&path).expect("written file"), expected);
    }
    let unnamed = program
        .fw()
        .try_new_java_object(class, &[STRING], &[DexValue::Null], 0)
        .expect("no engine error");
    let Err(DexExecutionResult::Throw(exception)) = unnamed else {
        panic!("a null name should throw");
    };
    assert!(program.value_matches_type(&exception, "Ljava/lang/NullPointerException;"));
    assert_eq!(
        call_library(
            &program,
            "Ljava/io/File;",
            "getCanonicalPath()Ljava/lang/String;",
            vec![file_value(
                &program,
                "/data/user/0/com.example/files/../files/log.txt"
            )]
        ),
        string_outcome(guest_path)
    );
    assert_eq!(
        call_library(
            &program,
            "Ljava/io/File;",
            "getCanonicalPath()Ljava/lang/String;",
            vec![file_value(&program, "/system/lib/../fonts")]
        ),
        string_outcome("/system/fonts")
    );
}

// cite: libcore ZipOutputStream.java#putNextEntry, closeEntry, setComment
// cite: libcore ZipInputStream.java#getNextEntry
// cite: libcore ZipFile.java#ZipFile, entries, getEntry, getInputStream, getComment
// cite: libcore GZIPInputStream.java#read
#[test]
fn zip_files_are_written_and_read_back() {
    const ENTRY: &str = "Ljava/util/zip/ZipEntry;";
    const INPUT: &str = "Ljava/io/InputStream;";
    const OUTPUT: &str = "Ljava/io/OutputStream;";
    let fixture = GuestIoFixture::new("zip_files");
    let program = fixture.program();
    let files = fixture.private.join("files");
    fs::create_dir_all(&files).expect("files directory should exist");
    let path = |name: &str| string_value(&format!("/data/user/0/com.example/files/{name}"));
    let new = |class: &str, parameters: &[&str], arguments: &[DexValue]| {
        construct(&program, class, parameters, arguments)
    };
    let ask = |receiver: &DexValue, name: &str, result: &str| {
        call(&program, receiver, name, &[], result, &[])
    };
    let read_all = |stream: &DexValue| -> Vec<u8> {
        let bytes = ask(stream, "readAllBytes", "[B");
        let values = program.array_to_vec(&bytes).expect("bytes");
        values
            .iter()
            .map(|value| match value {
                DexValue::Int(byte) => *byte as u8,
                other => panic!("not a byte: {other}"),
            })
            .collect()
    };
    let bytes = |bytes: &[u8]| {
        let values = bytes.iter().map(|byte| DexValue::Int((*byte as i8).into()));
        program.allocate_filled_array("[B".to_owned(), values.collect())
    };
    let long_text = b"pack my box with five dozen jugs ".repeat(3000);

    let file = new("Ljava/io/FileOutputStream;", &[STRING], &[path("made.zip")]);
    let zip = new("Ljava/util/zip/ZipOutputStream;", &[OUTPUT], &[file]);
    let comment = [string_value("by hand")];
    call(&program, &zip, "setComment", &[STRING], "V", &comment);
    for (name, content) in [("a/", &b""[..]), ("a/long.txt", &long_text)] {
        let entry = new(ENTRY, &[STRING], &[string_value(name)]);
        call(&program, &zip, "putNextEntry", &[ENTRY], "V", &[entry]);
        call(&program, &zip, "write", &["[B"], "V", &[bytes(content)]);
        ask(&zip, "closeEntry", "V");
    }
    ask(&zip, "close", "V");
    assert!(fs::metadata(files.join("made.zip")).expect("zip").len() < 3000);

    let file = new("Ljava/io/FileInputStream;", &[STRING], &[path("made.zip")]);
    let stream = new("Ljava/util/zip/ZipInputStream;", &[INPUT], &[file]);
    let folder = ask(&stream, "getNextEntry", ENTRY);
    assert_eq!(ask(&folder, "isDirectory", "Z"), DexValue::Int(1));
    let entry = ask(&stream, "getNextEntry", ENTRY);
    assert_eq!(text(&program, &entry), "a/long.txt");
    assert!(read_all(&stream) == long_text);
    assert_eq!(ask(&stream, "getNextEntry", ENTRY), DexValue::Null);

    let zip = new("Ljava/util/zip/ZipFile;", &[STRING], &[path("made.zip")]);
    assert_eq!(ask(&zip, "size", "I"), DexValue::Int(2));
    assert_eq!(ask(&zip, "getComment", STRING), string_value("by hand"));
    let find = |name: &str| {
        let name = [string_value(name)];
        call(&program, &zip, "getEntry", &[STRING], ENTRY, &name)
    };
    assert_eq!(ask(&find("a"), "getSize", "J"), DexValue::Long(0));
    assert_eq!(find("b"), DexValue::Null);
    let entry = find("a/long.txt");
    assert_eq!(
        ask(&entry, "getSize", "J"),
        DexValue::Long(long_text.len() as i64)
    );
    let content = call(&program, &zip, "getInputStream", &[ENTRY], INPUT, &[entry]);
    assert!(read_all(&content) == long_text);
    ask(&zip, "close", "V");

    let mut packed = flate2::read::GzEncoder::new(&long_text[..], flate2::Compression::fast());
    let mut gzip = Vec::new();
    std::io::Read::read_to_end(&mut packed, &mut gzip).expect("gzip");
    let source = new("Ljava/io/ByteArrayInputStream;", &["[B"], &[bytes(&gzip)]);
    let stream = new("Ljava/util/zip/GZIPInputStream;", &[INPUT], &[source]);
    assert!(read_all(&stream) == long_text);

    fs::write(files.join("broken.zip"), b"not a zip file").expect("broken zip");
    let broken = program.allocate_object_descriptor("Ljava/util/zip/ZipFile;");
    assert_eq!(
        thrown_class(call_library(
            &program,
            "Ljava/util/zip/ZipFile;",
            "<init>(Ljava/lang/String;)V",
            vec![broken, path("broken.zip")]
        )),
        "Ljava/util/zip/ZipException;"
    );
}

// cite: libcore RandomAccessFile.java#RandomAccessFile, writeInt, seek, readInt, length, setLength, getFilePointer, close
#[test]
fn a_random_access_file_is_read_and_written_in_place() {
    const FILE: &str = "Ljava/io/RandomAccessFile;";
    let fixture = GuestIoFixture::new("random_access");
    let program = fixture.program();
    let files = fixture.private.join("files");
    fs::create_dir_all(&files).expect("files directory should exist");
    let open = |name: &str, mode: &str| {
        let file = program.allocate_object_descriptor(FILE);
        let path = string_value(&format!("/data/user/0/com.example/files/{name}"));
        let outcome = call_library(
            &program,
            FILE,
            "<init>(Ljava/lang/String;Ljava/lang/String;)V",
            vec![file.clone(), path, string_value(mode)],
        );
        (file, outcome)
    };
    let (file, opened) = open("data.bin", "rw");
    assert_eq!(opened, Some(DexExecutionResult::Void));
    let ask = |name: &str, result: &str| call(&program, &file, name, &[], result, &[]);
    let write = |value: i32| {
        let value = [DexValue::Int(value)];
        call(&program, &file, "writeInt", &["I"], "V", &value);
    };
    let seek = |to: i64| call(&program, &file, "seek", &["J"], "V", &[DexValue::Long(to)]);

    write(1);
    write(0x0203_0405);
    seek(4);
    assert_eq!(ask("readInt", "I"), DexValue::Int(0x0203_0405));
    assert_eq!(ask("read", "I"), DexValue::Int(-1));
    seek(0);
    write(-2);
    assert_eq!(ask("length", "J"), DexValue::Long(8));
    seek(7);
    let shorter = [DexValue::Long(5)];
    call(&program, &file, "setLength", &["J"], "V", &shorter);
    assert_eq!(ask("getFilePointer", "J"), DexValue::Long(5));
    ask("close", "V");
    assert_eq!(
        fs::read(files.join("data.bin")).expect("data"),
        [0xff, 0xff, 0xff, 0xfe, 2]
    );
    assert_eq!(
        thrown_text(
            &program,
            call_library(&program, FILE, "length()J", vec![file.clone()])
        ),
        "java.io.IOException: fstat failed: EBADF (Bad file descriptor)"
    );
    assert_eq!(
        thrown_class(open("absent.bin", "r").1),
        "Ljava/io/FileNotFoundException;"
    );
}

// cite: libcore File.java#getParent, toURI, compareTo, setLastModified, lastModified, getUsableSpace, canExecute, createTempFile, toPath
#[test]
fn a_file_answers_every_question_android_answers() {
    const FILE: &str = "Ljava/io/File;";
    const TEXT: &str = "Ljava/lang/String;";
    let fixture = GuestIoFixture::new("whole_file");
    let program = fixture.program();
    let directory = fixture.private.join("files");
    fs::create_dir_all(&directory).expect("files directory should exist");
    fs::write(directory.join("a b.txt"), b"text").expect("test file");
    let file = file_value(&program, "/data/user/0/com.example/files/a b.txt");
    let ask = |name: &str, result: &str| call(&program, &file, name, &[], result, &[]);

    let parent = "/data/user/0/com.example/files";
    assert_eq!(ask("getParent", TEXT), string_value(parent));
    let uri = ask("toURI", "Ljava/net/URI;");
    assert_eq!(
        call(&program, &uri, "toString", &[], TEXT, &[]),
        string_value("file:/data/user/0/com.example/files/a%20b.txt")
    );
    let again = construct(&program, FILE, &["Ljava/net/URI;"], &[uri]);
    assert_eq!(
        call(&program, &file, "compareTo", &[FILE], "I", &[again]),
        DexValue::Int(0)
    );
    let time = [DexValue::Long(1_700_000_000_000)];
    assert_eq!(
        call(&program, &file, "setLastModified", &["J"], "Z", &time),
        DexValue::Int(1)
    );
    assert_eq!(ask("lastModified", "J"), time[0]);
    assert_eq!(ask("canExecute", "Z"), DexValue::Int(0));
    assert!(matches!(ask("getUsableSpace", "J"), DexValue::Long(1..)));
    let as_path = ask("toPath", "Ljava/nio/file/Path;");
    let shown = call(&program, &as_path, "toString", &[], STRING, &[]);
    assert_eq!(
        text(&program, &shown),
        "/data/user/0/com.example/files/a b.txt"
    );
    let names = [string_value("new"), DexValue::Null];
    let made = call_static(
        &program,
        FILE,
        "createTempFile",
        &[TEXT, TEXT],
        FILE,
        &names,
    );
    let made = file_path(&program, Some(DexExecutionResult::Value(made)));
    let made = made
        .strip_prefix("/data/user/0/com.example/cache/")
        .expect("the app's cache folder");
    assert!(fixture.private.join("cache").join(made).is_file());
}

// cite: libcore Files.java#write, readAllBytes, readAllLines, newBufferedReader, exists, size, list, createDirectories
// cite: libcore FileChannel.java#open
#[test]
fn nio_files_write_read_and_list_inside_the_app_folder() {
    const PATH: &str = "Ljava/nio/file/Path;";
    const FILES: &str = "Ljava/nio/file/Files;";
    const OPEN_OPTIONS: &str = "[Ljava/nio/file/OpenOption;";
    const CHARSET: &str = "Ljava/nio/charset/Charset;";
    const LIST: &str = "Ljava/util/List;";
    const CHANNEL: &str = "Ljava/nio/channels/FileChannel;";
    const BUFFER: &str = "Ljava/nio/ByteBuffer;";
    let fixture = GuestIoFixture::new("nio_files");
    let program = fixture.program();
    let files = fixture.private.join("files");
    fs::create_dir_all(&files).expect("files directory should exist");
    let path = |name: &str| {
        let more = program.allocate_filled_array("[Ljava/lang/String;".to_owned(), Vec::new());
        let name = string_value(&format!("/data/user/0/com.example/files/{name}"));
        call_static(
            &program,
            "Ljava/nio/file/Paths;",
            "get",
            &[STRING, "[Ljava/lang/String;"],
            PATH,
            &[name, more],
        )
    };
    let empty = |class: &str| program.allocate_filled_array(class.to_owned(), Vec::new());
    let files_call = |name: &str, parameters: &[&str], result: &str, arguments: &[DexValue]| {
        call_static(&program, FILES, name, parameters, result, arguments)
    };
    let bytes = |bytes: &[u8]| {
        let values = bytes.iter().map(|byte| DexValue::Int((*byte as i8).into()));
        program.allocate_filled_array("[B".to_owned(), values.collect())
    };

    let note = path("note.txt");
    let content = [note.clone(), bytes(b"one\ntwo\n"), empty(OPEN_OPTIONS)];
    files_call("write", &[PATH, "[B", OPEN_OPTIONS], PATH, &content);
    assert_eq!(
        fs::read(files.join("note.txt")).expect("written"),
        b"one\ntwo\n"
    );
    assert_eq!(
        files_call("size", &[PATH], "J", &[note.clone()]),
        DexValue::Long(8)
    );
    let link_options = "[Ljava/nio/file/LinkOption;";
    let exists = files_call(
        "exists",
        &[PATH, link_options],
        "Z",
        &[note.clone(), empty(link_options)],
    );
    assert_eq!(exists, DexValue::Int(1));

    let read = files_call("readAllBytes", &[PATH], "[B", &[note.clone()]);
    assert_eq!(program.array_to_vec(&read).expect("bytes").len(), 8);
    let lines = files_call("readAllLines", &[PATH], LIST, &[note.clone()]);
    assert_eq!(
        call(&program, &lines, "size", &[], "I", &[]),
        DexValue::Int(2)
    );
    let index = [DexValue::Int(1)];
    let second = call(
        &program,
        &lines,
        "get",
        &["I"],
        "Ljava/lang/Object;",
        &index,
    );
    assert_eq!(text(&program, &second), "two");
    let name = [string_value("UTF-8")];
    let utf8 = call_static(&program, CHARSET, "forName", &[STRING], CHARSET, &name);
    let reader = files_call(
        "newBufferedReader",
        &[PATH, CHARSET],
        "Ljava/io/BufferedReader;",
        &[note.clone(), utf8],
    );
    let first = call(&program, &reader, "readLine", &[], STRING, &[]);
    assert_eq!(text(&program, &first), "one");

    let open = [note.clone(), empty(OPEN_OPTIONS)];
    let channel = call_static(
        &program,
        CHANNEL,
        "open",
        &[PATH, OPEN_OPTIONS],
        CHANNEL,
        &open,
    );
    let size = [DexValue::Int(5)];
    let buffer = call_static(&program, BUFFER, "allocate", &["I"], BUFFER, &size);
    let count = call(&program, &channel, "read", &[BUFFER], "I", &[buffer]);
    assert_eq!(count, DexValue::Int(5));
    assert_eq!(
        call(&program, &channel, "position", &[], "J", &[]),
        DexValue::Long(5)
    );
    call(&program, &channel, "close", &[], "V", &[]);

    let attributes = "[Ljava/nio/file/attribute/FileAttribute;";
    let made = [path("sub/inner"), empty(attributes)];
    files_call("createDirectories", &[PATH, attributes], PATH, &made);
    assert!(files.join("sub/inner").is_dir());
    let listed = files_call("list", &[PATH], "Ljava/util/stream/Stream;", &[path("sub")]);
    let count = call(&program, &listed, "count", &[], "J", &[]);
    assert_eq!(count, DexValue::Long(1));
    files_call("delete", &[PATH], "V", &[note]);
    assert!(!files.join("note.txt").exists());
}

// cite: libcore UnixException.java#translateToIOException
#[test]
fn nio_files_refuse_a_path_outside_the_app_folders() {
    let fixture = GuestIoFixture::new("nio_outside");
    let program = fixture.program();
    let more = program.allocate_filled_array("[Ljava/lang/String;".to_owned(), Vec::new());
    let name = string_value("/data/user/0/com.other/files/secret.txt");
    let path = call_static(
        &program,
        "Ljava/nio/file/Paths;",
        "get",
        &[STRING, "[Ljava/lang/String;"],
        "Ljava/nio/file/Path;",
        &[name, more],
    );
    let refused = program.fw().call_java_static(
        "Ljava/nio/file/Files;",
        "readAllBytes",
        &["Ljava/nio/file/Path;"],
        "[B",
        &[path],
        0,
    );
    let error = refused.expect_err("a path outside the app's folders is refused");
    assert!(
        error.to_string().contains("AccessDeniedException"),
        "{error}"
    );
}

fn corner(name: &str) -> String {
    let fixture = GuestIoFixture::new(&format!("corner_{name}"));
    let dex_file = crate::dex::parse_dex_file(
        "library_corners.dex",
        include_bytes!("fixtures/library_corners.dex").to_vec(),
    )
    .expect("library corners DEX should parse");
    let program = DexProgram::with_guest_filesystem(
        vec![dex_file],
        "com.example",
        fixture.private.clone(),
        fixture.shared.clone(),
    )
    .expect("guest filesystem program should initialize");
    fs::create_dir_all(fixture.private.join("files")).expect("files directory should exist");
    let folder = [string_value("/data/user/0/com.example/files")];
    let needs_folder = ![
        "memory",
        "objects",
        "record",
        "dictionary",
        "checksum",
        "patterns",
    ]
    .contains(&name);
    let (parameters, arguments): (&[&str], &[DexValue]) = if needs_folder {
        (&[STRING], &folder)
    } else {
        (&[], &[])
    };
    let answer = call_static(
        &program,
        "LLibraryCorners;",
        name,
        parameters,
        STRING,
        arguments,
    );
    text(&program, &answer)
}

// cite: libcore ObjectOutputStream.java#writeObject, defaultWriteObject
// cite: libcore ObjectInputStream.java#readObject, defaultReadObject
#[test]
fn ordinary_objects_are_written_to_a_stream_and_read_back() {
    assert_eq!(corner("objects"), "5 lamp read 3 true 2 true text 12 2");
}

// cite: libcore Memory.java#peekLong
#[test]
fn raw_memory_functions_are_there_and_say_that_they_cannot_work() {
    assert_eq!(
        corner("memory"),
        "peekLong java.lang.UnsupportedOperationException: libcore.io.Memory.peekLongNative: \
         no raw memory addresses in this engine"
    );
}

// cite: libcore ObjectInputStream.java#readRecord
#[test]
fn a_record_is_written_to_a_stream_and_read_back() {
    assert_eq!(corner("record"), "7 -8 true nine 0.5 values 8.5");
}

// cite: libcore Deflater.java#setDictionary
// cite: libcore Inflater.java#setDictionary, needsDictionary
#[test]
fn a_preset_dictionary_works_both_ways_and_reads_zlibs_own_stream() {
    assert_eq!(
        corner("dictionary"),
        "true true !hello world, hello again true !hello world, hello again true"
    );
}

// cite: libcore CRC32.java#update
#[test]
fn a_checksum_reads_a_direct_buffer() {
    assert_eq!(corner("checksum"), "cbf43926");
}

// cite: libcore Pattern.java#compile
// cite: libcore String.java#matches
#[test]
fn a_bad_pattern_throws_and_matches_looks_ahead() {
    assert_eq!(corner("patterns"), "true a[b 3");
}

// cite: libcore File.java#setReadOnly, setWritable, canWrite
// cite: libcore Files.java#getPosixFilePermissions, getOwner
#[test]
fn a_read_only_file_refuses_writes_until_it_is_writable_again() {
    assert_eq!(
        corner("permissions"),
        "true false true refused r-------- true true false"
    );
}

// cite: libcore Files.java#createLink, createSymbolicLink
// cite: libcore FileSystem.java#getFileStores
#[test]
fn links_are_refused_and_the_list_of_file_stores_ends() {
    assert_eq!(
        corner("links"),
        "AccessDeniedException FileSystemException 0"
    );
}

// cite: libcore StandardCopyOption.java#COPY_ATTRIBUTES
#[test]
fn a_copy_with_attributes_keeps_the_time() {
    assert_eq!(corner("copy"), "[text] 1600000000000");
}

// cite: libcore SimpleAsynchronousFileChannelImpl.java#implRead, implWrite, implLock
#[test]
fn an_asynchronous_channel_writes_locks_and_reads() {
    assert_eq!(corner("async"), "3 true 2 bc");
}

// cite: libcore PollingWatchService.java#register
#[test]
fn a_folder_watcher_sees_a_new_file() {
    assert_eq!(corner("watch"), "new.txt");
}
