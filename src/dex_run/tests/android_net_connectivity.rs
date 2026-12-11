use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::framework::android::net::network_callback::pump_network_callbacks;
use crate::framework::vm::FrameworkVm;
use crate::host_network::{ConnectivityLevel, CostHint, HostNetwork, HostNetworkSource, LinkKind};

pub(super) type HostReading = std::result::Result<Option<HostNetwork>, String>;

const MANAGER: &str = "Landroid/net/ConnectivityManager;";
const NETWORK: &str = "Landroid/net/Network;";
const CAPABILITIES: &str = "Landroid/net/NetworkCapabilities;";
const NETWORK_INFO: &str = "Landroid/net/NetworkInfo;";
const BUILDER: &str = "Landroid/net/NetworkRequest$Builder;";
const REQUEST: &str = "Landroid/net/NetworkRequest;";
const CALLBACK: &str = "Landroid/net/ConnectivityManager$NetworkCallback;";
const RECORDING_CALLBACK: &str = "Ltest/RecordingCallback;";

const NET_CAPABILITY_NOT_METERED: i32 = 11;
const NET_CAPABILITY_INTERNET: i32 = 12;
const NET_CAPABILITY_NOT_VPN: i32 = 15;
const NET_CAPABILITY_VALIDATED: i32 = 16;
const TRANSPORT_WIFI: i32 = 1;
const TRANSPORT_ETHERNET: i32 = 3;

pub(super) struct HostHandle {
    pub(super) network: Rc<RefCell<HostReading>>,
    pub(super) generation: Rc<Cell<u64>>,
}

impl HostHandle {
    pub(super) fn set(&self, network: Option<HostNetwork>) {
        *self.network.borrow_mut() = Ok(network);
        self.generation.set(self.generation.get() + 1);
    }

    fn fail(&self, reason: &str) {
        *self.network.borrow_mut() = Err(reason.to_owned());
        self.generation.set(self.generation.get() + 1);
    }
}

pub(super) struct FakeSource {
    pub(super) network: Rc<RefCell<HostReading>>,
    pub(super) generation: Rc<Cell<u64>>,
}

impl HostNetworkSource for FakeSource {
    fn default_network(&self) -> HostReading {
        self.network.borrow().clone()
    }

    fn change_generation(&self) -> u64 {
        self.generation.get()
    }
}

pub(super) fn host(
    interface_index: u32,
    link: LinkKind,
    level: ConnectivityLevel,
    cost: CostHint,
) -> HostNetwork {
    HostNetwork {
        interface_index,
        link,
        level,
        cost,
        roaming: false,
    }
}

pub(super) fn wifi_with_internet() -> HostNetwork {
    host(
        20,
        LinkKind::Wifi,
        ConnectivityLevel::InternetAccess,
        CostHint::Unrestricted,
    )
}

fn recording_callback_dex() -> Vec<u8> {
    let record = |code: i8| {
        vec![
            Op::Sget(0, "order"),
            Op::MulLit8(0, 0, 10),
            Op::AddLit8(0, 0, code),
            Op::Sput(0, "order"),
        ]
    };
    let mut available = record(1);
    available.extend([Op::SputObject(2, "lastNetwork"), Op::ReturnVoid]);
    let mut capabilities = record(2);
    capabilities.extend([
        Op::SputObject(2, "lastNetwork"),
        Op::SputObject(3, "lastCaps"),
        Op::ReturnVoid,
    ]);
    let mut blocked = record(3);
    blocked.push(Op::ReturnVoid);
    let mut lost = record(4);
    lost.extend([Op::SputObject(2, "lastNetwork"), Op::ReturnVoid]);
    build_dex(&TestClass {
        descriptor: RECORDING_CALLBACK,
        superclass: CALLBACK,
        static_fields: &[
            ("order", "I"),
            ("lastNetwork", NETWORK),
            ("lastCaps", CAPABILITIES),
        ],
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
                name: "onAvailable",
                return_type: "V",
                parameters: &[NETWORK],
                constructor: false,
                registers: 3,
                code: available,
            },
            TestMethod {
                name: "onCapabilitiesChanged",
                return_type: "V",
                parameters: &[NETWORK, CAPABILITIES],
                constructor: false,
                registers: 4,
                code: capabilities,
            },
            TestMethod {
                name: "onBlockedStatusChanged",
                return_type: "V",
                parameters: &[NETWORK, "Z"],
                constructor: false,
                registers: 4,
                code: blocked,
            },
            TestMethod {
                name: "onLost",
                return_type: "V",
                parameters: &[NETWORK],
                constructor: false,
                registers: 3,
                code: lost,
            },
        ],
    })
}

