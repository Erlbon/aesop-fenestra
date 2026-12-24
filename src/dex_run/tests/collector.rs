use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::vm_abi::object_slot;

const OBJECT: &str = "Ljava/lang/Object;";
const ARRAY_LIST: &str = "Ljava/util/ArrayList;";
const ITERATOR: &str = "Ljava/util/Iterator;";
const THREAD: &str = "Ljava/lang/Thread;";
const LOCK_SUPPORT: &str = "Ljava/util/concurrent/locks/LockSupport;";
const MESSAGE: &str = "Landroid/os/Message;";
const PARKER: &str = "Ltest/Parker;";

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexExecutionResult {
    program
        .invoke_builtin_method(
            &test_method(class, name, return_type, parameters),
            Some(&test_invocation(arguments)),
        )
        .unwrap_or_else(|| panic!("{class}.{name} is not implemented"))
}

fn static_field(class_descriptor: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn hold_in_static_field(program: &DexProgram, value: DexValue) {
    program
        .runtime
        .heap
        .borrow_mut()
        .static_fields
        .insert(&static_field("Ltest/Holder;", "held", OBJECT), value);
}

fn number(value: &DexValue) -> u64 {
    match value {
        DexValue::Object(object) => object.id,
        other => panic!("expected an object, got {other:?}"),
    }
}

fn is_alive(program: &DexProgram, value: &DexValue) -> bool {
    program.runtime.heap.borrow().is_current(number(value))
}

fn list_of(program: &DexProgram, element: DexValue) -> DexValue {
    let list = program.allocate_object_descriptor(ARRAY_LIST);
    invoke(program, ARRAY_LIST, "<init>", "V", &[], vec![list.clone()]);
    invoke(
        program,
        ARRAY_LIST,
        "add",
        "Z",
        &[OBJECT],
        vec![list.clone(), element],
    );
    list
}

// cite: art heap.cc#CollectGarbageInternal
// cite: art mark_sweep.cc#Sweep
#[test]
fn unreachable_objects_leave_with_their_entries_and_their_slots_are_used_again() {
    let program = DexProgram::new(Vec::new());
    let element = program
        .allocate_array("[I".to_owned(), 1000)
        .expect("array");
    let list = list_of(&program, element.clone());

    program.collect_garbage();

    assert!(!is_alive(&program, &element));
    assert!(!is_alive(&program, &list));
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .allocated_bytes(),
        0
    );
    let collections = program.runtime.framework.collections.borrow();
    assert!(!collections.list_entries.contains_id(number(&list)));

    let reusing = program.allocate_object_descriptor(OBJECT);
    assert_eq!(object_slot(number(&reusing)), object_slot(number(&element)));
    assert_ne!(number(&reusing), number(&element));
}

// cite: art heap.cc#GetBytesAllocated
#[test]
fn an_array_that_changed_its_storage_does_not_upset_the_count_of_used_bytes() {
    let program = DexProgram::new(Vec::new());
    let array = program
        .allocate_array("[I".to_owned(), 1000)
        .expect("array");
    let text = DexValue::String(std::rc::Rc::from("text"));
    assert!(program
        .runtime
        .heap
        .borrow_mut()
        .array_entries
        .set_value_by_id(number(&array), 0, text));

    program.collect_garbage();

    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .allocated_bytes(),
        0
    );
}

// cite: art class_linker.cc#VisitClassRoots
// cite: libcore ArrayList.java#Itr
#[test]
fn objects_held_by_a_static_field_a_side_table_or_a_name_survive() {
    let program = DexProgram::new(Vec::new());
    let element = program.allocate_object_descriptor(OBJECT);
    let list = list_of(&program, element.clone());
    let DexExecutionResult::Value(iterator) = invoke(
        &program,
        ARRAY_LIST,
        "iterator",
        ITERATOR,
        &[],
        vec![list.clone()],
    ) else {
        panic!("ArrayList.iterator returned no iterator");
    };
    assert!(matches!(iterator, DexValue::Reference(_)));
    hold_in_static_field(&program, iterator.clone());

    program.collect_garbage();

    assert!(is_alive(&program, &list));
    assert!(is_alive(&program, &element));
    assert_eq!(
        invoke(&program, ITERATOR, "next", OBJECT, &[], vec![iterator]),
        DexExecutionResult::Value(element.clone())
    );

    hold_in_static_field(&program, DexValue::Null);
    program.collect_garbage();

    assert!(!is_alive(&program, &list));
    assert!(!is_alive(&program, &element));
    let collections = program.runtime.framework.collections.borrow();
    assert!(collections.iterator_entries.is_empty());
}

