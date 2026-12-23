//! Native acceptance: `tests/e2e/native/credentials.spec.ts`.
//!
//! The credential store itself (write/status/remove and the paused-until-retry behaviour) is
//! driven through the desktop app's workspace store, then the notice of Settings › Images over it.

use desktop_services::credentials::{CredentialErrorCode, CredentialRef, CredentialStatus};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::services::failing_credential_store;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_shell, headless_window, open_headless_session};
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
    open_headless_session(None, 1280.0, 2000.0, AppTheme::Dark, LocalStorage::memory())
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
    drop(guard);

    settings_hides_credential_controls_while_healthy_and_retries_after_denial();
}

/// TS `credentials.spec.ts`: Settings > Images shows no credential notice while the store is
/// healthy, shows the paused section with "Retry access" after a denial, and hides it once retried.
/// Part of the test above: a process holds one headless session.
fn settings_hides_credential_controls_while_healthy_and_retries_after_denial() {
    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let find = |label: &str, role: AccessibleRole| {
        ElementHandle::find_by_accessible_label(&*window, label)
            .find(|el| el.accessible_role() == Some(role))
    };
    let retry = || find("Retry access", AccessibleRole::Button);
    let heading = "Access to saved credentials is paused.";
    shell.borrow_mut().open_settings_at(SettingsPage::Images);
    assert!(shell.borrow().settings_is_open());
    assert!(retry().is_none());
    assert!(find(heading, AccessibleRole::Text).is_none());

    let store = shell.borrow().workspace.borrow().credential_store.clone();
    store
        .lock()
        .expect("lock")
        .write(&reference(), "blocked-value")
        .expect_err("denied");
    shell.borrow_mut().show_settings_page(SettingsPage::Canvas);
    assert!(retry().is_none());
    shell.borrow_mut().show_settings_page(SettingsPage::Images);
    assert!(find(heading, AccessibleRole::Text).is_some());
    retry()
        .expect("Retry access")
        .invoke_accessible_default_action();
    assert!(!store.lock().expect("lock").access_paused());
    assert!(retry().is_none());
    assert!(find(heading, AccessibleRole::Text).is_none());
}