fn program_with_host(initial: Option<HostNetwork>) -> (DexProgram, HostHandle) {
    let dex_file = crate::dex::parse_dex_file("classes.dex", recording_callback_dex())
        .expect("recording callback DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let network = Rc::new(RefCell::new(Ok(initial)));
    let generation = Rc::new(Cell::new(1));
    program.framework().connectivity.borrow_mut().source = Some(Box::new(FakeSource {
        network: network.clone(),
        generation: generation.clone(),
    }));
    (
        program,
        HostHandle {
            network,
            generation,
        },
    )
}

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    program.invoke_builtin_method(
        &test_method(class, name, return_type, parameters),
        Some(&test_invocation(arguments)),
    )
}

fn value_of(result: Option<DexExecutionResult>) -> DexValue {
    match result {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("expected a value result, got {other:?}"),
    }
}

fn flag_of(result: Option<DexExecutionResult>) -> bool {
    match result {
        Some(DexExecutionResult::Int(value)) => value != 0,
        other => panic!("expected a boolean result, got {other:?}"),
    }
}

fn thrown_class(result: Option<DexExecutionResult>) -> String {
    match result {
        Some(DexExecutionResult::Throw(exception)) => value_class_descriptor(&exception)
            .expect("class")
            .to_owned(),
        other => panic!("expected a thrown exception, got {other:?}"),
    }
}

fn manager(program: &DexProgram) -> DexValue {
    program.allocate_object(MANAGER.to_owned())
}

fn active_network(program: &DexProgram) -> DexValue {
    value_of(invoke(
        program,
        MANAGER,
        "getActiveNetwork",
        NETWORK,
        &[],
        vec![manager(program)],
    ))
}

fn capabilities_of(program: &DexProgram, network: &DexValue) -> DexValue {
    value_of(invoke(
        program,
        MANAGER,
        "getNetworkCapabilities",
        CAPABILITIES,
        &[NETWORK],
        vec![manager(program), network.clone()],
    ))
}

fn has_capability(program: &DexProgram, capabilities: &DexValue, index: i32) -> bool {
    flag_of(invoke(
        program,
        CAPABILITIES,
        "hasCapability",
        "Z",
        &["I"],
        vec![capabilities.clone(), DexValue::Int(index)],
    ))
}

fn has_transport(program: &DexProgram, capabilities: &DexValue, index: i32) -> bool {
    flag_of(invoke(
        program,
        CAPABILITIES,
        "hasTransport",
        "Z",
        &["I"],
        vec![capabilities.clone(), DexValue::Int(index)],
    ))
}

fn active_capabilities(program: &DexProgram) -> DexValue {
    let network = active_network(program);
    capabilities_of(program, &network)
}

fn new_callback(program: &DexProgram) -> DexValue {
    let callback = program.allocate_object(RECORDING_CALLBACK.to_owned());
    let constructor = DexMethodId {
        class_descriptor: RECORDING_CALLBACK.to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let resolved = program
        .resolve_exact_method(&constructor)
        .expect("constructor resolves")
        .expect("constructor exists");
    program
        .execute_method(None, &resolved, Some(&[callback.clone()]), 0)
        .expect("constructor runs");
    callback
}

fn register_default(program: &DexProgram, callback: &DexValue) -> Option<DexExecutionResult> {
    invoke(
        program,
        MANAGER,
        "registerDefaultNetworkCallback",
        "V",
        &[CALLBACK],
        vec![manager(program), callback.clone()],
    )
}

fn unregister(program: &DexProgram, callback: &DexValue) -> Option<DexExecutionResult> {
    invoke(
        program,
        MANAGER,
        "unregisterNetworkCallback",
        "V",
        &[CALLBACK],
        vec![manager(program), callback.clone()],
    )
}

fn recorded_order(program: &DexProgram) -> i32 {
    let field = crate::dex::DexFieldId {
        class_descriptor: RECORDING_CALLBACK.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "order".to_owned(),
    };
    match FrameworkVm::read_static_field(program, &field) {
        Some(DexValue::Int(order)) => order,
        None => 0,
        other => panic!("unexpected order value {other:?}"),
    }
}

fn pump(program: &DexProgram) -> usize {
    pump_network_callbacks(program, 0).expect("pump network callbacks")
}

#[test]
fn wifi_with_internet_access_reports_validated_unmetered_wifi_capabilities() {
    // cite: frameworks-base NetworkCapabilities.java#hasCapability, hasTransport, NET_CAPABILITY_VALIDATED, NET_CAPABILITY_NOT_METERED
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    let capabilities = active_capabilities(&program);
    assert!(has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_INTERNET
    ));
    assert!(has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_VALIDATED
    ));
    assert!(has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_NOT_METERED
    ));
    assert!(has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_NOT_VPN
    ));
    assert!(has_transport(&program, &capabilities, TRANSPORT_WIFI));
    assert!(!has_transport(&program, &capabilities, TRANSPORT_ETHERNET));
}

