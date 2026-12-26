use std::rc::Rc;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::framework::vm::FrameworkVm;

const PARCEL: &str = "Landroid/os/Parcel;";
const BINDER: &str = "Landroid/os/Binder;";
const STRING: &str = "Ljava/lang/String;";
const ECHO_BINDER: &str = "Ltest/EchoBinder;";
const DESCRIPTOR: &str = "test.IEcho";

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexExecutionResult {
    program
        .invoke_method(
            &test_method(class, name, return_type, parameters),
            Some(&test_invocation(arguments)),
        )
        .unwrap_or_else(|| panic!("{class}.{name} is not implemented"))
}

fn text(value: &str) -> DexValue {
    DexValue::String(Rc::from(value))
}

fn new_parcel(program: &DexProgram) -> DexValue {
    match invoke(program, PARCEL, "obtain", PARCEL, &[], vec![]) {
        DexExecutionResult::Value(parcel) => parcel,
        other => panic!("obtain returned {other:?}"),
    }
}

fn call(
    program: &DexProgram,
    parcel: &DexValue,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    mut arguments: Vec<DexValue>,
) -> DexExecutionResult {
    arguments.insert(0, parcel.clone());
    invoke(program, PARCEL, name, return_type, parameters, arguments)
}

fn read_int(program: &DexProgram, parcel: &DexValue) -> i32 {
    match call(program, parcel, "readInt", "I", &[], vec![]) {
        DexExecutionResult::Int(value) => value,
        other => panic!("readInt returned {other:?}"),
    }
}

fn write_int(program: &DexProgram, parcel: &DexValue, value: i32) {
    call(
        program,
        parcel,
        "writeInt",
        "V",
        &["I"],
        vec![DexValue::Int(value)],
    );
}

fn position(program: &DexProgram, parcel: &DexValue) -> i32 {
    match call(program, parcel, "dataPosition", "I", &[], vec![]) {
        DexExecutionResult::Int(value) => value,
        other => panic!("dataPosition returned {other:?}"),
    }
}

fn size(program: &DexProgram, parcel: &DexValue) -> i32 {
    match call(program, parcel, "dataSize", "I", &[], vec![]) {
        DexExecutionResult::Int(value) => value,
        other => panic!("dataSize returned {other:?}"),
    }
}

fn set_position(program: &DexProgram, parcel: &DexValue, position: i32) {
    call(
        program,
        parcel,
        "setDataPosition",
        "V",
        &["I"],
        vec![DexValue::Int(position)],
    );
}

fn write_token(program: &DexProgram, parcel: &DexValue, descriptor: &str) {
    call(
        program,
        parcel,
        "writeInterfaceToken",
        "V",
        &[STRING],
        vec![text(descriptor)],
    );
}

fn read_string(program: &DexProgram, parcel: &DexValue) -> DexValue {
    match call(program, parcel, "readString", STRING, &[], vec![]) {
        DexExecutionResult::Value(value) => value,
        other => panic!("readString returned {other:?}"),
    }
}

fn thrown_class(result: DexExecutionResult) -> String {
    match result {
        DexExecutionResult::Throw(exception) => value_class_descriptor(&exception)
            .expect("class")
            .to_owned(),
        other => panic!("expected a thrown exception, got {other:?}"),
    }
}

fn echo_binder_dex() -> Vec<u8> {
    const ENFORCE: Op = Op::InvokeVirtual {
        owner: PARCEL,
        name: "enforceInterface",
        return_type: "V",
        parameters: &[STRING],
        registers: &[5, 0],
    };
    build_dex(&TestClass {
        descriptor: ECHO_BINDER,
        superclass: BINDER,
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "onTransact",
                return_type: "Z",
                parameters: &["I", PARCEL, PARCEL, "I"],
                constructor: false,
                registers: 8,
                code: vec![
                    Op::ConstString(0, DESCRIPTOR),
                    ENFORCE,
                    Op::InvokeVirtual {
                        owner: PARCEL,
                        name: "readInt",
                        return_type: "I",
                        parameters: &[],
                        registers: &[5],
                    },
                    Op::MoveResult(1),
                    Op::MulLit8(1, 1, 2),
                    Op::InvokeVirtual {
                        owner: PARCEL,
                        name: "writeNoException",
                        return_type: "V",
                        parameters: &[],
                        registers: &[6],
                    },
                    Op::InvokeVirtual {
                        owner: PARCEL,
                        name: "writeInt",
                        return_type: "V",
                        parameters: &["I"],
                        registers: &[6, 1],
                    },
                    Op::Const4(2, 1),
                    Op::Return(2),
                ],
            },
        ],
    })
}

fn echo_program() -> (DexProgram, DexValue) {
    let dex_file = crate::dex::parse_dex_file("echo_binder.dex", echo_binder_dex())
        .expect("echo binder dex should parse");
    let program = DexProgram::new(vec![dex_file]);
    let binder = program.allocate_object(ECHO_BINDER.to_owned());
    (program, binder)
}

fn transact(
    program: &DexProgram,
    binder: &DexValue,
    data: &DexValue,
    reply: &DexValue,
) -> DexExecutionResult {
    invoke(
        program,
        BINDER,
        "transact",
        "Z",
        &["I", PARCEL, PARCEL, "I"],
        vec![
            binder.clone(),
            DexValue::Int(1),
            data.clone(),
            reply.clone(),
            DexValue::Int(0),
        ],
    )
}

// cite: frameworks-native Parcel.cpp#writeAligned, writeInplace, readAligned
// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_writeString16
#[test]
fn parcel_layout_pads_strings_to_four_bytes_and_reads_past_the_end_as_zero() {
    let (program, _) = echo_program();
    let parcel = new_parcel(&program);
    write_int(&program, &parcel, 7);
    call(
        &program,
        &parcel,
        "writeLong",
        "V",
        &["J"],
        vec![DexValue::Long(-5)],
    );
    call(
        &program,
        &parcel,
        "writeString",
        "V",
        &[STRING],
        vec![text("hi")],
    );
    call(
        &program,
        &parcel,
        "writeString",
        "V",
        &[STRING],
        vec![DexValue::Null],
    );
    assert_eq!(size(&program, &parcel), 4 + 8 + 12 + 4);

    set_position(&program, &parcel, 0);
    assert_eq!(read_int(&program, &parcel), 7);
    assert_eq!(
        call(&program, &parcel, "readLong", "J", &[], vec![]),
        DexExecutionResult::Value(DexValue::Long(-5))
    );
    assert_eq!(read_string(&program, &parcel), text("hi"));
    assert_eq!(read_string(&program, &parcel), DexValue::Null);
    assert_eq!(read_int(&program, &parcel), 0);
}

// cite: frameworks-native Parcel.cpp#setDataPosition, finishWrite
#[test]
fn parcel_overwrite_at_an_earlier_position_keeps_the_size_like_safe_parcel_headers() {
    let (program, _) = echo_program();
    let parcel = new_parcel(&program);
    let start = position(&program, &parcel);
    write_int(&program, &parcel, 0);
    write_int(&program, &parcel, 99);
    let end = position(&program, &parcel);
    set_position(&program, &parcel, start);
    write_int(&program, &parcel, end - start);
    set_position(&program, &parcel, end);
    assert_eq!(size(&program, &parcel), 8);
    set_position(&program, &parcel, 0);
    assert_eq!(read_int(&program, &parcel), 8);
    assert_eq!(read_int(&program, &parcel), 99);
}

// cite: frameworks-native Parcel.cpp#writeInterfaceToken, enforceInterface
// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_enforceInterface
#[test]
fn parcel_enforce_interface_accepts_its_own_token_and_rejects_another() {
    let (program, _) = echo_program();
    let parcel = new_parcel(&program);
    write_token(&program, &parcel, DESCRIPTOR);
    assert_eq!(size(&program, &parcel), 12 + 4 + 24);
    set_position(&program, &parcel, 0);
    assert_eq!(
        call(
            &program,
            &parcel,
            "enforceInterface",
            "V",
            &[STRING],
            vec![text(DESCRIPTOR)]
        ),
        DexExecutionResult::Void
    );
    set_position(&program, &parcel, 0);
    assert_eq!(
        thrown_class(call(
            &program,
            &parcel,
            "enforceInterface",
            "V",
            &[STRING],
            vec![text("other.IEcho")]
        )),
        "Ljava/lang/SecurityException;"
    );
}

