//! Native frameless `tao` + `wry` WebView shell for Runvil Suite installer and uninstaller.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use rust_embed::RustEmbed;
use suite_engine::{
    EngineEvent, InstallRequest, ProgressSink, SystemCommandRunner, UninstallRequest,
    UpgradeBlockReason, UpgradeResolution, available_disk_bytes, default_install_dir, install,
    launch_runvil_auth, read_installed_manifest, schedule_self_delete, uninstall,
};
use suite_payload::{ComponentId, PayloadReader, open_embedded};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;
use wry::http::{Response, StatusCode, header};

use crate::cli::infer_uninstall_root;
use crate::ipc::{
    ComponentSummary, InitPayload, InstalledSummary, UiCommand, UiEvent, open_allowed_url,
};

#[derive(RustEmbed)]
#[folder = "ui/"]
struct UiAssets;

#[derive(Debug)]
enum AppUserEvent {
    ToUi(UiEvent),
    FromUi(UiCommand),
}

struct SharedState {
    exe_path: PathBuf,
    uninstall_mode: bool,
    initial_root: PathBuf,
    payload: Option<Arc<PayloadReader>>,
    upgrade_tx: Mutex<Option<mpsc::Sender<UpgradeResolution>>>,
    uninstall_completed: Mutex<Option<PathBuf>>,
}

struct GuiProgressSink {
    proxy: EventLoopProxy<AppUserEvent>,
    upgrade_tx_slot: Arc<SharedState>,
}

impl ProgressSink for GuiProgressSink {
    fn emit(&mut self, event: EngineEvent) {
        let _ = self.proxy.send_event(AppUserEvent::ToUi(event.into()));
    }

    fn on_upgrade_blocked(
        &mut self,
        _reason: UpgradeBlockReason,
        _detail: &str,
    ) -> UpgradeResolution {
        let (tx, rx) = mpsc::channel();
        if let Ok(mut slot) = self.upgrade_tx_slot.upgrade_tx.lock() {
            *slot = Some(tx);
        }
        rx.recv().unwrap_or(UpgradeResolution::Abort)
    }
}

pub(crate) fn run_gui(
    exe_path: &Path,
    uninstall_mode: bool,
    root_override: Option<PathBuf>,
) -> Result<(), String> {
    let payload = if uninstall_mode {
        None
    } else {
        Some(Arc::new(
            open_embedded(exe_path).map_err(|error| error.to_string())?,
        ))
    };
    let initial_root = root_override.unwrap_or_else(|| {
        if uninstall_mode {
            infer_uninstall_root(exe_path)
        } else {
            default_install_dir()
        }
    });
    let state = Arc::new(SharedState {
        exe_path: exe_path.to_path_buf(),
        uninstall_mode,
        initial_root,
        payload,
        upgrade_tx: Mutex::new(None),
        uninstall_completed: Mutex::new(None),
    });

    let event_loop = EventLoopBuilder::<AppUserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let title = if uninstall_mode {
        "Uninstall Runvil Suite".to_owned()
    } else {
        state
            .payload
            .as_ref()
            .map_or_else(|| "Runvil Suite".to_owned(), |p| p.manifest().title())
    };
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(860.0_f64, 600.0_f64))
        .with_resizable(false)
        .with_decorations(false)
        .with_visible(false)
        .build(&event_loop)
        .map_err(|error| format!("failed to create installer window: {error}"))?;

    let mut web_context = wry::WebContext::new(Some(
        std::env::temp_dir().join("runvil-suite-installer-webview"),
    ));
    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((23, 24, 27, 255))
        .with_custom_protocol("runvil-setup".into(), |_webview_id, request| {
            serve_embedded_asset(request.uri().path())
        })
        .with_ipc_handler(move |msg| {
            if let Ok(cmd) = serde_json::from_str::<UiCommand>(msg.body()) {
                let _ = ipc_proxy.send_event(AppUserEvent::FromUi(cmd));
            }
        })
        .with_url("runvil-setup://localhost/index.html")
        .build(&window)
        .map_err(|error| {
            format!(
                "failed to initialize system WebView (ensure Edge WebView2 on Windows or WebKitGTK 4.1 on Linux is available): {error}"
            )
        })?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                maybe_schedule_uninstall_self_delete(&state);
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(AppUserEvent::ToUi(ui_event)) => {
                dispatch_to_ui(&webview, &ui_event);
            }
            Event::UserEvent(AppUserEvent::FromUi(cmd)) => {
                handle_ui_command(cmd, &state, &window, &proxy, control_flow);
            }
            _ => {}
        }
    });
}