#[test]
fn constrained_internet_access_has_internet_but_is_not_validated() {
    // cite: frameworks-base NetworkCapabilities.java#NET_CAPABILITY_INTERNET, NET_CAPABILITY_VALIDATED
    let (program, _) = program_with_host(Some(host(
        7,
        LinkKind::Ethernet,
        ConnectivityLevel::ConstrainedInternetAccess,
        CostHint::Fixed,
    )));
    let capabilities = active_capabilities(&program);
    assert!(has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_INTERNET
    ));
    assert!(!has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_VALIDATED
    ));
    assert!(!has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_NOT_METERED
    ));
    assert!(has_transport(&program, &capabilities, TRANSPORT_ETHERNET));
}

#[test]
fn local_access_only_network_is_not_the_active_network() {
    // cite: frameworks-base ConnectivityService.java#createDefaultNetworkCapabilitiesForUid
    let (program, _) = program_with_host(Some(host(
        9,
        LinkKind::Ethernet,
        ConnectivityLevel::LocalAccess,
        CostHint::Unknown,
    )));
    assert_eq!(active_network(&program), DexValue::Null);
    assert_eq!(
        value_of(invoke(
            &program,
            MANAGER,
            "getActiveNetworkInfo",
            NETWORK_INFO,
            &[],
            vec![manager(&program)],
        )),
        DexValue::Null
    );
}

#[test]
fn unclassified_interface_asserts_no_transport_and_no_not_vpn() {
    // cite: frameworks-base NetworkCapabilities.java#NET_CAPABILITY_NOT_VPN, hasTransport
    let (program, _) = program_with_host(Some(host(
        31,
        LinkKind::Unclassified,
        ConnectivityLevel::InternetAccess,
        CostHint::Unknown,
    )));
    let capabilities = active_capabilities(&program);
    assert!(has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_VALIDATED
    ));
    assert!(!has_capability(
        &program,
        &capabilities,
        NET_CAPABILITY_NOT_VPN
    ));
    for transport in 0..5 {
        assert!(!has_transport(&program, &capabilities, transport));
    }
}

#[test]
fn no_default_route_means_no_network_and_a_metered_answer() {
    // cite: frameworks-base ConnectivityService.java#isActiveNetworkMetered
    let (program, _) = program_with_host(None);
    assert_eq!(active_network(&program), DexValue::Null);
    assert!(flag_of(invoke(
        &program,
        MANAGER,
        "isActiveNetworkMetered",
        "Z",
        &[],
        vec![manager(&program)],
    )));
}

#[test]
fn unmetered_wifi_is_not_reported_metered_and_fixed_cost_is() {
    // cite: frameworks-base ConnectivityService.java#isActiveNetworkMetered
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let metered = |program: &DexProgram| {
        flag_of(invoke(
            program,
            MANAGER,
            "isActiveNetworkMetered",
            "Z",
            &[],
            vec![manager(program)],
        ))
    };
    assert!(!metered(&program));
    handle.set(Some(host(
        20,
        LinkKind::Wifi,
        ConnectivityLevel::InternetAccess,
        CostHint::Fixed,
    )));
    assert!(metered(&program));
}