// cite: frameworks-base Parcel.java#createIntArray, writeIntArray
// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_createByteArray
#[test]
fn parcel_arrays_round_trip_and_reject_lengths_beyond_the_data() {
    let (program, _) = echo_program();
    let parcel = new_parcel(&program);
    let ints =
        program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(3), DexValue::Int(-4)]);
    let bytes = program.allocate_filled_array(
        "[B".to_owned(),
        vec![DexValue::Int(1), DexValue::Int(-2), DexValue::Int(3)],
    );
    call(&program, &parcel, "writeIntArray", "V", &["[I"], vec![ints]);
    call(
        &program,
        &parcel,
        "writeByteArray",
        "V",
        &["[B"],
        vec![bytes],
    );
    call(
        &program,
        &parcel,
        "writeByteArray",
        "V",
        &["[B"],
        vec![DexValue::Null],
    );
    write_int(&program, &parcel, 1000);

    set_position(&program, &parcel, 0);
    let DexExecutionResult::Value(ints) =
        call(&program, &parcel, "createIntArray", "[I", &[], vec![])
    else {
        panic!("createIntArray returned no value");
    };
    assert_eq!(
        program.array_to_vec(&ints),
        Some(vec![DexValue::Int(3), DexValue::Int(-4)])
    );
    let DexExecutionResult::Value(bytes) =
        call(&program, &parcel, "createByteArray", "[B", &[], vec![])
    else {
        panic!("createByteArray returned no value");
    };
    assert_eq!(
        program.array_to_vec(&bytes),
        Some(vec![DexValue::Int(1), DexValue::Int(-2), DexValue::Int(3)])
    );
    assert_eq!(
        call(&program, &parcel, "createByteArray", "[B", &[], vec![]),
        DexExecutionResult::Value(DexValue::Null)
    );
    assert_eq!(
        call(&program, &parcel, "createByteArray", "[B", &[], vec![]),
        DexExecutionResult::Value(DexValue::Null)
    );
}

// cite: frameworks-base Binder.java#transact
// cite: frameworks-base Parcel.java#writeNoException, readException
#[test]
fn binder_transact_runs_the_guest_on_transact_and_rewinds_only_the_reply() {
    let (program, binder) = echo_program();
    let data = new_parcel(&program);
    let reply = new_parcel(&program);
    write_token(&program, &data, DESCRIPTOR);
    write_int(&program, &data, 21);

    assert_eq!(
        transact(&program, &binder, &data, &reply),
        DexExecutionResult::Int(1)
    );

    assert_eq!(position(&program, &data), size(&program, &data));
    assert_eq!(position(&program, &reply), 0);
    assert_eq!(
        call(&program, &reply, "readException", "V", &[], vec![]),
        DexExecutionResult::Void
    );
    assert_eq!(read_int(&program, &reply), 42);
}

// cite: frameworks-base Binder.java#transact
#[test]
fn binder_transact_lets_a_guest_exception_escape_without_touching_the_reply() {
    let (program, binder) = echo_program();
    let data = new_parcel(&program);
    let reply = new_parcel(&program);
    write_token(&program, &data, "wrong.IEcho");
    write_int(&program, &data, 21);

    assert_eq!(
        thrown_class(transact(&program, &binder, &data, &reply)),
        "Ljava/lang/SecurityException;"
    );
    assert_eq!(size(&program, &reply), 0);
}

// cite: frameworks-base Binder.java#attachInterface, queryLocalInterface, getInterfaceDescriptor, onTransact
#[test]
fn binder_descriptor_owner_and_interface_transaction_follow_binder_java() {
    let (program, binder) = echo_program();
    let owner = program.allocate_object(ECHO_BINDER.to_owned());
    invoke(
        &program,
        BINDER,
        "attachInterface",
        "V",
        &["Landroid/os/IInterface;", STRING],
        vec![binder.clone(), owner.clone(), text(DESCRIPTOR)],
    );
    let query = |descriptor: &str| {
        invoke(
            &program,
            BINDER,
            "queryLocalInterface",
            "Landroid/os/IInterface;",
            &[STRING],
            vec![binder.clone(), text(descriptor)],
        )
    };
    assert_eq!(query(DESCRIPTOR), DexExecutionResult::Value(owner));
    assert_eq!(
        query("other.IEcho"),
        DexExecutionResult::Value(DexValue::Null)
    );

    let reply = new_parcel(&program);
    let data = new_parcel(&program);
    let interface_transaction = i32::from_be_bytes(*b"_NTF");
    let on_transact = |code: i32| {
        invoke(
            &program,
            BINDER,
            "onTransact",
            "Z",
            &["I", PARCEL, PARCEL, "I"],
            vec![
                binder.clone(),
                DexValue::Int(code),
                data.clone(),
                reply.clone(),
                DexValue::Int(0),
            ],
        )
    };
    assert_eq!(
        on_transact(interface_transaction),
        DexExecutionResult::Int(1)
    );
    set_position(&program, &reply, 0);
    assert_eq!(read_string(&program, &reply), text(DESCRIPTOR));
    assert_eq!(on_transact(12345), DexExecutionResult::Int(0));
}

fn write_strong_binder(program: &DexProgram, parcel: &DexValue, binder: DexValue) {
    call(
        program,
        parcel,
        "writeStrongBinder",
        "V",
        &["Landroid/os/IBinder;"],
        vec![binder],
    );
}

fn read_strong_binder(program: &DexProgram, parcel: &DexValue) -> DexValue {
    match call(
        program,
        parcel,
        "readStrongBinder",
        "Landroid/os/IBinder;",
        &[],
        vec![],
    ) {
        DexExecutionResult::Value(value) => value,
        other => panic!("readStrongBinder returned {other:?}"),
    }
}

// cite: frameworks-native Parcel.cpp#flattenBinder, finishFlattenBinder, unflattenBinder, readObject
// cite: bionic binder.h#flat_binder_object
#[test]
fn parcel_strong_binder_round_trips_the_same_local_object_and_a_null() {
    let (program, binder) = echo_program();
    let parcel = new_parcel(&program);
    write_strong_binder(&program, &parcel, binder.clone());
    write_strong_binder(&program, &parcel, DexValue::Null);
    assert_eq!(size(&program, &parcel), 2 * (24 + 4));

    set_position(&program, &parcel, 0);
    assert_eq!(read_strong_binder(&program, &parcel), binder);
    assert_eq!(read_strong_binder(&program, &parcel), DexValue::Null);
    assert_eq!(position(&program, &parcel), size(&program, &parcel));
}

// cite: frameworks-native Parcel.cpp#validateReadData, readObject
#[test]
fn parcel_refuses_plain_reads_of_binder_bytes_and_binders_that_were_never_written() {
    let (program, binder) = echo_program();
    let parcel = new_parcel(&program);
    write_strong_binder(&program, &parcel, binder);
    set_position(&program, &parcel, 0);
    assert_eq!(read_int(&program, &parcel), 0);
    assert_eq!(position(&program, &parcel), 4);

    let forged = new_parcel(&program);
    for word in [i32::from_be_bytes(*b"sb*\x85"), 0, 7, 0, 7, 0, 12] {
        write_int(&program, &forged, word);
    }
    set_position(&program, &forged, 0);
    assert_eq!(read_strong_binder(&program, &forged), DexValue::Null);
}

const PROXY: &str = "Landroid/os/BinderProxy;";
const UID_BINDER: &str = "Ltest/UidBinder;";

fn uid_binder_dex() -> Vec<u8> {
    build_dex(&TestClass {
        descriptor: UID_BINDER,
        superclass: BINDER,
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "onTransact",
                return_type: "Z",
                parameters: &["I", PARCEL, PARCEL, "I"],
                constructor: false,
                registers: 8,
                code: vec![
                    Op::InvokeStatic {
                        owner: BINDER,
                        name: "getCallingUid",
                        return_type: "I",
                        parameters: &[],
                        registers: &[],
                    },
                    Op::MoveResult(1),
                    Op::InvokeVirtual {
                        owner: PARCEL,
                        name: "writeInt",
                        return_type: "V",
                        parameters: &["I"],
                        registers: &[6, 1],
                    },
                    Op::Const4(2, 1),
                    Op::Return(2),
                ],
            },
        ],
    })
}

fn linked_programs(dex: Vec<u8>, class: &str) -> (DexProgram, Rc<DexProgram>, DexValue, DexValue) {
    let dex_file = crate::dex::parse_dex_file("service.dex", dex).expect("service dex");
    let server = Rc::new(DexProgram::new(vec![dex_file]));
    let binder = server.allocate_object(class.to_owned());
    let client = DexProgram::new(Vec::new());
    let hub = FrameworkVm::framework(&client).parcel.borrow().hub.clone();
    let server_vm: Rc<dyn FrameworkVm> = server.clone();
    let handle = hub.register(&server_vm, binder.clone());
    let proxy = crate::framework::android::os::binder_proxy::new_proxy(&client, handle);
    (client, server, binder, proxy)
}

