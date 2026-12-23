use std::cell::Cell;
use std::rc::Rc;

use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::state::{
    StreamPipelineShared, StreamSource, StreamStageOp, StreamStageState,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const STREAM_METHODS: &[MethodSpec] = &[
    // cite: libcore Stream.java#map
    MethodSpec {
        name: "map",
        proto: "(Ljava/util/function/Function;)Ljava/util/stream/Stream;",
        handler: stream_map,
    },
    // cite: libcore Stream.java#filter
    MethodSpec {
        name: "filter",
        proto: "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;",
        handler: stream_filter,
    },
    // cite: libcore Stream.java#forEach
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/Consumer;)V",
        handler: stream_for_each,
    },
    // cite: libcore Stream.java#toArray
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: stream_to_object_array,
    },
    // cite: libcore Stream.java#toArray
    MethodSpec {
        name: "toArray",
        proto: "(Ljava/util/function/IntFunction;)[Ljava/lang/Object;",
        handler: stream_to_typed_array,
    },
    // cite: libcore Stream.java#Stream
    MethodSpec {
        name: "count",
        proto: "()J",
        handler: stream_count,
    },
    // cite: libcore BaseStream.java#BaseStream
    MethodSpec {
        name: "close",
        proto: "()V",
        handler: stream_close,
    },
];