#[test]
fn network_info_of_the_active_network_is_connected() {
    // cite: frameworks-base NetworkInfo.java#isConnected, getState, State
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    let info = value_of(invoke(
        &program,
        MANAGER,
        "getActiveNetworkInfo",
        NETWORK_INFO,
        &[],
        vec![manager(&program)],
    ));
    assert!(flag_of(invoke(
        &program,
        NETWORK_INFO,
        "isConnected",
        "Z",
        &[],
        vec![info.clone()],
    )));
    assert!(flag_of(invoke(
        &program,
        NETWORK_INFO,
        "isConnectedOrConnecting",
        "Z",
        &[],
        vec![info.clone()],
    )));
    let state = value_of(invoke(
        &program,
        NETWORK_INFO,
        "getState",
        "Landroid/net/NetworkInfo$State;",
        &[],
        vec![info],
    ));
    assert_eq!(
        Some(state),
        FrameworkVm::bootstrap_static_field(
            &program,
            &crate::dex::DexFieldId {
                class_descriptor: "Landroid/net/NetworkInfo$State;".to_owned(),
                type_descriptor: "Landroid/net/NetworkInfo$State;".to_owned(),
                name: "CONNECTED".to_owned()
            }
        )
    );
}

#[test]
fn capabilities_of_a_network_that_is_not_current_are_null() {
    // cite: frameworks-base ConnectivityManager.java#getNetworkCapabilities
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let network = active_network(&program);
    assert_ne!(capabilities_of(&program, &network), DexValue::Null);
    handle.set(Some(host(
        7,
        LinkKind::Ethernet,
        ConnectivityLevel::InternetAccess,
        CostHint::Unrestricted,
    )));
    assert_eq!(capabilities_of(&program, &network), DexValue::Null);
    assert_ne!(active_capabilities(&program), DexValue::Null);
}

#[test]
fn the_same_host_interface_is_the_same_network_object() {
    // cite: frameworks-base Network.java#equals
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    assert_eq!(active_network(&program), active_network(&program));
}