// cite: art thread.cc#VisitRoots
#[test]
fn an_object_held_only_by_a_parked_thread_is_there_when_the_thread_goes_on() {
    let bytes = build_dex(&TestClass {
        descriptor: PARKER,
        superclass: THREAD,
        static_fields: &[("kept", MESSAGE)],
        methods: vec![TestMethod {
            name: "run",
            return_type: "V",
            parameters: &[],
            constructor: false,
            registers: 4,
            code: vec![
                Op::ConstWide16(1, 1000),
                Op::InvokeStatic {
                    owner: MESSAGE,
                    name: "obtain",
                    return_type: MESSAGE,
                    parameters: &[],
                    registers: &[],
                },
                Op::MoveResultObject(0),
                Op::InvokeStatic {
                    owner: LOCK_SUPPORT,
                    name: "parkNanos",
                    return_type: "V",
                    parameters: &["J"],
                    registers: &[1, 2],
                },
                Op::SputObject(0, "kept"),
                Op::ReturnVoid,
            ],
        }],
    });
    let program = DexProgram::new(vec![
        crate::dex::parse_dex_file("parker.dex", bytes).expect("dex")
    ]);
    let thread = program.allocate_object_descriptor(PARKER);
    invoke(&program, THREAD, "start", "V", &[], vec![thread.clone()]);
    program
        .run_while_looper_waits(Some(1), 0)
        .expect("run until parked");
    assert_eq!(program.runtime.vm.borrow().parked_threads.len(), 1);

    program.collect_garbage();
    program.allocate_object_descriptor(OBJECT);
    invoke(
        &program,
        LOCK_SUPPORT,
        "unpark",
        "V",
        &[THREAD],
        vec![thread],
    );
    program
        .dispatch_pending_main_loop_with_budget(420, 760, 0, 1, None)
        .expect("run to the end");

    let kept = program
        .fw()
        .read_static_field(&static_field(PARKER, "kept", MESSAGE))
        .expect("the thread finished");
    assert!(is_alive(&program, &kept));
    assert!(matches!(&kept, DexValue::Object(object) if &*object.class_descriptor == MESSAGE));
}

// cite: libcore Reference.java#get
// cite: art reference_queue.cc#ClearWhiteReferences
// cite: art reference_processor.cc#ForwardSoftReferences
#[test]
fn a_weak_reference_to_a_dead_object_returns_null_and_a_soft_one_keeps_it() {
    let program = DexProgram::new(Vec::new());
    let referring = |class: &str, referent: &DexValue| {
        let reference = program.allocate_object_descriptor(class);
        invoke(
            &program,
            class,
            "<init>",
            "V",
            &[OBJECT],
            vec![reference.clone(), referent.clone()],
        );
        reference
    };
    let get = |class: &str, reference: &DexValue| {
        invoke(&program, class, "get", OBJECT, &[], vec![reference.clone()])
    };
    let weak = "Ljava/lang/ref/WeakReference;";
    let soft = "Ljava/lang/ref/SoftReference;";
    let referent = program.allocate_object_descriptor(OBJECT);
    let cached = program.allocate_object_descriptor(OBJECT);
    let weak_reference = referring(weak, &referent);
    let soft_reference = referring(soft, &cached);
    let holders = list_of(&program, weak_reference.clone());
    for element in [&soft_reference, &referent] {
        invoke(
            &program,
            ARRAY_LIST,
            "add",
            "Z",
            &[OBJECT],
            vec![holders.clone(), element.clone()],
        );
    }
    hold_in_static_field(&program, holders.clone());

    program.collect_garbage();
    assert_eq!(
        get(weak, &weak_reference),
        DexExecutionResult::Value(referent.clone())
    );

    invoke(
        &program,
        ARRAY_LIST,
        "remove",
        "Z",
        &[OBJECT],
        vec![holders, referent.clone()],
    );
    program.collect_garbage();
    assert!(!is_alive(&program, &referent));
    assert_eq!(
        get(weak, &weak_reference),
        DexExecutionResult::Value(DexValue::Null)
    );
    assert_eq!(
        get(soft, &soft_reference),
        DexExecutionResult::Value(cached)
    );
}
