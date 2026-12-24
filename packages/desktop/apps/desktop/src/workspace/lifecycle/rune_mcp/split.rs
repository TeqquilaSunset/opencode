//! Native desktop host adapter (`#[rune::split("rune_mcp")]`) for
//! `opencode-feature-workspace-tools::rune_mcp`, `plugin_host::native::app_control`, and
//! `opencode_kit::client_mcp::ClientMcp`.
//!
//! On native desktop, `rune_mcp.rs` calls [`init_impl`] and its own `*_impl` functions directly
//! with zero vtable, slot allocation, or deferral. `RuneMcpHost`, the host tool catalog
//! (`app_control`), `WindowMcp`, `RuneMcpHub`, and `ClientMcp` load only once a live, writable
//! (or `--client-mcp` non-default headless) server is active and at least one folder requires a
//! `name=rune` client-MCP WebSocket.

#![deny(unsafe_code)]


use std::sync::{Arc, Mutex};

use opencode_feature_workspace_tools::rune_mcp::{
    McpRoute, McpTab, REMOTE_BROWSER_MCP_ERROR, REMOTE_HOST_CONTROL_MCP_ERROR, RuneMcpHost,
    WindowMcp, is_host_control_tool, tools,
};
use opencode_kit::client::Server;
use opencode_kit::client_mcp::{McpCall, McpResult, McpTool};
use opencode_kit::model::SessionInfo;
use opencode_kit::servers::ServerKey;
use rune::Tx;

use crate::{App, Route, Source};

/// The host's own tools (knobs, settings) ahead of the plugins', so a window without a woken
/// plugin still serves them. Cached by plugin tool generation so `reconcile_locked` shares one
/// immutable `Arc<[McpTool]>` instead of deep-cloning tool schemas per folder.
fn catalog() -> Arc<[McpTool]> {
    static CACHE: Mutex<Option<(u64, Arc<[McpTool]>)>> = Mutex::new(None);
    let generation = crate::plugin_host::mcp_tools_generation();
    let cached = {
        let guard = CACHE.lock().ok();
        guard
            .as_ref()
            .and_then(|g| g.as_ref())
            .filter(|(cg, _)| *cg == generation)
            .map(|(_, tools)| Arc::clone(tools))
    };
    if let Some(tools) = cached {
        return tools;
    }
    let plugin = crate::plugin_host::mcp_tools();
    let mut tools = crate::plugin_host::native::app_control::tools();
    tools.reserve(plugin.len());
    tools.extend(plugin.iter().cloned());
    let built: Arc<[McpTool]> = Arc::from(tools);
    if crate::plugin_host::mcp_tools_generation() == generation {
        let old = {
            let Ok(mut guard) = CACHE.lock() else { return built };
            if guard.as_ref().is_some_and(|(cg, _)| *cg >= generation) {
                None
            } else {
                guard.replace((generation, Arc::clone(&built)))
            }
        };
        drop(old);
    }
    built
}

/// Registers desktop's MCP tool catalog and generation counter once per process.
pub(super) fn init_impl() {
    tools::configure(tools::ToolsProvider {
        catalog,
        generation: crate::plugin_host::mcp_tools_generation,
    });
}

fn is_same_machine(s: &App, server_key: &ServerKey) -> bool {
    server_key.is_sidecar()
        && match &*s.source {
            Source::Live { server, .. } => server.is_local(),
            Source::Fixture => true,
        }
}

impl RuneMcpHost for App {
    fn rune_mcp(&self) -> &WindowMcp {
        self.kernel.slots.untracked(super::window_mcp_slot())
    }

    fn rune_mcp_mut(&mut self) -> &mut WindowMcp {
        self.kernel.slots.get_mut(super::window_mcp_slot())
    }

    fn is_launch_waiting(&self) -> bool {
        crate::launch::waiting(self)
    }

    fn client_mcp_flag(&self) -> bool {
        crate::flag("--client-mcp")
    }