fn maybe_schedule_uninstall_self_delete(state: &SharedState) {
    if let Ok(mut slot) = state.uninstall_completed.lock()
        && let Some(target_dir) = slot.take()
    {
        schedule_self_delete(&target_dir, &state.exe_path);
    }
}

fn handle_ui_command(
    cmd: UiCommand,
    state: &Arc<SharedState>,
    window: &tao::window::Window,
    proxy: &EventLoopProxy<AppUserEvent>,
    control_flow: &mut ControlFlow,
) {
    match cmd {
        UiCommand::Ready => {
            let init = build_init_payload(state);
            let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::Init(init)));
        }
        UiCommand::Painted => {
            window.set_visible(true);
            window.set_focus();
        }
        UiCommand::DragWindow => {
            let _ = window.drag_window();
        }
        UiCommand::Minimize => window.set_minimized(true),
        UiCommand::Close | UiCommand::FinishUninstall => {
            maybe_schedule_uninstall_self_delete(state);
            *control_flow = ControlFlow::Exit;
        }
        UiCommand::OpenExternal { url } => open_allowed_url(&url),
        UiCommand::BrowseFolder { current_dir } => {
            let mut dialog = rfd::FileDialog::new().set_title("Choose Runvil Suite Install Folder");
            let current = PathBuf::from(&current_dir);
            if current.is_dir() {
                dialog = dialog.set_directory(&current);
            }
            if let Some(picked) = dialog.pick_folder() {
                let free_bytes = available_disk_bytes(&picked);
                let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::FolderSelected {
                    path: picked.to_string_lossy().into_owned(),
                    free_bytes,
                }));
            }
        }
        UiCommand::UpgradeDecision { action } => {
            let decision = if action == "retry" {
                UpgradeResolution::Retry
            } else {
                UpgradeResolution::Abort
            };
            if let Ok(mut slot) = state.upgrade_tx.lock()
                && let Some(tx) = slot.take()
            {
                let _ = tx.send(decision);
            }
        }
        UiCommand::StartInstall {
            target_dir,
            components,
        } => spawn_install_worker(Arc::clone(state), target_dir, components, proxy.clone()),
        UiCommand::StartUninstall { target_dir } => {
            spawn_uninstall_worker(Arc::clone(state), target_dir, proxy.clone());
        }
        UiCommand::FinishInstall {
            launch_auth,
            target_dir,
        } => {
            if launch_auth {
                let _ = launch_runvil_auth(Path::new(&target_dir));
            }
            *control_flow = ControlFlow::Exit;
        }
    }
}

fn spawn_install_worker(
    state: Arc<SharedState>,
    target_dir: String,
    component_ids: Vec<String>,
    proxy: EventLoopProxy<AppUserEvent>,
) {
    thread::spawn(move || {
        let Some(payload) = state.payload.as_ref() else {
            let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::Error {
                message: "no embedded payload loaded".to_owned(),
            }));
            return;
        };
        let components: Vec<ComponentId> = component_ids
            .iter()
            .filter_map(|id| ComponentId::parse(id))
            .collect();
        let skip_service = std::env::var("RUNVIL_SKIP_SERVICE_INSTALL").as_deref() == Ok("1");
        let target_path = PathBuf::from(&target_dir);
        let request = InstallRequest {
            target_dir: target_path,
            components,
            current_exe: state.exe_path.clone(),
            skip_path_update: false,
            skip_os_registration: false,
            skip_service_install: skip_service,
        };
        let mut runner = SystemCommandRunner;
        let mut sink = GuiProgressSink {
            proxy: proxy.clone(),
            upgrade_tx_slot: Arc::clone(&state),
        };
        match install(payload, &request, &mut runner, &mut sink) {
            Ok(_) => {
                let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::InstallDone { target_dir }));
            }
            Err(error) => {
                let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::Error {
                    message: error.to_string(),
                }));
            }
        }
    });
}

