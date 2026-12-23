use ntix_rs::package_manager::choco_ops;

mod common;
use common::MockCommandRunner;

#[tokio::test]
async fn latest_matching_version_parses_output_and_errors_when_empty() {
    let mut runner = MockCommandRunner::new();
    runner.output_responses.insert(
        "choco search mpkg --exact --all-versions".to_string(),
        "mpkg|18.0.0\nmpkg|18.2.5\nother|99.0.0\nmpkg|19.1.0\n".to_string(),
    );
    let result = choco_ops::latest_matching_version(&runner, "mpkg", "18.*")
        .await
        .unwrap();
    assert_eq!(result, Some("18.2.5".to_string()));

    let err = choco_ops::latest_matching_version(&MockCommandRunner::new(), "mpkg", "18.*")
        .await
        .unwrap_err();
    assert!(err.contains("No versions found"), "got: {err}");
}