// cite: libcore BaseStream.java#BaseStream
// cite: libcore Stream.java#Stream, filter, map, forEach, toArray
// cite: libcore AbstractPipeline.java#AbstractPipeline, close
// cite: libcore ReferencePipeline.java#ReferencePipeline, Head, StatelessOp
// cite: libcore Function.java#Function
// cite: libcore IntFunction.java#IntFunction
// cite: libcore Predicate.java#Predicate
// cite: libcore Consumer.java#Consumer
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/stream/BaseStream;",
        superclass: None,
        interfaces: &["Ljava/lang/AutoCloseable;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore BaseStream.java#BaseStream
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/stream/Stream;",
        superclass: None,
        interfaces: &["Ljava/util/stream/BaseStream;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STREAM_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/stream/AbstractPipeline;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/stream/BaseStream;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AbstractPipeline.java#close
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/stream/ReferencePipeline;",
        superclass: Some("Ljava/util/stream/AbstractPipeline;"),
        interfaces: &["Ljava/util/stream/Stream;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STREAM_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/stream/ReferencePipeline$Head;",
        superclass: Some("Ljava/util/stream/ReferencePipeline;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STREAM_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/stream/ReferencePipeline$StatelessOp;",
        superclass: Some("Ljava/util/stream/ReferencePipeline;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STREAM_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/function/Function;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/function/IntFunction;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/function/Predicate;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/function/Consumer;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

// cite: libcore ReferencePipeline.java#Head
pub(crate) fn create_array_stream_object(
    call: &mut FrameworkCall<'_>,
    array: DexValue,
    start: usize,
    end: usize,
) -> DexValue {
    let stream = call.alloc_object("Ljava/util/stream/ReferencePipeline$Head;");
    let key = call.value_identity_key(&stream);
    let stage = StreamStageState {
        shared: StreamPipelineShared {
            source: StreamSource::ArraySlice { array, start, end },
            consumed_or_closed: Rc::new(Cell::new(false)),
        },
        ops: Vec::new(),
        linked: false,
    };
    call.collections_mut().stream_entries.insert(key, stage);
    stream
}

// cite: libcore AbstractPipeline.java#MSG_STREAM_LINKED, AbstractPipeline
fn link_intermediate_stage(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    op: StreamStageOp,
) -> std::result::Result<DexValue, DexValue> {
    let key = call.value_identity_key(receiver);
    let (shared, mut ops) = {
        let mut collections = call.collections_mut();
        let Some(stage) = collections.stream_entries.get_mut(&key) else {
            drop(collections);
            return Err(call.alloc_object("Ljava/lang/IllegalStateException;"));
        };
        if stage.linked || stage.shared.consumed_or_closed.get() {
            drop(collections);
            return Err(call.alloc_object("Ljava/lang/IllegalStateException;"));
        }
        stage.linked = true;
        (stage.shared.clone(), stage.ops.clone())
    };
    ops.push(op);
    let next = call.alloc_object("Ljava/util/stream/ReferencePipeline$StatelessOp;");
    let next_key = call.value_identity_key(&next);
    call.collections_mut().stream_entries.insert(
        next_key,
        StreamStageState {
            shared,
            ops,
            linked: false,
        },
    );
    Ok(next)
}

// cite: libcore AbstractPipeline.java#MSG_STREAM_LINKED, evaluate
fn consume_stream_stage(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
) -> std::result::Result<(StreamSource, Vec<StreamStageOp>), DexValue> {
    let key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let Some(stage) = collections.stream_entries.get_mut(&key) else {
        drop(collections);
        return Err(call.alloc_object("Ljava/lang/IllegalStateException;"));
    };
    if stage.linked || stage.shared.consumed_or_closed.get() {
        drop(collections);
        return Err(call.alloc_object("Ljava/lang/IllegalStateException;"));
    }
    stage.linked = true;
    stage.shared.consumed_or_closed.set(true);
    Ok((stage.shared.source.clone(), stage.ops.clone()))
}

fn materialize_source_elements(
    call: &mut FrameworkCall<'_>,
    source: &StreamSource,
) -> Option<Vec<DexValue>> {
    match source {
        StreamSource::ArraySlice { array, start, end } => {
            let elements = call.vm().array_to_vec(array)?;
            let clamped_start = (*start).min(elements.len());
            let clamped_end = (*end).min(elements.len());
            if clamped_start > clamped_end {
                return Some(Vec::new());
            }
            Some(elements[clamped_start..clamped_end].to_vec())
        }
    }
}

pub(crate) fn invoke_guest_callback(
    call: &mut FrameworkCall<'_>,
    target: &DexValue,
    name: &str,
    proto: DexProto,
    args: &[DexValue],
) -> Result<Option<DexExecutionResult>> {
    let Some(class_descriptor) = call.value_class_descriptor(target).map(str::to_owned) else {
        return Ok(None);
    };
    let method = DexMethodId {
        class_descriptor: class_descriptor.clone(),
        name: name.to_owned(),
        proto,
    };
    let resolved = match call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&class_descriptor, &method)?
    {
        Some(resolved) => Some(resolved),
        None => call
            .vm()
            .resolve_interface_method_in_class_hierarchy(&class_descriptor, &method)?,
    };
    let depth = call.depth() + 1;
    if let Some(resolved) = resolved {
        let result = call
            .vm()
            .execute_method(None, &resolved, Some(args), depth)?;
        return Ok(Some(result));
    }
    let invocation = DexInvocation {
        kind: DexInvokeKind::Interface,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: args.iter().cloned().collect(),
    };
    call.vm()
        .invoke_builtin_method_in_hierarchy_at_depth(&method, &invocation, depth, None)
}

enum ElementOutcome {
    Emitted(DexValue),
    FilteredOut,
    Throw(DexValue),
    Parked(crate::dex_interpreter::DexParkedExecution),
    Unsupported,
}

// cite: libcore ReferencePipeline.java#filter, map
fn evaluate_element_through_ops(
    call: &mut FrameworkCall<'_>,
    mut current: DexValue,
    ops: &[StreamStageOp],
) -> Result<ElementOutcome> {
    let map_proto = DexProto {
        shorty: "LL".to_owned(),
        return_type: "Ljava/lang/Object;".to_owned(),
        parameters: vec!["Ljava/lang/Object;".to_owned()],
    };
    let filter_proto = DexProto {
        shorty: "ZL".to_owned(),
        return_type: "Z".to_owned(),
        parameters: vec!["Ljava/lang/Object;".to_owned()],
    };
    for op in ops {
        match op {
            StreamStageOp::Map(mapper) => {
                let Some(result) = invoke_guest_callback(
                    call,
                    mapper,
                    "apply",
                    map_proto.clone(),
                    &[mapper.clone(), current],
                )?
                else {
                    return Ok(ElementOutcome::Unsupported);
                };
                match result {
                    DexExecutionResult::Value(DexValue::Int(0)) => current = DexValue::Null,
                    DexExecutionResult::Value(value) => current = value,
                    DexExecutionResult::Throw(ex) => return Ok(ElementOutcome::Throw(ex)),
                    DexExecutionResult::Parked(execution) => {
                        return Ok(ElementOutcome::Parked(execution));
                    }
                    _ => return Ok(ElementOutcome::Unsupported),
                }
            }
            StreamStageOp::Filter(predicate) => {
                let Some(result) = invoke_guest_callback(
                    call,
                    predicate,
                    "test",
                    filter_proto.clone(),
                    &[predicate.clone(), current.clone()],
                )?
                else {
                    return Ok(ElementOutcome::Unsupported);
                };
                match result {
                    DexExecutionResult::Int(v) if v != 0 => {}
                    DexExecutionResult::Int(_) => return Ok(ElementOutcome::FilteredOut),
                    DexExecutionResult::Throw(ex) => return Ok(ElementOutcome::Throw(ex)),
                    DexExecutionResult::Parked(execution) => {
                        return Ok(ElementOutcome::Parked(execution));
                    }
                    _ => return Ok(ElementOutcome::Unsupported),
                }
            }
        }
    }
    Ok(ElementOutcome::Emitted(current))
}

enum CollectOutcome {
    Collected(Vec<DexValue>),
    Throw(DexValue),
    Parked(crate::dex_interpreter::DexParkedExecution),
    Unsupported,
}

fn collect_pipeline_elements(
    call: &mut FrameworkCall<'_>,
    source: &StreamSource,
    ops: &[StreamStageOp],
) -> Result<CollectOutcome> {
    let Some(source_elements) = materialize_source_elements(call, source) else {
        return Ok(CollectOutcome::Unsupported);
    };
    let mut collected = Vec::with_capacity(source_elements.len());
    for item in source_elements {
        match evaluate_element_through_ops(call, item, ops)? {
            ElementOutcome::Emitted(value) => collected.push(value),
            ElementOutcome::FilteredOut => {}
            ElementOutcome::Throw(ex) => return Ok(CollectOutcome::Throw(ex)),
            ElementOutcome::Parked(execution) => return Ok(CollectOutcome::Parked(execution)),
            ElementOutcome::Unsupported => return Ok(CollectOutcome::Unsupported),
        }
    }
    Ok(CollectOutcome::Collected(collected))
}

// cite: libcore ReferencePipeline.java#map
fn stream_map(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, mapper]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let mapper = mapper.clone();
    if matches!(mapper, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    match link_intermediate_stage(call, &receiver, StreamStageOp::Map(mapper)) {
        Ok(next) => Ok(Some(DexExecutionResult::Value(next))),
        Err(ex) => Ok(Some(DexExecutionResult::Throw(ex))),
    }
}

// cite: libcore ReferencePipeline.java#filter
fn stream_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, predicate]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let predicate = predicate.clone();
    if matches!(predicate, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    match link_intermediate_stage(call, &receiver, StreamStageOp::Filter(predicate)) {
        Ok(next) => Ok(Some(DexExecutionResult::Value(next))),
        Err(ex) => Ok(Some(DexExecutionResult::Throw(ex))),
    }
}

// cite: libcore ReferencePipeline.java#forEach
fn stream_for_each(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, consumer]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let consumer = consumer.clone();
    if matches!(consumer, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let (source, ops) = match consume_stream_stage(call, &receiver) {
        Ok(stage) => stage,
        Err(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
    };
    let Some(source_elements) = materialize_source_elements(call, &source) else {
        return Ok(None);
    };
    let proto = DexProto {
        shorty: "VL".to_owned(),
        return_type: "V".to_owned(),
        parameters: vec!["Ljava/lang/Object;".to_owned()],
    };
    for item in source_elements {
        let emitted = match evaluate_element_through_ops(call, item, &ops)? {
            ElementOutcome::Emitted(value) => value,
            ElementOutcome::FilteredOut => continue,
            ElementOutcome::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
            ElementOutcome::Parked(execution) => {
                return Ok(Some(DexExecutionResult::Parked(execution)));
            }
            ElementOutcome::Unsupported => return Ok(None),
        };
        let Some(result) = invoke_guest_callback(
            call,
            &consumer,
            "accept",
            proto.clone(),
            &[consumer.clone(), emitted],
        )?
        else {
            return Ok(None);
        };
        match result {
            DexExecutionResult::Void => {}
            DexExecutionResult::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
            DexExecutionResult::Parked(execution) => {
                return Ok(Some(DexExecutionResult::Parked(execution)));
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ReferencePipeline.java#toArray
fn stream_to_object_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let (source, ops) = match consume_stream_stage(call, &receiver) {
        Ok(stage) => stage,
        Err(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
    };
    let elements = match collect_pipeline_elements(call, &source, &ops)? {
        CollectOutcome::Collected(elements) => elements,
        CollectOutcome::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
        CollectOutcome::Parked(execution) => {
            return Ok(Some(DexExecutionResult::Parked(execution)));
        }
        CollectOutcome::Unsupported => return Ok(None),
    };
    let array = call
        .vm()
        .allocate_filled_array("[Ljava/lang/Object;".to_owned(), elements);
    Ok(Some(DexExecutionResult::Value(array)))
}

// cite: libcore ReferencePipeline.java#toArray
// cite: libcore Nodes.java#FixedNodeBuilder
fn stream_to_typed_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, generator]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let generator = generator.clone();
    if matches!(generator, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let (source, ops) = match consume_stream_stage(call, &receiver) {
        Ok(stage) => stage,
        Err(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
    };
    let elements = match collect_pipeline_elements(call, &source, &ops)? {
        CollectOutcome::Collected(elements) => elements,
        CollectOutcome::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
        CollectOutcome::Parked(execution) => {
            return Ok(Some(DexExecutionResult::Parked(execution)));
        }
        CollectOutcome::Unsupported => return Ok(None),
    };
    let proto = DexProto {
        shorty: "LI".to_owned(),
        return_type: "Ljava/lang/Object;".to_owned(),
        parameters: vec!["I".to_owned()],
    };
    let len = i32::try_from(elements.len()).unwrap_or(i32::MAX);
    let Some(result) = invoke_guest_callback(
        call,
        &generator,
        "apply",
        proto,
        &[generator.clone(), DexValue::Int(len)],
    )?
    else {
        return Ok(None);
    };
    let target_array = match result {
        DexExecutionResult::Value(DexValue::Null | DexValue::Int(0)) => {
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/NullPointerException;"),
            )));
        }
        DexExecutionResult::Value(value) => value,
        DexExecutionResult::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
        DexExecutionResult::Parked(execution) => {
            return Ok(Some(DexExecutionResult::Parked(execution)));
        }
        _ => return Ok(None),
    };
    let Some(array_desc) = call
        .value_class_descriptor(&target_array)
        .map(str::to_owned)
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        )));
    };
    let Some(component_desc) = array_desc.strip_prefix('[') else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        )));
    };
    let Some(target_len) = call.vm().array_len(&target_array) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        )));
    };
    if target_len < elements.len() {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;"),
        )));
    }
    for (idx, item) in elements.into_iter().enumerate() {
        if !matches!(item, DexValue::Null | DexValue::Int(0))
            && !call.vm().value_matches_type(&item, component_desc)
        {
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/ArrayStoreException;"),
            )));
        }
        if !call.vm().array_set(&target_array, idx, item) {
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;"),
            )));
        }
    }
    Ok(Some(DexExecutionResult::Value(target_array)))
}

// cite: libcore ReferencePipeline.java#count
fn stream_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let (source, ops) = match consume_stream_stage(call, &receiver) {
        Ok(stage) => stage,
        Err(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
    };
    let elements = match collect_pipeline_elements(call, &source, &ops)? {
        CollectOutcome::Collected(elements) => elements,
        CollectOutcome::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
        CollectOutcome::Parked(execution) => {
            return Ok(Some(DexExecutionResult::Parked(execution)));
        }
        CollectOutcome::Unsupported => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        elements.len() as i64,
    ))))
}

// cite: libcore AbstractPipeline.java#close
fn stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(stage) = call.collections_mut().stream_entries.get_mut(&key) {
        stage.linked = true;
        stage.shared.consumed_or_closed.set(true);
    }
    Ok(Some(DexExecutionResult::Void))
}