    fn live_server(&self) -> Option<(&Server, bool)> {
        match &*self.source {
            Source::Live { server, allow_send, .. } => Some((server, *allow_send)),
            Source::Fixture => None,
        }
    }

    fn route(&self) -> McpRoute<'_> {
        match &*self.route {
            Route::Home | Route::Automations => McpRoute::Home,
            Route::Draft(id) => McpRoute::Draft(id.as_str()),
            Route::Session { server, id } => McpRoute::Session { server, id: id.as_str() },
        }
    }

    fn draft_dir(&self) -> &str {
        App::draft_dir(self)
    }

    fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    fn tab_at(&self, index: usize) -> Option<McpTab<'_>> {
        let active = crate::servers::runtime::active(self);
        let busy_live = super::background_busy_ready(self);
        self.tabs.get(index).map(|t| {
            let busy = if t.is_draft() {
                false
            } else if t.server == *active {
                busy_live && self.family_busy(&t.id)
            } else {
                self.checkout.snap_busy(&t.server, &t.id)
            };
            McpTab {
                id: t.id.as_str(),
                directory: t.directory.as_str(),
                server: &t.server,
                busy,
            }
        })
    }

    fn collect_tabs(&self) -> Vec<McpTab<'_>> {
        let tabs = rune::Tracked::untracked(&self.tabs);
        if tabs.is_empty() {
            return Vec::new();
        }
        let active = crate::servers::runtime::active(self);
        let busy_live = super::background_busy_ready(self);
        let busy_roots = busy_live.then(|| self.busy_roots_untracked());
        let mut out = Vec::with_capacity(tabs.len());
        for t in tabs {
            let busy = if t.is_draft() {
                false
            } else if t.server == *active {
                busy_roots
                    .as_ref()
                    .is_some_and(|roots| roots.contains(t.id.as_str()))
            } else {
                self.checkout.snap_busy(&t.server, &t.id)
            };
            out.push(McpTab {
                id: t.id.as_str(),
                directory: t.directory.as_str(),
                server: &t.server,
                busy,
            });
        }
        out
    }

    fn sessions(&self) -> &[SessionInfo] {
        &self.sessions
    }

    fn session(&self, id: &str) -> Option<&SessionInfo> {
        App::session(self, id)
    }

    fn sessions_version(&self) -> (u64, u64) {
        crate::session_cost::sessions_lineage_version(self)
    }

    fn root_of<'a>(&'a self, id: &'a str) -> &'a str {
        App::root_of(self, id)
    }

    fn active_server(&self) -> &ServerKey {
        crate::servers::runtime::active(self)
    }

    fn browser_mcp_refusal(&self, session_id: &str) -> Option<&'static str> {
        let server_key = crate::servers::runtime::active(self);
        if !is_same_machine(self, server_key) {
            return Some(REMOTE_BROWSER_MCP_ERROR);
        }
        let _ = session_id;
        None
    }

    fn host_control_mcp_refusal(&self) -> Option<&'static str> {
        let server_key = crate::servers::runtime::active(self);
        (!is_same_machine(self, server_key)).then_some(REMOTE_HOST_CONTROL_MCP_ERROR)
    }

    fn dispatch_mcp_call(&mut self, session_id: &str, call: McpCall, tx: &mut Tx) -> Option<McpCall> {
        if is_host_control_tool(&call.name)
            && let Some(reason) = self.host_control_mcp_refusal()
        {
            call.respond(McpResult::error(reason));
            return None;
        }
        // The host's own tools answer before any plugin's, woken or not.
        let call = crate::plugin_host::native::app_control::call(self, call, tx)?;
        crate::plugin_host::mcp_call(self, session_id, call, tx)
    }

    fn expire_plugin_calls(&mut self, tx: &mut Tx) -> bool {
        crate::plugin_host::commands::expire_calls(self, tx)
    }
}