fn proxy_transact(
    client: &DexProgram,
    proxy: &DexValue,
    data: &DexValue,
    reply: &DexValue,
    flags: i32,
) -> DexExecutionResult {
    invoke(
        client,
        PROXY,
        "transact",
        "Z",
        &["I", PARCEL, PARCEL, "I"],
        vec![
            proxy.clone(),
            DexValue::Int(1),
            data.clone(),
            reply.clone(),
            DexValue::Int(flags),
        ],
    )
}

// cite: frameworks-base BinderProxy.java#transact
// cite: frameworks-base Binder.java#execTransact, execTransactInternal
// cite: frameworks-native ProcessState.cpp#getStrongProxyForHandle
#[test]
fn binder_proxy_transact_runs_the_service_in_its_own_vm_and_copies_the_reply_back() {
    let (client, _server, _binder, proxy) = linked_programs(echo_binder_dex(), ECHO_BINDER);
    let data = new_parcel(&client);
    write_token(&client, &data, DESCRIPTOR);
    write_int(&client, &data, 21);
    let reply = new_parcel(&client);

    assert_eq!(
        proxy_transact(&client, &proxy, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );

    assert_eq!(position(&client, &data), size(&client, &data));
    assert_eq!(position(&client, &reply), 0);
    assert_eq!(
        call(&client, &reply, "readException", "V", &[], vec![]),
        DexExecutionResult::Void
    );
    assert_eq!(read_int(&client, &reply), 42);
}

// cite: frameworks-base Binder.java#execTransactInternal
// cite: frameworks-base Parcel.java#writeException, readException, createExceptionOrNull
#[test]
fn binder_proxy_carries_a_service_exception_in_the_reply_to_read_exception() {
    let (client, _server, _binder, proxy) = linked_programs(echo_binder_dex(), ECHO_BINDER);
    let data = new_parcel(&client);
    write_token(&client, &data, "another.IInterface");
    write_int(&client, &data, 21);
    let reply = new_parcel(&client);

    assert_eq!(
        proxy_transact(&client, &proxy, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );
    assert_eq!(
        thrown_class(call(&client, &reply, "readException", "V", &[], vec![])),
        "Ljava/lang/SecurityException;"
    );
}

// cite: frameworks-base Binder.java#getCallingUid
// cite: frameworks-native IPCThreadState.cpp#getCallingUid, clearCallingIdentity
#[test]
fn service_sees_the_calling_package_uid_only_during_the_transaction() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-binder-uid-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let (mut client, server, _binder, proxy) = linked_programs(uid_binder_dex(), UID_BINDER);
    let mut caller =
        super::android_app_job::installed_package("com.example.client", "1", b"c", &directory);
    caller.uid = Some(10042);
    client.package_name = Some("com.example.client".to_owned());
    client.installed_packages = vec![caller];
    let data = new_parcel(&client);
    let reply = new_parcel(&client);

    assert_eq!(
        proxy_transact(&client, &proxy, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );
    assert_eq!(read_int(&client, &reply), 10042);

    assert_eq!(
        invoke(&server, BINDER, "getCallingUid", "I", &[], vec![]),
        DexExecutionResult::Int(10000)
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base BinderProxy.java#getInterfaceDescriptor, queryLocalInterface
// cite: frameworks-base Binder.java#onTransact, INTERFACE_TRANSACTION
#[test]
fn binder_proxy_reads_the_descriptor_from_the_service_and_has_no_local_interface() {
    let (client, server, binder, proxy) = linked_programs(echo_binder_dex(), BINDER);
    invoke(
        &server,
        BINDER,
        "attachInterface",
        "V",
        &["Landroid/os/IInterface;", STRING],
        vec![binder, DexValue::Null, text(DESCRIPTOR)],
    );

    assert_eq!(
        invoke(
            &client,
            PROXY,
            "getInterfaceDescriptor",
            STRING,
            &[],
            vec![proxy.clone()]
        ),
        DexExecutionResult::Value(text(DESCRIPTOR))
    );
    assert_eq!(
        invoke(
            &client,
            PROXY,
            "queryLocalInterface",
            "Landroid/os/IInterface;",
            &[STRING],
            vec![proxy, text(DESCRIPTOR)]
        ),
        DexExecutionResult::Value(DexValue::Null)
    );
}

const RELAY_BINDER: &str = "Ltest/RelayBinder;";
const SELF_BINDER: &str = "Ltest/SelfBinder;";
const CALLBACK_BINDER: &str = "Ltest/CallbackBinder;";
const IBINDER: &str = "Landroid/os/IBinder;";

fn service_dex(class: &'static str, registers: u16, code: Vec<Op>) -> Vec<u8> {
    build_dex(&TestClass {
        descriptor: class,
        superclass: BINDER,
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "onTransact",
                return_type: "Z",
                parameters: &["I", PARCEL, PARCEL, "I"],
                constructor: false,
                registers,
                code,
            },
        ],
    })
}

fn parcel_op(
    name: &'static str,
    parameters: &'static [&'static str],
    registers: &'static [u8],
) -> Op {
    Op::InvokeVirtual {
        owner: PARCEL,
        name,
        return_type: "V",
        parameters,
        registers,
    }
}

fn relay_dex() -> Vec<u8> {
    service_dex(
        RELAY_BINDER,
        8,
        vec![
            Op::InvokeVirtual {
                owner: PARCEL,
                name: "readStrongBinder",
                return_type: IBINDER,
                parameters: &[],
                registers: &[5],
            },
            Op::MoveResultObject(0),
            parcel_op("writeStrongBinder", &[IBINDER], &[6, 0]),
            Op::Const4(1, 1),
            Op::Return(1),
        ],
    )
}

fn self_dex() -> Vec<u8> {
    service_dex(
        SELF_BINDER,
        8,
        vec![
            parcel_op("writeStrongBinder", &[IBINDER], &[6, 3]),
            Op::Const4(1, 1),
            Op::Return(1),
        ],
    )
}

fn callback_dex() -> Vec<u8> {
    let obtain = || Op::InvokeStatic {
        owner: PARCEL,
        name: "obtain",
        return_type: PARCEL,
        parameters: &[],
        registers: &[],
    };
    service_dex(
        CALLBACK_BINDER,
        12,
        vec![
            Op::InvokeVirtual {
                owner: PARCEL,
                name: "readStrongBinder",
                return_type: IBINDER,
                parameters: &[],
                registers: &[9],
            },
            Op::MoveResultObject(0),
            obtain(),
            Op::MoveResultObject(1),
            obtain(),
            Op::MoveResultObject(2),
            Op::ConstString(3, DESCRIPTOR),
            parcel_op("writeInterfaceToken", &[STRING], &[1, 3]),
            Op::Const4(4, 7),
            parcel_op("writeInt", &["I"], &[1, 4]),
            Op::Const4(5, 1),
            Op::Const4(6, 0),
            Op::InvokeVirtual {
                owner: PROXY,
                name: "transact",
                return_type: "Z",
                parameters: &["I", PARCEL, PARCEL, "I"],
                registers: &[0, 5, 1, 2, 6],
            },
            parcel_op("readException", &[], &[2]),
            Op::InvokeVirtual {
                owner: PARCEL,
                name: "readInt",
                return_type: "I",
                parameters: &[],
                registers: &[2],
            },
            Op::MoveResult(4),
            parcel_op("writeInt", &["I"], &[10, 4]),
            Op::Const4(5, 1),
            Op::Return(5),
        ],
    )
}

fn shared_program(dex: Vec<u8>) -> Rc<DexProgram> {
    let dex_file = crate::dex::parse_dex_file("guest.dex", dex).expect("guest dex");
    DexProgram::new(vec![dex_file]).into_shared()
}

fn proxy_handle_of(program: &DexProgram, proxy: &DexValue) -> Option<DexValue> {
    program.read_stored_instance_field(
        proxy,
        &crate::dex::DexFieldId {
            class_descriptor: PROXY.to_owned(),
            name: "mHandle".to_owned(),
            type_descriptor: "I".to_owned(),
        },
    )
}

fn connect(client: &Rc<DexProgram>, server: &Rc<DexProgram>, class: &str) -> DexValue {
    let hub = FrameworkVm::framework(&**client)
        .parcel
        .borrow()
        .hub
        .clone();
    FrameworkVm::framework(&**server).parcel.borrow_mut().hub = hub.clone();
    let binder = server.allocate_object(class.to_owned());
    let server_vm: Rc<dyn FrameworkVm> = server.clone();
    let handle = hub.register(&server_vm, binder);
    crate::framework::android::os::binder_proxy::new_proxy(&**client, handle)
}

// cite: bionic binder.h#BINDER_TYPE_HANDLE, BINDER_TYPE_BINDER
// cite: frameworks-native Parcel.cpp#flattenBinder, unflattenBinder
#[test]
fn a_binder_sent_through_a_service_comes_back_as_the_original_object() {
    let client = shared_program(echo_binder_dex());
    let server = shared_program(relay_dex());
    let relay = connect(&client, &server, RELAY_BINDER);
    let local = client.allocate_object(ECHO_BINDER.to_owned());
    let data = new_parcel(&client);
    write_strong_binder(&client, &data, local.clone());
    let reply = new_parcel(&client);

    assert_eq!(
        proxy_transact(&client, &relay, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );

    assert_eq!(read_strong_binder(&client, &reply), local);
}

// cite: frameworks-native ProcessState.cpp#getStrongProxyForHandle, lookupHandleLocked
#[test]
fn a_service_binder_in_a_reply_becomes_a_proxy_for_the_same_handle_that_can_be_called() {
    let client = shared_program(echo_binder_dex());
    let server = shared_program(self_dex());
    let service = connect(&client, &server, SELF_BINDER);
    let data = new_parcel(&client);
    let reply = new_parcel(&client);
    assert_eq!(
        proxy_transact(&client, &service, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );

    let received = read_strong_binder(&client, &reply);

    assert_eq!(value_class_descriptor(&received), Some(PROXY));
    assert_eq!(
        proxy_handle_of(&client, &received),
        proxy_handle_of(&client, &service)
    );
    let second_data = new_parcel(&client);
    let second_reply = new_parcel(&client);
    assert_eq!(
        proxy_transact(&client, &received, &second_data, &second_reply, 0),
        DexExecutionResult::Int(1)
    );
}

// cite: frameworks-base Binder.java#execTransact
// cite: frameworks-native Parcel.cpp#unflattenBinder
#[test]
fn a_service_can_call_back_into_the_client_through_the_binder_it_was_sent() {
    let client = shared_program(echo_binder_dex());
    let server = shared_program(callback_dex());
    let service = connect(&client, &server, CALLBACK_BINDER);
    let echo = client.allocate_object(ECHO_BINDER.to_owned());
    let data = new_parcel(&client);
    write_strong_binder(&client, &data, echo);
    let reply = new_parcel(&client);

    assert_eq!(
        proxy_transact(&client, &service, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );

    assert_eq!(read_int(&client, &reply), 14);
}

const SERVICE_CLASS: &str = "Ltest/BoundService;";
const CONNECTION_CLASS: &str = "Ltest/Connection;";
const ANDROID_NAMESPACE: &str = "http://schemas.android.com/apk/res/android";

fn bound_service_dex() -> Vec<u8> {
    build_dex(&TestClass {
        descriptor: SERVICE_CLASS,
        superclass: "Landroid/app/Service;",
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "onBind",
                return_type: IBINDER,
                parameters: &["Landroid/content/Intent;"],
                constructor: false,
                registers: 2,
                code: vec![Op::ReturnObject(0)],
            },
            TestMethod {
                name: "onTransact",
                return_type: "Z",
                parameters: &["I", PARCEL, PARCEL, "I"],
                constructor: false,
                registers: 8,
                code: vec![
                    Op::InvokeStatic {
                        owner: BINDER,
                        name: "getCallingUid",
                        return_type: "I",
                        parameters: &[],
                        registers: &[],
                    },
                    Op::MoveResult(0),
                    parcel_op("writeInt", &["I"], &[6, 0]),
                    Op::Const4(1, 1),
                    Op::Return(1),
                ],
            },
        ],
    })
}

fn connection_dex() -> Vec<u8> {
    build_dex(&TestClass {
        descriptor: CONNECTION_CLASS,
        superclass: "Ljava/lang/Object;",
        static_fields: &[("binder", IBINDER)],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "onServiceConnected",
                return_type: "V",
                parameters: &["Landroid/content/ComponentName;", IBINDER],
                constructor: false,
                registers: 4,
                code: vec![Op::SputObject(3, "binder"), Op::ReturnVoid],
            },
        ],
    })
}

