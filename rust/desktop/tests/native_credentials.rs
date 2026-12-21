//! Native acceptance: `tests/e2e/native/credentials.spec.ts`.
//!
//! The credential store itself (write/status/remove and the paused-until-retry behaviour) is
//! driven through the desktop app's workspace store. The Settings › General credential-access
//! section from the TS spec is missing in Rust, so its two cases stay ignored.

use desktop_services::credentials::{CredentialErrorCode, CredentialRef, CredentialStatus};
use pairdraw_desktop::services::failing_credential_store;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_shell, open_headless_session};
use ui_theme::theme::AppTheme;

fn reference() -> CredentialRef {
    CredentialRef {
        integration_id: "native-test".to_owned(),
        profile_id: "isolation".to_owned(),
        field: "api-key".to_owned(),
    }
}

#[test]
fn credential_store_write_status_remove_and_paused_retry() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    let reference = reference();
    let store = shell.borrow().workspace.borrow().credential_store.clone();
    {
        let mut guard = store.lock().expect("lock");
        assert_eq!(
            guard.status(&reference).expect("status"),
            CredentialStatus::Missing
        );
        guard
            .write(&reference, "disposable-test-value")
            .expect("write");
        assert_eq!(
            guard.status(&reference).expect("status"),
            CredentialStatus::Configured
        );
        guard.remove(&reference).expect("remove");
        assert_eq!(
            guard.status(&reference).expect("status"),
            CredentialStatus::Missing
        );
    }

    // A locked backend pauses interactive access until an explicit retry.
    shell.borrow_mut().workspace.borrow_mut().credential_store =
        failing_credential_store(desktop_services::credentials::BackendError::Locked);
    let locked = shell.borrow().workspace.borrow().credential_store.clone();
    let mut guard = locked.lock().expect("lock");
    let error = guard
        .write(&reference, "blocked-value")
        .expect_err("locked store must fail an interactive write");
    assert_eq!(error.code, CredentialErrorCode::Locked);
    assert!(guard.access_paused());
    guard.retry_access();
    assert!(!guard.access_paused());
}

#[test]
#[ignore = "missing: Settings credential access section (paused notice and Retry access button)"]
fn settings_hides_credential_controls_while_healthy_and_retries_after_denial() {
    // TS `credentials.spec.ts`: Settings › General shows no credential notice while the store is
    // healthy, shows the paused section with a "Retry access" button after a denial, and hides it
    // once retried. `rust/desktop/src/shell/settings.rs` has no credential-access rows.
    panic!("Settings credential access section is not implemented");
}
