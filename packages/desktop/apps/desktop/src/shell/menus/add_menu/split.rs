//! Native desktop host adapter (`#[rune::split("add_menu")]`) for the composer `+`
//! add-menu popover, open-menu keyboard navigation, plugin item assembly, and `/command` / `!shell`
//! submission and `PendingExec` settlement/restore logic.
//!
//! Lightweight state types (`Item`, `Menu`, `Close`, `MenuEvent`, `MenuEffect`, `step_menu`,
//! `AddMenu`, `ADD_MENU`), `has_composer`, `choose_add`, shell-mode transitions (`composer_mode`,
//! `enter_shell`, `exit_shell`, `composer_typed`), closed-menu `add_key` paths (`Bind::Attach` and
//! shell Escape/Backspace), the three Frame-0 toolbar widgets (`trigger`, `shell_hidden`,
//! `exit_shell_button`), and non-command draft promotion (`promote_draft_only`) stay eager in
//! the main module. On native desktop, [`eager_module`] returns the initialized
//! `Copy` vtable synchronously in zero frames via `OnceLock`.

#![deny(unsafe_code)]


use std::sync::OnceLock;

use opencode_kit::client::Prompt;
use opencode_kit::wire_error::WireError;
use rune::{El, KeyEvent, Tx};

use super::{Close, Item, MenuEvent};
use crate::App;
use crate::palette::Pal;

/// `Copy` vtable of plain function pointers returned across `#[rune::split("add_menu")]`.
#[derive(Clone, Copy)]
pub(super) struct AddMenuModule {
    add_menu: fn(&mut App, MenuEvent, &mut Tx),
    open_add_menu: fn(&mut App, bool, &mut Tx),
    close_add_menu: fn(&mut App, Close, &mut Tx),
    open_menu_key: fn(&mut App, Option<Item>, &KeyEvent, &mut Tx) -> bool,
    menu: fn(&App, &Pal) -> Option<[El; 2]>,
    send_command: fn(&mut App, Prompt, bool, &mut Tx),
    submit_shell: fn(&mut App, bool, &mut Tx),
    promote_created: fn(&mut App, Option<&str>, &str, &str, &mut Tx) -> bool,
    confirm_pending_exec: fn(&mut App, &str) -> bool,
    fail_pending_exec_in: fn(&mut App, &str, &str, &WireError) -> bool,
}

fn build_module() -> AddMenuModule {
    AddMenuModule {
        add_menu: App::add_menu_impl,
        open_add_menu: App::open_add_menu_impl,
        close_add_menu: App::close_add_menu_impl,
        open_menu_key: App::open_menu_key_impl,
        menu: super::menu_impl,
        send_command: App::send_command_impl,
        submit_shell: App::submit_shell_impl,
        promote_created: App::promote_created_impl,
        confirm_pending_exec: App::confirm_pending_exec_impl,
        fail_pending_exec_in: App::fail_pending_exec_in_impl,
    }
}

#[inline]
fn eager_module() -> AddMenuModule {
    static MOD: OnceLock<AddMenuModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

pub(super) fn add_menu(s: &mut App, event: MenuEvent, tx: &mut Tx) {
    (eager_module().add_menu)(s, event, tx);
}

pub(super) fn open_add_menu(s: &mut App, keyboard: bool, tx: &mut Tx) {
    (eager_module().open_add_menu)(s, keyboard, tx);
}

pub(super) fn close_add_menu(s: &mut App, why: Close, tx: &mut Tx) {
    (eager_module().close_add_menu)(s, why, tx);
}

pub(super) fn open_menu_key(s: &mut App, active: Option<Item>, ev: &KeyEvent, tx: &mut Tx) -> bool {
    {
        (eager_module().open_menu_key)(s, active, ev, tx)
    }
}

pub(super) fn menu(s: &App, p: &Pal) -> Option<[El; 2]> {
    {
        (eager_module().menu)(s, p)
    }
}

pub(super) fn send_command(s: &mut App, prompt: Prompt, alternate: bool, tx: &mut Tx) {
    (eager_module().send_command)(s, prompt, alternate, tx);
}

pub(super) fn submit_shell(s: &mut App, alternate: bool, tx: &mut Tx) {
    (eager_module().submit_shell)(s, alternate, tx);
}

pub(super) fn promote_created(
    s: &mut App,
    req_id: Option<&str>,
    session: &str,
    directory: &str,
    tx: &mut Tx,
) -> bool {
    {
        (eager_module().promote_created)(s, req_id, session, directory, tx)
    }
}

pub(super) fn confirm_pending_exec(s: &mut App, id: &str) -> bool {
    {
        (eager_module().confirm_pending_exec)(s, id)
    }
}

pub(super) fn fail_pending_exec_in(
    s: &mut App,
    session: &str,
    id: &str,
    error: &WireError,
) -> bool {
    {
        (eager_module().fail_pending_exec_in)(s, session, id, error)
    }
}