fn manifest_xml(package: &str, service: &str) -> Vec<u8> {
    const NO_INDEX: u32 = u32::MAX;
    let strings = [
        "package",
        "name",
        "manifest",
        "application",
        "service",
        ANDROID_NAMESPACE,
        package,
        service,
    ];
    let mut pool = Vec::new();
    let mut offsets = Vec::new();
    for text in strings {
        offsets.push(pool.len() as u32);
        pool.extend_from_slice(&[text.len() as u8, text.len() as u8]);
        pool.extend_from_slice(text.as_bytes());
        pool.push(0);
    }
    while pool.len() % 4 != 0 {
        pool.push(0);
    }
    let strings_start = 28 + 4 * strings.len() as u32;
    let mut body = Vec::new();
    let words = |out: &mut Vec<u8>, values: &[u32]| {
        for value in values {
            out.extend_from_slice(&value.to_le_bytes());
        }
    };
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&28u16.to_le_bytes());
    words(
        &mut body,
        &[
            strings_start + pool.len() as u32,
            strings.len() as u32,
            0,
            0x100,
            strings_start,
            0,
        ],
    );
    words(&mut body, &offsets);
    body.extend_from_slice(&pool);
    let start = |out: &mut Vec<u8>, name: u32, attributes: &[(u32, u32, u32)]| {
        out.extend_from_slice(&0x0102u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        words(
            out,
            &[
                36 + 20 * attributes.len() as u32,
                1,
                NO_INDEX,
                NO_INDEX,
                name,
            ],
        );
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&(attributes.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0; 6]);
        for (namespace, attribute, value) in attributes {
            words(out, &[*namespace, *attribute, *value]);
            out.extend_from_slice(&8u16.to_le_bytes());
            out.extend_from_slice(&[0, 3]);
            words(out, &[*value]);
        }
    };
    let end = |out: &mut Vec<u8>, name: u32| {
        out.extend_from_slice(&0x0103u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        words(out, &[24, 1, NO_INDEX, NO_INDEX, name]);
    };
    start(&mut body, 2, &[(NO_INDEX, 0, 6)]);
    start(&mut body, 3, &[]);
    start(&mut body, 4, &[(5, 1, 7)]);
    end(&mut body, 4);
    end(&mut body, 3);
    end(&mut body, 2);
    let mut document = Vec::new();
    document.extend_from_slice(&3u16.to_le_bytes());
    document.extend_from_slice(&8u16.to_le_bytes());
    words(&mut document, &[8 + body.len() as u32]);
    document.extend_from_slice(&body);
    document
}

