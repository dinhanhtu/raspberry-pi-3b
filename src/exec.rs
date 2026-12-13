// Subprocess helper. Every caller passes argv explicitly, so a value that came
// from a form can never be read as shell syntax — no shell is ever spawned.

use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Output {
    pub code: i32,
    pub text: String,
}

impl Output {
    pub fn ok(&self) -> bool {
        self.code == 0
    }
}

pub async fn run(argv: &[&str], timeout: Duration) -> Output {
    let Some((prog, args)) = argv.split_first() else {
        return Output {
            code: 1,
            text: "empty command".into(),
        };
    };
    let mut cmd = tokio::process::Command::new(prog);
    cmd.args(args).kill_on_drop(true);
    match tokio::time::timeout(timeout, cmd.output()).await {
        Err(_) => Output {
            code: 124,
            text: format!("{prog}: timed out after {}s", timeout.as_secs()),
        },
        Ok(Err(err)) if err.kind() == std::io::ErrorKind::NotFound => Output {
            code: 127,
            text: format!("{prog}: not found"),
        },
        Ok(Err(err)) => Output {
            code: 1,
            text: format!("{prog}: {err}"),
        },
        Ok(Ok(out)) => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            Output {
                code: out.status.code().unwrap_or(-1),
                text,
            }
        }
    }
}

/// systemd unit state as a plain word: active / inactive / failed / unknown.
pub async fn service_active(unit: &str) -> String {
    let out = run(&["systemctl", "is-active", unit], Duration::from_secs(3)).await;
    let state = out
        .text
        .trim()
        .lines()
        .last()
        .unwrap_or("")
        .trim()
        .to_string();
    if state.is_empty() {
        if out.ok() {
            "active".into()
        } else {
            "unknown".into()
        }
    } else {
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn returns_output_and_code() {
        let out = run(&["true"], Duration::from_secs(5)).await;
        assert_eq!(out.code, 0);
        let out = run(&["false"], Duration::from_secs(5)).await;
        assert_eq!(out.code, 1);
    }

    #[tokio::test]
    async fn missing_binary_is_127() {
        let out = run(
            &["definitely-not-a-real-binary-xyz"],
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(out.code, 127);
        assert!(out.text.contains("not found"));
    }

    #[tokio::test]
    async fn timeout_is_124() {
        let out = run(&["sleep", "5"], Duration::from_millis(120)).await;
        assert_eq!(out.code, 124);
        assert!(out.text.contains("timed out"));
    }

    #[tokio::test]
    async fn stdout_and_stderr_are_merged() {
        let out = run(
            &["sh", "-c", "echo out; echo err >&2"],
            Duration::from_secs(5),
        )
        .await;
        assert!(out.text.contains("out"));
        assert!(out.text.contains("err"));
    }

    #[tokio::test]
    async fn args_are_not_shell_expanded() {
        let out = run(
            &["printf", "%s", "$(reboot); echo hi"],
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(out.text, "$(reboot); echo hi");
    }

    #[tokio::test]
    async fn unknown_unit_reports_a_word() {
        let state = service_active("definitely-not-a-unit.service").await;
        assert!(
            [
                "inactive",
                "unknown",
                "failed",
                "activating",
                "deactivating"
            ]
            .contains(&state.as_str()),
            "{state}"
        );
    }
}
