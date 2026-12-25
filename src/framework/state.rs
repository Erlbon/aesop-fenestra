mod animation;
mod app;
mod audio;
mod binder_hub;
mod collections;
mod connectivity;
mod gles;
mod graphics;
mod input;
mod io_net;
mod io_tls;
mod jobs;
mod native_bn;
mod nio;
mod object_map;
mod parcel;
mod proxy;
mod resources;
mod storage;
mod text;
mod view;
mod window;

use std::cell::RefCell;

use crate::dex_interpreter::DexValue;
use crate::framework::reachability::Pass;

pub(crate) use animation::*;
pub(crate) use app::*;
pub(crate) use audio::*;
pub(crate) use binder_hub::*;
pub(crate) use collections::*;
pub(crate) use connectivity::*;
pub(crate) use gles::*;
pub(crate) use graphics::*;
pub(crate) use input::*;
pub(crate) use io_net::*;
pub(crate) use io_tls::*;
pub(crate) use jobs::*;
pub(crate) use native_bn::*;
pub(crate) use nio::*;
pub(crate) use object_map::*;
pub(crate) use parcel::*;
pub(crate) use proxy::*;
pub(crate) use resources::*;
pub(crate) use storage::*;
pub(crate) use text::*;
pub(crate) use view::*;
pub(crate) use window::*;

pub(crate) struct FrameworkState {
    pub(crate) text: RefCell<TextState>,
    pub(crate) animation: RefCell<AnimationState>,
    pub(crate) collections: RefCell<CollectionState>,
    pub(crate) graphics: RefCell<GraphicsState>,
    pub(crate) view: RefCell<ViewState>,
    pub(crate) app: RefCell<AppState>,
    pub(crate) window: RefCell<WindowManagerState>,
    pub(crate) input: RefCell<InputState>,
    pub(crate) resources: RefCell<ResourcesState>,
    pub(crate) storage: RefCell<StorageState>,
    pub(crate) sqlite_sessions: SqliteSessionPool,
    pub(crate) io_net: RefCell<IoNetState>,
    pub(crate) connectivity: RefCell<ConnectivityState>,
    pub(crate) jobs: RefCell<JobsState>,
    pub(crate) native_bn: RefCell<NativeBnState>,
    pub(crate) nio: RefCell<NioBufferState>,
    pub(crate) gles: RefCell<GlesState>,
    pub(crate) audio: RefCell<AudioState>,
    pub(crate) parcel: RefCell<ParcelState>,
    pub(crate) proxy: RefCell<ProxyState>,
    pub(crate) message_pool: RefCell<Vec<DexValue>>,
}

impl FrameworkState {
    pub(crate) fn visit(&self, pass: &mut Pass<'_>) {
        let Self {
            text,
            animation,
            collections,
            graphics,
            view,
            app,
            window,
            input,
            resources,
            storage,
            sqlite_sessions: _,
            io_net,
            connectivity,
            jobs,
            native_bn: _,
            nio,
            gles,
            audio,
            parcel,
            proxy: _,
            message_pool,
        } = self;
        text.borrow_mut().visit(pass);
        animation.borrow_mut().visit(pass);
        collections.borrow_mut().visit(pass);
        graphics.borrow_mut().visit(pass);
        view.borrow_mut().visit(pass);
        app.borrow_mut().visit(pass);
        window.borrow_mut().visit(pass);
        input.borrow_mut().visit(pass);
        resources.borrow_mut().visit(pass);
        storage.borrow_mut().visit(pass);
        io_net.borrow_mut().visit(pass);
        connectivity.borrow_mut().visit(pass);
        jobs.borrow_mut().visit(pass);
        nio.borrow_mut().visit(pass);
        gles.borrow_mut().visit(pass);
        audio.borrow_mut().visit(pass);
        parcel.borrow_mut().visit(pass);
        pass.roots(&*message_pool.borrow());
    }
}

impl FrameworkState {
    pub(crate) fn new() -> Self {
        Self {
            text: RefCell::new(TextState::new()),
            animation: RefCell::new(AnimationState::new()),
            collections: RefCell::new(CollectionState::new()),
            graphics: RefCell::new(GraphicsState::new()),
            view: RefCell::new(ViewState::new()),
            app: RefCell::new(AppState::new()),
            window: RefCell::new(WindowManagerState::new()),
            input: RefCell::new(InputState::new()),
            resources: RefCell::new(ResourcesState::new()),
            storage: RefCell::new(StorageState::new()),
            sqlite_sessions: SqliteSessionPool::new(),
            io_net: RefCell::new(IoNetState::new()),
            connectivity: RefCell::new(ConnectivityState::new()),
            jobs: RefCell::new(JobsState::new()),
            native_bn: RefCell::new(NativeBnState::default()),
            nio: RefCell::new(NioBufferState::new()),
            gles: RefCell::new(GlesState::new()),
            audio: RefCell::new(AudioState::new()),
            parcel: RefCell::new(ParcelState::default()),
            proxy: RefCell::new(ProxyState::new()),
            message_pool: RefCell::new(Vec::new()),
        }
    }
}