// cite: frameworks-base Binder.java#getCallingUid
// cite: frameworks-native ProcessState.cpp#getStrongProxyForHandle
#[test]
fn bind_service_starts_the_other_packages_vm_and_hands_the_client_a_proxy_for_its_binder() {
    let root =
        std::env::temp_dir().join(format!("aesopfenestra-bind-service-{}", std::process::id()));
    let client_dir = root.join("client");
    let service_dir = root.join("service");
    std::fs::create_dir_all(&client_dir).unwrap();
    std::fs::create_dir_all(service_dir.join("runtime").join("dex")).unwrap();
    std::fs::write(
        service_dir.join("runtime").join("AndroidManifest.xml"),
        manifest_xml("com.example.service", "test.BoundService"),
    )
    .unwrap();
    std::fs::write(
        service_dir.join("runtime").join("dex").join("classes.dex"),
        bound_service_dex(),
    )
    .unwrap();
    let mut client_package =
        super::android_app_job::installed_package("com.example.client", "1", b"c", &client_dir);
    client_package.uid = Some(10042);
    let mut service_package =
        super::android_app_job::installed_package("com.example.service", "1", b"s", &service_dir);
    service_package.uid = Some(10043);
    let dex_file = crate::dex::parse_dex_file("client.dex", connection_dex()).expect("client dex");
    let mut client = DexProgram::new(vec![dex_file]);
    client.package_name = Some("com.example.client".to_owned());
    client.installed_packages = vec![client_package, service_package];
    let client = client.into_shared();
    let connection = client.allocate_object(CONNECTION_CLASS.to_owned());
    let intent = client.allocate_object("Landroid/content/Intent;".to_owned());
    let component = crate::framework::android::content::intent::allocate_component_name(
        &*client,
        "com.example.service",
        "test.BoundService",
    );
    client.write_stored_instance_field(
        &intent,
        &crate::framework::android::content::intent::intent_component_field(),
        component,
    );

    let bind = test_method(
        "Landroid/content/Context;",
        "bindService",
        "Z",
        &[
            "Landroid/content/Intent;",
            "Landroid/content/ServiceConnection;",
            "I",
        ],
    );
    let arguments = test_invocation(vec![
        client.allocate_object("Landroid/app/Application;".to_owned()),
        intent,
        connection,
        DexValue::Int(1),
    ]);
    assert_eq!(
        client
            .invoke_registered_framework_method(&bind, Some(&arguments), 0, None)
            .unwrap(),
        Some(DexExecutionResult::Int(1))
    );

    let proxy = client
        .read_static_field(&crate::dex::DexFieldId {
            class_descriptor: CONNECTION_CLASS.to_owned(),
            name: "binder".to_owned(),
            type_descriptor: IBINDER.to_owned(),
        })
        .expect("onServiceConnected ran in the client");
    assert_eq!(value_class_descriptor(&proxy), Some(PROXY));
    let data = new_parcel(&client);
    let reply = new_parcel(&client);
    assert_eq!(
        proxy_transact(&client, &proxy, &data, &reply, 0),
        DexExecutionResult::Int(1)
    );
    assert_eq!(read_int(&client, &reply), 10042);
    std::fs::remove_dir_all(&root).ok();
}

// cite: frameworks-base ContextImpl.java#bindServiceCommon
#[test]
fn bind_service_by_name_runs_on_bind_in_the_service_package_and_names_the_binder() {
    use crate::framework::android::app::service::{bind_service_by_name, ServiceBindOutcome};

    let root =
        std::env::temp_dir().join(format!("aesopfenestra-bind-by-name-{}", std::process::id()));
    let service_dir = root.join("service");
    std::fs::create_dir_all(service_dir.join("runtime").join("dex")).unwrap();
    std::fs::write(
        service_dir.join("runtime").join("AndroidManifest.xml"),
        manifest_xml("com.example.service", "test.BoundService"),
    )
    .unwrap();
    std::fs::write(
        service_dir.join("runtime").join("dex").join("classes.dex"),
        bound_service_dex(),
    )
    .unwrap();
    let service_package =
        super::android_app_job::installed_package("com.example.service", "1", b"s", &service_dir);
    let mut host = DexProgram::new(Vec::new());
    host.installed_packages = vec![service_package];
    let host = host.into_shared();
    let service_vm = host
        .start_package_vm("com.example.service")
        .unwrap()
        .expect("package vm");

    let bound = bind_service_by_name(
        &*service_vm,
        "com.example.service",
        "test.BoundService",
        "com.example.BIND",
    )
    .unwrap();
    let ServiceBindOutcome::Bound {
        binder,
        binder_class,
        interface_descriptor,
    } = bound
    else {
        panic!("service should bind");
    };
    assert_eq!(binder_class.as_deref(), Some(SERVICE_CLASS));
    assert_eq!(interface_descriptor, None);
    assert!(matches!(
        bind_service_by_name(&*service_vm, "com.example.service", "test.Other", "x").unwrap(),
        ServiceBindOutcome::NoSuchService
    ));

    let reply = crate::framework::android::os::binder_proxy::transact_from_host(
        &*host,
        &*service_vm,
        &binder,
        1,
        &crate::framework::state::ParcelData::default(),
    )
    .unwrap()
    .expect("transact runs onTransact in the service VM");
    assert!(reply.handled);
    assert_eq!(reply.reply_size, 4);
    std::fs::remove_dir_all(&root).ok();
}

// cite: GmsCore SafeParcelWriter.java#beginObjectHeader, writeHeader
// cite: GmsCore SafeParcelReader.java#readHeader
#[test]
fn parcel_script_writes_safe_parcelable_with_gmscore_field_headers() {
    let client = DexProgram::new(Vec::new()).into_shared();
    let mut parcel = crate::parcel_script::build_parcel(
        &*client,
        Some(DESCRIPTOR),
        "token,int:7,safe[1=int:6;4=string:ab]",
    )
    .expect("script");
    parcel.set_position(0);
    assert_eq!(parcel.read_i32(), 0x8000_0000_u32 as i32);
    assert_eq!(parcel.read_i32(), -1);
    assert_eq!(parcel.read_i32(), 0x5359_5354);
    assert_eq!(parcel.read_string().as_deref(), Some(DESCRIPTOR));
    assert_eq!(parcel.read_i32(), 7);
    assert_eq!(parcel.read_i32(), 0xFFFF_4F45_u32 as i32);
    assert_eq!(parcel.read_i32(), 24);
    assert_eq!(parcel.read_i32(), 4 << 16 | 1);
    assert_eq!(parcel.read_i32(), 6);
    assert_eq!(parcel.read_i32(), 12 << 16 | 4);
    assert_eq!(parcel.read_string().as_deref(), Some("ab"));
    assert_eq!(parcel.available(), 0);
}

// cite: frameworks-base Binder.java#onTransact, execTransact
// cite: GmsCore IGmsCallbacks.aidl#onPostInitComplete
#[test]
fn host_callback_binder_records_incoming_transaction_and_reports_it_handled() {
    let client = DexProgram::new(Vec::new()).into_shared();
    let mut parcel = crate::parcel_script::build_parcel(&*client, None, "binder:test.ICallback")
        .expect("script");
    parcel.set_position(0);
    let Some(crate::framework::state::StrongBinder::Local(cookie)) = parcel.read_strong_binder()
    else {
        panic!("script did not write a local binder");
    };
    let binder = client
        .framework()
        .parcel
        .borrow()
        .local_binders
        .get(&cookie)
        .cloned()
        .expect("local binder registered");
    let mut data = ParcelData::default();
    data.write_i32(42);

    let reply = crate::framework::android::os::binder_proxy::transact_from_host(
        &*client, &*client, &binder, 7, &data,
    )
    .expect("transact")
    .expect("reply");

    assert!(reply.handled);
    let inbox = &client.framework().parcel.borrow().host_inbox;
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].0, 7);
    let mut received = inbox[0].1.clone();
    received.set_position(0);
    assert_eq!(received.read_i32(), 42);
}

// cite: frameworks-base Parcel.java#writeTypedArray
// cite: GmsCore GetServiceRequest.java (field 6 scopes), Scope.java (fields 1, 2)
#[test]
fn parcel_script_writes_scope_array_as_typed_array_of_safe_parcelables() {
    let client = DexProgram::new(Vec::new()).into_shared();
    let mut parcel =
        crate::parcel_script::build_parcel(&*client, None, "safe[6=scopes:profile|email]")
            .expect("script");
    parcel.set_position(0);
    assert_eq!(parcel.read_i32(), 0xFFFF_4F45_u32 as i32);
    let body_size = parcel.read_i32();
    assert_eq!(parcel.read_i32() & 0xFFFF, 6);
    assert_eq!(parcel.read_i32(), 2);
    for uri in ["profile", "email"] {
        assert_eq!(parcel.read_i32(), 1);
        assert_eq!(parcel.read_i32(), 0xFFFF_4F45_u32 as i32);
        parcel.read_i32();
        assert_eq!(parcel.read_i32(), 4 << 16 | 1);
        assert_eq!(parcel.read_i32(), 1);
        parcel.read_i32();
        assert_eq!(parcel.read_string().as_deref(), Some(uri));
    }
    assert_eq!(parcel.available(), 0);
    assert_eq!(body_size as usize, parcel.size() - 8);
}

const MESSENGER: &str = "Landroid/os/Messenger;";
const MESSAGE: &str = "Landroid/os/Message;";
const HANDLER_SUBCLASS: &str = "Ltest/MsgHandler;";

fn message_handler_dex() -> Vec<u8> {
    build_dex(&TestClass {
        descriptor: HANDLER_SUBCLASS,
        superclass: "Landroid/os/Handler;",
        static_fields: &[("ran", "I")],
        methods: vec![TestMethod {
            name: "handleMessage",
            return_type: "V",
            parameters: &[MESSAGE],
            constructor: false,
            registers: 4,
            code: vec![Op::Const4(0, 7), Op::Sput(0, "ran"), Op::ReturnVoid],
        }],
    })
}

