//! Production-grade structured logging (`tracing`) with daily rolling files,
//! bounded log retention, and panic hook capture.

use std::path::Path;

use tracing::error;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

const LOG_FILE_PREFIX: &str = "wisp.log";
const DEFAULT_RETENTION_FILES: usize = 7;

/// Guard keeping the non-blocking background log writer alive until process exit.
pub struct LogGuard {
    _worker_guard: WorkerGuard,
}

/// Initializes structured tracing to daily rolling files in `logs_dir` plus stderr in debug builds.
///
/// Honors `WISP_LOG` or `RUST_LOG` environment overrides; defaults to `info` for Wisp crates.
#[optimize(size)]
pub fn init_logging(logs_dir: &Path) -> Result<LogGuard, std::io::Error> {
    std::fs::create_dir_all(logs_dir)?;
    prune_old_logs(logs_dir, DEFAULT_RETENTION_FILES);

    let file_appender = tracing_appender::rolling::daily(logs_dir, LOG_FILE_PREFIX);
    let (non_blocking, worker_guard) = tracing_appender::non_blocking(file_appender);

    let filter = EnvFilter::try_from_env("WISP_LOG")
        .or_else(|_| EnvFilter::try_from_env("RUST_LOG"))
        .unwrap_or_else(|_| {
            EnvFilter::new("warn,wisp_core=info,wisp_platform=info,wisp_sensors=info,wisp_app=info")
        });

    let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let timer = OffsetTime::new(offset, time::format_description::well_known::Rfc3339);

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true)
        .with_timer(timer.clone());

    let stderr_layer = cfg!(debug_assertions).then(|| {
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_target(true)
            .with_timer(timer)
    });

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stderr_layer)
        .try_init();

    install_panic_hook();

    Ok(LogGuard {
        _worker_guard: worker_guard,
    })
}

/// Deletes oldest `wisp.log.*` files exceeding `keep_count` without touching unrelated files.
pub fn prune_old_logs(logs_dir: &Path, keep_count: usize) {
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return;
    };
    let mut managed: Vec<(String, std::path::PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            if !file_type.is_file() {
                return None;
            }
            let name = entry.file_name().into_string().ok()?;
            if name.starts_with(LOG_FILE_PREFIX) {
                Some((name, entry.path()))
            } else {
                None
            }
        })
        .collect();

    if managed.len() <= keep_count {
        return;
    }

    // Daily rolling names (`wisp.log.YYYY-MM-DD`) sort lexicographically in chronological order.
    managed.sort_by(|a, b| a.0.cmp(&b.0));
    let remove_count = managed.len().saturating_sub(keep_count);
    for (_, path) in managed.into_iter().take(remove_count) {
        let _ = std::fs::remove_file(path);
    }
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic>");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        error!(payload = %payload, location = %location, "unhandled panic captured");
        prev(info);
    }));
}