fn spawn_uninstall_worker(
    state: Arc<SharedState>,
    target_dir: String,
    proxy: EventLoopProxy<AppUserEvent>,
) {
    thread::spawn(move || {
        let request = UninstallRequest {
            target_dir: PathBuf::from(&target_dir),
            current_exe: state.exe_path.clone(),
            skip_path_update: false,
            skip_os_registration: false,
        };
        let mut runner = SystemCommandRunner;
        let mut sink = GuiProgressSink {
            proxy: proxy.clone(),
            upgrade_tx_slot: Arc::clone(&state),
        };
        match uninstall(&request, &mut runner, &mut sink) {
            Ok(()) => {
                if let Ok(mut slot) = state.uninstall_completed.lock() {
                    *slot = Some(PathBuf::from(&target_dir));
                }
                let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::UninstallDone { target_dir }));
            }
            Err(error) => {
                let _ = proxy.send_event(AppUserEvent::ToUi(UiEvent::Error {
                    message: error.to_string(),
                }));
            }
        }
    });
}

fn build_init_payload(state: &SharedState) -> InitPayload {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let installed_manifest =
        read_installed_manifest(&state.initial_root)
            .ok()
            .map(|m| InstalledSummary {
                version: m.version,
                install_dir: m.install_dir,
                installed_bytes: m.installed_bytes,
            });
    let (version, title, target_label, components) = if let Some(reader) = &state.payload {
        let m = reader.manifest();
        let list = m
            .components
            .iter()
            .map(|c| ComponentSummary {
                id: c.id.as_str().to_owned(),
                name: c.id.display_name().to_owned(),
                description: c.id.description().to_owned(),
                installed_bytes: c.installed_bytes,
            })
            .collect();
        (
            m.version.clone(),
            m.title(),
            m.platform.display_label().to_owned(),
            list,
        )
    } else {
        let ver = installed_manifest.as_ref().map_or_else(
            || env!("CARGO_PKG_VERSION").to_owned(),
            |m| m.version.clone(),
        );
        (
            ver.clone(),
            format!("Runvil Suite {ver}"),
            String::new(),
            Vec::new(),
        )
    };
    InitPayload {
        mode: if state.uninstall_mode {
            "uninstall"
        } else {
            "install"
        },
        os,
        version,
        title,
        target_label,
        target_dir: state.initial_root.to_string_lossy().into_owned(),
        free_bytes: available_disk_bytes(&state.initial_root),
        components,
        installed_manifest,
    }
}

fn dispatch_to_ui(webview: &wry::WebView, event: &UiEvent) {
    if let Ok(json) = serde_json::to_string(event) {
        let script = format!("window.__runvilEvent && window.__runvilEvent({json});");
        let _ = webview.evaluate_script(&script);
    }
}

fn serve_embedded_asset(raw_path: &str) -> Response<std::borrow::Cow<'static, [u8]>> {
    let clean = raw_path.trim_start_matches('/');
    let key = if clean.is_empty() {
        "index.html"
    } else {
        clean
    };
    if key == "runvil-look/src/tokens.css"
        && let Ok(resp) = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/css; charset=utf-8")
            .body(std::borrow::Cow::Borrowed(
                runvil_look::TOKENS_CSS.as_bytes(),
            ))
    {
        return resp;
    }
    if let Some(file) = UiAssets::get(key) {
        let mime = content_type_for(key);
        if let Ok(resp) = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .body(file.data)
        {
            return resp;
        }
    }
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(std::borrow::Cow::Borrowed(b"not found" as &[u8]))
        .unwrap_or_else(|_| Response::new(std::borrow::Cow::Borrowed(b"" as &[u8])))
}

fn content_type_for(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}