// cite: frameworks-base Messenger.java#Messenger, getBinder, send
// cite: frameworks-base Handler.java#MessengerImpl.send
#[test]
fn messenger_built_from_a_local_messenger_binder_delivers_to_the_handler() {
    let dex_file = crate::dex::parse_dex_file("message_handler.dex", message_handler_dex())
        .expect("handler dex should parse");
    let program = DexProgram::new(vec![dex_file]);
    let handler = program.allocate_object(HANDLER_SUBCLASS.to_owned());
    let owner = program.allocate_object(MESSENGER.to_owned());
    invoke(
        &program,
        MESSENGER,
        "<init>",
        "V",
        &["Landroid/os/Handler;"],
        vec![owner.clone(), handler],
    );
    let DexExecutionResult::Value(binder) =
        invoke(&program, MESSENGER, "getBinder", IBINDER, &[], vec![owner])
    else {
        panic!("getBinder should return the target binder");
    };

    let client = program.allocate_object(MESSENGER.to_owned());
    invoke(
        &program,
        MESSENGER,
        "<init>",
        "V",
        &[IBINDER],
        vec![client.clone(), binder],
    );
    let message = program.allocate_object(MESSAGE.to_owned());
    invoke(
        &program,
        MESSENGER,
        "send",
        "V",
        &[MESSAGE],
        vec![client, message],
    );

    let ran = crate::dex::DexFieldId {
        class_descriptor: HANDLER_SUBCLASS.to_owned(),
        name: "ran".to_owned(),
        type_descriptor: "I".to_owned(),
    };
    assert_ne!(program.read_static_field(&ran), Some(DexValue::Int(7)));
    program
        .dispatch_pending_main_loop(420, 760, 0)
        .expect("the queued message should dispatch");
    assert_eq!(program.read_static_field(&ran), Some(DexValue::Int(7)));
}

// cite: frameworks-base Message.java#setData
#[test]
fn message_set_data_stores_the_bundle_that_obtain_copy_carries() {
    let program = DexProgram::new(Vec::new());
    let message = program.allocate_object("Landroid/os/Message;".to_owned());
    let bundle = program.allocate_object("Landroid/os/Bundle;".to_owned());
    let result = invoke(
        &program,
        "Landroid/os/Message;",
        "setData",
        "V",
        &["Landroid/os/Bundle;"],
        vec![message.clone(), bundle.clone()],
    );
    assert!(matches!(result, DexExecutionResult::Void));

    let DexExecutionResult::Value(copy) = invoke(
        &program,
        "Landroid/os/Message;",
        "obtain",
        "Landroid/os/Message;",
        &["Landroid/os/Message;"],
        vec![message],
    ) else {
        panic!("Message.obtain(Message) should return a copy");
    };
    let data_field = DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
        name: "data".to_owned(),
    };
    assert_eq!(
        program.read_stored_instance_field(&copy, &data_field),
        Some(bundle)
    );
}

// cite: frameworks-base AccountManager.java#get
#[test]
fn account_manager_get_returns_the_same_manager_for_every_context() {
    let program = DexProgram::new(Vec::new());
    let context = program.allocate_object("Landroid/content/Context;".to_owned());
    let manager = |program: &DexProgram| {
        invoke(
            program,
            "Landroid/accounts/AccountManager;",
            "get",
            "Landroid/accounts/AccountManager;",
            &["Landroid/content/Context;"],
            vec![context.clone()],
        )
    };
    let DexExecutionResult::Value(first) = manager(&program) else {
        panic!("AccountManager.get should return a manager");
    };
    let DexExecutionResult::Value(second) = manager(&program) else {
        panic!("AccountManager.get should return a manager");
    };
    assert_eq!(first, second);
    assert_eq!(
        value_class_descriptor(&first),
        Some("Landroid/accounts/AccountManager;")
    );
}

// cite: frameworks-base Account.java#Account, CREATOR
// cite: frameworks-base Parcel.java#writeString
#[test]
fn account_creator_reads_name_type_and_access_id_through_the_creator_interface() {
    let program = DexProgram::new(Vec::new());
    let parcel = new_parcel(&program);
    for value in [
        Some("alice@example.invalid"),
        Some("org.example.test"),
        None,
    ] {
        call(
            &program,
            &parcel,
            "writeString",
            "V",
            &[STRING],
            vec![value.map_or(DexValue::Null, text)],
        );
    }
    set_position(&program, &parcel, 0);
    let creator = FrameworkVm::bootstrap_static_field(
        &program,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/accounts/Account;".to_owned(),
            name: "CREATOR".to_owned(),
            type_descriptor: "Landroid/os/Parcelable$Creator;".to_owned(),
        },
    )
    .expect("Account.CREATOR");

    let DexExecutionResult::Value(account) = invoke(
        &program,
        "Landroid/os/Parcelable$Creator;",
        "createFromParcel",
        "Ljava/lang/Object;",
        &[PARCEL],
        vec![creator, parcel],
    ) else {
        panic!("createFromParcel should return an account");
    };

    let field = |name: &str| {
        program.read_stored_instance_field(
            &account,
            &crate::dex::DexFieldId {
                class_descriptor: "Landroid/accounts/Account;".to_owned(),
                name: name.to_owned(),
                type_descriptor: STRING.to_owned(),
            },
        )
    };
    assert_eq!(field("name"), Some(text("alice@example.invalid")));
    assert_eq!(field("type"), Some(text("org.example.test")));
    assert_eq!(field("accessId"), Some(DexValue::Null));
}

// cite: frameworks-base AccountManager.java#getAccountsByType
#[test]
fn account_manager_without_an_account_store_lists_no_accounts() {
    let program = DexProgram::new(Vec::new());
    let manager = program.allocate_object("Landroid/accounts/AccountManager;".to_owned());
    let DexExecutionResult::Value(accounts) = invoke(
        &program,
        "Landroid/accounts/AccountManager;",
        "getAccountsByType",
        "[Landroid/accounts/Account;",
        &[STRING],
        vec![manager, text("org.example.test")],
    ) else {
        panic!("getAccountsByType should return an array");
    };
    assert_eq!(FrameworkVm::array_len(&program, &accounts), Some(0));
}

// cite: GmsCore SafeParcelWriter.java#writeParcelable
// cite: frameworks-base Account.java#writeToParcel
#[test]
fn parcel_script_nests_safe_parcelable_and_account_inside_a_field() {
    let client = DexProgram::new(Vec::new()).into_shared();
    let mut parcel = crate::parcel_script::build_parcel(
        &*client,
        None,
        "safe[1=int:1;2=safe[1=int:2;2=account:a|t;3=int:0]]",
    )
    .expect("script");
    parcel.set_position(0);
    assert_eq!(parcel.read_i32(), 0xFFFF_4F45_u32 as i32);
    parcel.read_i32();
    assert_eq!(parcel.read_i32(), 4 << 16 | 1);
    assert_eq!(parcel.read_i32(), 1);
    let nested_header = parcel.read_i32();
    assert_eq!(nested_header & 0xFFFF, 2);
    assert_eq!(nested_header >> 16, parcel.available() as i32);
    assert_eq!(parcel.read_i32(), 0xFFFF_4F45_u32 as i32);
    parcel.read_i32();
    assert_eq!(parcel.read_i32(), 4 << 16 | 1);
    assert_eq!(parcel.read_i32(), 2);
    parcel.read_i32();
    assert_eq!(parcel.read_string().as_deref(), Some("a"));
    assert_eq!(parcel.read_string().as_deref(), Some("t"));
    assert_eq!(parcel.read_string(), None);
}

// cite: libcore Class.java#getDeclaredField
// cite: art java_lang_reflect_Field.cc#GetFieldValue
#[test]
fn reflection_reads_the_creator_static_field_of_a_framework_parcelable() {
    let program = DexProgram::new(Vec::new());
    let account_class =
        DexValue::Reference(Rc::from("Ljava/lang/Class;:Landroid/accounts/Account;"));
    let DexExecutionResult::Value(field) = invoke(
        &program,
        "Ljava/lang/Class;",
        "getDeclaredField",
        "Ljava/lang/reflect/Field;",
        &[STRING],
        vec![account_class, text("CREATOR")],
    ) else {
        panic!("getDeclaredField should return a field");
    };

    let DexExecutionResult::Value(creator) = invoke(
        &program,
        "Ljava/lang/reflect/Field;",
        "get",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;"],
        vec![field, DexValue::Null],
    ) else {
        panic!("Field.get should return the creator");
    };
    assert_eq!(
        value_class_descriptor(&creator),
        Some("Landroid/accounts/Account$1;")
    );
}

