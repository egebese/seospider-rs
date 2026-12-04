//! Two things a concurrent caller exercises that a single crawl never does.
//!
//! A parallel suite took ~32s for work that takes ~1.2s serially, because every Chrome in the
//! process was given the same profile directory: the name was `{pid}-{millis}` and concurrent
//! launches share both, measured 199 duplicates in 200 calls. The second Chrome refused the
//! profile, and the launch then waited out the full endpoint timeout before retrying.

use sfcore::cdp::launch_profile_name_for_test;

/// The profile name a launch uses must be unique per launch, not per moment.
#[test]
fn profile_names_are_unique_across_concurrent_launches() {
    let names: std::collections::HashSet<String> =
        (0..500).map(|_| launch_profile_name_for_test()).collect();
    assert_eq!(
        names.len(),
        500,
        "concurrent launches shared a profile directory: {} unique names",
        names.len()
    );
    for name in names.iter().take(50) {
        assert!(
            name.starts_with("sf-cdp-"),
            "the profile name lost its prefix: {name}"
        );
    }
}

/// Only the port race is retried.
///
/// Retrying an unusable browser path spent the timeout three times over, so a certain fault took
/// up to 90s to report.
#[test]
fn only_the_port_race_is_retryable() {
    assert!(
        sfcore::cdp::is_port_race_for_test(
            "Chrome DevTools endpoint did not start on port 9222; /chrome said:"
        ),
        "a lost bind must be retried on a fresh port"
    );
    assert!(
        sfcore::cdp::is_port_race_for_test("Address already in use"),
        "an explicit bind failure must be retried"
    );
    assert!(
        !sfcore::cdp::is_port_race_for_test(
            "no Chrome/Chromium found; install Google Chrome or set SF_CHROME"
        ),
        "a missing browser cannot be fixed by another port"
    );
    assert!(
        !sfcore::cdp::is_port_race_for_test("launch /x/chrome: No such file or directory"),
        "a spawn failure cannot be fixed by another port"
    );
    assert!(
        !sfcore::cdp::is_port_race_for_test(
            "/tmp/not-a-browser exited with exit status: 127 before DevTools started; said:"
        ),
        "a process that exited before starting DevTools cannot be fixed by another port"
    );
    assert!(
        sfcore::cdp::is_port_race_for_test(
            "/chrome exited with exit status: 1 before DevTools started; said:\nAddress already in use"
        ),
        "an immediate exit caused by a bind conflict must still retry on a fresh port"
    );
}
