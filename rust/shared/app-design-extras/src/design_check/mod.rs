//! Design check app logic (`src/app/editor/design-check/`): issue identity, grouping and range
//! queries, row copy and one-step fixes, the per-page background check state machine, and the
//! session that keeps the current page checked while a view shows issues.

pub mod format;
pub mod issues;
pub mod pages;
pub mod session;

pub use format::{
    Allowance, DesignCheckMessages, FULL_RADIUS, IssueAction, IssueSwatch, LintFixRequest,
    issue_action, issue_allowance, issue_detail, issue_swatch, rule_help, rule_title,
};
pub use issues::{
    DESIGN_ISSUE_SEVERITIES, count_issues, group_issues_by_rule, highlight_for_issue,
    issues_within, to_design_issues,
};
pub use pages::{BACKGROUND_DELAY_MS, BACKGROUND_STEP_MS, PageChecks, PageChecksHost, page_of};
pub use session::{
    CHECK_DELAY_MS, DesignCheckEditor, DesignCheckPreferences, DesignCheckSession,
    DesignCheckSnapshot, design_issue_highlight,
};