const PARCELABLE_TOKEN: &str = "Ltest/Token;";
const LOADER: &str = "Ljava/lang/ClassLoader;.app";

fn write_with(program: &DexProgram, signature: &str, arguments: &[DexValue]) -> DexValue {
    let parcel = new_parcel(program);
    assert_eq!(
        on(program, &parcel, signature, arguments),
        Some(DexExecutionResult::Void),
        "{signature}"
    );
    set_position(program, &parcel, 0);
    parcel
}

fn boxed(text: &str) -> DexValue {
    DexValue::Reference(Rc::from(text))
}

fn elements(program: &DexProgram, array: &DexValue) -> Vec<DexValue> {
    program
        .fw()
        .array_to_vec(array)
        .unwrap_or_else(|| panic!("{array:?} is not an array"))
}

// cite: frameworks-base Parcel.java#writeValue, readValue, getValueType, VAL_NULL, VAL_STRING, VAL_INTEGER, VAL_SHORT, VAL_LONG, VAL_FLOAT, VAL_DOUBLE, VAL_BOOLEAN, VAL_BYTE, VAL_CHAR
#[test]
fn parcel_values_carry_their_type_code_and_come_back_as_the_same_boxes() {
    let program = DexProgram::new(Vec::new());
    for (code, bytes, value) in [
        (-1, 4, DexValue::Null),
        (0, 12, text("s")),
        (1, 8, boxed("Ljava/lang/Integer;:-5")),
        (5, 8, boxed("Ljava/lang/Short;:-7")),
        (6, 12, boxed("Ljava/lang/Long;:5000000000")),
        (7, 8, boxed("Ljava/lang/Float;:3fc00000")),
        (8, 12, boxed("Ljava/lang/Double;:3ff8000000000000")),
        (9, 8, boxed("Ljava/lang/Boolean;:true")),
        (20, 8, boxed("Ljava/lang/Byte;:-1")),
        (29, 8, boxed("Ljava/lang/Character;:65")),
    ] {
        let parcel = write_with(
            &program,
            "writeValue(Ljava/lang/Object;)V",
            std::slice::from_ref(&value),
        );
        assert_eq!(read_int(&program, &parcel), code, "{value:?}");
        assert_eq!(size(&program, &parcel), bytes, "{value:?}");
        set_position(&program, &parcel, 0);
        let read = on(
            &program,
            &parcel,
            "readValue(Ljava/lang/ClassLoader;)Ljava/lang/Object;",
            &[DexValue::Null],
        );
        assert_eq!(read, Some(DexExecutionResult::Value(value)));
    }

    let unknown = write_with(&program, "writeInt(I)V", &[DexValue::Int(77)]);
    assert_eq!(
        thrown_class(
            on(
                &program,
                &unknown,
                "readValue(Ljava/lang/ClassLoader;)Ljava/lang/Object;",
                &[DexValue::Null],
            )
            .expect("result")
        ),
        "Landroid/os/BadParcelableException;"
    );
}

// cite: frameworks-base Parcel.java#writeList, writeValue, isLengthPrefixed, writeMapInternal, VAL_LIST, VAL_MAP, VAL_INTARRAY, VAL_FLOATARRAY, VAL_OBJECTARRAY, VAL_SPARSEARRAY, readArrayList
#[test]
fn parcel_lists_maps_and_arrays_nest_with_their_byte_lengths() {
    let program = DexProgram::new(Vec::new());
    let one = boxed("Ljava/lang/Integer;:1");
    let floats = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(1.5)]);
    let ints = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(9)]);
    let objects = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), vec![ints]);
    let map = program
        .fw()
        .new_java_map("Ljava/util/HashMap;", vec![(text("k"), one.clone())], 0)
        .unwrap();
    let inner = list_of(&program, vec![one.clone()]);
    let sparse = construct(&program, "Landroid/util/SparseArray;", &[], &[]);
    super::helpers::call(
        &program,
        &sparse,
        "put",
        &["I", "Ljava/lang/Object;"],
        "V",
        &[DexValue::Int(-4), one.clone()],
    );
    let outer = list_of(&program, vec![inner, floats, objects, map, sparse]);
    let parcel = write_with(&program, "writeList(Ljava/util/List;)V", &[outer]);

    let header: Vec<i32> = (0..6).map(|_| read_int(&program, &parcel)).collect();
    assert_eq!(header, [5, 11, 12, 1, 1, 1]);

    set_position(&program, &parcel, 0);
    let read = returned(on(
        &program,
        &parcel,
        "readArrayList(Ljava/lang/ClassLoader;)Ljava/util/ArrayList;",
        &[DexValue::Null],
    ));
    let [inner, floats, objects, map, sparse]: [DexValue; 5] =
        contents(&program, &read).try_into().expect("five elements");
    assert_eq!(contents(&program, &inner), [one.clone()]);
    assert_eq!(
        elements(&program, &floats),
        [DexValue::Int(1.5f32.to_bits() as i32)]
    );
    assert_eq!(
        elements(&program, &elements(&program, &objects)[0]),
        [DexValue::Int(9)]
    );
    let pairs = program.fw().java_map_pairs(&map, 0).unwrap();
    assert_eq!(pairs.expect("pairs"), [(text("k"), one.clone())]);
    assert_eq!(
        on(
            &program,
            &sparse,
            "get(I)Ljava/lang/Object;",
            &[DexValue::Int(-4)]
        ),
        Some(DexExecutionResult::Value(one))
    );
    assert_eq!(
        call(&program, &parcel, "dataAvail", "I", &[], vec![]),
        DexExecutionResult::Int(0)
    );
}