#[test]
fn default_callback_gets_available_capabilities_blocked_in_that_order() {
    // cite: frameworks-base ConnectivityManager.java#CallbackHandler, CALLBACK_AVAILABLE
    // cite: frameworks-base ConnectivityManager.java#NetworkCallback
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    assert_eq!(
        register_default(&program, &callback),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(recorded_order(&program), 0);
    assert_eq!(pump(&program), 1);
    assert_eq!(recorded_order(&program), 123);
    assert_eq!(pump(&program), 0);
    assert_eq!(recorded_order(&program), 123);
}

#[test]
fn capabilities_change_on_the_same_network_delivers_only_capabilities_changed() {
    // cite: frameworks-base ConnectivityManager.java#CallbackHandler, CALLBACK_CAP_CHANGED
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    register_default(&program, &callback);
    pump(&program);
    handle.set(Some(host(
        20,
        LinkKind::Wifi,
        ConnectivityLevel::InternetAccess,
        CostHint::Fixed,
    )));
    assert_eq!(pump(&program), 1);
    assert_eq!(recorded_order(&program), 1232);
}

#[test]
fn switching_default_interface_delivers_available_of_the_new_before_lost_of_the_old() {
    // cite: frameworks-base ConnectivityService.java#rematchNetworkAndRequests, notifyNetworkAvailable, notifyNetworkLosing
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    register_default(&program, &callback);
    pump(&program);
    handle.set(Some(host(
        7,
        LinkKind::Ethernet,
        ConnectivityLevel::InternetAccess,
        CostHint::Unrestricted,
    )));
    assert_eq!(pump(&program), 2);
    assert_eq!(recorded_order(&program), 1_231_234);
}

#[test]
fn losing_the_default_route_delivers_lost() {
    // cite: frameworks-base ConnectivityManager.java#CallbackHandler, CALLBACK_LOST
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    register_default(&program, &callback);
    pump(&program);
    handle.set(None);
    assert_eq!(pump(&program), 1);
    assert_eq!(recorded_order(&program), 1234);
    handle.set(Some(wifi_with_internet()));
    assert_eq!(pump(&program), 1);
    assert_eq!(recorded_order(&program), 12_341_23);
}

#[test]
fn unregistered_callback_hears_nothing_further() {
    // cite: frameworks-base ConnectivityManager.java#unregisterNetworkCallback
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    register_default(&program, &callback);
    pump(&program);
    assert_eq!(
        unregister(&program, &callback),
        Some(DexExecutionResult::Void)
    );
    handle.set(None);
    assert_eq!(pump(&program), 0);
    assert_eq!(recorded_order(&program), 123);
}

#[test]
fn registering_twice_and_unregistering_unknown_callbacks_throw_illegal_argument() {
    // cite: frameworks-base ConnectivityManager.java#registerNetworkCallback, unregisterNetworkCallback
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    assert_eq!(
        register_default(&program, &callback),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        thrown_class(register_default(&program, &callback)),
        "Ljava/lang/IllegalArgumentException;"
    );
    let other = new_callback(&program);
    assert_eq!(
        thrown_class(unregister(&program, &other)),
        "Ljava/lang/IllegalArgumentException;"
    );
}

fn request_with_transport(program: &DexProgram, transport: i32) -> DexValue {
    let builder = program.allocate_object(BUILDER.to_owned());
    assert_eq!(
        invoke(program, BUILDER, "<init>", "V", &[], vec![builder.clone()]),
        Some(DexExecutionResult::Void)
    );
    let builder = value_of(invoke(
        program,
        BUILDER,
        "addTransport",
        BUILDER,
        &["I"],
        vec![builder, DexValue::Int(transport)],
    ));
    let builder = value_of(invoke(
        program,
        BUILDER,
        "addCapability",
        BUILDER,
        &["I"],
        vec![builder, DexValue::Int(NET_CAPABILITY_INTERNET)],
    ));
    value_of(invoke(
        program,
        BUILDER,
        "build",
        REQUEST,
        &[],
        vec![builder],
    ))
}

fn register_request(
    program: &DexProgram,
    request: &DexValue,
    callback: &DexValue,
) -> Option<DexExecutionResult> {
    invoke(
        program,
        MANAGER,
        "registerNetworkCallback",
        "V",
        &[REQUEST, CALLBACK],
        vec![manager(program), request.clone(), callback.clone()],
    )
}

#[test]
fn request_for_a_transport_the_host_network_lacks_is_never_satisfied() {
    // cite: frameworks-base NetworkCapabilities.java#satisfiedByNetworkCapabilities, satisfiedByTransportTypes
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    let request = request_with_transport(&program, TRANSPORT_ETHERNET);
    let callback = new_callback(&program);
    assert_eq!(
        register_request(&program, &request, &callback),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(pump(&program), 0);
    assert_eq!(recorded_order(&program), 0);
}

#[test]
fn request_for_the_hosts_transport_is_satisfied_and_delivered() {
    // cite: frameworks-base NetworkCapabilities.java#satisfiedByNetworkCapabilities, satisfiedByTransportTypes
    // cite: frameworks-base ConnectivityManager.java#registerNetworkCallback
    let (program, _) = program_with_host(Some(wifi_with_internet()));
    let request = request_with_transport(&program, TRANSPORT_WIFI);
    let callback = new_callback(&program);
    register_request(&program, &request, &callback);
    assert_eq!(pump(&program), 1);
    assert_eq!(recorded_order(&program), 123);
}

#[test]
fn builder_rejects_capability_indices_outside_the_bit_mask() {
    // cite: frameworks-base NetworkCapabilities.java#checkValidCapability
    let (program, _) = program_with_host(None);
    let builder = program.allocate_object(BUILDER.to_owned());
    invoke(&program, BUILDER, "<init>", "V", &[], vec![builder.clone()]);
    assert_eq!(
        thrown_class(invoke(
            &program,
            BUILDER,
            "addCapability",
            BUILDER,
            &["I"],
            vec![builder, DexValue::Int(64)],
        )),
        "Ljava/lang/IllegalArgumentException;"
    );
}

#[test]
fn unreadable_host_state_is_reported_as_a_missing_primitive_not_as_offline() {
    // cite: frameworks-base ConnectivityManager.java#getActiveNetwork
    let (program, handle) = program_with_host(Some(wifi_with_internet()));
    let callback = new_callback(&program);
    register_default(&program, &callback);
    handle.fail("test failure of the host network source");
    assert_eq!(pump(&program), 0);
    assert_eq!(recorded_order(&program), 0);
    assert!(crate::missing::recorded_entries()
        .iter()
        .any(|entry| entry.primitive == "host network state"));
    assert_eq!(
        invoke(
            &program,
            MANAGER,
            "getActiveNetwork",
            NETWORK,
            &[],
            vec![manager(&program)],
        ),
        None
    );
}
