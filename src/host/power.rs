// Restarting the machine itself.

use std::time::Duration;

use crate::exec;

/// Queue a reboot. `--no-block` returns once systemd has taken the job, so the
/// answer reaches the browser before the shutdown stops this server, and a
/// refusal (no permission, no systemd) still comes back as a message.
pub async fn reboot() -> Result<(), String> {
    let out = exec::run(
        &["systemctl", "reboot", "--no-block"],
        Duration::from_secs(10),
    )
    .await;
    if out.ok() {
        Ok(())
    } else {
        Err(out.text.trim().to_string())
    }
}