// cite: frameworks-base Parcel.java#writeStringArray, createStringArray, writeStringList, createStringArrayList, readIntArray
// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_readByteArray
#[test]
fn parcel_string_collections_keep_nulls_and_fixed_arrays_demand_the_same_length() {
    let program = DexProgram::new(Vec::new());
    let strings = vec![text("a"), DexValue::Null];
    let array = program.allocate_filled_array("[Ljava/lang/String;".to_owned(), strings.clone());
    let list = list_of(&program, strings.clone());

    let parcel = write_with(&program, "writeStringArray([Ljava/lang/String;)V", &[array]);
    let list_parcel = write_with(&program, "writeStringList(Ljava/util/List;)V", &[list]);
    let created = returned(on(
        &program,
        &parcel,
        "createStringArray()[Ljava/lang/String;",
        &[],
    ));
    assert_eq!(elements(&program, &created), strings);
    let created = returned(on(
        &program,
        &list_parcel,
        "createStringArrayList()Ljava/util/ArrayList;",
        &[],
    ));
    assert_eq!(contents(&program, &created), strings);
    let absent = write_with(
        &program,
        "writeStringList(Ljava/util/List;)V",
        &[DexValue::Null],
    );
    assert_eq!(
        on(
            &program,
            &absent,
            "createStringArrayList()Ljava/util/ArrayList;",
            &[]
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );

    for (kind, value) in [("[I", 7), ("[B", -7)] {
        let written = [value, value + 1].map(DexValue::Int).to_vec();
        let source = program.allocate_filled_array(kind.to_owned(), written.clone());
        let [write, read] = if kind == "[I" {
            ["writeIntArray([I)V", "readIntArray([I)V"]
        } else {
            ["writeByteArray([B)V", "readByteArray([B)V"]
        };
        let parcel = write_with(&program, write, &[source]);
        let target =
            |length| program.allocate_filled_array(kind.to_owned(), vec![DexValue::Int(0); length]);
        let same = target(2);
        assert_eq!(
            on(&program, &parcel, read, std::slice::from_ref(&same)),
            Some(DexExecutionResult::Void)
        );
        assert_eq!(elements(&program, &same), written);
        set_position(&program, &parcel, 0);
        assert_eq!(
            thrown_class(on(&program, &parcel, read, &[target(3)]).expect("result")),
            "Ljava/lang/RuntimeException;"
        );
    }
}

// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_marshall, android_os_Parcel_unmarshall
#[test]
fn parcel_marshalls_its_bytes_but_refuses_binders() {
    let program = DexProgram::new(Vec::new());
    let source = write_with(&program, "writeInt(I)V", &[DexValue::Int(0x0403_02ff)]);
    let bytes = returned(on(&program, &source, "marshall()[B", &[]));
    assert_eq!(elements(&program, &bytes), [-1, 2, 3, 4].map(DexValue::Int));

    let copy = write_with(&program, "writeString(Ljava/lang/String;)V", &[text("old")]);
    on(
        &program,
        &copy,
        "unmarshall([BII)V",
        &[bytes, DexValue::Int(0), DexValue::Int(4)],
    );
    assert_eq!((position(&program, &copy), size(&program, &copy)), (4, 4));
    set_position(&program, &copy, 0);
    assert_eq!(read_int(&program, &copy), 0x0403_02ff);

    let binder = program.allocate_object(BINDER.to_owned());
    write_strong_binder(&program, &source, binder);
    assert_eq!(
        thrown_class(on(&program, &source, "marshall()[B", &[]).expect("result")),
        "Ljava/lang/RuntimeException;"
    );
}

// cite: frameworks-base BaseBundle.java#writeToParcelInner, readFromParcelInner, BUNDLE_MAGIC
// cite: frameworks-base Parcel.java#writeBundle, readBundle, writeArrayMapInternal
// cite: frameworks-base ArrayMap.java#indexOf
#[test]
fn parcel_bundles_store_length_magic_and_entries_in_hash_order() {
    let program = DexProgram::new(Vec::new());
    let bundle = construct(&program, "Landroid/os/Bundle;", &[], &[]);
    let empty = write_with(
        &program,
        "writeBundle(Landroid/os/Bundle;)V",
        std::slice::from_ref(&bundle),
    );
    assert_eq!((read_int(&program, &empty), size(&program, &empty)), (0, 4));

    for key in ["name", "b", "a"] {
        on(
            &program,
            &bundle,
            "putInt(Ljava/lang/String;I)V",
            &[text(key), DexValue::Int(key.len() as i32)],
        );
    }
    on(
        &program,
        &bundle,
        "putBundle(Ljava/lang/String;Landroid/os/Bundle;)V",
        &[
            text("own"),
            construct(&program, "Landroid/os/Bundle;", &[], &[]),
        ],
    );
    let parcel = write_with(&program, "writeBundle(Landroid/os/Bundle;)V", &[bundle]);
    let length = read_int(&program, &parcel);
    assert_eq!(length, size(&program, &parcel) - 8);
    assert_eq!(read_int(&program, &parcel), 0x4C44_4E42);
    assert_eq!(read_int(&program, &parcel), 4);
    for (key, value) in [("a", 1), ("b", 1)] {
        assert_eq!(read_string(&program, &parcel), text(key));
        assert_eq!(read_int(&program, &parcel), 1);
        assert_eq!(read_int(&program, &parcel), value);
    }

    set_position(&program, &parcel, 0);
    let read = returned(on(
        &program,
        &parcel,
        "readBundle()Landroid/os/Bundle;",
        &[],
    ));
    assert_eq!(
        on(
            &program,
            &read,
            "getInt(Ljava/lang/String;)I",
            &[text("name")]
        ),
        Some(DexExecutionResult::Int(4))
    );
    let own = returned(on(
        &program,
        &read,
        "getBundle(Ljava/lang/String;)Landroid/os/Bundle;",
        &[text("own")],
    ));
    assert_eq!(value_class_descriptor(&own), Some("Landroid/os/Bundle;"));

    let broken = write_with(&program, "writeInt(I)V", &[DexValue::Int(4)]);
    assert_eq!(
        thrown_class(
            on(&program, &broken, "readBundle()Landroid/os/Bundle;", &[]).expect("result")
        ),
        "Ljava/lang/IllegalStateException;"
    );
}

fn token_program() -> DexProgram {
    let token = build_dex(&TestClass {
        descriptor: PARCELABLE_TOKEN,
        superclass: "Landroid/content/Intent;",
        static_fields: &[("CREATOR", "Landroid/os/Parcelable$Creator;")],
        methods: vec![TestMethod {
            name: "writeToParcel",
            return_type: "V",
            parameters: &[PARCEL, "I"],
            constructor: false,
            registers: 4,
            code: vec![
                Op::InvokeVirtual {
                    owner: PARCEL,
                    name: "writeInt",
                    return_type: "V",
                    parameters: &["I"],
                    registers: &[2, 3],
                },
                Op::ReturnVoid,
            ],
        }],
    });
    let creator = build_dex(&TestClass {
        descriptor: "Ltest/TokenCreator;",
        superclass: "Landroid/content/Intent$1;",
        static_fields: &[],
        methods: vec![TestMethod {
            name: "createFromParcel",
            return_type: "Ljava/lang/Object;",
            parameters: &[PARCEL],
            constructor: false,
            registers: 3,
            code: vec![
                Op::InvokeVirtual {
                    owner: PARCEL,
                    name: "readString",
                    return_type: STRING,
                    parameters: &[],
                    registers: &[2],
                },
                Op::MoveResultObject(0),
                Op::ReturnObject(0),
            ],
        }],
    });
    let program = DexProgram::new(
        [("token.dex", token), ("creator.dex", creator)]
            .into_iter()
            .map(|(name, bytes)| crate::dex::parse_dex_file(name, bytes).expect("dex"))
            .collect(),
    );
    let field = DexFieldId {
        class_descriptor: PARCELABLE_TOKEN.to_owned(),
        type_descriptor: "Landroid/os/Parcelable$Creator;".to_owned(),
        name: "CREATOR".to_owned(),
    };
    let creator = program.allocate_object("Ltest/TokenCreator;".to_owned());
    program.write_static_field(&field, creator);
    program
}

// cite: frameworks-base Parcel.java#writeParcelable, writeParcelableCreator, readParcelableInternal, readParcelableCreatorInternal
#[test]
fn parcel_parcelables_are_named_and_read_through_their_static_creator() {
    let program = token_program();
    let token = program.allocate_object(PARCELABLE_TOKEN.to_owned());
    let parcel = write_with(
        &program,
        "writeParcelable(Landroid/os/Parcelable;I)V",
        &[token, DexValue::Int(-1)],
    );
    let read = |parcel: &DexValue, loader| {
        on(
            &program,
            parcel,
            "readParcelable(Ljava/lang/ClassLoader;)Landroid/os/Parcelable;",
            &[loader],
        )
    };
    assert_eq!(read_string(&program, &parcel), text("test.Token"));
    assert_eq!(read_int(&program, &parcel), -1);

    set_position(&program, &parcel, 0);
    assert_eq!(
        read(&parcel, boxed(LOADER)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    set_position(&program, &parcel, 0);
    assert_eq!(
        thrown_class(read(&parcel, DexValue::Null).expect("result")),
        "Landroid/os/BadParcelableException;"
    );
    let not_parcelable = write_with(
        &program,
        "writeString(Ljava/lang/String;)V",
        &[text("java.lang.Object")],
    );
    assert_eq!(
        thrown_class(read(&not_parcelable, boxed(LOADER)).expect("result")),
        "Landroid/os/BadParcelableException;"
    );
}

// cite: frameworks-base Parcel.java#writeTypedList, writeTypedArray, writeTypedObject, createTypedArrayList, createTypedArray
#[test]
fn parcel_typed_collections_mark_each_element_present_or_null() {
    let program = token_program();
    let token = program.allocate_object(PARCELABLE_TOKEN.to_owned());
    let list = list_of(&program, vec![token.clone(), DexValue::Null]);
    let parcel = write_with(&program, "writeTypedList(Ljava/util/List;)V", &[list]);
    let written: Vec<i32> = (0..4).map(|_| read_int(&program, &parcel)).collect();
    assert_eq!(written, [2, 1, 0, 0]);

    let array = program.allocate_filled_array("[Landroid/os/Parcelable;".to_owned(), vec![token]);
    let parcel = write_with(
        &program,
        "writeTypedArray([Landroid/os/Parcelable;I)V",
        &[array, DexValue::Int(1)],
    );
    let written: Vec<i32> = (0..3).map(|_| read_int(&program, &parcel)).collect();
    assert_eq!(written, [1, 1, 1]);

    let strings = new_parcel(&program);
    for present in [2, 1] {
        write_int(&program, &strings, present);
    }
    on(
        &program,
        &strings,
        "writeString(Ljava/lang/String;)V",
        &[text("made")],
    );
    write_int(&program, &strings, 0);
    set_position(&program, &strings, 0);
    let created = returned(on(
        &program,
        &strings,
        "createTypedArrayList(Landroid/os/Parcelable$Creator;)Ljava/util/ArrayList;",
        &[program.allocate_object("Ltest/TokenCreator;".to_owned())],
    ));
    assert_eq!(contents(&program, &created), [text("made"), DexValue::Null]);
}
