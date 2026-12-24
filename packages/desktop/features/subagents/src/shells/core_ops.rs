//! Safe `Copy` function-pointer table and single-source dispatch wrappers for `subagent_shells`
//! sharing `subagents`-owned `lib`, `cache`, `jobs`, `marks`, `ownership`, and
//! `<H as SubagentsHost>` vtable items.
//!
//! `CORE_OPS` is registered once by `subagents` (and eagerly before Frame 0 on native desktop),
//! returning a safe no-op, `None`, `false`, or empty value without panicking if called before
//! registration.

#![forbid(unsafe_code)]

use rune::El;
use session_view::palette::Pal;
use session_view::tools::Call;

use super::capsule::Counts;
use super::{FollowStampVersions, Shell, StopTarget};
use crate::SubagentsHost;
use crate::activity::{Kind, Work};

fn has_owned_job_core(host: &dyn SubagentsHost, id: &str) -> bool {
    crate::jobs::owned_by(host, id).next().is_some()
}

fn shell_activity_live_core(
    host: &dyn SubagentsHost,
    session: &str,
    call: &Call<'_>,
    shell: &str,
    note: bool,
) -> bool {
    super::ownership::activity(host, session, call, shell, note).live()
}

fn mark_lead_core(p: &Pal, kind: Kind) -> El {
    crate::marks::lead(p, kind, None)
}

#[inline]
pub(super) fn work(host: &dyn SubagentsHost) -> Work {
    {
        super::work_core(host)
    }
}

#[inline]
pub(super) fn replace(host: &mut dyn SubagentsHost, scope: &str, directory: &str, list: Vec<Shell>) {
    super::replace(host, scope, directory, list);
}

#[inline]
pub(super) fn counts(host: &dyn SubagentsHost, id: &str) -> Counts {
    {
        crate::counts(host, id)
    }
}

#[inline]
pub(super) fn live_counts(host: &dyn SubagentsHost, id: &str) -> Counts {
    {
        crate::live_counts(host, id)
    }
}

#[inline]
pub(super) fn subtree_running(host: &dyn SubagentsHost, id: &str) -> bool {
    {
        crate::subtree_running(host, id)
    }
}

#[inline]
pub(super) fn has_owned_job(host: &dyn SubagentsHost, id: &str) -> bool {
    {
        has_owned_job_core(host, id)
    }
}

#[inline]
pub(super) fn follow_stamp_parts(host: &dyn SubagentsHost) -> Option<FollowStampVersions> {
    {
        super::follow_stamp_parts(host)
    }
}

#[inline]
pub(super) fn shell_activity_live(
    host: &dyn SubagentsHost,
    session: &str,
    call: &Call<'_>,
    shell: &str,
    note: bool,
) -> bool {
    {
        shell_activity_live_core(host, session, call, shell, note)
    }
}

#[inline]
pub(super) fn subagent_stop_target(host: &dyn SubagentsHost, key: String) -> Option<StopTarget> {
    {
        Some(super::subagent_stop_target(host, key))
    }
}

#[inline]
pub(super) fn script_code(host: &dyn SubagentsHost, session: &str, job_id: &str) -> Option<String> {
    {
        crate::jobs::script_code(host, session, job_id)
    }
}

#[inline]
pub(super) fn mark_lead(p: &Pal, kind: Kind) -> El {
    {
        mark_lead_core(p, kind)
    }
}

